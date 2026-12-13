//! Freight documents (agent_docs/design.md §17.7): the VICS-style straight bill of lading of a
//! shipping load, and the packing list of an order.
//!
//! Both are built from what is picked onto the load (`picks` PICKED) and the cartons it is
//! packed in. Quantities are in base units. Weights are gross carton weights where the stock is
//! packed (the scale weight, else the expected weight), and item weight × quantity where it
//! isn't.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{FlowError, FlowResult};
use crate::reports::ManifestAddress;

/// The NMFC freight classes.
pub const FREIGHT_CLASSES: [&str; 18] =
    ["50", "55", "60", "65", "70", "77.5", "85", "92.5", "100", "110", "125", "150", "175", "200", "250", "300", "400", "500"];

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// ------------------------------------------------------------------------------ item freight

/// How an item is described to a carrier.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ItemFreight {
    #[serde(default)]
    pub sku: String,
    /// NMFC class, 50 to 500
    #[serde(default)]
    pub freight_class: Option<String>,
    /// NMFC item number, e.g. 79300-07
    #[serde(default)]
    pub nmfc_code: Option<String>,
    #[serde(default)]
    pub hazmat: bool,
    /// The shipping description of a hazardous item, e.g. "UN1993, Flammable liquid, n.o.s., 3, PG III"
    #[serde(default)]
    pub hazmat_description: Option<String>,
}

pub async fn find_item_freight(conn: &mut SqliteConnection, sku: &str) -> FlowResult<ItemFreight> {
    let f: Option<ItemFreight> = query_as("SELECT sku, freight_class, nmfc_code, hazmat, hazmat_description FROM items WHERE sku = ? AND active")
        .bind(sku)
        .fetch_optional(&mut *conn)
        .await?;
    f.ok_or_else(|| FlowError::NotFound(format!("Item {sku}")))
}

fn clean(v: &Option<String>, max: usize, name: &str) -> FlowResult<Option<String>> {
    let v = v.as_deref().map(str::trim).filter(|v| !v.is_empty());
    match v {
        Some(v) if v.chars().count() > max => Err(FlowError::Invalid(format!("{name} is at most {max} characters"))),
        _ => Ok(v.map(str::to_string)),
    }
}

/// Saves an item's freight description. A hazardous item needs its hazmat description.
pub async fn save_item_freight(conn: &mut SqliteConnection, sku: &str, dto: &ItemFreight, user_id: i64) -> FlowResult<ItemFreight> {
    find_item_freight(conn, sku).await?;
    let class = clean(&dto.freight_class, 8, "freightClass")?;
    if let Some(c) = class.as_deref().filter(|c| !FREIGHT_CLASSES.contains(c)) {
        return Err(FlowError::Invalid(format!("freightClass must be an NMFC class ({}): {c}", FREIGHT_CLASSES.join(", "))));
    }
    let nmfc = clean(&dto.nmfc_code, 20, "nmfcCode")?;
    let hazmat_description = clean(&dto.hazmat_description, 256, "hazmatDescription")?;
    if dto.hazmat && hazmat_description.is_none() {
        return Err(FlowError::Invalid("A hazardous item needs its shipping description (UN number, name, class, packing group)".to_string()));
    }
    query("UPDATE items SET freight_class = ?, nmfc_code = ?, hazmat = ?, hazmat_description = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE sku = ? AND active")
        .bind(&class)
        .bind(&nmfc)
        .bind(dto.hazmat)
        .bind(dto.hazmat.then_some(hazmat_description).flatten())
        .bind(user_id)
        .bind(sku)
        .execute(&mut *conn)
        .await?;
    find_item_freight(conn, sku).await
}

// ------------------------------------------------------------------------------ what is on a load

/// A picked quantity of a lot on the load, with what it is packed in.
#[derive(Debug, Clone, FromRow)]
struct Shipped {
    order_id: Option<i64>,
    sku: String,
    item_name: Option<String>,
    lot_scan_code: Option<String>,
    best_by: Option<DateTime<Utc>>,
    /// The outbound pallet the pick went onto
    pallet_id: Option<i64>,
    qty: i64,
    /// Of `qty`, how much is in cartons
    packed: i64,
    unit_weight: Option<f64>,
    freight_class: Option<String>,
    nmfc_code: Option<String>,
    hazmat: bool,
    hazmat_description: Option<String>,
}

const SHIPPED: &str = "SELECT ol.order_id, lt.sku, i.name AS item_name, lt.scan_code AS lot_scan_code, lt.item_best_by_date AS best_by, p.pallet_id,
        p.qty, COALESCE((SELECT SUM(cc.qty) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id
            WHERE cc.pick_id = p.id AND c.status <> 'CANCELLED' AND c.active), 0) AS packed,
        CAST(i.default_uom_weight AS REAL) AS unit_weight, i.freight_class, i.nmfc_code, COALESCE(i.hazmat, false) AS hazmat, i.hazmat_description
    FROM picks p JOIN lots lt ON lt.id = COALESCE(p.picked_lot_id, p.lot_id) LEFT JOIN items i ON i.sku = lt.sku
    LEFT JOIN order_lines ol ON ol.id = p.order_line_id
    WHERE p.status = 'PICKED' AND p.active";

async fn shipped(conn: &mut SqliteConnection, load_id: i64) -> FlowResult<Vec<Shipped>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!("{SHIPPED} AND p.load_id = ? ORDER BY ol.order_id, lt.sku, p.id"))).bind(load_id).fetch_all(&mut *conn).await?)
}

/// A closed or loaded carton's gross weight: the scale weight, else the expected one.
#[derive(Debug, Clone, FromRow)]
struct CartonWeight {
    order_id: i64,
    weight: Option<f64>,
}

async fn carton_weights(conn: &mut SqliteConnection, load_id: i64) -> FlowResult<Vec<CartonWeight>> {
    Ok(query_as(
        "SELECT order_id, CAST(COALESCE(weight, expected_weight) AS REAL) AS weight FROM cartons
         WHERE load_id = ? AND active AND status <> 'CANCELLED' ORDER BY id",
    )
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?)
}

// ------------------------------------------------------------------------------ bill of lading

/// A line of the carrier information: one per freight description on a stop.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BolCommodity {
    /// The item names, or the hazmat description of a hazardous item
    pub description: String,
    pub freight_class: Option<String>,
    pub nmfc_code: Option<String>,
    pub hazmat: bool,
    pub pieces: i64,
    /// Item weight × pieces; null when an item has no weight
    pub weight: Option<f64>,
}

/// A customer order on a stop.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BolOrder {
    pub order_id: i64,
    pub order_number: String,
    pub customer_po: Option<String>,
    pub cartons: i64,
    pub pieces: i64,
    pub weight: Option<f64>,
}

/// An underlying bill of lading: one consignee.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BolStop {
    /// 1, 2, …
    pub stop: i64,
    /// The master number with the stop, e.g. BOL-DEMO-SHIP-1-1
    pub bol_number: String,
    pub consignee: ManifestAddress,
    pub orders: Vec<BolOrder>,
    pub commodities: Vec<BolCommodity>,
    /// The orders' delivery instructions
    pub instructions: Vec<String>,
    /// Cartons, plus outbound pallets holding unpacked stock
    pub handling_units: i64,
    pub cartons: i64,
    pub pallets: i64,
    pub pieces: i64,
    /// Gross weight: cartons as weighed, unpacked stock by item weight; null if any is unknown
    pub weight: Option<f64>,
    pub hazmat: bool,
}

/// A VICS-style straight bill of lading: the master for the load, and an underlying bill per
/// consignee.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BillOfLading {
    pub load_id: i64,
    pub bol_number: String,
    pub reference_number: Option<String>,
    pub status: String,
    /// When it shipped, or else when it is due
    pub ship_date: Option<DateTime<Utc>>,
    pub carrier_name: Option<String>,
    /// From the truck's gate visit (design.md §15.7)
    pub trailer_number: Option<String>,
    pub seal_number: Option<String>,
    pub dock_name: Option<String>,
    pub shipper: Option<ManifestAddress>,
    pub stops: Vec<BolStop>,
    pub handling_units: i64,
    pub pieces: i64,
    pub weight: Option<f64>,
    pub hazmat: bool,
}

#[derive(FromRow)]
struct BolHead {
    reference_number: Option<String>,
    load_type: String,
    status: String,
    ship_date: Option<DateTime<Utc>>,
    carrier_name: Option<String>,
    trailer_number: Option<String>,
    seal_number: Option<String>,
    dock_name: Option<String>,
}

#[derive(FromRow)]
struct OrderHead {
    id: i64,
    order_number: String,
    customer_po: Option<String>,
    ship_to_name: Option<String>,
    ship_to_address1: Option<String>,
    ship_to_address2: Option<String>,
    ship_to_city: Option<String>,
    ship_to_state: Option<String>,
    ship_to_postal_code: Option<String>,
    ship_to_country: Option<String>,
    ship_to_phone: Option<String>,
    delivery_instructions: Option<String>,
}

impl OrderHead {
    fn address(&self) -> ManifestAddress {
        ManifestAddress {
            name: self.ship_to_name.clone(),
            street1: self.ship_to_address1.clone(),
            street2: self.ship_to_address2.clone(),
            city: self.ship_to_city.clone(),
            state: self.ship_to_state.clone(),
            postal_code: self.ship_to_postal_code.clone(),
            country: self.ship_to_country.clone(),
            contact_name: None,
            contact_phone: self.ship_to_phone.clone(),
        }
    }

    /// Orders to the same place are one stop.
    fn consignee_key(&self) -> String {
        [&self.ship_to_name, &self.ship_to_address1, &self.ship_to_city, &self.ship_to_postal_code]
            .iter()
            .map(|v| v.as_deref().unwrap_or("").trim().to_lowercase())
            .collect::<Vec<_>>()
            .join("|")
    }
}

const ORDER_HEAD: &str = "SELECT id, order_number, customer_po, ship_to_name, ship_to_address1, ship_to_address2, ship_to_city, ship_to_state,
    ship_to_postal_code, ship_to_country, ship_to_phone, delivery_instructions FROM orders WHERE id = ?";

async fn order_head(conn: &mut SqliteConnection, id: i64) -> FlowResult<OrderHead> {
    let o: Option<OrderHead> = query_as(ORDER_HEAD).bind(id).fetch_optional(&mut *conn).await?;
    o.ok_or_else(|| FlowError::NotFound(format!("Order {id}")))
}

async fn shipper(conn: &mut SqliteConnection, warehouse_sql: &str, id: i64) -> FlowResult<Option<ManifestAddress>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!(
        "SELECT w.name, a.street1, a.street2, a.city, a.state, a.postal_code, a.country, a.contact_name, a.contact_phone
         FROM warehouses w LEFT JOIN addresses a ON a.id = w.address_id WHERE w.id = ({warehouse_sql})"
    )))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Sums weights; None when any is unknown.
fn total(weights: impl IntoIterator<Item = Option<f64>>) -> Option<f64> {
    weights.into_iter().try_fold(0.0, |sum, w| w.map(|w| sum + w)).map(round2)
}

/// Not hazmat (so hazmat sorts first), freight class, NMFC code, hazmat description.
type CommodityKey = (bool, String, String, String);

/// The commodity lines of some shipped stock, by freight description.
fn commodities(rows: &[&Shipped]) -> Vec<BolCommodity> {
    let mut groups: BTreeMap<CommodityKey, (Vec<String>, i64, Option<f64>)> = BTreeMap::new();
    for r in rows {
        let key = (
            !r.hazmat,
            r.freight_class.clone().unwrap_or_default(),
            r.nmfc_code.clone().unwrap_or_default(),
            if r.hazmat { r.hazmat_description.clone().unwrap_or_default() } else { String::new() },
        );
        let g = groups.entry(key).or_insert((Vec::new(), 0, Some(0.0)));
        let name = r.item_name.clone().unwrap_or_else(|| r.sku.clone());
        if !g.0.contains(&name) {
            g.0.push(name);
        }
        g.1 += r.qty;
        g.2 = match (g.2, r.unit_weight) {
            (Some(sum), Some(w)) => Some(sum + w * r.qty as f64),
            _ => None,
        };
    }
    groups
        .into_iter()
        .map(|((not_hazmat, class, nmfc, hazmat_description), (names, pieces, weight))| BolCommodity {
            description: if not_hazmat { names.join(", ") } else { hazmat_description },
            freight_class: (!class.is_empty()).then_some(class),
            nmfc_code: (!nmfc.is_empty()).then_some(nmfc),
            hazmat: !not_hazmat,
            pieces,
            weight: weight.map(round2),
        })
        .collect()
}

/// The bill of lading of a shipping load. 409 for a receiving load.
pub async fn bill_of_lading(conn: &mut SqliteConnection, load_id: i64) -> FlowResult<BillOfLading> {
    let head: Option<BolHead> = query_as(
        "SELECT ld.reference_number, ld.load_type, ld.status, COALESCE(ld.completed_at, ld.expected_delivery) AS ship_date, ca.name AS carrier_name,
            (SELECT cd.trailer_number FROM container_loads cl JOIN container_details cd ON cd.id = cl.container_id WHERE cl.load_id = ld.id ORDER BY cd.id DESC LIMIT 1) AS trailer_number,
            (SELECT cd.seal_number FROM container_loads cl JOIN container_details cd ON cd.id = cl.container_id WHERE cl.load_id = ld.id ORDER BY cd.id DESC LIMIT 1) AS seal_number,
            d.name AS dock_name
         FROM loads ld LEFT JOIN companies ca ON ca.id = ld.carrier_company_id LEFT JOIN docks d ON d.id = ld.dock_id WHERE ld.id = ? AND ld.active",
    )
    .bind(load_id)
    .fetch_optional(&mut *conn)
    .await?;
    let head = head.ok_or_else(|| FlowError::NotFound(format!("Load {load_id}")))?;
    if head.load_type != "SHIPPING" {
        return Err(FlowError::Conflict(format!("Load {load_id} is a {} load; a bill of lading is for a shipping load", head.load_type.to_lowercase())));
    }
    let master = format!("BOL-{}", head.reference_number.as_deref().filter(|r| !r.is_empty()).map(str::to_string).unwrap_or_else(|| load_id.to_string()));
    let rows = shipped(conn, load_id).await?;
    let cartons = carton_weights(conn, load_id).await?;

    // Stops: orders grouped by where they go; stock without an order goes to the load's customer.
    let mut stops: Vec<(String, ManifestAddress, Vec<OrderHead>)> = Vec::new();
    let mut order_ids: Vec<i64> = rows.iter().filter_map(|r| r.order_id).chain(cartons.iter().map(|c| c.order_id)).collect();
    order_ids.sort();
    order_ids.dedup();
    for id in order_ids {
        let o = order_head(conn, id).await?;
        let key = o.consignee_key();
        match stops.iter_mut().find(|(k, ..)| *k == key) {
            Some((_, _, orders)) => orders.push(o),
            None => stops.push((key, o.address(), vec![o])),
        }
    }
    let unordered: Vec<&Shipped> = rows.iter().filter(|r| r.order_id.is_none()).collect();

    let mut out = Vec::new();
    let mut add_stop = |consignee: ManifestAddress, orders: Vec<OrderHead>, stock: Vec<&Shipped>| {
        let ids: Vec<i64> = orders.iter().map(|o| o.id).collect();
        let stop_cartons: Vec<&CartonWeight> = cartons.iter().filter(|c| ids.contains(&c.order_id)).collect();
        let mut pallets: Vec<i64> = stock.iter().filter(|r| r.qty > r.packed).filter_map(|r| r.pallet_id).collect();
        pallets.sort();
        pallets.dedup();
        let loose_weight = total(stock.iter().filter(|r| r.qty > r.packed).map(|r| r.unit_weight.map(|w| w * (r.qty - r.packed) as f64)));
        let weight = total(stop_cartons.iter().map(|c| c.weight).chain([loose_weight]));
        let bol_orders = orders
            .iter()
            .map(|o| {
                let mine: Vec<&&Shipped> = stock.iter().filter(|r| r.order_id == Some(o.id)).collect();
                let boxes: Vec<&&CartonWeight> = stop_cartons.iter().filter(|c| c.order_id == o.id).collect();
                let loose = total(mine.iter().filter(|r| r.qty > r.packed).map(|r| r.unit_weight.map(|w| w * (r.qty - r.packed) as f64)));
                BolOrder {
                    order_id: o.id,
                    order_number: o.order_number.clone(),
                    customer_po: o.customer_po.clone(),
                    cartons: boxes.len() as i64,
                    pieces: mine.iter().map(|r| r.qty).sum(),
                    weight: total(boxes.iter().map(|c| c.weight).chain([loose])),
                }
            })
            .collect();
        let commodities = commodities(&stock);
        let stop = out.len() as i64 + 1;
        out.push(BolStop {
            stop,
            bol_number: format!("{master}-{stop}"),
            consignee,
            orders: bol_orders,
            hazmat: commodities.iter().any(|c| c.hazmat),
            commodities,
            instructions: orders.iter().filter_map(|o| o.delivery_instructions.clone()).collect(),
            handling_units: stop_cartons.len() as i64 + pallets.len() as i64,
            cartons: stop_cartons.len() as i64,
            pallets: pallets.len() as i64,
            pieces: stock.iter().map(|r| r.qty).sum(),
            weight,
        });
    };
    for (_, consignee, orders) in stops {
        let ids: Vec<i64> = orders.iter().map(|o| o.id).collect();
        let stock = rows.iter().filter(|r| r.order_id.is_some_and(|o| ids.contains(&o))).collect();
        add_stop(consignee, orders, stock);
    }
    if !unordered.is_empty() {
        let customer: Option<ManifestAddress> = query_as(
            "SELECT CAST(NULL AS TEXT) AS name, a.street1, a.street2, a.city, a.state, a.postal_code, a.country, a.contact_name, a.contact_phone
             FROM addresses a JOIN loads l ON l.customer_address_id = a.id WHERE l.id = ?",
        )
        .bind(load_id)
        .fetch_optional(&mut *conn)
        .await?;
        let consignee = customer.unwrap_or(ManifestAddress {
            name: None,
            street1: None,
            street2: None,
            city: None,
            state: None,
            postal_code: None,
            country: None,
            contact_name: None,
            contact_phone: None,
        });
        add_stop(consignee, vec![], unordered);
    }

    Ok(BillOfLading {
        load_id,
        reference_number: head.reference_number,
        status: head.status,
        ship_date: head.ship_date,
        carrier_name: head.carrier_name,
        trailer_number: head.trailer_number,
        seal_number: head.seal_number,
        dock_name: head.dock_name,
        shipper: shipper(conn, "SELECT warehouse_id FROM loads WHERE id = ?", load_id).await?,
        handling_units: out.iter().map(|s| s.handling_units).sum(),
        pieces: out.iter().map(|s| s.pieces).sum(),
        weight: total(out.iter().map(|s| s.weight)),
        hazmat: out.iter().any(|s| s.hazmat),
        bol_number: master,
        stops: out,
    })
}

// ------------------------------------------------------------------------------ packing list

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackingListItem {
    pub sku: String,
    pub name: Option<String>,
    pub lot_scan_code: Option<String>,
    pub best_by: Option<DateTime<Utc>>,
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackingListCarton {
    /// 1, 2, … of `cartonCount`
    pub number: i64,
    pub sscc: Option<String>,
    pub weight: Option<f64>,
    pub length: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub tracking_number: Option<String>,
    pub contents: Vec<PackingListItem>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackingListLine {
    pub line_number: i64,
    pub sku: String,
    pub name: Option<String>,
    pub qty_ordered: i64,
    /// On this list
    pub qty_shipped: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackingList {
    pub order_id: i64,
    pub order_number: String,
    pub customer_po: Option<String>,
    pub ship_from: Option<ManifestAddress>,
    pub ship_to: ManifestAddress,
    pub load_id: Option<i64>,
    pub load_reference: Option<String>,
    pub delivery_instructions: Option<String>,
    pub lines: Vec<PackingListLine>,
    pub cartons: Vec<PackingListCarton>,
    /// Picked but not in a carton (shipped on the pallet)
    pub loose: Vec<PackingListItem>,
    pub carton_count: i64,
    pub total_units: i64,
}

/// An order's packing list: on one load, or every open or shipped load it is on.
pub async fn packing_list(conn: &mut SqliteConnection, order_id: i64, load_id: Option<i64>) -> FlowResult<PackingList> {
    let order = order_head(conn, order_id).await?;
    let load_reference: Option<String> = match load_id {
        Some(l) => {
            let r: Option<Option<String>> = query_scalar("SELECT reference_number FROM loads WHERE id = ? AND active").bind(l).fetch_optional(&mut *conn).await?;
            r.ok_or_else(|| FlowError::NotFound(format!("Load {l}")))?
        }
        None => None,
    };
    let rows: Vec<Shipped> = query_as(sqlx::AssertSqlSafe(format!(
        "{SHIPPED} AND ol.order_id = ? AND (? IS NULL OR p.load_id = ?)
           AND p.load_id IN (SELECT id FROM loads WHERE status <> 'CANCELLED') ORDER BY lt.sku, p.id"
    )))
    .bind(order_id)
    .bind(load_id)
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut cartons = Vec::new();
    let all = crate::packing::service::find_cartons(conn, Some(order_id), load_id).await?;
    for (i, c) in all.iter().enumerate() {
        let mut contents = Vec::new();
        for content in &c.contents {
            let (name, best_by): (Option<String>, Option<DateTime<Utc>>) = query_as(
                "SELECT i.name, lt.item_best_by_date FROM lots lt LEFT JOIN items i ON i.sku = lt.sku WHERE lt.id = ?",
            )
            .bind(content.lot_id)
            .fetch_one(&mut *conn)
            .await?;
            contents.push(PackingListItem { sku: content.sku.clone(), name, lot_scan_code: content.lot_scan_code.clone(), best_by, qty: content.qty });
        }
        cartons.push(PackingListCarton {
            number: i as i64 + 1,
            sscc: c.scan_code.clone(),
            weight: c.weight.or(c.expected_weight),
            length: c.length,
            width: c.width,
            height: c.height,
            tracking_number: c.tracking_number.clone(),
            contents,
        });
    }
    let loose: Vec<PackingListItem> = rows
        .iter()
        .filter(|r| r.qty > r.packed)
        .map(|r| PackingListItem { sku: r.sku.clone(), name: r.item_name.clone(), lot_scan_code: r.lot_scan_code.clone(), best_by: r.best_by, qty: r.qty - r.packed })
        .collect();
    let mut lines: Vec<PackingListLine> = query_as(
        "SELECT ol.line_number, ol.sku, i.name, ol.qty_ordered, 0 AS qty_shipped FROM order_lines ol LEFT JOIN items i ON i.sku = ol.sku
         WHERE ol.order_id = ? AND ol.active ORDER BY ol.line_number",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    for line in &mut lines {
        line.qty_shipped = rows.iter().filter(|r| r.sku == line.sku).map(|r| r.qty).sum();
    }
    Ok(PackingList {
        order_id,
        order_number: order.order_number.clone(),
        customer_po: order.customer_po.clone(),
        ship_from: shipper(conn, "SELECT warehouse_id FROM orders WHERE id = ?", order_id).await?,
        ship_to: order.address(),
        load_id,
        load_reference,
        delivery_instructions: order.delivery_instructions.clone(),
        lines,
        carton_count: cartons.len() as i64,
        total_units: rows.iter().map(|r| r.qty).sum(),
        cartons,
        loose,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(sku: &str, qty: i64, weight: Option<f64>, class: Option<&str>, hazmat: Option<&str>) -> Shipped {
        Shipped {
            order_id: Some(1),
            sku: sku.into(),
            item_name: Some(format!("{sku} name")),
            lot_scan_code: None,
            best_by: None,
            pallet_id: Some(1),
            qty,
            packed: 0,
            unit_weight: weight,
            freight_class: class.map(str::to_string),
            nmfc_code: None,
            hazmat: hazmat.is_some(),
            hazmat_description: hazmat.map(str::to_string),
        }
    }

    #[test]
    fn commodities_group_by_freight_description_hazmat_first() {
        let rows = [row("A", 2, Some(1.5), Some("70"), None), row("B", 3, Some(2.0), Some("70"), None), row("C", 1, None, Some("85"), Some("UN1993, Paint, 3, PG III"))];
        let refs: Vec<&Shipped> = rows.iter().collect();
        let lines = commodities(&refs);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].hazmat, lines[0].description.as_str(), lines[0].weight), (true, "UN1993, Paint, 3, PG III", None));
        assert_eq!((lines[1].description.as_str(), lines[1].pieces, lines[1].weight), ("A name, B name", 5, Some(9.0)));
        assert_eq!(total([Some(1.004), Some(2.0)]), Some(3.0));
        assert_eq!(total([Some(1.0), None]), None);
    }
}
