//! Customer orders and planning them onto shipping loads (agent_docs/design.md §17.1, §17.2).
//!
//! An order is what a customer wants; a load is what leaves the dock. Planning an order line
//! onto a load adds a `load_lines` row with `order_line_id`, so FEFO allocation, picking and
//! shipping work unchanged. How much of a line is planned, allocated, picked and shipped is
//! computed from `load_lines` and `picks` ([`LINE_SELECT`]), and the order's status follows
//! from those numbers ([`refresh_orders`]) unless the order is on hold or cancelled.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::inventory::uom;
use crate::loads::status::{LoadStatus, SHIPPING};

pub mod order_status {
    pub const NEW: &str = "NEW";
    pub const ALLOCATED: &str = "ALLOCATED";
    pub const PICKING: &str = "PICKING";
    pub const PICKED: &str = "PICKED";
    /// Everything ordered is picked and in closed cartons (design.md §17.4)
    pub const PACKED: &str = "PACKED";
    pub const PARTIALLY_SHIPPED: &str = "PARTIALLY_SHIPPED";
    pub const SHIPPED: &str = "SHIPPED";
    pub const ON_HOLD: &str = "ON_HOLD";
    pub const CANCELLED: &str = "CANCELLED";
    pub const ALL: [&str; 9] = [NEW, ALLOCATED, PICKING, PICKED, PACKED, PARTIALLY_SHIPPED, SHIPPED, ON_HOLD, CANCELLED];
    /// Statuses whose orders can't be planned, allocated or changed further by planning.
    pub const CLOSED: [&str; 3] = [SHIPPED, ON_HOLD, CANCELLED];
}

pub const SHIP_METHODS: [&str; 4] = ["LTL", "FTL", "PARCEL", "PICKUP"];

// ------------------------------------------------------------------------------ types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: i64,
    pub warehouse_id: i64,
    pub order_number: String,
    pub customer_company_id: Option<i64>,
    /// The customer's name, for display
    pub customer_name: Option<String>,
    pub customer_po: Option<String>,
    pub ship_to_name: Option<String>,
    pub ship_to_address1: Option<String>,
    pub ship_to_address2: Option<String>,
    pub ship_to_city: Option<String>,
    pub ship_to_state: Option<String>,
    pub ship_to_postal_code: Option<String>,
    pub ship_to_country: Option<String>,
    pub ship_to_phone: Option<String>,
    pub ship_to_email: Option<String>,
    pub requested_ship_date: Option<chrono::DateTime<chrono::Utc>>,
    pub requested_delivery_date: Option<chrono::DateTime<chrono::Utc>>,
    /// 1 (most urgent) to 5
    pub priority: i64,
    /// LTL, FTL, PARCEL or PICKUP
    pub ship_method: Option<String>,
    pub carrier_company_id: Option<i64>,
    /// The carrier's name, for display
    pub carrier_name: Option<String>,
    pub service_level: Option<String>,
    /// NEW, ALLOCATED, PICKING, PICKED, PARTIALLY_SHIPPED, SHIPPED, ON_HOLD or CANCELLED
    pub status: String,
    pub hold_reason: Option<String>,
    pub notes: Option<String>,
    pub delivery_instructions: Option<String>,
    /// Sum over the lines, in base units
    pub qty_ordered: i64,
    pub qty_planned: i64,
    pub qty_allocated: i64,
    pub qty_picked: i64,
    /// In closed or loaded cartons
    pub qty_packed: i64,
    pub qty_shipped: i64,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrderLine {
    pub id: i64,
    pub order_id: i64,
    pub line_number: i64,
    pub sku: String,
    /// The item's name
    pub name: Option<String>,
    /// In the item's base unit
    pub qty_ordered: i64,
    /// On open or completed shipping loads (a completed load counts what it shipped)
    pub qty_planned: i64,
    /// In pending or picked picks
    pub qty_allocated: i64,
    pub qty_picked: i64,
    /// In closed or loaded cartons (design.md §17.4)
    pub qty_packed: i64,
    /// Picked onto loads that have completed
    pub qty_shipped: i64,
    /// Only this lot (scan code) may be picked
    pub lot_scan_code: Option<String>,
    /// Only lots with at least this many days before their best-by date may be picked
    pub min_days_to_expiry: Option<i64>,
    /// The ordered quantity in the item's units, e.g. "2 PL + 6 CS"
    #[sqlx(skip)]
    #[serde(default)]
    pub qty_display: Option<String>,
}

/// A load an order is planned onto.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrderLoad {
    pub load_id: i64,
    pub reference_number: String,
    pub status: String,
    pub expected_delivery: chrono::DateTime<chrono::Utc>,
    /// How much of the order is planned onto this load
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrderDetail {
    pub order: Order,
    pub lines: Vec<OrderLine>,
    pub loads: Vec<OrderLoad>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrderLineDto {
    /// May be left empty when `gtin` is given
    #[serde(default)]
    pub sku: String,
    /// In `uom`, or the item's base unit
    pub qty: i64,
    /// A unit of the item (e.g. CS); absent means the base unit
    #[serde(default)]
    pub uom: Option<String>,
    /// A GTIN instead of the SKU (gives the item and the unit)
    #[serde(default)]
    pub gtin: Option<String>,
    #[serde(default)]
    pub lot_scan_code: Option<String>,
    #[serde(default)]
    pub min_days_to_expiry: Option<i64>,
}

/// A new order, or the full new state of one being edited.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrderDto {
    pub warehouse_id: i64,
    /// Unique per warehouse; sending the same number again is a 409, so an ERP can resend safely
    pub order_number: String,
    /// A company that is a customer
    #[serde(default)]
    pub customer_company_id: Option<i64>,
    #[serde(default)]
    pub customer_po: Option<String>,
    #[serde(default)]
    pub ship_to_name: Option<String>,
    #[serde(default)]
    pub ship_to_address1: Option<String>,
    #[serde(default)]
    pub ship_to_address2: Option<String>,
    #[serde(default)]
    pub ship_to_city: Option<String>,
    #[serde(default)]
    pub ship_to_state: Option<String>,
    #[serde(default)]
    pub ship_to_postal_code: Option<String>,
    #[serde(default)]
    pub ship_to_country: Option<String>,
    #[serde(default)]
    pub ship_to_phone: Option<String>,
    #[serde(default)]
    pub ship_to_email: Option<String>,
    #[serde(default)]
    pub requested_ship_date: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub requested_delivery_date: Option<chrono::DateTime<chrono::Utc>>,
    /// 1 (most urgent) to 5; default 3
    #[serde(default)]
    pub priority: Option<i64>,
    /// LTL, FTL, PARCEL or PICKUP
    #[serde(default)]
    pub ship_method: Option<String>,
    /// A company that is a carrier
    #[serde(default)]
    pub carrier_company_id: Option<i64>,
    #[serde(default)]
    pub service_level: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    /// For the carrier, printed on the bill of lading (design.md §17.7)
    #[serde(default)]
    pub delivery_instructions: Option<String>,
    pub lines: Vec<OrderLineDto>,
}

/// Hold, release or cancel an order.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrderActionDto {
    /// HOLD, RELEASE or CANCEL
    pub action: String,
    /// Why (kept with a hold)
    #[serde(default)]
    pub reason: Option<String>,
}

/// An order whose status changed, for the `order.status_changed` event.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderChange {
    pub order_id: i64,
    pub order_number: String,
    pub warehouse_id: i64,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default)]
pub struct OrderFilter {
    pub warehouse_id: i64,
    pub statuses: Vec<String>,
    pub customer_company_id: Option<i64>,
    /// Order number, customer PO or ship-to name contains this
    pub search: Option<String>,
    /// Requested ship date from / to (YYYY-MM-DD, inclusive)
    pub from: Option<String>,
    pub to: Option<String>,
}

// ------------------------------------------------------------------------------ reading

/// Every active order line with its computed quantities. Picks and lines on cancelled loads
/// don't count; a completed load counts what was picked onto it, so the rest can be planned again.
pub const LINE_SELECT: &str = "SELECT ol.id, ol.order_id, ol.line_number, ol.sku, i.name, ol.qty_ordered,
    COALESCE((SELECT SUM(CASE WHEN ld.status = 'COMPLETED'
                THEN COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.load_line_id = ll.id AND p.status = 'PICKED' AND p.active), 0)
                ELSE ll.qty END)
        FROM load_lines ll JOIN loads ld ON ld.id = ll.load_id
        WHERE ll.order_line_id = ol.id AND ll.active AND ld.active AND ld.status <> 'CANCELLED'), 0) AS qty_planned,
    COALESCE((SELECT SUM(p.qty) FROM picks p JOIN loads ld ON ld.id = p.load_id
        WHERE p.order_line_id = ol.id AND p.status IN ('PENDING', 'PICKED') AND p.active AND ld.status <> 'CANCELLED'), 0) AS qty_allocated,
    COALESCE((SELECT SUM(p.qty) FROM picks p JOIN loads ld ON ld.id = p.load_id
        WHERE p.order_line_id = ol.id AND p.status = 'PICKED' AND p.active AND ld.status <> 'CANCELLED'), 0) AS qty_picked,
    COALESCE((SELECT SUM(cc.qty) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id
        WHERE cc.order_line_id = ol.id AND c.active AND c.status IN ('CLOSED', 'LOADED')), 0) AS qty_packed,
    COALESCE((SELECT SUM(p.qty) FROM picks p JOIN loads ld ON ld.id = p.load_id
        WHERE p.order_line_id = ol.id AND p.status = 'PICKED' AND p.active AND ld.status = 'COMPLETED'), 0) AS qty_shipped,
    ol.lot_scan_code, ol.min_days_to_expiry
  FROM order_lines ol LEFT JOIN items i ON i.sku = ol.sku
  WHERE ol.active";

const ORDER_SELECT: &str = "SELECT o.id, o.warehouse_id, o.order_number, o.customer_company_id, cu.name AS customer_name, o.customer_po,
    o.ship_to_name, o.ship_to_address1, o.ship_to_address2, o.ship_to_city, o.ship_to_state, o.ship_to_postal_code,
    o.ship_to_country, o.ship_to_phone, o.ship_to_email, o.requested_ship_date, o.requested_delivery_date, o.priority,
    o.ship_method, o.carrier_company_id, ca.name AS carrier_name, o.service_level, o.status, o.hold_reason, o.notes, o.delivery_instructions,
    COALESCE(q.qty_ordered, 0) AS qty_ordered, COALESCE(q.qty_planned, 0) AS qty_planned, COALESCE(q.qty_allocated, 0) AS qty_allocated,
    COALESCE(q.qty_picked, 0) AS qty_picked, COALESCE(q.qty_packed, 0) AS qty_packed, COALESCE(q.qty_shipped, 0) AS qty_shipped, o.created_at, o.updated_at
  FROM orders o
  LEFT JOIN companies cu ON cu.id = o.customer_company_id
  LEFT JOIN companies ca ON ca.id = o.carrier_company_id
  LEFT JOIN (SELECT order_id, SUM(qty_ordered) AS qty_ordered, SUM(qty_planned) AS qty_planned, SUM(qty_allocated) AS qty_allocated,
        SUM(qty_picked) AS qty_picked, SUM(qty_packed) AS qty_packed, SUM(qty_shipped) AS qty_shipped FROM (LINES) GROUP BY order_id) q ON q.order_id = o.id";

fn order_select() -> String {
    ORDER_SELECT.replace("LINES", LINE_SELECT)
}

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

pub async fn find_orders(conn: &mut SqliteConnection, filter: &OrderFilter, page: i64, page_size: i64) -> FlowResult<(Vec<Order>, i64)> {
    let mut wheres = vec!["o.active".to_string()];
    let mut binds: Vec<String> = Vec::new();
    if filter.warehouse_id > 0 {
        wheres.push(format!("o.warehouse_id = {}", filter.warehouse_id));
    }
    if !filter.statuses.is_empty() {
        wheres.push(format!("o.status IN ({})", vec!["?"; filter.statuses.len()].join(", ")));
        binds.extend(filter.statuses.iter().cloned());
    }
    if let Some(c) = filter.customer_company_id {
        wheres.push(format!("o.customer_company_id = {c}"));
    }
    if let Some(s) = &filter.search {
        wheres.push("(o.order_number LIKE ? OR o.customer_po LIKE ? OR o.ship_to_name LIKE ?)".to_string());
        let like = format!("%{s}%");
        binds.extend([like.clone(), like.clone(), like]);
    }
    if let Some(from) = &filter.from {
        wheres.push("date(o.requested_ship_date) >= date(?)".to_string());
        binds.push(from.clone());
    }
    if let Some(to) = &filter.to {
        wheres.push("date(o.requested_ship_date) <= date(?)".to_string());
        binds.push(to.clone());
    }
    let where_sql = wheres.join(" AND ");

    let count_sql = format!("SELECT COUNT(*) FROM orders o WHERE {where_sql}");
    let mut count = query_scalar(sql(count_sql));
    for b in &binds {
        count = count.bind(b);
    }
    let total: i64 = count.fetch_one(&mut *conn).await?;

    let list_sql = format!(
        "{} WHERE {where_sql} ORDER BY o.status IN ('SHIPPED', 'CANCELLED'), o.requested_ship_date IS NULL, o.requested_ship_date, o.priority, o.id
         LIMIT {page_size} OFFSET {}",
        order_select(),
        page * page_size
    );
    let mut list = query_as(sql(list_sql));
    for b in &binds {
        list = list.bind(b);
    }
    Ok((list.fetch_all(&mut *conn).await?, total))
}

pub async fn find_order(conn: &mut SqliteConnection, id: i64) -> FlowResult<Order> {
    let found: Option<Order> = query_as(sql(format!("{} WHERE o.id = ? AND o.active", order_select())))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    found.ok_or_else(|| FlowError::NotFound(format!("Order {id}")))
}

pub async fn find_lines(conn: &mut SqliteConnection, order_id: i64) -> FlowResult<Vec<OrderLine>> {
    let mut lines: Vec<OrderLine> = query_as(sql(format!("{LINE_SELECT} AND ol.order_id = ? ORDER BY ol.line_number")))
        .bind(order_id)
        .fetch_all(&mut *conn)
        .await?;
    let book = uom::units_for_skus(conn, lines.iter().map(|l| l.sku.clone())).await?;
    for line in lines.iter_mut() {
        line.qty_display = Some(uom::display(book.get(&line.sku).map(Vec::as_slice).unwrap_or(&[]), line.qty_ordered));
    }
    Ok(lines)
}

pub async fn find_detail(conn: &mut SqliteConnection, id: i64) -> FlowResult<OrderDetail> {
    let order = find_order(conn, id).await?;
    let lines = find_lines(conn, id).await?;
    let loads: Vec<OrderLoad> = query_as(
        "SELECT ld.id AS load_id, ld.reference_number, ld.status, ld.expected_delivery, SUM(ll.qty) AS qty
         FROM load_lines ll JOIN order_lines ol ON ol.id = ll.order_line_id JOIN loads ld ON ld.id = ll.load_id
         WHERE ol.order_id = ? AND ll.active AND ld.active
         GROUP BY ld.id ORDER BY ld.expected_delivery, ld.id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(OrderDetail { order, lines, loads })
}

/// The orders with lines on a load.
pub async fn orders_on_load(conn: &mut SqliteConnection, load_id: i64) -> Result<Vec<i64>, sqlx::Error> {
    query_scalar("SELECT DISTINCT ol.order_id FROM load_lines ll JOIN order_lines ol ON ol.id = ll.order_line_id WHERE ll.load_id = ?")
        .bind(load_id)
        .fetch_all(conn)
        .await
}

// ------------------------------------------------------------------------------ status

/// The status an order's lines put it in (ignoring holds and cancellation).
pub fn status_from_lines(lines: &[OrderLine]) -> &'static str {
    let total = |f: fn(&OrderLine) -> i64| lines.iter().map(|l| f(l).min(l.qty_ordered)).sum::<i64>();
    let ordered: i64 = lines.iter().map(|l| l.qty_ordered).sum();
    let (allocated, picked, shipped) = (total(|l| l.qty_allocated), total(|l| l.qty_picked), total(|l| l.qty_shipped));
    let packed = total(|l| l.qty_packed);
    if ordered > 0 && shipped >= ordered {
        order_status::SHIPPED
    } else if shipped > 0 {
        order_status::PARTIALLY_SHIPPED
    } else if ordered > 0 && picked >= ordered && packed >= ordered {
        order_status::PACKED
    } else if ordered > 0 && picked >= ordered {
        order_status::PICKED
    } else if picked > 0 {
        order_status::PICKING
    } else if ordered > 0 && allocated >= ordered {
        order_status::ALLOCATED
    } else {
        order_status::NEW
    }
}

/// Brings each order's status in line with its lines (orders on hold or cancelled keep theirs)
/// and returns the orders that changed.
pub async fn refresh_orders(conn: &mut SqliteConnection, order_ids: &[i64], user_id: i64) -> FlowResult<Vec<OrderChange>> {
    let mut changes = Vec::new();
    for &id in order_ids {
        let current: Option<(String, String, i64)> = query_as("SELECT status, order_number, warehouse_id FROM orders WHERE id = ? AND active")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?;
        let Some((from, order_number, warehouse_id)) = current else { continue };
        if from == order_status::ON_HOLD || from == order_status::CANCELLED {
            continue;
        }
        let lines = find_lines(conn, id).await?;
        let to = status_from_lines(&lines);
        if from != to {
            query("UPDATE orders SET status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(to)
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            changes.push(OrderChange { order_id: id, order_number, warehouse_id, from, to: to.to_string() });
        }
    }
    Ok(changes)
}

/// Refreshes the orders on a load (after allocation, picking or a load status change).
pub async fn refresh_load_orders(conn: &mut SqliteConnection, load_id: i64, user_id: i64) -> FlowResult<Vec<OrderChange>> {
    let ids = orders_on_load(conn, load_id).await?;
    refresh_orders(conn, &ids, user_id).await
}

/// Sends `order.status_changed` (and `order.cancelled`) for each change. Call after commit.
pub fn emit_changes(app_state: &AppState, changes: &[OrderChange]) {
    use crate::integrations::{emit, event};
    for c in changes {
        let data = serde_json::json!({ "orderId": c.order_id, "orderNumber": c.order_number, "warehouseId": c.warehouse_id,
            "from": c.from, "status": c.to });
        emit(app_state, event::ORDER_STATUS_CHANGED, data.clone());
        if c.to == order_status::CANCELLED {
            emit(app_state, event::ORDER_CANCELLED, data);
        }
    }
}

// ------------------------------------------------------------------------------ writing

fn clean(value: &Option<String>, max: usize, field: &str) -> FlowResult<Option<String>> {
    match value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) if v.chars().count() > max => Err(FlowError::Invalid(format!("{field} is longer than {max} characters"))),
        Some(v) => Ok(Some(v.to_string())),
        None => Ok(None),
    }
}

async fn company_has(conn: &mut SqliteConnection, id: i64, flag: &str) -> Result<bool, sqlx::Error> {
    query_scalar(sql(format!("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND active AND {flag})")))
        .bind(id)
        .fetch_one(conn)
        .await
}

/// A checked order, ready to save: lines are in base units with a known SKU.
struct CheckedOrder {
    order_number: String,
    text: Vec<Option<String>>,
    priority: i64,
    ship_method: Option<String>,
    lines: Vec<(String, i64, Option<String>, Option<i64>)>,
}

const TEXT_FIELDS: [(&str, usize); 13] = [
    ("customer_po", 64),
    ("ship_to_name", 256),
    ("ship_to_address1", 256),
    ("ship_to_address2", 256),
    ("ship_to_city", 128),
    ("ship_to_state", 64),
    ("ship_to_postal_code", 32),
    ("ship_to_country", 64),
    ("ship_to_phone", 64),
    ("ship_to_email", 256),
    ("service_level", 64),
    ("notes", 1024),
    ("delivery_instructions", 512),
];

async fn check(conn: &mut SqliteConnection, dto: &OrderDto) -> FlowResult<CheckedOrder> {
    let order_number = dto.order_number.trim().to_string();
    if order_number.is_empty() || order_number.chars().count() > 64 {
        return Err(FlowError::Invalid("The order number must be 1 to 64 characters".to_string()));
    }
    let warehouse: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)")
        .bind(dto.warehouse_id)
        .fetch_one(&mut *conn)
        .await?;
    if !warehouse {
        return Err(FlowError::Invalid(format!("Unknown warehouse {}", dto.warehouse_id)));
    }
    if let Some(c) = dto.customer_company_id {
        if !company_has(conn, c, "is_customer").await? {
            return Err(FlowError::Invalid(format!("Company {c} isn't a customer")));
        }
    }
    if let Some(c) = dto.carrier_company_id {
        if !company_has(conn, c, "is_carrier").await? {
            return Err(FlowError::Invalid(format!("Company {c} isn't a carrier")));
        }
    }
    let priority = dto.priority.unwrap_or(3);
    if !(1..=5).contains(&priority) {
        return Err(FlowError::Invalid(format!("The priority must be 1 to 5: {priority}")));
    }
    let ship_method = dto.ship_method.as_deref().map(|m| m.trim().to_uppercase()).filter(|m| !m.is_empty());
    if let Some(m) = &ship_method {
        if !SHIP_METHODS.contains(&m.as_str()) {
            return Err(FlowError::Invalid(format!("The ship method must be one of {}: {m}", SHIP_METHODS.join(", "))));
        }
    }
    let values = [
        &dto.customer_po,
        &dto.ship_to_name,
        &dto.ship_to_address1,
        &dto.ship_to_address2,
        &dto.ship_to_city,
        &dto.ship_to_state,
        &dto.ship_to_postal_code,
        &dto.ship_to_country,
        &dto.ship_to_phone,
        &dto.ship_to_email,
        &dto.service_level,
        &dto.notes,
        &dto.delivery_instructions,
    ];
    let mut text = Vec::new();
    for ((field, max), value) in TEXT_FIELDS.iter().zip(values) {
        text.push(clean(value, *max, field)?);
    }
    if let (Some(ship), Some(delivery)) = (dto.requested_ship_date, dto.requested_delivery_date) {
        if delivery < ship {
            return Err(FlowError::Invalid("The requested delivery date is before the ship date".to_string()));
        }
    }

    if dto.lines.is_empty() {
        return Err(FlowError::Invalid("An order needs at least one line".to_string()));
    }
    let mut lines = Vec::new();
    for (i, line) in dto.lines.iter().enumerate() {
        let n = i + 1;
        if line.qty < 1 {
            return Err(FlowError::Invalid(format!("Line {n}: the quantity must be 1 or more")));
        }
        if line.min_days_to_expiry.is_some_and(|d| d < 0) {
            return Err(FlowError::Invalid(format!("Line {n}: the minimum days to expiry can't be negative")));
        }
        let (sku, qty) = uom::to_base(conn, line.sku.trim(), line.gtin.as_deref(), line.uom.as_deref(), line.qty)
            .await
            .map_err(|e| match e {
                FlowError::Invalid(m) => FlowError::Invalid(format!("Line {n}: {m}")),
                other => other,
            })?;
        let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(&sku).fetch_one(&mut *conn).await?;
        if !known {
            return Err(FlowError::Invalid(format!("Line {n}: unknown SKU {sku}")));
        }
        let lot = clean(&line.lot_scan_code, 64, "The lot")?;
        lines.push((sku, qty, lot, line.min_days_to_expiry));
    }
    Ok(CheckedOrder { order_number, text, priority, ship_method, lines })
}

async fn duplicate(conn: &mut SqliteConnection, warehouse_id: i64, order_number: &str, except: i64) -> FlowResult<()> {
    let existing: Option<i64> = query_scalar("SELECT id FROM orders WHERE warehouse_id = ? AND order_number = ? AND active AND id <> ?")
        .bind(warehouse_id)
        .bind(order_number)
        .bind(except)
        .fetch_optional(&mut *conn)
        .await?;
    match existing {
        Some(id) => Err(FlowError::Conflict(format!("Order {order_number} already exists in warehouse {warehouse_id} (id {id})"))),
        None => Ok(()),
    }
}

async fn insert_lines(conn: &mut SqliteConnection, order_id: i64, checked: &CheckedOrder, user_id: i64) -> FlowResult<()> {
    for (i, (sku, qty, lot, min_days)) in checked.lines.iter().enumerate() {
        query("INSERT INTO order_lines (order_id, line_number, sku, qty_ordered, lot_scan_code, min_days_to_expiry, created_by, updated_by)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(order_id)
            .bind(i as i64 + 1)
            .bind(sku)
            .bind(qty)
            .bind(lot)
            .bind(min_days)
            .bind(user_id)
            .bind(user_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Creates an order (status NEW). A repeated order number in the warehouse is a 409.
pub async fn create_order(conn: &mut SqliteConnection, dto: &OrderDto, user_id: i64) -> FlowResult<i64> {
    let checked = check(conn, dto).await?;
    duplicate(conn, dto.warehouse_id, &checked.order_number, 0).await?;
    let t = &checked.text;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO orders (warehouse_id, order_number, customer_company_id, customer_po, ship_to_name, ship_to_address1, ship_to_address2,
            ship_to_city, ship_to_state, ship_to_postal_code, ship_to_country, ship_to_phone, ship_to_email, service_level, notes,
            delivery_instructions, requested_ship_date, requested_delivery_date, priority, ship_method, carrier_company_id, status, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'NEW', ?, ?) RETURNING id",
    )
    .bind(dto.warehouse_id)
    .bind(&checked.order_number)
    .bind(dto.customer_company_id)
    .bind(&t[0])
    .bind(&t[1])
    .bind(&t[2])
    .bind(&t[3])
    .bind(&t[4])
    .bind(&t[5])
    .bind(&t[6])
    .bind(&t[7])
    .bind(&t[8])
    .bind(&t[9])
    .bind(&t[10])
    .bind(&t[11])
    .bind(&t[12])
    .bind(dto.requested_ship_date)
    .bind(dto.requested_delivery_date)
    .bind(checked.priority)
    .bind(&checked.ship_method)
    .bind(dto.carrier_company_id)
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    insert_lines(conn, id, &checked, user_id).await?;
    Ok(id)
}

/// Replaces an order's details and lines. Only a NEW or ON_HOLD order that isn't planned onto
/// any load can be edited.
pub async fn update_order(conn: &mut SqliteConnection, id: i64, dto: &OrderDto, user_id: i64) -> FlowResult<()> {
    let order = find_order(conn, id).await?;
    if order.status != order_status::NEW && order.status != order_status::ON_HOLD {
        return Err(FlowError::Conflict(format!("Order {} is {}; only new or held orders can be edited", order.order_number, order.status)));
    }
    if order.qty_planned > 0 {
        return Err(FlowError::Conflict(format!("Order {} is planned onto a load; take it off the load first", order.order_number)));
    }
    if dto.warehouse_id != order.warehouse_id {
        return Err(FlowError::Invalid("An order can't move to another warehouse".to_string()));
    }
    let checked = check(conn, dto).await?;
    duplicate(conn, dto.warehouse_id, &checked.order_number, id).await?;
    let t = &checked.text;
    query(
        "UPDATE orders SET order_number = ?, customer_company_id = ?, customer_po = ?, ship_to_name = ?, ship_to_address1 = ?,
            ship_to_address2 = ?, ship_to_city = ?, ship_to_state = ?, ship_to_postal_code = ?, ship_to_country = ?, ship_to_phone = ?,
            ship_to_email = ?, service_level = ?, notes = ?, delivery_instructions = ?, requested_ship_date = ?, requested_delivery_date = ?, priority = ?,
            ship_method = ?, carrier_company_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(&checked.order_number)
    .bind(dto.customer_company_id)
    .bind(&t[0])
    .bind(&t[1])
    .bind(&t[2])
    .bind(&t[3])
    .bind(&t[4])
    .bind(&t[5])
    .bind(&t[6])
    .bind(&t[7])
    .bind(&t[8])
    .bind(&t[9])
    .bind(&t[10])
    .bind(&t[11])
    .bind(&t[12])
    .bind(dto.requested_ship_date)
    .bind(dto.requested_delivery_date)
    .bind(checked.priority)
    .bind(&checked.ship_method)
    .bind(dto.carrier_company_id)
    .bind(user_id)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    query("UPDATE order_lines SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE order_id = ? AND active")
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    insert_lines(conn, id, &checked, user_id).await
}

/// Cancels the pending picks on an order's lines (optionally only on one load).
async fn release_pending_picks(conn: &mut SqliteConnection, order_id: i64, load_id: Option<i64>, user_id: i64) -> FlowResult<u64> {
    let result = query(
        "UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE status = 'PENDING' AND active AND (? IS NULL OR load_id = ?)
           AND order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?)",
    )
    .bind(user_id)
    .bind(load_id)
    .bind(load_id)
    .bind(order_id)
    .execute(&mut *conn)
    .await?;
    crate::tasks::service::sync_pick_tasks(&mut *conn, user_id).await?;
    Ok(result.rows_affected())
}

/// Holds, releases or cancels an order and returns the status change.
///
/// - HOLD: a NEW or ALLOCATED order; its pending picks are released so others can use the stock.
/// - RELEASE: an order on hold goes back to the status its lines give it.
/// - CANCEL: anything not shipped, unless something is picked and not yet shipped (put it back
///   first: [`crate::picking::service::unpick`], KI-67). Pending picks
///   are released and the order comes off the loads that haven't left.
pub async fn act_on_order(conn: &mut SqliteConnection, id: i64, dto: &OrderActionDto, user_id: i64) -> FlowResult<OrderChange> {
    let order = find_order(conn, id).await?;
    let action = dto.action.trim().to_uppercase();
    let reason = clean(&dto.reason, 256, "The reason")?;
    let change = |to: &str| OrderChange {
        order_id: id,
        order_number: order.order_number.clone(),
        warehouse_id: order.warehouse_id,
        from: order.status.clone(),
        to: to.to_string(),
    };
    match action.as_str() {
        "HOLD" => {
            if order.status != order_status::NEW && order.status != order_status::ALLOCATED {
                return Err(FlowError::Conflict(format!("Order {} is {}; only new or allocated orders can be held", order.order_number, order.status)));
            }
            release_pending_picks(conn, id, None, user_id).await?;
            query("UPDATE orders SET status = 'ON_HOLD', hold_reason = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(&reason)
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            Ok(change(order_status::ON_HOLD))
        }
        "RELEASE" => {
            if order.status != order_status::ON_HOLD {
                return Err(FlowError::Conflict(format!("Order {} isn't on hold", order.order_number)));
            }
            let lines = find_lines(conn, id).await?;
            let to = status_from_lines(&lines);
            query("UPDATE orders SET status = ?, hold_reason = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(to)
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            Ok(change(to))
        }
        "CANCEL" => {
            if order.status == order_status::SHIPPED || order.status == order_status::CANCELLED {
                return Err(FlowError::Conflict(format!("Order {} is already {}", order.order_number, order.status)));
            }
            if order.qty_picked > order.qty_shipped {
                return Err(FlowError::Conflict(format!(
                    "Order {} has {} picked that hasn't shipped; put its picks back first (Unpick on the load's picks)",
                    order.order_number,
                    order.qty_picked - order.qty_shipped
                )));
            }
            release_pending_picks(conn, id, None, user_id).await?;
            query(
                "UPDATE load_lines SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP
                 WHERE active AND order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?)
                   AND load_id IN (SELECT id FROM loads WHERE status NOT IN ('COMPLETED', 'CANCELLED'))",
            )
            .bind(user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
            query("UPDATE orders SET status = 'CANCELLED', hold_reason = COALESCE(?, hold_reason), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(&reason)
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            Ok(change(order_status::CANCELLED))
        }
        other => Err(FlowError::Invalid(format!("The action must be HOLD, RELEASE or CANCEL: {other}"))),
    }
}

// ------------------------------------------------------------------------------ planning

/// Plan whole orders, or chosen lines and quantities, onto a shipping load.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlanOrdersDto {
    /// Orders to plan in full (whatever isn't planned yet)
    #[serde(default)]
    pub order_ids: Vec<i64>,
    /// Lines to plan in part (a partial shipment)
    #[serde(default)]
    pub lines: Vec<PlanLineDto>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlanLineDto {
    pub order_line_id: i64,
    /// In base units; at most what isn't planned yet
    pub qty: i64,
}

/// An order line still to plan.
#[derive(Debug, Clone, FromRow)]
pub struct Unplanned {
    pub order_line_id: i64,
    pub sku: String,
    pub remaining: i64,
}

async fn unplanned_lines(conn: &mut SqliteConnection, order_id: i64) -> FlowResult<Vec<Unplanned>> {
    Ok(query_as(sql(format!(
        "SELECT id AS order_line_id, sku, qty_ordered - qty_planned AS remaining FROM ({LINE_SELECT}) WHERE order_id = ? ORDER BY line_number"
    )))
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?)
}

async fn plannable_order(conn: &mut SqliteConnection, order_id: i64, warehouse_id: i64) -> FlowResult<Order> {
    let order = find_order(conn, order_id).await?;
    if order.warehouse_id != warehouse_id {
        return Err(FlowError::Invalid(format!("Order {} is in another warehouse", order.order_number)));
    }
    if order_status::CLOSED.contains(&order.status.as_str()) {
        return Err(FlowError::Invalid(format!("Order {} is {}", order.order_number, order.status)));
    }
    Ok(order)
}

/// Adds load lines for the orders and lines to an open shipping load. Returns the order ids.
pub async fn plan_onto_load(conn: &mut SqliteConnection, load_id: i64, dto: &PlanOrdersDto, user_id: i64) -> FlowResult<Vec<i64>> {
    let load = crate::loads::find_load(load_id, conn).await?;
    if load.load_type != SHIPPING {
        return Err(FlowError::Invalid(format!("Load {load_id} is a {} load; orders go on shipping loads", load.load_type)));
    }
    if load.status != LoadStatus::Scheduled.as_str() && load.status != LoadStatus::Picking.as_str() {
        return Err(FlowError::Invalid(format!("Load {load_id} is {}; orders can be added while it is scheduled or picking", load.status)));
    }
    if dto.order_ids.is_empty() && dto.lines.is_empty() {
        return Err(FlowError::Invalid("Choose orders or lines to plan".to_string()));
    }

    let mut planned: Vec<(i64, i64, String, i64)> = Vec::new(); // order, line, sku, qty
    for &order_id in &dto.order_ids {
        plannable_order(conn, order_id, load.warehouse_id).await?;
        for line in unplanned_lines(conn, order_id).await?.into_iter().filter(|l| l.remaining > 0) {
            planned.push((order_id, line.order_line_id, line.sku, line.remaining));
        }
    }
    for chosen in &dto.lines {
        let order_id: Option<i64> = query_scalar("SELECT order_id FROM order_lines WHERE id = ? AND active")
            .bind(chosen.order_line_id)
            .fetch_optional(&mut *conn)
            .await?;
        let order_id = order_id.ok_or_else(|| FlowError::NotFound(format!("Order line {}", chosen.order_line_id)))?;
        let order = plannable_order(conn, order_id, load.warehouse_id).await?;
        let line = unplanned_lines(conn, order_id)
            .await?
            .into_iter()
            .find(|l| l.order_line_id == chosen.order_line_id)
            .ok_or_else(|| FlowError::NotFound(format!("Order line {}", chosen.order_line_id)))?;
        let already: i64 = planned.iter().filter(|p| p.1 == chosen.order_line_id).map(|p| p.3).sum();
        if chosen.qty < 1 || chosen.qty > line.remaining - already {
            return Err(FlowError::Invalid(format!(
                "Order {} line {}: plan 1 to {} (the rest is planned already)",
                order.order_number,
                chosen.order_line_id,
                line.remaining - already
            )));
        }
        planned.push((order_id, line.order_line_id, line.sku, chosen.qty));
    }
    if planned.is_empty() {
        return Err(FlowError::Invalid("Everything on these orders is planned already".to_string()));
    }

    for (_, line_id, sku, qty) in &planned {
        query("INSERT INTO load_lines (load_id, sku, qty, order_line_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(load_id)
            .bind(sku)
            .bind(qty)
            .bind(line_id)
            .bind(user_id)
            .bind(user_id)
            .execute(&mut *conn)
            .await?;
    }
    let mut ids: Vec<i64> = planned.iter().map(|p| p.0).collect();
    ids.dedup();
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

/// Takes an order off a load, releasing its pending picks there. Refused once anything of the
/// order is picked onto the load.
pub async fn unplan_from_load(conn: &mut SqliteConnection, load_id: i64, order_id: i64, user_id: i64) -> FlowResult<()> {
    let load = crate::loads::find_load(load_id, conn).await?;
    let on_load: i64 = query_scalar(
        "SELECT COUNT(*) FROM load_lines WHERE load_id = ? AND active AND order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?)",
    )
    .bind(load_id)
    .bind(order_id)
    .fetch_one(&mut *conn)
    .await?;
    if on_load == 0 {
        return Err(FlowError::NotFound(format!("Order {order_id} on load {load_id}")));
    }
    if load.status == LoadStatus::Completed.as_str() || load.status == LoadStatus::Cancelled.as_str() {
        return Err(FlowError::Invalid(format!("Load {load_id} is {}", load.status)));
    }
    let picked: i64 = query_scalar(
        "SELECT COUNT(*) FROM picks WHERE load_id = ? AND status = 'PICKED' AND active AND order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?)",
    )
    .bind(load_id)
    .bind(order_id)
    .fetch_one(&mut *conn)
    .await?;
    if picked > 0 {
        return Err(FlowError::Conflict(format!("Order {order_id} already has {picked} picks made on load {load_id}")));
    }
    release_pending_picks(conn, order_id, Some(load_id), user_id).await?;
    query(
        "UPDATE load_lines SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE load_id = ? AND active AND order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?)",
    )
    .bind(user_id)
    .bind(load_id)
    .bind(order_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The group parcel orders are planned in.
pub const PARCEL_GROUP: &str = "PARCEL";

/// The reference of a warehouse's parcel load for a day.
pub fn parcel_load_reference(day: chrono::NaiveDate) -> String {
    format!("PARCEL {}", day.format("%Y-%m-%d"))
}

/// Plans parcel orders onto the warehouse's parcel load for the day, in the caller's
/// transaction: the open one (SCHEDULED or PICKING) if there is one, else a new one due at the
/// end of the day. Returns its id, and the new load to announce after the commit.
async fn plan_parcel_load(
    trans: &mut SqliteConnection,
    app_state: &AppState,
    warehouse_id: i64,
    day: chrono::NaiveDate,
    order_ids: &[i64],
    user: &AuthenticatedUser,
) -> FlowResult<(i64, Option<crate::loads::SavedLoad>)> {
    let reference = parcel_load_reference(day);
    let open: Option<i64> = query_scalar(
        "SELECT id FROM loads WHERE active AND warehouse_id = ? AND load_type = 'SHIPPING' AND reference_number = ? AND status IN ('SCHEDULED', 'PICKING')
         ORDER BY id LIMIT 1",
    )
    .bind(warehouse_id)
    .bind(&reference)
    .fetch_optional(&mut *trans)
    .await?;
    if let Some(id) = open {
        plan_onto_load(&mut *trans, id, &PlanOrdersDto { order_ids: order_ids.to_vec(), lines: vec![] }, user.user_id).await?;
        return Ok((id, None));
    }
    let mut lines = Vec::new();
    for &id in order_ids {
        for l in unplanned_lines(&mut *trans, id).await?.into_iter().filter(|l| l.remaining > 0) {
            lines.push(crate::loads::LoadLineDto { sku: l.sku, qty: l.remaining, gtin: None, uom: None, order_line_id: Some(l.order_line_id) });
        }
    }
    let load = crate::loads::LoadDto {
        id: None,
        load_type: SHIPPING.to_string(),
        status: String::new(),
        warehouse_id,
        customer_address_id: None,
        dock_id: None,
        reference_number: reference,
        expected_delivery: day.and_hms_opt(23, 0, 0).unwrap().and_utc(),
        actual_delivery: None,
        number_of_pallets: None,
        carrier_company_id: None,
        vendor_company_id: None,
        created_at: None,
        updated_at: None,
        created_by: None,
        updated_by: None,
        active: None,
    };
    let saved = crate::loads::save_load_in(user, crate::loads::CreateLoadDto { load, pallets: vec![], lines }, app_state, &mut *trans).await?;
    Ok((saved.load.id.unwrap_or_default(), Some(saved)))
}

/// Suggest (and optionally create) loads for a day's open orders.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlanLoadsDto {
    pub warehouse_id: i64,
    /// Orders due to ship on or before this day (YYYY-MM-DD) are planned
    pub date: String,
    /// carrier, customer or ship_method
    pub group_by: String,
    /// true: only show the groups; false: create a SCHEDULED load for each
    #[serde(default)]
    pub preview: bool,
    /// Only these orders, whatever their ship date (e.g. "put this order on a new load")
    #[serde(default)]
    pub order_ids: Vec<i64>,
}

/// A group of orders that goes on one load.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlannedLoad {
    /// The carrier, customer or ship method shared by the group ("–" when unset)
    pub group: String,
    pub order_ids: Vec<i64>,
    pub order_numbers: Vec<String>,
    /// Base units still to plan
    pub qty: i64,
    /// The new load, unless previewing
    pub load_id: Option<i64>,
}

pub async fn plan_loads(app_state: &AppState, dto: &PlanLoadsDto, user: &AuthenticatedUser) -> FlowResult<Vec<PlannedLoad>> {
    let day = chrono::NaiveDate::parse_from_str(dto.date.trim(), "%Y-%m-%d")
        .map_err(|_| FlowError::Invalid(format!("The date must be YYYY-MM-DD: {}", dto.date)))?;
    let group_sql = match dto.group_by.trim().to_lowercase().as_str() {
        "carrier" => "COALESCE(ca.name, '–')",
        "customer" => "COALESCE(cu.name, '–')",
        "ship_method" | "shipmethod" => "COALESCE(o.ship_method, '–')",
        other => return Err(FlowError::Invalid(format!("groupBy must be carrier, customer or ship_method: {other}"))),
    };
    // Planning reads what is left to plan and makes the loads in one write transaction, so two
    // planners at once can't both plan the same order (KI-68): the second waits, then finds it
    // planned. A preview only reads.
    let mut write = if dto.preview { None } else { Some(crate::db::begin_write(&app_state.pool).await?) };
    let mut read = if dto.preview { Some(app_state.pool.acquire().await?) } else { None };
    let conn: &mut SqliteConnection = match (write.as_mut(), read.as_mut()) {
        (Some(t), _) => t,
        (None, Some(c)) => c,
        (None, None) => unreachable!("one of the two is set"),
    };
    // Parcel orders all go on the warehouse's parcel load for the day, whatever the grouping
    // (the carrier is chosen per carton when it is labeled; design.md §17.9).
    let rows: Vec<(i64, String, String, Option<i64>, Option<chrono::DateTime<chrono::Utc>>)> = query_as(sql(format!(
        "SELECT o.id, o.order_number, CASE WHEN o.ship_method = 'PARCEL' THEN '{PARCEL_GROUP}' ELSE {group_sql} END, o.carrier_company_id, o.requested_ship_date
         FROM orders o LEFT JOIN companies cu ON cu.id = o.customer_company_id LEFT JOIN companies ca ON ca.id = o.carrier_company_id
         WHERE o.active AND o.warehouse_id = ? AND o.status NOT IN ('SHIPPED', 'ON_HOLD', 'CANCELLED')
           AND {chosen}
         ORDER BY o.priority, o.requested_ship_date, o.id",
        chosen = if dto.order_ids.is_empty() {
            "o.requested_ship_date IS NOT NULL AND date(o.requested_ship_date) <= date(?)".to_string()
        } else {
            format!("o.id IN ({}) AND ? IS NOT NULL", dto.order_ids.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(", "))
        }
    )))
    .bind(dto.warehouse_id)
    .bind(day.format("%Y-%m-%d").to_string())
    .fetch_all(&mut *conn)
    .await?;

    // Group the orders that still have something to plan.
    struct Group {
        orders: Vec<(i64, String)>,
        lines: Vec<Unplanned>,
        carriers: Vec<Option<i64>>,
        earliest: Option<chrono::DateTime<chrono::Utc>>,
    }
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for (id, number, key, carrier, ship_date) in rows {
        let lines: Vec<Unplanned> = unplanned_lines(&mut *conn, id).await?.into_iter().filter(|l| l.remaining > 0).collect();
        if lines.is_empty() {
            continue;
        }
        let g = groups.entry(key).or_insert(Group { orders: vec![], lines: vec![], carriers: vec![], earliest: None });
        g.orders.push((id, number));
        g.lines.extend(lines);
        g.carriers.push(carrier);
        g.earliest = match (g.earliest, ship_date) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }

    let mut planned = Vec::new();
    let mut made: Vec<crate::loads::SavedLoad> = Vec::new();
    for (key, g) in groups {
        let mut load_id = None;
        if !dto.preview && key == PARCEL_GROUP {
            let (id, new) = plan_parcel_load(&mut *conn, app_state, dto.warehouse_id, day, &g.orders.iter().map(|o| o.0).collect::<Vec<_>>(), user).await?;
            made.extend(new);
            load_id = Some(id);
        } else if !dto.preview {
            let carrier = g.carriers.first().copied().flatten().filter(|c| g.carriers.iter().all(|x| *x == Some(*c)));
            let expected = g.earliest.unwrap_or_else(|| day.and_hms_opt(12, 0, 0).unwrap().and_utc());
            let load = crate::loads::LoadDto {
                id: None,
                load_type: SHIPPING.to_string(),
                status: String::new(),
                warehouse_id: dto.warehouse_id,
                customer_address_id: None,
                dock_id: None,
                reference_number: format!("PLAN {} {}", day.format("%Y-%m-%d"), key),
                expected_delivery: expected,
                actual_delivery: None,
                number_of_pallets: None,
                carrier_company_id: carrier,
                vendor_company_id: None,
                created_at: None,
                updated_at: None,
                created_by: None,
                updated_by: None,
                active: None,
            };
            let lines = g
                .lines
                .iter()
                .map(|l| crate::loads::LoadLineDto { sku: l.sku.clone(), qty: l.remaining, gtin: None, uom: None, order_line_id: Some(l.order_line_id) })
                .collect();
            let create = crate::loads::CreateLoadDto { load, pallets: vec![], lines };
            let saved = crate::loads::save_load_in(user, create, app_state, &mut *conn).await?;
            load_id = saved.load.id;
            made.push(saved);
        }
        planned.push(PlannedLoad {
            group: key,
            order_ids: g.orders.iter().map(|o| o.0).collect(),
            order_numbers: g.orders.iter().map(|o| o.1.clone()).collect(),
            qty: g.lines.iter().map(|l| l.remaining).sum(),
            load_id,
        });
    }
    if let Some(trans) = write {
        trans.commit().await?;
        for saved in &made {
            crate::loads::announce_new_load(user, saved, app_state).await?;
        }
    }
    Ok(planned)
}

// ------------------------------------------------------------------------------ CSV import

/// The result of an order import.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    /// Orders created, by number
    pub created: Vec<ImportedOrder>,
    /// Order numbers that already exist in the warehouse (sent before), left as they are
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportedOrder {
    pub id: i64,
    pub order_number: String,
}

/// Splits CSV text into rows of fields: commas, double quotes ("" inside quotes), CRLF or LF.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (false, c) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|f| !f.trim().is_empty()));
    rows
}

/// Header names each column may have (compared lower case, without spaces, `_` or `-`).
const COLUMNS: [(&str, &[&str]); 22] = [
    ("order", &["order", "ordernumber", "orderno", "order#"]),
    ("sku", &["sku", "item", "itemsku"]),
    ("qty", &["qty", "quantity", "qtyordered"]),
    ("uom", &["unit", "uom", "unitofmeasure"]),
    ("customer", &["customer", "customername", "customerid"]),
    ("po", &["customerpo", "po", "ponumber"]),
    ("name", &["shiptoname", "shipto", "name"]),
    ("address1", &["shiptoaddress1", "address1", "address"]),
    ("address2", &["shiptoaddress2", "address2"]),
    ("city", &["shiptocity", "city"]),
    ("state", &["shiptostate", "state"]),
    ("postal", &["shiptopostalcode", "postalcode", "zip", "zipcode"]),
    ("country", &["shiptocountry", "country"]),
    ("phone", &["shiptophone", "phone"]),
    ("email", &["shiptoemail", "email"]),
    ("shipdate", &["requestedshipdate", "shipdate", "shipby"]),
    ("deliverydate", &["requesteddeliverydate", "deliverydate", "deliverby"]),
    ("priority", &["priority"]),
    ("method", &["shipmethod", "method"]),
    ("carrier", &["carrier", "carriername"]),
    ("lot", &["lot", "lotscancode", "lotcode"]),
    ("mindays", &["mindaystoexpiry", "mindays", "minshelflife"]),
];

fn parse_date(value: &str, line: usize, field: &str) -> FlowResult<Option<chrono::DateTime<chrono::Utc>>> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(None);
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d") {
        return Ok(Some(d.and_hms_opt(12, 0, 0).unwrap().and_utc()));
    }
    chrono::DateTime::parse_from_rfc3339(v)
        .map(|d| Some(d.with_timezone(&chrono::Utc)))
        .map_err(|_| FlowError::Invalid(format!("Line {line}: can't read the {field} {v} (use YYYY-MM-DD)")))
}

async fn company_by_name_or_id(conn: &mut SqliteConnection, value: &str, flag: &str, line: usize) -> FlowResult<Option<i64>> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(None);
    }
    let found: Option<i64> = query_scalar(sql(format!(
        "SELECT id FROM companies WHERE active AND {flag} AND (CAST(id AS TEXT) = ? OR lower(name) = lower(?)) ORDER BY id LIMIT 1"
    )))
    .bind(v)
    .bind(v)
    .fetch_optional(&mut *conn)
    .await?;
    let kind = if flag == "is_customer" { "customer" } else { "carrier" };
    found.map(Some).ok_or_else(|| FlowError::Invalid(format!("Line {line}: no {kind} called {v}")))
}

/// Turns CSV rows (one per order line; the order's details come from its first row) into orders.
pub async fn import_orders(conn: &mut SqliteConnection, warehouse_id: i64, text: &str, user_id: i64) -> FlowResult<(ImportResult, Vec<i64>)> {
    let rows = parse_csv(text);
    let Some((header, body)) = rows.split_first() else {
        return Err(FlowError::Invalid("The file is empty".to_string()));
    };
    let norm = |h: &str| h.trim().to_lowercase().replace([' ', '_', '-'], "");
    let at: BTreeMap<&str, usize> = COLUMNS
        .iter()
        .filter_map(|(key, names)| header.iter().position(|h| names.contains(&norm(h).as_str())).map(|i| (*key, i)))
        .collect();
    for needed in ["order", "sku", "qty"] {
        if !at.contains_key(needed) {
            return Err(FlowError::Invalid(format!("The file needs an {needed} column")));
        }
    }
    if body.is_empty() {
        return Err(FlowError::Invalid("The file has no order lines".to_string()));
    }
    let get = |row: &Vec<String>, key: &str| at.get(key).and_then(|&i| row.get(i)).map(|v| v.trim().to_string()).unwrap_or_default();
    let opt = |row: &Vec<String>, key: &str| Some(get(row, key)).filter(|v| !v.is_empty());

    // Group rows by order number, in file order.
    let mut order_rows: Vec<(String, Vec<(usize, &Vec<String>)>)> = Vec::new();
    for (i, row) in body.iter().enumerate() {
        let line = i + 2;
        let number = get(row, "order");
        if number.is_empty() {
            return Err(FlowError::Invalid(format!("Line {line}: the order number is empty")));
        }
        match order_rows.iter_mut().find(|(n, _)| *n == number) {
            Some((_, rows)) => rows.push((line, row)),
            None => order_rows.push((number, vec![(line, row)])),
        }
    }

    let mut result = ImportResult { created: vec![], skipped: vec![] };
    let mut ids = Vec::new();
    for (number, rows) in order_rows {
        let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM orders WHERE warehouse_id = ? AND order_number = ? AND active)")
            .bind(warehouse_id)
            .bind(&number)
            .fetch_one(&mut *conn)
            .await?;
        if exists {
            result.skipped.push(number);
            continue;
        }
        let (line, first) = rows[0];
        let priority = match opt(first, "priority") {
            Some(p) => Some(p.parse::<i64>().map_err(|_| FlowError::Invalid(format!("Line {line}: the priority must be 1 to 5: {p}")))?),
            None => None,
        };
        let mut lines = Vec::new();
        for (line, row) in &rows {
            let qty_text = get(row, "qty");
            let qty = qty_text
                .parse::<i64>()
                .ok()
                .filter(|q| *q > 0)
                .ok_or_else(|| FlowError::Invalid(format!("Line {line}: the quantity must be a whole number above 0: {qty_text}")))?;
            let min_days = match opt(row, "mindays") {
                Some(d) => Some(d.parse::<i64>().map_err(|_| FlowError::Invalid(format!("Line {line}: min days to expiry must be a whole number: {d}")))?),
                None => None,
            };
            lines.push(OrderLineDto { sku: get(row, "sku"), qty, uom: opt(row, "uom"), gtin: None, lot_scan_code: opt(row, "lot"), min_days_to_expiry: min_days });
        }
        let dto = OrderDto {
            warehouse_id,
            order_number: number.clone(),
            customer_company_id: company_by_name_or_id(conn, &get(first, "customer"), "is_customer", line).await?,
            customer_po: opt(first, "po"),
            ship_to_name: opt(first, "name"),
            ship_to_address1: opt(first, "address1"),
            ship_to_address2: opt(first, "address2"),
            ship_to_city: opt(first, "city"),
            ship_to_state: opt(first, "state"),
            ship_to_postal_code: opt(first, "postal"),
            ship_to_country: opt(first, "country"),
            ship_to_phone: opt(first, "phone"),
            ship_to_email: opt(first, "email"),
            requested_ship_date: parse_date(&get(first, "shipdate"), line, "ship date")?,
            requested_delivery_date: parse_date(&get(first, "deliverydate"), line, "delivery date")?,
            priority,
            ship_method: opt(first, "method"),
            carrier_company_id: company_by_name_or_id(conn, &get(first, "carrier"), "is_carrier", line).await?,
            service_level: None,
            notes: None,
            delivery_instructions: None,
            lines,
        };
        let id = create_order(conn, &dto, user_id).await.map_err(|e| match e {
            FlowError::Invalid(m) => FlowError::Invalid(format!("Order {number} (line {line}): {m}")),
            other => other,
        })?;
        result.created.push(ImportedOrder { id, order_number: number });
        ids.push(id);
    }
    Ok((result, ids))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(ordered: i64, allocated: i64, picked: i64, shipped: i64) -> OrderLine {
        OrderLine {
            id: 1,
            order_id: 1,
            line_number: 1,
            sku: "S".into(),
            name: None,
            qty_ordered: ordered,
            qty_planned: 0,
            qty_allocated: allocated,
            qty_picked: picked,
            qty_packed: 0,
            qty_shipped: shipped,
            lot_scan_code: None,
            min_days_to_expiry: None,
            qty_display: None,
        }
    }

    #[test]
    fn status_follows_the_lines() {
        assert_eq!(status_from_lines(&[line(10, 0, 0, 0)]), "NEW");
        assert_eq!(status_from_lines(&[line(10, 5, 0, 0)]), "NEW");
        assert_eq!(status_from_lines(&[line(10, 10, 0, 0), line(5, 5, 0, 0)]), "ALLOCATED");
        // Over-allocating one line doesn't cover another.
        assert_eq!(status_from_lines(&[line(10, 15, 0, 0), line(5, 0, 0, 0)]), "NEW");
        assert_eq!(status_from_lines(&[line(10, 10, 3, 0)]), "PICKING");
        assert_eq!(status_from_lines(&[line(10, 10, 10, 0)]), "PICKED");
        assert_eq!(status_from_lines(&[line(10, 10, 10, 4)]), "PARTIALLY_SHIPPED");
        assert_eq!(status_from_lines(&[line(10, 10, 10, 10)]), "SHIPPED");
        let packed = |n| OrderLine { qty_packed: n, ..line(10, 10, 10, 0) };
        assert_eq!(status_from_lines(&[packed(9)]), "PICKED");
        assert_eq!(status_from_lines(&[packed(10)]), "PACKED");
    }

    #[test]
    fn csv_handles_quotes_and_line_endings() {
        let rows = parse_csv("\u{feff}order,sku,qty\r\n\"A,1\",X,\"5\"\n\nB,\"say \"\"hi\"\"\",2");
        assert_eq!(rows, vec![vec!["order", "sku", "qty"], vec!["A,1", "X", "5"], vec!["B", "say \"hi\"", "2"]]);
    }
}
