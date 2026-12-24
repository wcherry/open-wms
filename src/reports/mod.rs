//! Reports and printables (agent_docs/design.md §14.5): inventory valuation, the timesheet
//! export and the load manifest / bill of lading. Labels and badges are drawn by the web app
//! from existing endpoints. Tabular reports answer JSON, or CSV with `format=csv`.

pub mod library;
pub mod registry;
pub mod schedules;

use std::collections::HashMap;

use actix_web::{get, http::header, web, Error, HttpResponse};
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::{query_as, FromRow, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_i64, AppState, FlowError, FlowResult};

/// One CSV field, quoted when it holds a comma, quote or line break. A field that a spreadsheet
/// would read as a formula gets a leading apostrophe.
pub fn csv_field(value: &str) -> String {
    let value = if value.starts_with(['=', '+', '-', '@']) && value.parse::<f64>().is_err() {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

pub(crate) fn csv_row(fields: &[String]) -> String {
    let mut line = fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(",");
    line.push_str("\r\n");
    line
}

pub(crate) fn csv_response(file_name: &str, body: String) -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/csv; charset=utf-8")
        .insert_header((header::CONTENT_DISPOSITION, format!("attachment; filename=\"{file_name}\"")))
        .body(body)
}

pub(crate) fn wants_csv(query: &HashMap<String, String>) -> bool {
    query.get("format").is_some_and(|f| f.eq_ignore_ascii_case("csv"))
}

fn query_date(query: &HashMap<String, String>, key: &str) -> FlowResult<Option<NaiveDate>> {
    match query.get(key) {
        None => Ok(None),
        Some(v) => NaiveDate::parse_from_str(v, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| FlowError::Invalid(format!("{key} must be a date, YYYY-MM-DD"))),
    }
}

// ---------------------------------------------------------------- Inventory valuation

/// One item's (or, by lot, one lot's) on-hand stock (received, stored or picked) in a
/// warehouse, and its value under the warehouse's costing method (design.md §16.10).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ValuationRow {
    pub warehouse_id: i64,
    pub warehouse: String,
    pub sku: String,
    pub name: String,
    /// By lot only
    pub lot_id: Option<i64>,
    /// STANDARD, FIFO or AVERAGE
    pub method: String,
    pub qty: i64,
    /// Value ÷ quantity; `None` when some of the stock has no cost
    pub unit_cost: Option<f64>,
    pub value: Option<f64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Valuation {
    pub rows: Vec<ValuationRow>,
    pub total_qty: i64,
    pub total_value: f64,
    /// Items with stock but no unit cost (left out of the total value)
    pub items_without_cost: i64,
}

pub async fn inventory_valuation(warehouse_id: i64, by_lot: bool, pool: &SqlitePool) -> Result<Valuation, sqlx::Error> {
    let (lot_col, group) = if by_lot { ("l.id", ", l.id") } else { ("NULL", "") };
    let rows: Vec<ValuationRow> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT w.id AS warehouse_id, w.name AS warehouse, i.sku, i.name, {lot_col} AS lot_id, MAX(c.method) AS method,
            CAST(SUM(l.item_qty) AS INTEGER) AS qty,
            CASE WHEN COUNT(c.unit_cost) = COUNT(*) THEN ROUND(SUM(l.item_qty * c.unit_cost) / SUM(l.item_qty), 4) END AS unit_cost,
            CASE WHEN COUNT(c.unit_cost) = COUNT(*) THEN ROUND(SUM(l.item_qty * c.unit_cost), 2) END AS value
        FROM lots l
        JOIN lot_costs_v c ON c.lot_id = l.id
        JOIN items i ON i.sku = l.sku
        JOIN warehouses w ON w.id = l.warehouse_id
        WHERE l.active AND l.status IN ('RECEIVED', 'STORED', 'PICKED') AND l.item_qty > 0 AND (? = 0 OR l.warehouse_id = ?)
        GROUP BY w.id, i.sku{group}
        ORDER BY w.name, i.sku{group}"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    let total_qty = rows.iter().map(|r| r.qty).sum();
    let total_value = (rows.iter().filter_map(|r| r.value).sum::<f64>() * 100.0).round() / 100.0;
    let items_without_cost = rows.iter().filter(|r| r.unit_cost.is_none()).count() as i64;
    Ok(Valuation { rows, total_qty, total_value, items_without_cost })
}

/// Inventory valuation. Admin only.
#[utoipa::path(
    get,
    tag = "Reports",
    path = "/api/reports/inventory-valuation",
    params(
        ("warehouseId" = Option<i64>, Query, description = "Warehouse, or 0 for all (default)"),
        ("byLot" = Option<bool>, Query, description = "One row per lot instead of per item"),
        ("format" = Option<String>, Query, description = "json (default) or csv"),
    ),
    responses((status = 200, body = Valuation), (status = 403, description = "The caller is not an admin")),
)]
#[get("/reports/inventory-valuation")]
pub async fn get_inventory_valuation(
    web::Query(query): web::Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ViewFinancials)?;
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let by_lot = query.get("byLot").is_some_and(|v| v == "true" || v == "1");
    let valuation = inventory_valuation(warehouse_id, by_lot, &app_state.pool).await.map_err(FlowError::from)?;
    if !wants_csv(&query) {
        return Ok(HttpResponse::Ok().json(valuation));
    }
    let mut body = csv_row(&["Warehouse", "SKU", "Item", "Lot", "Method", "Quantity", "Unit cost", "Value"].map(String::from));
    for r in &valuation.rows {
        body.push_str(&csv_row(&[
            r.warehouse.clone(),
            r.sku.clone(),
            r.name.clone(),
            r.lot_id.map(|l| l.to_string()).unwrap_or_default(),
            r.method.clone(),
            r.qty.to_string(),
            r.unit_cost.map(|c| format!("{c:.2}")).unwrap_or_default(),
            r.value.map(|v| format!("{v:.2}")).unwrap_or_default(),
        ]));
    }
    let blank = String::new;
    body.push_str(&csv_row(&["Total".to_string(), blank(), blank(), blank(), blank(), valuation.total_qty.to_string(), blank(), format!("{:.2}", valuation.total_value)]));
    Ok(csv_response("inventory-valuation.csv", body))
}

// ---------------------------------------------------------------- Timesheets

/// Timesheet export: every punch between two dates. Admin only.
#[utoipa::path(
    get,
    tag = "Reports",
    path = "/api/reports/timesheets",
    params(
        ("startDate" = String, Query, description = "First day, YYYY-MM-DD"),
        ("endDate" = String, Query, description = "Last day, YYYY-MM-DD (included)"),
        ("format" = Option<String>, Query, description = "csv (default) or json"),
    ),
    responses(
        (status = 200, description = "CSV: date, username, name, clock in, clock out, minutes worked"),
        (status = 400, description = "Missing or bad dates"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[get("/reports/timesheets")]
pub async fn get_timesheet_export(
    web::Query(query): web::Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageWorkforce)?;
    let (Some(start), Some(end)) = (query_date(&query, "startDate")?, query_date(&query, "endDate")?) else {
        return Err(FlowError::Invalid("startDate and endDate are required".to_string()).into());
    };
    if end < start || (end - start).num_days() > 366 {
        return Err(FlowError::Invalid("endDate must be on or after startDate, and at most a year later".to_string()).into());
    }
    let punches = crate::workers::find_timeclocks(None, start, end + chrono::Duration::days(1), true, &app_state.pool)
        .await
        .map_err(FlowError::from)?;
    if query.get("format").is_some_and(|f| f.eq_ignore_ascii_case("json")) {
        return Ok(HttpResponse::Ok().json(punches));
    }
    let mut body = csv_row(&["Date", "Username", "Name", "Clock in", "Clock out", "Minutes worked"].map(String::from));
    for p in &punches {
        body.push_str(&csv_row(&[
            p.date.format("%Y-%m-%d").to_string(),
            p.username.clone(),
            p.full_name.clone(),
            p.clock_in_time.format("%H:%M").to_string(),
            p.clock_out_time.map(|t| t.format("%H:%M").to_string()).unwrap_or_default(),
            p.time_worked.to_string(),
        ]));
    }
    Ok(csv_response(&format!("timesheets-{start}-to-{end}.csv"), body))
}

// ---------------------------------------------------------------- Load manifest / BOL

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ManifestAddress {
    pub name: Option<String>,
    pub street1: Option<String>,
    pub street2: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub postal_code: Option<String>,
    pub country: Option<String>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ManifestLine {
    pub pallet_id: i64,
    pub pallet_scan_code: Option<String>,
    pub lot_id: i64,
    pub sku: String,
    pub name: Option<String>,
    pub qty: i64,
    pub uom: Option<String>,
    pub best_by: Option<chrono::DateTime<chrono::Utc>>,
    /// Unit weight × quantity, when the item has a weight
    pub weight: Option<f64>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ManifestLoad {
    pub id: i64,
    pub load_type: String,
    pub status: String,
    pub reference_number: Option<String>,
    pub dock_name: Option<String>,
    pub expected_delivery: Option<chrono::DateTime<chrono::Utc>>,
    pub actual_delivery: Option<chrono::DateTime<chrono::Utc>>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    /// The carrier (design.md §15.6)
    pub carrier_name: Option<String>,
}

/// A load's manifest: for a shipping load it is also the bill of lading (the warehouse ships to
/// the customer); for a receiving load the warehouse is the consignee.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub load: ManifestLoad,
    pub warehouse: Option<ManifestAddress>,
    pub customer: Option<ManifestAddress>,
    pub lines: Vec<ManifestLine>,
    pub total_pallets: i64,
    pub total_units: i64,
    pub total_weight: Option<f64>,
}

pub async fn load_manifest(load_id: i64, pool: &SqlitePool) -> FlowResult<Manifest> {
    let load: ManifestLoad = query_as(
        "SELECT l.id, l.load_type, l.status, l.reference_number, d.name AS dock_name, l.expected_delivery, l.actual_delivery, l.completed_at, c.name AS carrier_name
        FROM loads l LEFT JOIN docks d ON d.id = l.dock_id LEFT JOIN companies c ON c.id = l.carrier_company_id WHERE l.id = ? AND l.active",
    )
    .bind(load_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| FlowError::NotFound(format!("Load {load_id}")))?;
    let warehouse: Option<ManifestAddress> = query_as(
        "SELECT w.name, a.street1, a.street2, a.city, a.state, a.postal_code, a.country, a.contact_name, a.contact_phone
         FROM loads l JOIN warehouses w ON w.id = l.warehouse_id LEFT JOIN addresses a ON a.id = w.address_id WHERE l.id = ?",
    )
    .bind(load_id)
    .fetch_optional(pool)
    .await?;
    let customer: Option<ManifestAddress> = query_as(
        "SELECT CAST(NULL AS TEXT) AS name, a.street1, a.street2, a.city, a.state, a.postal_code, a.country, a.contact_name, a.contact_phone
         FROM addresses a JOIN loads l ON l.customer_address_id = a.id WHERE l.id = ?",
    )
    .bind(load_id)
    .fetch_optional(pool)
    .await?;
    let lines: Vec<ManifestLine> = query_as(
        "SELECT p.id AS pallet_id, p.scan_code AS pallet_scan_code, lt.id AS lot_id, lt.sku, i.name, lt.item_qty AS qty,
            i.default_uom AS uom, lt.item_best_by_date AS best_by,
            CASE WHEN i.default_uom_weight IS NULL THEN NULL ELSE ROUND(lt.item_qty * CAST(i.default_uom_weight AS REAL), 2) END AS weight,
            lt.status
        FROM pallets p
        JOIN lots lt ON lt.pallet_id = p.id AND lt.active
        LEFT JOIN items i ON i.sku = lt.sku
        WHERE p.load_id = ? AND p.active
        ORDER BY p.id, lt.sku, lt.id",
    )
    .bind(load_id)
    .fetch_all(pool)
    .await?;
    let mut pallets: Vec<i64> = lines.iter().map(|l| l.pallet_id).collect();
    pallets.dedup();
    let total_units = lines.iter().map(|l| l.qty).sum();
    let weights: Vec<f64> = lines.iter().filter_map(|l| l.weight).collect();
    let total_weight = (!weights.is_empty()).then(|| (weights.iter().sum::<f64>() * 100.0).round() / 100.0);
    Ok(Manifest { load, warehouse, customer, lines, total_pallets: pallets.len() as i64, total_units, total_weight })
}

/// A load's manifest (bill of lading for a shipping load)
#[utoipa::path(
    get,
    tag = "Reports",
    path = "/api/loads/{id}/manifest",
    params(("id" = i64, Path, description = "Id of the load")),
    responses((status = 200, body = Manifest), (status = 404, description = "No such load")),
)]
#[get("/loads/{id:[0-9]+}/manifest")]
pub async fn get_load_manifest(path: web::Path<i64>, _user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(load_manifest(path.into_inner(), &app_state.pool).await?))
}

// ---------------------------------------------------------------- Cost of goods shipped

/// What was shipped of one item in a warehouse between two dates, and what it cost (the SHIP
/// ledger rows' value; design.md §16.10).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CogsRow {
    pub warehouse_id: i64,
    pub warehouse: String,
    pub sku: String,
    pub name: Option<String>,
    pub qty: i64,
    /// The cost of what was shipped; rows with no cost are left out (see `qtyWithoutCost`)
    pub cost: f64,
    pub qty_without_cost: i64,
    /// Returned by customers in the same days (RETURN rows; design.md §18.2)
    pub qty_returned: i64,
    /// What the returns came back at
    pub returned_cost: f64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostOfGoodsShipped {
    pub rows: Vec<CogsRow>,
    pub total_qty: i64,
    pub total_cost: f64,
    pub total_returned_qty: i64,
    pub total_returned_cost: f64,
}

pub async fn cost_of_goods_shipped(warehouse_id: i64, start: NaiveDate, end: NaiveDate, pool: &SqlitePool) -> Result<CostOfGoodsShipped, sqlx::Error> {
    let rows: Vec<CogsRow> = query_as(
        "SELECT w.id AS warehouse_id, w.name AS warehouse, t.sku, MAX(i.name) AS name,
            CAST(-SUM(CASE WHEN t.txn_type = 'SHIP' THEN t.qty_delta ELSE 0 END) AS INTEGER) AS qty,
            ROUND(-COALESCE(SUM(CASE WHEN t.txn_type = 'SHIP' THEN t.extended_cost END), 0), 2) AS cost,
            CAST(-SUM(CASE WHEN t.txn_type = 'SHIP' AND t.extended_cost IS NULL THEN t.qty_delta ELSE 0 END) AS INTEGER) AS qty_without_cost,
            CAST(SUM(CASE WHEN t.txn_type = 'RETURN' THEN t.qty_delta ELSE 0 END) AS INTEGER) AS qty_returned,
            ROUND(COALESCE(SUM(CASE WHEN t.txn_type = 'RETURN' THEN t.extended_cost END), 0), 2) AS returned_cost
        FROM inventory_transactions t
        JOIN warehouses w ON w.id = t.warehouse_id
        LEFT JOIN items i ON i.sku = t.sku
        WHERE t.txn_type IN ('SHIP', 'RETURN') AND (? = 0 OR t.warehouse_id = ?) AND date(t.created_at) >= date(?) AND date(t.created_at) <= date(?)
        GROUP BY w.id, t.sku
        ORDER BY w.name, t.sku",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(start.to_string())
    .bind(end.to_string())
    .fetch_all(pool)
    .await?;
    let total_qty = rows.iter().map(|r| r.qty).sum();
    let total_cost = (rows.iter().map(|r| r.cost).sum::<f64>() * 100.0).round() / 100.0;
    let total_returned_qty = rows.iter().map(|r| r.qty_returned).sum();
    let total_returned_cost = (rows.iter().map(|r| r.returned_cost).sum::<f64>() * 100.0).round() / 100.0;
    Ok(CostOfGoodsShipped { rows, total_qty, total_cost, total_returned_qty, total_returned_cost })
}

/// Cost of goods shipped. Needs VIEW_FINANCIALS.
#[utoipa::path(
    get,
    tag = "Reports",
    path = "/api/reports/cost-of-goods-shipped",
    params(
        ("warehouseId" = Option<i64>, Query, description = "Warehouse, or 0 for all (default)"),
        ("startDate" = String, Query, description = "First day, YYYY-MM-DD"),
        ("endDate" = String, Query, description = "Last day, YYYY-MM-DD (included)"),
        ("format" = Option<String>, Query, description = "json (default) or csv"),
    ),
    responses((status = 200, body = CostOfGoodsShipped), (status = 400), (status = 403)),
)]
#[get("/reports/cost-of-goods-shipped")]
pub async fn get_cost_of_goods_shipped(
    web::Query(query): web::Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ViewFinancials)?;
    let (Some(start), Some(end)) = (query_date(&query, "startDate")?, query_date(&query, "endDate")?) else {
        return Err(FlowError::Invalid("startDate and endDate are required".to_string()).into());
    };
    if end < start || (end - start).num_days() > 366 {
        return Err(FlowError::Invalid("endDate must be on or after startDate, and at most a year later".to_string()).into());
    }
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let report = cost_of_goods_shipped(warehouse_id, start, end, &app_state.pool).await.map_err(FlowError::from)?;
    if !wants_csv(&query) {
        return Ok(HttpResponse::Ok().json(report));
    }
    let mut body = csv_row(&["Warehouse", "SKU", "Item", "Quantity", "Cost", "Quantity without cost", "Returned", "Returned cost"].map(String::from));
    for r in &report.rows {
        body.push_str(&csv_row(&[
            r.warehouse.clone(),
            r.sku.clone(),
            r.name.clone().unwrap_or_default(),
            r.qty.to_string(),
            format!("{:.2}", r.cost),
            r.qty_without_cost.to_string(),
            r.qty_returned.to_string(),
            format!("{:.2}", r.returned_cost),
        ]));
    }
    body.push_str(&csv_row(&[
        "Total".to_string(),
        String::new(),
        String::new(),
        report.total_qty.to_string(),
        format!("{:.2}", report.total_cost),
        String::new(),
        report.total_returned_qty.to_string(),
        format!("{:.2}", report.total_returned_cost),
    ]));
    Ok(csv_response("cost-of-goods-shipped.csv", body))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_inventory_valuation).service(get_cost_of_goods_shipped).service(get_timesheet_export).service(get_load_manifest);
}

#[cfg(test)]
mod tests {
    use super::csv_field;

    #[test]
    fn csv_fields_are_quoted_and_formulas_defused() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(csv_field("-12.5"), "-12.5");
    }
}
