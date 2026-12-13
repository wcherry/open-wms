//! Ship confirmation (agent_docs/design.md §17.5): what left on a completed shipping load, per
//! order, line, lot and carton. Sent as the `shipment.confirmed` event and served at
//! `GET /loads/{id}/shipment-notice` for ERPs that pull.

use actix_web::{get, web, Error, HttpResponse};
use serde::Serialize;
use sqlx::{query_as, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult, ServiceError};

/// The notice's format version; raise it on any change that isn't adding a field.
pub const SCHEMA_VERSION: i64 = 1;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShippedLot {
    pub lot_id: i64,
    pub lot_scan_code: Option<String>,
    pub best_by: Option<chrono::DateTime<chrono::Utc>>,
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShippedLine {
    /// Null for a load line without an order
    pub order_line_id: Option<i64>,
    pub line_number: Option<i64>,
    pub sku: String,
    pub qty_ordered: Option<i64>,
    /// Base units on this load
    pub qty_shipped: i64,
    /// Shipped on this and earlier loads
    pub qty_shipped_total: Option<i64>,
    pub lots: Vec<ShippedLot>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShippedCartonItem {
    pub sku: String,
    pub lot_id: i64,
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShippedCarton {
    pub sscc: Option<String>,
    pub weight: Option<f64>,
    pub length: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub tracking_number: Option<String>,
    /// The parcel carrier and service, when the carton has a parcel label (design.md §17.9)
    pub parcel_carrier: Option<String>,
    pub parcel_service: Option<String>,
    pub contents: Vec<ShippedCartonItem>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShippedOrder {
    pub order_id: i64,
    pub order_number: String,
    pub customer_po: Option<String>,
    /// The order's status after this shipment: SHIPPED, or PARTIALLY_SHIPPED
    pub status: String,
    pub lines: Vec<ShippedLine>,
    pub cartons: Vec<ShippedCarton>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShipmentNotice {
    pub schema_version: i64,
    pub load_id: i64,
    pub reference_number: Option<String>,
    pub warehouse_id: i64,
    pub carrier_company_id: Option<i64>,
    pub carrier_name: Option<String>,
    /// From the truck's gate visit, if it was checked in
    pub trailer_number: Option<String>,
    pub seal_number: Option<String>,
    pub shipped_at: Option<chrono::DateTime<chrono::Utc>>,
    pub orders: Vec<ShippedOrder>,
    /// What shipped on load lines without an order
    pub other_lines: Vec<ShippedLine>,
}

#[derive(FromRow)]
struct Head {
    reference_number: Option<String>,
    warehouse_id: i64,
    carrier_company_id: Option<i64>,
    carrier_name: Option<String>,
    trailer_number: Option<String>,
    seal_number: Option<String>,
    completed_at: Option<chrono::DateTime<chrono::Utc>>,
    load_type: String,
    status: String,
}

#[derive(FromRow)]
struct PickedRow {
    order_line_id: Option<i64>,
    sku: String,
    lot_id: i64,
    lot_scan_code: Option<String>,
    best_by: Option<chrono::DateTime<chrono::Utc>>,
    qty: i64,
}

/// The notice for a COMPLETED shipping load (409 for any other load).
pub async fn shipment_notice(conn: &mut SqliteConnection, load_id: i64) -> FlowResult<ShipmentNotice> {
    let head: Option<Head> = query_as(
        "SELECT ld.reference_number, ld.warehouse_id, ld.carrier_company_id, ca.name AS carrier_name,
            (SELECT cd.trailer_number FROM container_loads cl JOIN container_details cd ON cd.id = cl.container_id WHERE cl.load_id = ld.id ORDER BY cd.id DESC LIMIT 1) AS trailer_number,
            (SELECT cd.seal_number FROM container_loads cl JOIN container_details cd ON cd.id = cl.container_id WHERE cl.load_id = ld.id ORDER BY cd.id DESC LIMIT 1) AS seal_number,
            ld.completed_at, ld.load_type, ld.status
         FROM loads ld LEFT JOIN companies ca ON ca.id = ld.carrier_company_id WHERE ld.id = ? AND ld.active",
    )
    .bind(load_id)
    .fetch_optional(&mut *conn)
    .await?;
    let head = head.ok_or_else(|| FlowError::NotFound(format!("Load {load_id}")))?;
    if head.load_type != "SHIPPING" || head.status != "COMPLETED" {
        return Err(FlowError::Conflict(format!("Load {load_id} hasn't shipped: it is a {} load, {}", head.load_type.to_lowercase(), head.status.to_lowercase())));
    }

    let picked: Vec<PickedRow> = query_as(
        "SELECT p.order_line_id, l.sku, l.id AS lot_id, l.scan_code AS lot_scan_code, l.item_best_by_date AS best_by, SUM(p.qty) AS qty
         FROM picks p JOIN lots l ON l.id = p.picked_lot_id
         WHERE p.load_id = ? AND p.status = 'PICKED' AND p.active
         GROUP BY p.order_line_id, l.id ORDER BY p.order_line_id, l.id",
    )
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut other: Vec<ShippedLine> = Vec::new();
    let mut by_line: Vec<(i64, Vec<&PickedRow>)> = Vec::new();
    for row in &picked {
        let lot = ShippedLot { lot_id: row.lot_id, lot_scan_code: row.lot_scan_code.clone(), best_by: row.best_by, qty: row.qty };
        match row.order_line_id {
            Some(line) => match by_line.iter_mut().find(|(l, _)| *l == line) {
                Some((_, rows)) => rows.push(row),
                None => by_line.push((line, vec![row])),
            },
            None => match other.iter_mut().find(|l| l.sku == row.sku) {
                Some(l) => {
                    l.qty_shipped += row.qty;
                    l.lots.push(lot);
                }
                None => other.push(ShippedLine {
                    order_line_id: None,
                    line_number: None,
                    sku: row.sku.clone(),
                    qty_ordered: None,
                    qty_shipped: row.qty,
                    qty_shipped_total: None,
                    lots: vec![lot],
                }),
            },
        }
    }

    let line_ids: Vec<i64> = by_line.iter().map(|(l, _)| *l).collect();
    let mut orders: Vec<ShippedOrder> = Vec::new();
    if !line_ids.is_empty() {
        let ids = line_ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let lines: Vec<crate::orders::service::OrderLine> = query_as(sqlx::AssertSqlSafe(format!(
            "{} AND ol.id IN ({ids}) ORDER BY ol.order_id, ol.line_number",
            crate::orders::service::LINE_SELECT
        )))
        .fetch_all(&mut *conn)
        .await?;
        for line in lines {
            let rows = by_line.iter().find(|(l, _)| *l == line.id).map(|(_, r)| r.clone()).unwrap_or_default();
            let shipped = ShippedLine {
                order_line_id: Some(line.id),
                line_number: Some(line.line_number),
                sku: line.sku.clone(),
                qty_ordered: Some(line.qty_ordered),
                qty_shipped: rows.iter().map(|r| r.qty).sum(),
                qty_shipped_total: Some(line.qty_shipped),
                lots: rows.iter().map(|r| ShippedLot { lot_id: r.lot_id, lot_scan_code: r.lot_scan_code.clone(), best_by: r.best_by, qty: r.qty }).collect(),
            };
            match orders.iter_mut().find(|o| o.order_id == line.order_id) {
                Some(o) => o.lines.push(shipped),
                None => {
                    let (order_number, customer_po, status): (String, Option<String>, String) =
                        query_as("SELECT order_number, customer_po, status FROM orders WHERE id = ?").bind(line.order_id).fetch_one(&mut *conn).await?;
                    orders.push(ShippedOrder { order_id: line.order_id, order_number, customer_po, status, lines: vec![shipped], cartons: vec![] });
                }
            }
        }
    }
    for carton in crate::packing::service::find_cartons(conn, None, Some(load_id)).await? {
        let (parcel_carrier, parcel_service) = crate::parcel::service::carton_service(conn, carton.id).await?.unwrap_or_default();
        if let Some(o) = orders.iter_mut().find(|o| o.order_id == carton.order_id) {
            o.cartons.push(ShippedCarton {
                parcel_carrier,
                parcel_service,
                sscc: carton.scan_code,
                weight: carton.weight,
                length: carton.length,
                width: carton.width,
                height: carton.height,
                tracking_number: carton.tracking_number,
                contents: carton.contents.iter().map(|c| ShippedCartonItem { sku: c.sku.clone(), lot_id: c.lot_id, qty: c.qty }).collect(),
            });
        }
    }

    Ok(ShipmentNotice {
        schema_version: SCHEMA_VERSION,
        load_id,
        reference_number: head.reference_number,
        warehouse_id: head.warehouse_id,
        carrier_company_id: head.carrier_company_id,
        carrier_name: head.carrier_name,
        trailer_number: head.trailer_number,
        seal_number: head.seal_number,
        shipped_at: head.completed_at,
        orders,
        other_lines: other,
    })
}

/// Sends `shipment.confirmed` for a load that has just shipped. Never fails.
pub async fn confirm_shipment(app_state: &AppState, load_id: i64) {
    let notice = match app_state.pool.acquire().await {
        Ok(mut conn) => shipment_notice(&mut conn, load_id).await,
        Err(e) => return log::warn!("Couldn't build the shipment notice of load {load_id}: {e}"),
    };
    match notice.map(|n| serde_json::to_value(n).expect("the notice serializes")) {
        Ok(data) => crate::integrations::emit(app_state, crate::integrations::event::SHIPMENT_CONFIRMED, data),
        Err(e) => log::warn!("Couldn't build the shipment notice of load {load_id}: {e:?}"),
    }
}

/// What shipped on a load, for ERPs that pull
///
/// The same JSON as the `shipment.confirmed` event's `data` (design.md §17.5).
#[utoipa::path(tag = "Loads", path = "/api/loads/{id}/shipment-notice", params(("id" = i64, Path)),
    responses((status = 200, body = ShipmentNotice), (status = 404), (status = 409, description = "Not a completed shipping load")))]
#[get("/loads/{id}/shipment-notice")]
pub async fn get_shipment_notice(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    Ok(HttpResponse::Ok().json(shipment_notice(&mut conn, path.into_inner()).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_shipment_notice);
}
