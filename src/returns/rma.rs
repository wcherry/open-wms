//! Return authorizations (RMA) and returns receiving (agent_docs/design.md §18.1).
//!
//! An RMA says what a customer may send back: lines of SKUs and quantities, against an order's
//! lines (capped at what shipped less what other RMAs already authorize) or free. A return is
//! received against it: each receipt is a new lot that keeps the history of the lot it shipped
//! from (lot code, best-by date, cost), comes in with a RETURN ledger row and is placed on a
//! RETURN_PENDING hold in the same transaction. Only a disposition (§18.2) takes it off.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::integrations::{self, event};
use crate::inventory::ledger;
use crate::loads::lot_status;

use super::{clean, SCHEMA_VERSION};

pub mod status {
    pub const OPEN: &str = "OPEN";
    pub const PARTIALLY_RECEIVED: &str = "PARTIALLY_RECEIVED";
    pub const RECEIVED: &str = "RECEIVED";
    pub const CLOSED: &str = "CLOSED";
    pub const CANCELLED: &str = "CANCELLED";
    pub const EXPIRED: &str = "EXPIRED";
    /// Still taking receipts
    pub const RECEIVABLE: [&str; 2] = [OPEN, PARTIALLY_RECEIVED];
}

pub mod kind {
    pub const CUSTOMER: &str = "CUSTOMER";
    pub const RECALL: &str = "RECALL";
}

/// The hold every return receipt is placed on until it is dispositioned.
pub const RETURN_PENDING: &str = "RETURN_PENDING";
/// The location type for returns staging (held returns may go there, as to QUARANTINE).
pub const RETURNS_SPACE: &str = "RETURNS";
pub const CONDITIONS: [&str; 3] = ["SEALED", "OPENED", "DAMAGED"];

// ------------------------------------------------------------------------------ reasons

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnReason {
    pub code: String,
    pub description: String,
    #[serde(default = "yes")]
    pub active: bool,
    /// On an RMA line: it can't be retired
    #[serde(default)]
    #[sqlx(default)]
    pub in_use: bool,
}

fn yes() -> bool {
    true
}

pub async fn find_reasons(conn: &mut SqliteConnection, include_inactive: bool) -> FlowResult<Vec<ReturnReason>> {
    Ok(query_as(
        "SELECT r.code, r.description, r.active, EXISTS(SELECT 1 FROM rma_lines l WHERE l.return_reason = r.code) AS in_use
         FROM return_reasons r WHERE r.active OR ? ORDER BY r.code",
    )
    .bind(include_inactive)
    .fetch_all(&mut *conn)
    .await?)
}

/// Adds a return reason, or changes one by its code. One in use on an RMA can't be retired.
pub async fn save_reason(conn: &mut SqliteConnection, code: &str, dto: &ReturnReason, user_id: i64) -> FlowResult<ReturnReason> {
    let code = code.trim().to_uppercase();
    if code.is_empty() || code.len() > 32 || !code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
        return Err(FlowError::Invalid("A reason code is 1 to 32 letters, digits or _, e.g. DEFECTIVE".to_string()));
    }
    let description = dto.description.trim();
    if description.is_empty() || description.chars().count() > 256 {
        return Err(FlowError::Invalid("Describe the reason in 1 to 256 characters".to_string()));
    }
    let in_use: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM rma_lines WHERE return_reason = ?)").bind(&code).fetch_one(&mut *conn).await?;
    if in_use && !dto.active {
        return Err(FlowError::Invalid(format!("{code} is on RMA lines: it can't be retired")));
    }
    query(
        "INSERT INTO return_reasons (code, description, active, created_by, updated_by) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (code) DO UPDATE SET description = excluded.description, active = excluded.active, updated_by = excluded.updated_by,
            updated_at = CURRENT_TIMESTAMP",
    )
    .bind(&code)
    .bind(description)
    .bind(dto.active)
    .bind(user_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    let r: ReturnReason = query_as(
        "SELECT r.code, r.description, r.active, EXISTS(SELECT 1 FROM rma_lines l WHERE l.return_reason = r.code) AS in_use FROM return_reasons r WHERE r.code = ?",
    )
    .bind(&code)
    .fetch_one(&mut *conn)
    .await?;
    Ok(r)
}

// ------------------------------------------------------------------------------ RMAs

/// A return authorization.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Rma {
    pub id: i64,
    pub warehouse_id: i64,
    /// RMA-00012: the label's barcode
    pub rma_number: String,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub order_id: Option<i64>,
    pub order_number: Option<String>,
    pub customer_po: Option<String>,
    /// CUSTOMER or RECALL
    pub rma_type: String,
    pub recall_id: Option<i64>,
    /// Made at the dock for a return that came without one (exception 22)
    pub unauthorized: bool,
    /// OPEN, PARTIALLY_RECEIVED, RECEIVED, CLOSED, CANCELLED or EXPIRED
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub customer_reference: Option<String>,
    pub note: Option<String>,
    /// The receiving load a bulk return arrives on
    pub load_id: Option<i64>,
    pub created_at: Option<DateTime<Utc>>,
    pub created_by_name: Option<String>,
    pub closed_at: Option<DateTime<Utc>>,
    /// Base units, all lines
    pub qty_authorized: i64,
    pub qty_received: i64,
    /// Given a disposition (§18.2)
    pub qty_decided: i64,
    /// Units received whose original lot isn't known: a recall by lot code won't cover them
    pub qty_origin_unknown: i64,
    #[sqlx(skip)]
    pub lines: Vec<RmaLine>,
    #[sqlx(skip)]
    pub receipts: Vec<RmaReceipt>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RmaLine {
    pub id: i64,
    pub line_number: i64,
    pub sku: String,
    pub item_name: Option<String>,
    /// Base units
    pub qty_authorized: i64,
    pub qty_received: i64,
    pub qty_decided: i64,
    pub order_line_id: Option<i64>,
    pub return_reason: String,
    pub expected_lot_code: Option<String>,
    #[sqlx(skip)]
    pub serials: Vec<String>,
    #[serde(skip)]
    pub serials_json: Option<String>,
    /// The serial tracking of the item: NONE, OUTBOUND or FULL
    pub serial_tracking: String,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RmaReceipt {
    pub id: i64,
    pub rma_line_id: i64,
    pub line_number: i64,
    pub sku: String,
    /// The new lot the units became
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub pallet_scan_code: Option<String>,
    pub storage_name: Option<String>,
    pub qty: i64,
    /// SEALED, OPENED or DAMAGED
    pub condition: String,
    /// The lot they shipped from, when known
    pub original_lot_id: Option<i64>,
    /// More than the line authorized (allowed by `returns_allow_over_receipt`)
    pub over_receipt: bool,
    pub received_by_name: Option<String>,
    pub received_at: DateTime<Utc>,
    /// Units given a disposition
    pub qty_decided: i64,
    /// Units still waiting for one (on the RETURN_PENDING hold)
    pub qty_pending: i64,
    pub has_photo: bool,
}

const RMA_SELECT: &str = "SELECT r.id, r.warehouse_id, r.rma_number, r.customer_id, COALESCE(c.name, o.ship_to_name) AS customer_name, r.order_id,
        o.order_number, o.customer_po, r.rma_type, r.recall_id, r.unauthorized, r.status, r.expires_at, r.customer_reference, r.note, r.load_id,
        r.created_at, NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS created_by_name, r.closed_at,
        COALESCE((SELECT SUM(l.qty_authorized) FROM rma_lines l WHERE l.rma_id = r.id), 0) AS qty_authorized,
        COALESCE((SELECT SUM(x.qty) FROM rma_receipts x JOIN rma_lines l ON l.id = x.rma_line_id WHERE l.rma_id = r.id), 0) AS qty_received,
        COALESCE((SELECT SUM(d.qty) FROM return_dispositions d JOIN rma_receipts x ON x.id = d.rma_receipt_id JOIN rma_lines l ON l.id = x.rma_line_id
                  WHERE l.rma_id = r.id AND NOT d.followup), 0) AS qty_decided,
        COALESCE((SELECT SUM(x.qty) FROM rma_receipts x JOIN rma_lines l ON l.id = x.rma_line_id WHERE l.rma_id = r.id AND x.original_lot_id IS NULL), 0)
            AS qty_origin_unknown
    FROM rmas r LEFT JOIN companies c ON c.id = r.customer_id LEFT JOIN orders o ON o.id = r.order_id LEFT JOIN users u ON u.id = r.created_by
    WHERE r.active";

const LINE_SELECT: &str = "SELECT l.id, l.line_number, l.sku, i.name AS item_name, l.qty_authorized,
        COALESCE((SELECT SUM(x.qty) FROM rma_receipts x WHERE x.rma_line_id = l.id), 0) AS qty_received,
        COALESCE((SELECT SUM(d.qty) FROM return_dispositions d JOIN rma_receipts x ON x.id = d.rma_receipt_id WHERE x.rma_line_id = l.id AND NOT d.followup), 0) AS qty_decided,
        l.order_line_id, l.return_reason, l.expected_lot_code, l.serials AS serials_json, COALESCE(i.serial_tracking, 'NONE') AS serial_tracking
    FROM rma_lines l LEFT JOIN items i ON i.sku = l.sku";

const RECEIPT_SELECT: &str = "SELECT x.id, x.rma_line_id, l.line_number, l.sku, x.lot_id, lt.scan_code AS lot_code, p.scan_code AS pallet_scan_code,
        ss.name AS storage_name, x.qty, x.condition, x.original_lot_id, x.over_receipt,
        NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS received_by_name, x.received_at,
        COALESCE((SELECT SUM(d.qty) FROM return_dispositions d WHERE d.rma_receipt_id = x.id AND NOT d.followup), 0) AS qty_decided,
        COALESCE((SELECT SUM(pl.item_qty) FROM lots pl WHERE pl.rma_receipt_id = x.id AND pl.active AND pl.status IN ('RECEIVED', 'STORED')
                  AND EXISTS (SELECT 1 FROM inventory_holds h WHERE h.scope_type = 'LOT' AND h.scope_id = pl.id AND h.reason = 'RETURN_PENDING'
                              AND h.status = 'ACTIVE' AND h.active)), 0) AS qty_pending,
        x.photo_data IS NOT NULL AS has_photo
    FROM rma_receipts x JOIN rma_lines l ON l.id = x.rma_line_id JOIN lots lt ON lt.id = x.lot_id LEFT JOIN pallets p ON p.id = lt.pallet_id
    LEFT JOIN storage_space ss ON ss.id = lt.storage_id LEFT JOIN users u ON u.id = x.received_by";

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

async fn with_detail(conn: &mut SqliteConnection, mut r: Rma) -> FlowResult<Rma> {
    let mut lines: Vec<RmaLine> = query_as(sql(format!("{LINE_SELECT} WHERE l.rma_id = ? ORDER BY l.line_number"))).bind(r.id).fetch_all(&mut *conn).await?;
    for l in lines.iter_mut() {
        l.serials = l.serials_json.as_deref().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
    }
    r.lines = lines;
    r.receipts = query_as(sql(format!("{RECEIPT_SELECT} WHERE l.rma_id = ? ORDER BY x.id"))).bind(r.id).fetch_all(&mut *conn).await?;
    Ok(r)
}

pub async fn find_rma(conn: &mut SqliteConnection, id: i64) -> FlowResult<Rma> {
    let r: Option<Rma> = query_as(sql(format!("{RMA_SELECT} AND r.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    with_detail(conn, r.ok_or_else(|| FlowError::NotFound(format!("RMA {id}")))?).await
}

#[derive(Debug, Clone, Default)]
pub struct RmaFilter {
    pub warehouse_id: Option<i64>,
    pub status: Option<String>,
    pub customer_id: Option<i64>,
    pub order_id: Option<i64>,
    pub recall_id: Option<i64>,
    pub page: i64,
}

/// RMAs, newest first, 100 a page (lines but not receipts).
pub async fn find_rmas(conn: &mut SqliteConnection, f: &RmaFilter) -> FlowResult<Vec<Rma>> {
    let found: Vec<Rma> = query_as(sql(format!(
        "{RMA_SELECT} AND (? IS NULL OR r.warehouse_id = ?) AND (? IS NULL OR r.status = ?) AND (? IS NULL OR r.customer_id = ?)
           AND (? IS NULL OR r.order_id = ?) AND (? IS NULL OR r.recall_id = ?) ORDER BY r.id DESC LIMIT 100 OFFSET ?"
    )))
    .bind(f.warehouse_id)
    .bind(f.warehouse_id)
    .bind(&f.status)
    .bind(&f.status)
    .bind(f.customer_id)
    .bind(f.customer_id)
    .bind(f.order_id)
    .bind(f.order_id)
    .bind(f.recall_id)
    .bind(f.recall_id)
    .bind(f.page.max(0) * 100)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::with_capacity(found.len());
    for r in found {
        let mut lines: Vec<RmaLine> = query_as(sql(format!("{LINE_SELECT} WHERE l.rma_id = ? ORDER BY l.line_number"))).bind(r.id).fetch_all(&mut *conn).await?;
        for l in lines.iter_mut() {
            l.serials = l.serials_json.as_deref().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
        }
        out.push(Rma { lines, ..r });
    }
    Ok(out)
}

/// Open RMAs whose number, order number or customer PO is `code` (the handheld's search).
pub async fn lookup(conn: &mut SqliteConnection, warehouse_id: Option<i64>, code: &str) -> FlowResult<Vec<Rma>> {
    let code = code.trim();
    if code.is_empty() {
        return Err(FlowError::Invalid("Scan or type an RMA, order or PO number".to_string()));
    }
    let ids: Vec<i64> = query_scalar(
        "SELECT r.id FROM rmas r LEFT JOIN orders o ON o.id = r.order_id
         WHERE r.active AND r.status IN ('OPEN', 'PARTIALLY_RECEIVED') AND (? IS NULL OR r.warehouse_id = ?)
           AND (r.rma_number = ? COLLATE NOCASE OR o.order_number = ? COLLATE NOCASE OR o.customer_po = ? COLLATE NOCASE OR r.customer_reference = ? COLLATE NOCASE)
         ORDER BY r.id DESC LIMIT 20",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(code)
    .bind(code)
    .bind(code)
    .bind(code)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::new();
    for id in ids {
        out.push(find_rma(conn, id).await?);
    }
    Ok(out)
}

/// A line of a new RMA: an order line (its SKU), or a SKU of the warehouse.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RmaLineDto {
    /// The order line returned; its SKU is the line's
    #[serde(default)]
    pub order_line_id: Option<i64>,
    #[serde(default)]
    pub sku: Option<String>,
    /// For a SKU scanned as a GTIN
    #[serde(default)]
    pub gtin: Option<String>,
    pub qty: i64,
    /// The unit `qty` is in (the base unit when left out)
    #[serde(default)]
    pub uom: Option<String>,
    /// A return reason code, e.g. DEFECTIVE
    pub return_reason: String,
    #[serde(default)]
    pub expected_lot_code: Option<String>,
    /// For serial-tracked items: the serials expected back
    #[serde(default)]
    pub serials: Option<Vec<String>>,
}

/// A new RMA (`POST /rmas`).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RmaDto {
    pub warehouse_id: i64,
    /// A company that is a customer; the order's when left out
    #[serde(default)]
    pub customer_id: Option<i64>,
    /// The order returned from; without one, any SKU of the warehouse may be authorized
    #[serde(default)]
    pub order_id: Option<i64>,
    #[serde(default)]
    pub customer_reference: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub lines: Vec<RmaLineDto>,
}

/// How an RMA is made: by customer service, at the dock without one, or by a recall.
#[derive(Debug, Clone, Copy, Default)]
pub struct Origin {
    pub recall_id: Option<i64>,
    pub unauthorized: bool,
}

/// What an order line shipped less what is authorized on other RMAs (not cancelled or expired;
/// a closed one counts what it received).
pub async fn returnable_qty(conn: &mut SqliteConnection, order_line_id: i64, except_rma: Option<i64>) -> FlowResult<(i64, i64)> {
    let shipped: i64 = query_scalar(
        "SELECT COALESCE(SUM(p.qty), 0) FROM picks p JOIN loads ld ON ld.id = p.load_id
         WHERE p.order_line_id = ? AND p.status = 'PICKED' AND p.active AND ld.status = 'COMPLETED'",
    )
    .bind(order_line_id)
    .fetch_one(&mut *conn)
    .await?;
    let authorized: i64 = query_scalar(
        "SELECT COALESCE(SUM(CASE WHEN r.status = 'CLOSED'
                THEN (SELECT COALESCE(SUM(x.qty), 0) FROM rma_receipts x WHERE x.rma_line_id = l.id) ELSE l.qty_authorized END), 0)
         FROM rma_lines l JOIN rmas r ON r.id = l.rma_id
         WHERE l.order_line_id = ? AND r.active AND r.status NOT IN ('CANCELLED', 'EXPIRED') AND r.id IS NOT ?",
    )
    .bind(order_line_id)
    .bind(except_rma)
    .fetch_one(&mut *conn)
    .await?;
    Ok((shipped, authorized))
}

/// Creates an RMA inside the caller's transaction; returns its id.
pub async fn create_in(app: &AppState, conn: &mut SqliteConnection, dto: &RmaDto, origin: Origin, user_id: i64) -> FlowResult<i64> {
    let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)").bind(dto.warehouse_id).fetch_one(&mut *conn).await?;
    if !known {
        return Err(FlowError::Invalid(format!("Unknown warehouse {}", dto.warehouse_id)));
    }
    let order: Option<(i64, Option<i64>)> = match dto.order_id {
        Some(id) => Some(
            query_as("SELECT warehouse_id, customer_company_id FROM orders WHERE id = ? AND active")
                .bind(id)
                .fetch_optional(&mut *conn)
                .await?
                .ok_or_else(|| FlowError::NotFound(format!("Order {id}")))?,
        ),
        None => None,
    };
    if let Some((wh, _)) = order
        && wh != dto.warehouse_id
    {
        return Err(FlowError::Invalid(format!("Order {} is in another warehouse", dto.order_id.unwrap_or_default())));
    }
    let customer_id = dto.customer_id.or(order.and_then(|o| o.1));
    if let Some(c) = customer_id {
        let customer: Option<bool> = query_scalar("SELECT is_customer FROM companies WHERE id = ? AND active").bind(c).fetch_optional(&mut *conn).await?;
        match customer {
            None => return Err(FlowError::NotFound(format!("Company {c}"))),
            Some(false) => return Err(FlowError::Invalid(format!("Company {c} isn't a customer"))),
            Some(true) => {}
        }
    }
    if dto.lines.is_empty() {
        return Err(FlowError::Invalid("An RMA needs at least one line".to_string()));
    }
    let mut lines: Vec<(String, i64, Option<i64>, String, Option<String>, Option<String>)> = Vec::new();
    for (i, line) in dto.lines.iter().enumerate() {
        let n = i + 1;
        if line.qty <= 0 {
            return Err(FlowError::Invalid(format!("Line {n} needs a quantity above 0")));
        }
        let reason = line.return_reason.trim().to_uppercase();
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM return_reasons WHERE code = ? AND active)").bind(&reason).fetch_one(&mut *conn).await?;
        if !ok {
            return Err(FlowError::Invalid(format!("Line {n}: {reason} isn't a return reason")));
        }
        let sku_in = line.sku.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or_default().to_string();
        let (sku, qty) = match line.order_line_id {
            Some(ol) => {
                let (order_id, line_sku): (i64, String) = query_as("SELECT order_id, sku FROM order_lines WHERE id = ? AND active")
                    .bind(ol)
                    .fetch_optional(&mut *conn)
                    .await?
                    .ok_or_else(|| FlowError::NotFound(format!("Order line {ol}")))?;
                if dto.order_id != Some(order_id) {
                    return Err(FlowError::Invalid(format!("Line {n}: order line {ol} isn't on this RMA's order")));
                }
                let (sku, qty) = crate::inventory::uom::to_base(&mut *conn, &line_sku, line.gtin.as_deref(), line.uom.as_deref(), line.qty).await?;
                if !sku_in.is_empty() && sku_in != sku && line.gtin.is_none() {
                    return Err(FlowError::Invalid(format!("Line {n}: order line {ol} is {sku}, not {sku_in}")));
                }
                let (shipped, authorized) = returnable_qty(&mut *conn, ol, None).await?;
                let earlier: i64 = lines.iter().filter(|l| l.2 == Some(ol)).map(|l| l.1).sum();
                let left = shipped - authorized - earlier;
                if qty > left {
                    return Err(FlowError::Invalid(format!(
                        "Line {n}: {left} {sku} can be returned on order line {ol} ({shipped} shipped, {} already authorized)",
                        authorized + earlier
                    )));
                }
                (sku, qty)
            }
            None => {
                if sku_in.is_empty() && line.gtin.is_none() {
                    return Err(FlowError::Invalid(format!("Line {n} needs an order line or a SKU")));
                }
                let (sku, qty) = crate::inventory::uom::to_base(&mut *conn, &sku_in, line.gtin.as_deref(), line.uom.as_deref(), line.qty).await?;
                let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(&sku).fetch_one(&mut *conn).await?;
                if !known {
                    return Err(FlowError::Invalid(format!("Line {n}: unknown SKU {sku}")));
                }
                (sku, qty)
            }
        };
        let serials = match &line.serials {
            Some(s) if !s.is_empty() => {
                let s: Vec<String> = s.iter().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
                Some(serde_json::to_string(&s).unwrap_or_default())
            }
            _ => None,
        };
        lines.push((sku, qty, line.order_line_id, reason, clean(line.expected_lot_code.as_deref(), 64, "The expected lot code")?, serials));
    }
    let days = app.get_setting_as_i64_or_default(dto.warehouse_id, "rma_valid_days", 30).max(1);
    let id = query(
        "INSERT INTO rmas (warehouse_id, rma_number, customer_id, order_id, rma_type, recall_id, unauthorized, status, expires_at, customer_reference, note,
            created_by, updated_by)
         VALUES (?, 'RMA-NEW-' || hex(randomblob(8)), ?, ?, ?, ?, ?, 'OPEN', datetime('now', '+' || ? || ' days'), ?, ?, ?, ?)",
    )
    .bind(dto.warehouse_id)
    .bind(customer_id)
    .bind(dto.order_id)
    .bind(if origin.recall_id.is_some() { kind::RECALL } else { kind::CUSTOMER })
    .bind(origin.recall_id)
    .bind(origin.unauthorized)
    .bind(days)
    .bind(clean(dto.customer_reference.as_deref(), 64, "The customer reference")?)
    .bind(clean(dto.note.as_deref(), 512, "The note")?)
    .bind(user_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?
    .last_insert_rowid();
    query("UPDATE rmas SET rma_number = printf('RMA-%05d', id) WHERE id = ?").bind(id).execute(&mut *conn).await?;
    for (i, (sku, qty, order_line, reason, lot, serials)) in lines.into_iter().enumerate() {
        query(
            "INSERT INTO rma_lines (rma_id, line_number, sku, qty_authorized, order_line_id, return_reason, expected_lot_code, serials, created_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(i as i64 + 1)
        .bind(sku)
        .bind(qty)
        .bind(order_line)
        .bind(reason)
        .bind(lot)
        .bind(serials)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(id)
}

/// Sends `return.authorized`.
pub fn emit_authorized(app: &AppState, r: &Rma) {
    integrations::emit(
        app,
        event::RETURN_AUTHORIZED,
        serde_json::json!({
            "schemaVersion": SCHEMA_VERSION, "rmaId": r.id, "rmaNumber": r.rma_number, "warehouseId": r.warehouse_id, "rmaType": r.rma_type,
            "customerId": r.customer_id, "customerName": r.customer_name, "orderId": r.order_id, "orderNumber": r.order_number,
            "customerReference": r.customer_reference, "unauthorized": r.unauthorized, "expiresAt": r.expires_at,
            "lines": r.lines.iter().map(|l| serde_json::json!({
                "lineNumber": l.line_number, "sku": l.sku, "qty": l.qty_authorized, "orderLineId": l.order_line_id, "returnReason": l.return_reason,
                "expectedLotCode": l.expected_lot_code, "serials": l.serials,
            })).collect::<Vec<_>>(),
        }),
    );
}

/// Creates an RMA (MANAGE_RETURNS; the route checks) and sends `return.authorized`.
pub async fn create(app: &AppState, dto: &RmaDto, user_id: i64) -> FlowResult<Rma> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let id = create_in(app, &mut trans, dto, Origin::default(), user_id).await?;
    let rma = find_rma(&mut trans, id).await?;
    trans.commit().await?;
    emit_authorized(app, &rma);
    Ok(rma)
}

/// What an order shipped and can still be returned, by line, with the lots that shipped.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnableLine {
    pub order_line_id: i64,
    pub line_number: i64,
    pub sku: String,
    pub item_name: Option<String>,
    pub qty_shipped: i64,
    /// On other RMAs
    pub qty_authorized: i64,
    pub qty_returnable: i64,
    pub lots: Vec<ReturnableLot>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnableLot {
    /// The lot that left on the load
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub best_by: Option<DateTime<Utc>>,
    pub qty: i64,
    pub load_id: i64,
    /// What a unit was valued at when it shipped
    #[serde(skip)]
    pub unit_cost: Option<f64>,
}

/// The lots an order line shipped in (picked onto completed loads), with their ship cost.
pub async fn shipped_lots(conn: &mut SqliteConnection, order_line_id: i64) -> FlowResult<Vec<ReturnableLot>> {
    Ok(query_as(
        "SELECT p.picked_lot_id AS lot_id, l.scan_code AS lot_code, l.item_best_by_date AS best_by, SUM(p.qty) AS qty, p.load_id,
            COALESCE((SELECT t.unit_cost FROM inventory_transactions t WHERE t.lot_id = p.picked_lot_id AND t.txn_type = 'SHIP' ORDER BY t.id DESC LIMIT 1),
                     l.unit_cost) AS unit_cost
         FROM picks p JOIN loads ld ON ld.id = p.load_id JOIN lots l ON l.id = p.picked_lot_id
         WHERE p.order_line_id = ? AND p.status = 'PICKED' AND p.active AND ld.status = 'COMPLETED' AND p.picked_lot_id IS NOT NULL
         GROUP BY p.picked_lot_id, p.load_id ORDER BY p.picked_lot_id",
    )
    .bind(order_line_id)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn returnable(conn: &mut SqliteConnection, order_id: i64) -> FlowResult<Vec<ReturnableLine>> {
    let lines: Vec<(i64, i64, String, Option<String>)> = query_as(
        "SELECT ol.id, ol.line_number, ol.sku, i.name FROM order_lines ol LEFT JOIN items i ON i.sku = ol.sku WHERE ol.order_id = ? AND ol.active ORDER BY ol.line_number",
    )
    .bind(order_id)
    .fetch_all(&mut *conn)
    .await?;
    let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM orders WHERE id = ? AND active)").bind(order_id).fetch_one(&mut *conn).await?;
    if !exists {
        return Err(FlowError::NotFound(format!("Order {order_id}")));
    }
    let mut out = Vec::new();
    for (id, line_number, sku, item_name) in lines {
        let (shipped, authorized) = returnable_qty(&mut *conn, id, None).await?;
        let lots = shipped_lots(&mut *conn, id).await?;
        out.push(ReturnableLine {
            order_line_id: id,
            line_number,
            sku,
            item_name,
            qty_shipped: shipped,
            qty_authorized: authorized,
            qty_returnable: (shipped - authorized).max(0),
            lots,
        });
    }
    Ok(out)
}

/// A status change (`PUT /rmas/{id}/status`): CANCELLED (nothing received) or CLOSED.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RmaStatusDto {
    pub status: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// Cancels an RMA with nothing received, or closes one (no more receipts). Its load, if any,
/// completes once the RMA is closed.
pub async fn change_status(conn: &mut SqliteConnection, id: i64, to: &str, note: Option<&str>, user_id: i64) -> FlowResult<Rma> {
    let r = find_rma(&mut *conn, id).await?;
    let to = to.trim().to_uppercase();
    let note = clean(note, 512, "The note")?;
    match to.as_str() {
        status::CANCELLED => {
            if r.status != status::OPEN || r.qty_received > 0 {
                return Err(FlowError::Conflict(format!("{} is {} with {} received: only an open RMA with nothing received is cancelled", r.rma_number, r.status, r.qty_received)));
            }
        }
        status::CLOSED => {
            if !matches!(r.status.as_str(), status::OPEN | status::PARTIALLY_RECEIVED | status::RECEIVED) {
                return Err(FlowError::Conflict(format!("{} is already {}", r.rma_number, r.status.to_lowercase())));
            }
        }
        other => return Err(FlowError::Invalid(format!("An RMA is cancelled or closed here, not set to {other}"))),
    }
    query(
        "UPDATE rmas SET status = ?, closed_at = CURRENT_TIMESTAMP, note = COALESCE(?, note), updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND status = ?",
    )
    .bind(&to)
    .bind(&note)
    .bind(user_id)
    .bind(id)
    .bind(&r.status)
    .execute(&mut *conn)
    .await?;
    if let Some(load) = r.load_id {
        if to == status::CLOSED {
            complete_load(&mut *conn, load, user_id).await?;
        } else {
            query("UPDATE loads SET rma_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(load).execute(&mut *conn).await?;
            query("UPDATE rmas SET load_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(id).execute(&mut *conn).await?;
        }
    }
    find_rma(conn, id).await
}

/// Attaching an RMA to a receiving load (`PUT /rmas/{id}/load`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RmaLoadDto {
    pub load_id: i64,
}

/// Attaches an open RMA to an open RECEIVING load of its warehouse, for a bulk return on a
/// truck: it then uses the dock, the gate and the load lifecycle, and completes with the RMA.
pub async fn attach_load(conn: &mut SqliteConnection, id: i64, load_id: i64, user_id: i64) -> FlowResult<Rma> {
    let r = find_rma(&mut *conn, id).await?;
    if !status::RECEIVABLE.contains(&r.status.as_str()) {
        return Err(FlowError::Conflict(format!("{} is {}: only an RMA still receiving goes on a load", r.rma_number, r.status.to_lowercase())));
    }
    let load: Option<(String, String, i64, Option<i64>, Option<i64>)> =
        query_as("SELECT load_type, status, warehouse_id, transfer_id, rma_id FROM loads WHERE id = ? AND active").bind(load_id).fetch_optional(&mut *conn).await?;
    let (load_type, load_status, wh, transfer, rma) = load.ok_or_else(|| FlowError::NotFound(format!("Load {load_id}")))?;
    if load_type != "RECEIVING" || matches!(load_status.as_str(), "COMPLETED" | "CANCELLED") {
        return Err(FlowError::Invalid(format!("Load {load_id} is a {} {} load: an RMA goes on an open receiving load", load_status.to_lowercase(), load_type.to_lowercase())));
    }
    if wh != r.warehouse_id {
        return Err(FlowError::Invalid(format!("Load {load_id} is in another warehouse")));
    }
    if transfer.is_some() || rma.is_some_and(|other| other != id) {
        return Err(FlowError::Conflict(format!("Load {load_id} already brings a transfer or another RMA")));
    }
    if let Some(old) = r.load_id.filter(|old| *old != load_id) {
        query("UPDATE loads SET rma_id = NULL, updated_by = ? WHERE id = ?").bind(user_id).bind(old).execute(&mut *conn).await?;
    }
    query("UPDATE loads SET rma_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(id).bind(user_id).bind(load_id).execute(&mut *conn).await?;
    query("UPDATE rmas SET load_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(load_id).bind(user_id).bind(id).execute(&mut *conn).await?;
    find_rma(conn, id).await
}

/// Completes an RMA's receiving load (its RMA is received or closed). Its appointment, trailer
/// and floor tasks follow, as for any load.
async fn complete_load(conn: &mut SqliteConnection, load_id: i64, user_id: i64) -> FlowResult<()> {
    let done = query(
        "UPDATE loads SET status = 'COMPLETED', completed_at = CURRENT_TIMESTAMP, actual_delivery = COALESCE(actual_delivery, CURRENT_TIMESTAMP),
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status NOT IN ('COMPLETED', 'CANCELLED')",
    )
    .bind(user_id)
    .bind(load_id)
    .execute(&mut *conn)
    .await?;
    if done.rows_affected() > 0 {
        crate::appointments::service::on_load_status(&mut *conn, load_id, "COMPLETED", user_id).await?;
        crate::yard::service::on_load_status(&mut *conn, load_id, user_id).await?;
        let wh: i64 = query_scalar("SELECT warehouse_id FROM loads WHERE id = ?").bind(load_id).fetch_one(&mut *conn).await?;
        crate::tasks::floor::sync_floor_tasks(&mut *conn, Some(wh), user_id).await?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------ receiving

/// One line of a return receipt.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptLineDto {
    pub rma_line_id: i64,
    pub qty: i64,
    /// The unit `qty` is in (the base unit when left out)
    #[serde(default)]
    pub uom: Option<String>,
    /// SEALED, OPENED or DAMAGED
    pub condition: String,
    /// The lot code on the units: chooses the lot they shipped from when several did
    #[serde(default)]
    pub lot_code: Option<String>,
    /// One per unit, for serial-tracked items
    #[serde(default)]
    pub serials: Option<Vec<String>>,
    /// A RETURNS or QUARANTINE location to put it in now (else it waits on its pallet)
    #[serde(default)]
    pub to_storage_scan_code: Option<String>,
}

/// A return receipt (`POST /rmas/{id}/receipts`). Floor work.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptDto {
    pub lines: Vec<ReceiptLineDto>,
}

/// What a receipt did.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptResult {
    pub rma: Rma,
    /// The receipts made now
    pub receipt_ids: Vec<i64>,
}

/// After a receipt is committed: the holds' follow-up (`after_placed`) and the event.
pub struct Received {
    pub rma_id: i64,
    pub receipt_ids: Vec<i64>,
    pub holds: Vec<i64>,
}

/// Receives units against an RMA inside the caller's transaction. Each line makes a new lot on
/// a new pallet `RMA-{id}-{n}`: RECEIVED, or STORED in the location scanned. The lot copies the
/// lot it shipped from (code, best-by, cost); with none known its code is `RMA{id}` and its cost
/// the item's. A RETURN ledger row brings it in and a RETURN_PENDING hold keeps it.
pub async fn receive_in(app: &AppState, conn: &mut SqliteConnection, id: i64, dto: &ReceiptDto, user: &AuthenticatedUser) -> FlowResult<Received> {
    let r = find_rma(&mut *conn, id).await?;
    if !status::RECEIVABLE.contains(&r.status.as_str()) {
        return Err(FlowError::Conflict(format!("{} is {}: it takes no more receipts", r.rma_number, r.status.to_lowercase())));
    }
    if dto.lines.is_empty() {
        return Err(FlowError::Invalid("Receive at least one line".to_string()));
    }
    let allow_over = app.get_setting_as_string_or_default(r.warehouse_id, "returns_allow_over_receipt", "false") == "true";
    let manage = crate::auth::rbac::has(user, crate::auth::rbac::Permission::ManageReturns);
    let mut receipt_ids = Vec::new();
    let mut holds = Vec::new();
    let mut taken: Vec<(i64, i64)> = Vec::new();
    for (i, line) in dto.lines.iter().enumerate() {
        let n = i + 1;
        let rl = r.lines.iter().find(|l| l.id == line.rma_line_id).ok_or_else(|| FlowError::Invalid(format!("Line {n}: line {} isn't on {}", line.rma_line_id, r.rma_number)))?;
        if line.qty <= 0 {
            return Err(FlowError::Invalid(format!("Line {n} needs a quantity above 0")));
        }
        let condition = line.condition.trim().to_uppercase();
        if !CONDITIONS.contains(&condition.as_str()) {
            return Err(FlowError::Invalid(format!("Line {n}: the condition is {}", CONDITIONS.join(", "))));
        }
        let (_, qty) = crate::inventory::uom::to_base(&mut *conn, &rl.sku, None, line.uom.as_deref(), line.qty).await?;
        let before: i64 = taken.iter().filter(|t| t.0 == rl.id).map(|t| t.1).sum();
        let received = rl.qty_received + before;
        let over = received + qty > rl.qty_authorized;
        if over && !allow_over {
            return Err(FlowError::Invalid(format!(
                "Line {} authorized {} {} and {received} are received: {} more can come in",
                rl.line_number,
                rl.qty_authorized,
                rl.sku,
                (rl.qty_authorized - received).max(0)
            )));
        }
        taken.push((rl.id, qty));

        // Where the units came from.
        let lot_code = clean(line.lot_code.as_deref(), 64, "The lot code")?;
        let origin = origin_lot(&mut *conn, &r, rl, lot_code.as_deref()).await?;
        let item_cost: Option<f64> = query_scalar("SELECT CAST(unit_cost AS REAL) FROM items WHERE sku = ?").bind(&rl.sku).fetch_optional(&mut *conn).await?.flatten();
        let (code, best_by, cost, original_lot) = match &origin {
            Some(o) => (o.lot_code.clone().unwrap_or_else(|| format!("RMA{id}")), o.best_by, o.unit_cost.or(item_cost), Some(o.lot_id)),
            None => (lot_code.clone().or(rl.expected_lot_code.clone()).unwrap_or_else(|| format!("RMA{id}")), None, item_cost, None),
        };

        // Where it goes now: held returns go to a RETURNS or QUARANTINE location.
        let storage = match clean(line.to_storage_scan_code.as_deref(), 64, "The location")? {
            Some(scan) => {
                let loc = crate::moves::service::location_by_scan(&mut *conn, r.warehouse_id, &scan).await?;
                let space_type: Option<String> = query_scalar("SELECT space_type FROM storage_space WHERE id = ?").bind(loc.id).fetch_one(&mut *conn).await?;
                if !matches!(space_type.as_deref(), Some(RETURNS_SPACE) | Some(crate::quality::service::QUARANTINE)) {
                    return Err(FlowError::Invalid(format!("{} isn't a returns or quarantine location: a return waits on hold there", loc.name)));
                }
                // The same room, temperature and size checks as putaway (KI-126).
                let needs = crate::receiving::service::item_needs(std::slice::from_ref(&rl.sku), &mut *conn).await?;
                if let Some(reason) = crate::receiving::service::unfit_reason(&loc, &needs) {
                    return Err(FlowError::Invalid(format!("It can't go there: {reason}")));
                }
                Some(loc.id)
            }
            None => None,
        };
        let count: i64 = query_scalar("SELECT COUNT(*) FROM rma_receipts x JOIN rma_lines l ON l.id = x.rma_line_id WHERE l.rma_id = ?").bind(id).fetch_one(&mut *conn).await?;
        let pallet_code = format!("RMA-{id}-{}", count + 1);
        let pallet_id = sqlx::query_scalar::<_, i64>("INSERT INTO pallets (scan_code, load_id, warehouse_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?) RETURNING id")
            .bind(&pallet_code)
            .bind(r.load_id)
            .bind(r.warehouse_id)
            .bind(user.user_id)
            .bind(user.user_id)
            .fetch_one(&mut *conn)
            .await?
            ;
        let lot_id = query(
            "INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, storage_id, unit_cost, created_by, updated_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(if storage.is_some() { lot_status::STORED } else { lot_status::RECEIVED })
        .bind(r.warehouse_id)
        .bind(&rl.sku)
        .bind(best_by)
        .bind(qty)
        .bind(&code)
        .bind(pallet_id)
        .bind(storage)
        .bind(cost)
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(&mut *conn)
        .await?
        .last_insert_rowid();
        let receipt = sqlx::query_scalar::<_, i64>(
            "INSERT INTO rma_receipts (rma_line_id, lot_id, qty, condition, original_lot_id, over_receipt, received_by) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(rl.id)
        .bind(lot_id)
        .bind(qty)
        .bind(&condition)
        .bind(original_lot)
        .bind(over)
        .bind(user.user_id)
        .fetch_one(&mut *conn)
        .await?
        ;
        query("UPDATE lots SET rma_receipt_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(receipt).bind(user.user_id).bind(lot_id).execute(&mut *conn).await?;

        // In, at the cost it shipped at (the average moves as for a receipt).
        let after = ledger::snapshot(&mut *conn, &[lot_id]).await?;
        let mut note = format!("{} line {} ({})", r.rma_number, rl.line_number, condition.to_lowercase());
        if original_lot.is_none() {
            note.push_str("; origin unknown");
        }
        if over {
            note.push_str("; over the authorized quantity");
        }
        let cause = ledger::Cause::new(ledger::txn_type::RETURN, ledger::ref_type::RMA, id, user.user_id).reason(&rl.return_reason).note(note);
        ledger::record(&mut *conn, &cause, &[], &after).await?;

        // Serials: each unit's, back from the customer.
        on_serials(&mut *conn, &r, rl, lot_id, qty, line.serials.as_deref().unwrap_or_default(), manage, user.user_id).await?;

        let hold = crate::quality::service::HoldDto {
            scope_type: crate::quality::service::scope::LOT.to_string(),
            scope_id: Some(lot_id),
            reason: RETURN_PENDING.to_string(),
            note: Some(format!("Returned on {} line {}: waiting for a disposition", r.rma_number, rl.line_number)),
            ..Default::default()
        };
        holds.push(crate::quality::service::place_in(&mut *conn, &hold, None, user.user_id).await?);
        receipt_ids.push(receipt);
    }
    refresh_status(&mut *conn, id, user.user_id).await?;
    // The first pallet of a bulk return marks its load unloading.
    if let Some(load) = r.load_id {
        query("UPDATE loads SET status = 'UNLOADING', actual_delivery = COALESCE(actual_delivery, CURRENT_TIMESTAMP), updated_by = ?, updated_at = CURRENT_TIMESTAMP
               WHERE id = ? AND status IN ('SCHEDULED', 'IN_TRANSIT', 'AT_DOCK')")
            .bind(user.user_id)
            .bind(load)
            .execute(&mut *conn)
            .await?;
        crate::appointments::service::on_load_status(&mut *conn, load, "UNLOADING", user.user_id).await?;
    }
    super::recalls::on_return(&mut *conn, &receipt_ids).await?;
    Ok(Received { rma_id: id, receipt_ids, holds })
}

/// After a receipt commits: the holds' events and `return.received`.
pub async fn after_received(app: &AppState, received: &Received) -> FlowResult<Rma> {
    for hold in &received.holds {
        crate::quality::service::after_placed(app, *hold).await?;
    }
    let mut conn = app.pool.acquire().await?;
    let rma = find_rma(&mut conn, received.rma_id).await?;
    let mut serials: Vec<(i64, String)> = Vec::new();
    for rid in &received.receipt_ids {
        let lot: i64 = query_scalar("SELECT lot_id FROM rma_receipts WHERE id = ?").bind(rid).fetch_one(&mut *conn).await?;
        let s: Vec<String> = query_scalar("SELECT serial FROM serials WHERE lot_id = ? ORDER BY serial").bind(lot).fetch_all(&mut *conn).await?;
        serials.extend(s.into_iter().map(|s| (*rid, s)));
    }
    drop(conn);
    integrations::emit(
        app,
        event::RETURN_RECEIVED,
        serde_json::json!({
            "schemaVersion": SCHEMA_VERSION, "rmaId": rma.id, "rmaNumber": rma.rma_number, "warehouseId": rma.warehouse_id, "rmaType": rma.rma_type,
            "customerId": rma.customer_id, "customerName": rma.customer_name, "orderId": rma.order_id, "orderNumber": rma.order_number,
            "status": rma.status,
            "lines": rma.lines.iter().map(|l| serde_json::json!({
                "lineNumber": l.line_number, "sku": l.sku, "qtyAuthorized": l.qty_authorized, "qtyReceived": l.qty_received, "returnReason": l.return_reason,
            })).collect::<Vec<_>>(),
            "receipts": rma.receipts.iter().filter(|x| received.receipt_ids.contains(&x.id)).map(|x| serde_json::json!({
                "receiptId": x.id, "lineNumber": x.line_number, "sku": x.sku, "lotId": x.lot_id, "lotCode": x.lot_code, "qty": x.qty,
                "condition": x.condition, "originalLotId": x.original_lot_id, "overReceipt": x.over_receipt, "receivedAt": x.received_at,
                "serials": serials.iter().filter(|s| s.0 == x.id).map(|s| s.1.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        }),
    );
    Ok(rma)
}

/// Receives a return (floor work; the route checks).
pub async fn receive(app: &AppState, id: i64, dto: &ReceiptDto, user: &AuthenticatedUser) -> FlowResult<ReceiptResult> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let received = receive_in(app, &mut trans, id, dto, user).await?;
    trans.commit().await?;
    let rma = after_received(app, &received).await?;
    Ok(ReceiptResult { rma, receipt_ids: received.receipt_ids })
}

/// The lot a line's units shipped from: the order line's shipped lots (the scanned lot code
/// chooses among them); for a line with no order line, the newest shipped lot of the SKU with
/// the scanned code. None when it can't be known.
async fn origin_lot(conn: &mut SqliteConnection, r: &Rma, line: &RmaLine, lot_code: Option<&str>) -> FlowResult<Option<ReturnableLot>> {
    match line.order_line_id {
        Some(ol) => {
            let lots = shipped_lots(&mut *conn, ol).await?;
            let wanted = lot_code.or(line.expected_lot_code.as_deref());
            if let Some(code) = wanted {
                if let Some(l) = lots.iter().find(|l| l.lot_code.as_deref() == Some(code)) {
                    return Ok(Some(l.clone()));
                }
                if lot_code.is_some() && !lots.is_empty() {
                    let codes: Vec<String> = lots.iter().filter_map(|l| l.lot_code.clone()).collect();
                    return Err(FlowError::Invalid(format!("Lot {code} didn't ship on line {} of {}: it shipped {}", line.line_number, r.rma_number, codes.join(", "))));
                }
            }
            let mut codes: Vec<Option<String>> = lots.iter().map(|l| l.lot_code.clone()).collect();
            codes.sort();
            codes.dedup();
            match codes.len() {
                0 => Ok(None),
                1 => Ok(lots.into_iter().next()),
                _ => Err(FlowError::Invalid(format!(
                    "Line {} shipped from lots {}: scan or choose the lot code on the units",
                    line.line_number,
                    codes.into_iter().flatten().collect::<Vec<_>>().join(", ")
                ))),
            }
        }
        None => {
            let Some(code) = lot_code.or(line.expected_lot_code.as_deref()) else { return Ok(None) };
            Ok(query_as(
                "SELECT l.id AS lot_id, l.scan_code AS lot_code, l.item_best_by_date AS best_by, l.item_qty AS qty, COALESCE(p.load_id, 0) AS load_id,
                    COALESCE((SELECT t.unit_cost FROM inventory_transactions t WHERE t.lot_id = l.id AND t.txn_type = 'SHIP' ORDER BY t.id DESC LIMIT 1),
                             l.unit_cost) AS unit_cost
                 FROM lots l LEFT JOIN pallets p ON p.id = l.pallet_id
                 WHERE l.sku = ? AND l.scan_code = ? AND l.status = 'SHIPPED' ORDER BY l.id DESC LIMIT 1",
            )
            .bind(&line.sku)
            .bind(code)
            .fetch_optional(&mut *conn)
            .await?)
        }
    }
}

/// The serials of a returned, serial-tracked lot: one per unit. Each must have shipped (a serial
/// that went to another customer needs MANAGE_RETURNS, and is noted); an unknown one is
/// registered with a note. They become RETURNED in the new lot.
#[allow(clippy::too_many_arguments)]
async fn on_serials(conn: &mut SqliteConnection, r: &Rma, line: &RmaLine, lot_id: i64, qty: i64, scanned: &[String], manage: bool, user_id: i64) -> FlowResult<()> {
    if line.serial_tracking == crate::serials::service::tracking::NONE {
        return Ok(());
    }
    let mut serials: Vec<String> = scanned.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let n = serials.len();
    serials.sort();
    serials.dedup();
    if serials.len() != n {
        return Err(FlowError::Invalid("The same serial was scanned twice".to_string()));
    }
    if serials.len() as i64 != qty {
        return Err(FlowError::Invalid(format!("Scan the {qty} serials of {} returned ({} scanned)", line.sku, serials.len())));
    }
    for s in &serials {
        let found: Option<(i64, String, Option<i64>, Option<i64>)> = query_as(
            "SELECT s.id, s.status, s.order_id, o.customer_company_id FROM serials s LEFT JOIN orders o ON o.id = s.order_id WHERE s.sku = ? AND s.serial = ?",
        )
        .bind(&line.sku)
        .bind(s)
        .fetch_optional(&mut *conn)
        .await?;
        let (serial_id, note) = match found {
            Some((sid, st, order, customer)) => {
                if st != "SHIPPED" {
                    return Err(FlowError::Invalid(format!("Serial {s} of {} is {}, not shipped: it can't come back", line.sku, st.to_lowercase())));
                }
                let elsewhere = (r.order_id.is_some() && order != r.order_id) || (r.order_id.is_none() && r.customer_id.is_some() && customer != r.customer_id);
                if elsewhere && !manage {
                    return Err(FlowError::Invalid(format!("Serial {s} shipped to another customer or order: a returns manager must take it in")));
                }
                (sid, elsewhere.then(|| format!("Shipped on order {}; returned on {}", order.map(|o| o.to_string()).unwrap_or_default(), r.rma_number)))
            }
            None => {
                let sid = sqlx::query_scalar::<_, i64>("INSERT INTO serials (sku, serial, lot_id, status, created_by, updated_by) VALUES (?, ?, ?, 'RETURNED', ?, ?) RETURNING id")
                    .bind(&line.sku)
                    .bind(s)
                    .bind(lot_id)
                    .bind(user_id)
                    .bind(user_id)
                    .fetch_one(&mut *conn)
                    .await?
                    ;
                (sid, Some(format!("Unknown serial, returned on {}", r.rma_number)))
            }
        };
        query("UPDATE serials SET status = 'RETURNED', lot_id = ?, note = COALESCE(?, note), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(lot_id)
            .bind(&note)
            .bind(user_id)
            .bind(serial_id)
            .execute(&mut *conn)
            .await?;
        crate::serials::service::record_event(&mut *conn, serial_id, "RETURNED", Some(lot_id), (ledger::ref_type::RMA, r.id), user_id).await?;
    }
    Ok(())
}

/// The RMA's status from its lines: PARTIALLY_RECEIVED once anything is in, RECEIVED when every
/// line has its quantity. A received RMA's load completes.
async fn refresh_status(conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<()> {
    let r = find_rma(&mut *conn, id).await?;
    if !status::RECEIVABLE.contains(&r.status.as_str()) {
        return Ok(());
    }
    let all = r.lines.iter().all(|l| l.qty_received >= l.qty_authorized);
    let to = if all { status::RECEIVED } else if r.qty_received > 0 { status::PARTIALLY_RECEIVED } else { status::OPEN };
    if to != r.status {
        query("UPDATE rmas SET status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(to).bind(user_id).bind(id).execute(&mut *conn).await?;
    }
    if to == status::RECEIVED
        && let Some(load) = r.load_id
    {
        complete_load(&mut *conn, load, user_id).await?;
    }
    Ok(())
}

/// Closes an RMA once every unit received has its final disposition (`returns_auto_close`).
pub async fn auto_close(app: &AppState, conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<bool> {
    let r = find_rma(&mut *conn, id).await?;
    if r.status != status::RECEIVED || r.qty_decided < r.qty_received {
        return Ok(false);
    }
    if app.get_setting_as_string_or_default(r.warehouse_id, "returns_auto_close", "true") != "true" {
        return Ok(false);
    }
    query("UPDATE rmas SET status = 'CLOSED', closed_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'RECEIVED'")
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(true)
}

// ------------------------------------------------------------------------------ unauthorized

/// A line of a return that came without an RMA, made into one and received at once.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArrivalLineDto {
    #[serde(default)]
    pub order_line_id: Option<i64>,
    #[serde(default)]
    pub sku: Option<String>,
    #[serde(default)]
    pub gtin: Option<String>,
    pub qty: i64,
    #[serde(default)]
    pub uom: Option<String>,
    pub return_reason: String,
    /// SEALED, OPENED or DAMAGED
    pub condition: String,
    #[serde(default)]
    pub lot_code: Option<String>,
    #[serde(default)]
    pub serials: Option<Vec<String>>,
    #[serde(default)]
    pub to_storage_scan_code: Option<String>,
}

/// A return that came to the dock without an RMA (`POST /returns/unauthorized`). Floor work.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArrivalDto {
    pub warehouse_id: i64,
    #[serde(default)]
    pub customer_id: Option<i64>,
    /// Finds the order, to authorize against its lines
    #[serde(default)]
    pub order_number: Option<String>,
    #[serde(default)]
    pub tracking_number: Option<String>,
    pub note: String,
    /// REFUSE (nothing is received) or CREATE_RMA (an RMA is made now and received)
    pub decision: String,
    /// For CREATE_RMA
    #[serde(default)]
    pub lines: Vec<ArrivalLineDto>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnArrival {
    pub id: i64,
    pub warehouse_id: i64,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub order_number: Option<String>,
    pub tracking_number: Option<String>,
    pub note: Option<String>,
    /// REFUSED or RMA_CREATED
    pub decision: String,
    pub rma_id: Option<i64>,
    pub rma_number: Option<String>,
    pub recorded_by_name: Option<String>,
    pub recorded_at: DateTime<Utc>,
    pub has_photo: bool,
    /// Its exception 22, while open
    pub exception_id: Option<i64>,
}

const ARRIVAL_SELECT: &str = "SELECT a.id, a.warehouse_id, a.customer_id, c.name AS customer_name, a.order_number, a.tracking_number, a.note, a.decision,
        a.rma_id, r.rma_number, NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS recorded_by_name, a.recorded_at,
        a.photo_data IS NOT NULL AS has_photo,
        (SELECT e.id FROM exceptions e WHERE e.code = 22 AND e.ref_id = a.id AND e.status = 'NEW' AND e.active ORDER BY e.id DESC LIMIT 1) AS exception_id
    FROM return_arrivals a LEFT JOIN companies c ON c.id = a.customer_id LEFT JOIN rmas r ON r.id = a.rma_id LEFT JOIN users u ON u.id = a.recorded_by";

pub async fn find_arrival(conn: &mut SqliteConnection, id: i64) -> FlowResult<ReturnArrival> {
    let a: Option<ReturnArrival> = query_as(sql(format!("{ARRIVAL_SELECT} WHERE a.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    a.ok_or_else(|| FlowError::NotFound(format!("Return arrival {id}")))
}

pub async fn find_arrivals(conn: &mut SqliteConnection, warehouse_id: Option<i64>) -> FlowResult<Vec<ReturnArrival>> {
    Ok(query_as(sql(format!("{ARRIVAL_SELECT} WHERE (? IS NULL OR a.warehouse_id = ?) ORDER BY a.id DESC LIMIT 200")))
        .bind(warehouse_id)
        .bind(warehouse_id)
        .fetch_all(&mut *conn)
        .await?)
}

/// What recording an unauthorized return did.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArrivalResult {
    pub arrival: ReturnArrival,
    /// The RMA made at the dock, received
    pub rma: Option<Rma>,
}

/// Records a return that came without an RMA (decision D2). REFUSE receives nothing; CREATE_RMA
/// makes an RMA flagged `unauthorized` (against the order when found) and receives it through the
/// normal path. Either way exception 22 is raised for a supervisor.
pub async fn unauthorized(app: &AppState, dto: &ArrivalDto, user: &AuthenticatedUser) -> FlowResult<ArrivalResult> {
    let note = clean(Some(&dto.note), 512, "The note")?.ok_or_else(|| FlowError::Invalid("Say what arrived in the note".to_string()))?;
    let decision = match dto.decision.trim().to_uppercase().as_str() {
        "REFUSE" | "REFUSED" => "REFUSED",
        "CREATE_RMA" | "RMA_CREATED" => "RMA_CREATED",
        _ => return Err(FlowError::Invalid("The decision is REFUSE or CREATE_RMA".to_string())),
    };
    let order_number = clean(dto.order_number.as_deref(), 64, "The order number")?;
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let order: Option<i64> = match &order_number {
        Some(n) => query_scalar("SELECT id FROM orders WHERE warehouse_id = ? AND order_number = ? AND active").bind(dto.warehouse_id).bind(n).fetch_optional(&mut *trans).await?,
        None => None,
    };
    let mut received = None;
    let rma_id = if decision == "RMA_CREATED" {
        if dto.lines.is_empty() {
            return Err(FlowError::Invalid("Say what came back: an RMA made at the dock needs lines".to_string()));
        }
        let rma_dto = RmaDto {
            warehouse_id: dto.warehouse_id,
            customer_id: dto.customer_id,
            order_id: order,
            customer_reference: dto.tracking_number.clone(),
            note: Some(format!("Made at the dock: {note}")),
            lines: dto
                .lines
                .iter()
                .map(|l| RmaLineDto {
                    order_line_id: l.order_line_id,
                    sku: l.sku.clone(),
                    gtin: l.gtin.clone(),
                    qty: l.qty,
                    uom: l.uom.clone(),
                    return_reason: l.return_reason.clone(),
                    expected_lot_code: l.lot_code.clone(),
                    serials: l.serials.clone(),
                })
                .collect(),
        };
        let id = create_in(app, &mut trans, &rma_dto, Origin { recall_id: None, unauthorized: true }, user.user_id).await?;
        let rma = find_rma(&mut trans, id).await?;
        let receipt = ReceiptDto {
            lines: dto
                .lines
                .iter()
                .zip(rma.lines.iter())
                .map(|(l, rl)| ReceiptLineDto {
                    rma_line_id: rl.id,
                    qty: l.qty,
                    uom: l.uom.clone(),
                    condition: l.condition.clone(),
                    lot_code: l.lot_code.clone(),
                    serials: l.serials.clone(),
                    to_storage_scan_code: l.to_storage_scan_code.clone(),
                })
                .collect(),
        };
        received = Some(receive_in(app, &mut trans, id, &receipt, user).await?);
        Some(id)
    } else {
        None
    };
    let customer = dto.customer_id.or(match order {
        Some(o) => query_scalar("SELECT customer_company_id FROM orders WHERE id = ?").bind(o).fetch_one(&mut *trans).await?,
        None => None,
    });
    let arrival = sqlx::query_scalar::<_, i64>(
        "INSERT INTO return_arrivals (warehouse_id, customer_id, order_number, tracking_number, note, decision, rma_id, recorded_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(dto.warehouse_id)
    .bind(customer)
    .bind(&order_number)
    .bind(clean(dto.tracking_number.as_deref(), 64, "The tracking number")?)
    .bind(&note)
    .bind(decision)
    .bind(rma_id)
    .bind(user.user_id)
    .fetch_one(&mut *trans)
    .await?
    ;
    trans.commit().await?;

    let rma = match &received {
        Some(r) => {
            let rma = after_received(app, r).await?;
            emit_authorized(app, &rma);
            Some(rma)
        }
        None => None,
    };
    let who: Option<String> = query_scalar("SELECT first_name || ' ' || last_name FROM users WHERE id = ?").bind(user.user_id).fetch_optional(&app.pool).await?;
    let message = match &rma {
        Some(r) => format!("{} made {} at the dock for a return without an RMA and received it: {note}", who.unwrap_or_else(|| "Someone".into()), r.rma_number),
        None => format!("{} refused a return without an RMA: {note}", who.unwrap_or_else(|| "Someone".into())),
    };
    let mut ex = ExceptionDto::new(message, dto.warehouse_id, ExceptionLevel::Warning, ExceptionCode::UnauthorizedReturn, arrival);
    ex.created_by = Some(user.user_id);
    add_unique_exception(ex, app).await?;
    let mut conn = app.pool.acquire().await?;
    Ok(ArrivalResult { arrival: find_arrival(&mut conn, arrival).await?, rma })
}

/// RMAs past their expiry with nothing received become EXPIRED (a rules-engine pass; no
/// exception). Returns how many.
pub async fn expire(app: &AppState) -> FlowResult<u64> {
    let done = query(
        "UPDATE rmas SET status = ?, updated_at = CURRENT_TIMESTAMP
         WHERE status = 'OPEN' AND active AND expires_at IS NOT NULL AND datetime(expires_at) < datetime('now')
           AND NOT EXISTS (SELECT 1 FROM rma_receipts x JOIN rma_lines l ON l.id = x.rma_line_id WHERE l.rma_id = rmas.id)",
    )
    .bind(status::EXPIRED)
    .execute(&app.pool)
    .await?;
    Ok(done.rows_affected())
}

