//! Recalls (agent_docs/design.md §18.4).
//!
//! A recall names a SKU and what of it is affected: lot codes, a best-by range, a receipt date
//! range or serial numbers. Activating it places RECALL holds through the normal hold path
//! (SKU_LOT_CODE for codes, SKU_DATE_RANGE for dates, LOT holds for lots holding named serials
//! and for kits built from recalled lots), so stock that arrives later under a recalled code is
//! held on receipt. It works out who received the stock, from the shipped picks, and optionally
//! opens a RECALL RMA per order. Recovery is followed through those RMAs; closing never releases
//! the holds.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::integrations::{self, event};
use crate::quality::service::{scope, HoldDto, RECALL};

use super::{clean, ids_json, SCHEMA_VERSION};

pub mod status {
    pub const DRAFT: &str = "DRAFT";
    pub const ACTIVE: &str = "ACTIVE";
    pub const RECOVERING: &str = "RECOVERING";
    pub const CLOSED: &str = "CLOSED";
}

pub const SOURCES: [&str; 3] = ["VENDOR", "REGULATOR", "INTERNAL"];
pub const SEVERITIES: [&str; 4] = ["CLASS_I", "CLASS_II", "CLASS_III", "WITHDRAWAL"];
pub const DISPOSITIONS: [&str; 3] = ["QUARANTINE", "RETURN_TO_VENDOR", "DISPOSE"];
pub const SCOPES: [&str; 4] = ["LOT_CODES", "BEST_BY", "RECEIVED", "SERIALS"];

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

/// One part of what a recall covers.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecallScope {
    #[serde(default)]
    pub id: i64,
    /// LOT_CODES, BEST_BY, RECEIVED or SERIALS
    pub scope_type: String,
    /// LOT_CODES and SERIALS: the codes
    #[serde(default)]
    pub values: Vec<String>,
    /// BEST_BY and RECEIVED: YYYY-MM-DD, both included
    #[serde(default)]
    pub date_from: Option<String>,
    #[serde(default)]
    pub date_to: Option<String>,
}

#[derive(FromRow)]
struct ScopeRow {
    id: i64,
    scope_type: String,
    vals: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Recall {
    pub id: i64,
    /// RCL-00001
    pub recall_number: String,
    pub sku: String,
    pub item_name: Option<String>,
    /// 0 = every warehouse
    pub warehouse_id: i64,
    /// VENDOR, REGULATOR or INTERNAL
    pub source: String,
    /// CLASS_I, CLASS_II, CLASS_III or WITHDRAWAL
    pub severity: String,
    pub reason: String,
    /// What recalled stock becomes: QUARANTINE, RETURN_TO_VENDOR or DISPOSE
    pub disposition: String,
    pub external_ref: Option<String>,
    /// DRAFT, ACTIVE, RECOVERING or CLOSED
    pub status: String,
    pub opened_by_name: Option<String>,
    pub opened_at: Option<DateTime<Utc>>,
    pub closed_by_name: Option<String>,
    pub closed_at: Option<DateTime<Utc>>,
    pub note: Option<String>,
    pub close_note: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    #[sqlx(skip)]
    pub scopes: Vec<RecallScope>,
    #[sqlx(skip)]
    pub customers: Vec<RecallCustomer>,
    #[sqlx(skip)]
    pub progress: Option<Progress>,
}

/// A customer line of a recall: what an order line received, and what came back.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecallCustomer {
    pub id: i64,
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub order_id: Option<i64>,
    pub order_number: Option<String>,
    pub order_line_id: Option<i64>,
    pub qty_shipped: i64,
    pub qty_recovered: i64,
    pub rma_id: Option<i64>,
    pub rma_number: Option<String>,
    pub notified_at: Option<DateTime<Utc>>,
    /// TO_NOTIFY, NOTIFIED, RECOVERED or WRITTEN_OFF
    pub status: String,
    pub note: Option<String>,
}

/// Where a recall stands, in base units.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Everything the ledger says came in under the recalled lots
    pub affected: i64,
    pub on_hand: i64,
    pub in_transit: i64,
    pub shipped: i64,
    pub recovered: i64,
    pub sent_to_vendor: i64,
    pub disposed: i64,
    /// Shipped, not recovered and not written off
    pub with_customers: i64,
}

const SELECT: &str = "SELECT r.id, r.recall_number, r.sku, i.name AS item_name, r.warehouse_id, r.source, r.severity, r.reason, r.disposition, r.external_ref,
        r.status, NULLIF(TRIM(COALESCE(ou.first_name, '') || ' ' || COALESCE(ou.last_name, '')), '') AS opened_by_name, r.opened_at,
        NULLIF(TRIM(COALESCE(cu.first_name, '') || ' ' || COALESCE(cu.last_name, '')), '') AS closed_by_name, r.closed_at, r.note, r.close_note, r.created_at
    FROM recalls r LEFT JOIN items i ON i.sku = r.sku LEFT JOIN users ou ON ou.id = r.opened_by LEFT JOIN users cu ON cu.id = r.closed_by WHERE r.active";

async fn scopes(conn: &mut SqliteConnection, recall_id: i64) -> FlowResult<Vec<RecallScope>> {
    let rows: Vec<ScopeRow> = query_as("SELECT id, scope_type, vals, CAST(date_from AS TEXT) AS date_from, CAST(date_to AS TEXT) AS date_to FROM recall_scopes WHERE recall_id = ? ORDER BY id")
        .bind(recall_id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| RecallScope {
            id: r.id,
            scope_type: r.scope_type,
            values: r.vals.as_deref().and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default(),
            date_from: r.date_from,
            date_to: r.date_to,
        })
        .collect())
}

pub async fn customers(conn: &mut SqliteConnection, recall_id: i64) -> FlowResult<Vec<RecallCustomer>> {
    Ok(query_as(
        "SELECT c.id, c.customer_id, COALESCE(c.customer_name, co.name) AS customer_name, c.order_id, o.order_number, c.order_line_id, c.qty_shipped,
            c.qty_recovered, c.rma_id, r.rma_number, c.notified_at, c.status, c.note
         FROM recall_customers c LEFT JOIN companies co ON co.id = c.customer_id LEFT JOIN orders o ON o.id = c.order_id LEFT JOIN rmas r ON r.id = c.rma_id
         WHERE c.recall_id = ? ORDER BY customer_name, o.order_number, c.id",
    )
    .bind(recall_id)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn find_recall(conn: &mut SqliteConnection, id: i64) -> FlowResult<Recall> {
    let r: Option<Recall> = query_as(sql(format!("{SELECT} AND r.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    let mut r = r.ok_or_else(|| FlowError::NotFound(format!("Recall {id}")))?;
    r.scopes = scopes(&mut *conn, id).await?;
    r.customers = customers(&mut *conn, id).await?;
    r.progress = Some(trace(&mut *conn, id).await?.progress);
    Ok(r)
}

pub async fn find_recalls(conn: &mut SqliteConnection, status: Option<&str>, sku: Option<&str>) -> FlowResult<Vec<Recall>> {
    let ids: Vec<i64> = query_scalar("SELECT id FROM recalls WHERE active AND (? IS NULL OR status = ?) AND (? IS NULL OR sku = ?) ORDER BY id DESC LIMIT 200")
        .bind(status)
        .bind(status)
        .bind(sku)
        .bind(sku)
        .fetch_all(&mut *conn)
        .await?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        out.push(find_recall(&mut *conn, id).await?);
    }
    Ok(out)
}

/// Recalls in force (ACTIVE or RECOVERING) covering a lot, for banners and scan messages.
pub async fn for_lot(conn: &mut SqliteConnection, lot_id: i64) -> FlowResult<Vec<(i64, String)>> {
    Ok(query_as(
        "SELECT DISTINCT r.id, r.recall_number FROM lot_holds_v v JOIN inventory_holds h ON h.id = v.hold_id JOIN recalls r ON r.id = h.recall_id
         WHERE v.lot_id = ? AND r.status IN ('ACTIVE', 'RECOVERING') ORDER BY r.id",
    )
    .bind(lot_id)
    .fetch_all(&mut *conn)
    .await?)
}

/// A new or changed recall (`POST /recalls`, `PUT /recalls/{id}` while DRAFT).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecallDto {
    pub sku: String,
    /// One warehouse, or 0 / absent for every warehouse
    #[serde(default)]
    pub warehouse_id: Option<i64>,
    pub source: String,
    pub severity: String,
    pub reason: String,
    /// QUARANTINE (the default), RETURN_TO_VENDOR or DISPOSE
    #[serde(default)]
    pub disposition: Option<String>,
    #[serde(default)]
    pub external_ref: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub scopes: Vec<RecallScope>,
}

fn upper(v: &str) -> String {
    v.trim().to_uppercase()
}

fn day(v: &Option<String>, what: &str, n: usize) -> FlowResult<String> {
    let v = v.as_deref().map(str::trim).filter(|v| !v.is_empty()).ok_or_else(|| FlowError::Invalid(format!("Scope {n} needs {what}")))?;
    chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").map(|d| d.to_string()).map_err(|_| FlowError::Invalid(format!("Scope {n}: {what} is YYYY-MM-DD")))
}

/// Saves a recall's fields and scopes (`id` None: a new DRAFT). Returns its id.
pub async fn save(conn: &mut SqliteConnection, id: Option<i64>, dto: &RecallDto, user_id: i64) -> FlowResult<i64> {
    let sku = dto.sku.trim();
    let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(sku).fetch_one(&mut *conn).await?;
    if !known {
        return Err(FlowError::NotFound(format!("Item {sku}")));
    }
    let warehouse_id = dto.warehouse_id.unwrap_or(0).max(0);
    if warehouse_id > 0 {
        let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)").bind(warehouse_id).fetch_one(&mut *conn).await?;
        if !known {
            return Err(FlowError::Invalid(format!("Unknown warehouse {warehouse_id}")));
        }
    }
    let (source, severity) = (upper(&dto.source), upper(&dto.severity));
    if !SOURCES.contains(&source.as_str()) {
        return Err(FlowError::Invalid(format!("A recall's source is one of {}", SOURCES.join(", "))));
    }
    if !SEVERITIES.contains(&severity.as_str()) {
        return Err(FlowError::Invalid(format!("A recall's severity is one of {}", SEVERITIES.join(", "))));
    }
    let disposition = dto.disposition.as_deref().map(upper).unwrap_or_else(|| "QUARANTINE".to_string());
    if !DISPOSITIONS.contains(&disposition.as_str()) {
        return Err(FlowError::Invalid(format!("A recall's disposition is one of {} (recalled stock is never restocked)", DISPOSITIONS.join(", "))));
    }
    let reason = clean(Some(&dto.reason), 512, "The reason")?.ok_or_else(|| FlowError::Invalid("Say why it is recalled".to_string()))?;
    if dto.scopes.is_empty() || dto.scopes.len() > 20 {
        return Err(FlowError::Invalid("A recall covers 1 to 20 scopes".to_string()));
    }
    let mut scopes = Vec::new();
    for (i, s) in dto.scopes.iter().enumerate() {
        let n = i + 1;
        let kind = upper(&s.scope_type);
        match kind.as_str() {
            "LOT_CODES" | "SERIALS" => {
                let mut values: Vec<String> = s.values.iter().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
                values.sort();
                values.dedup();
                if values.is_empty() || values.len() > 1000 || values.iter().any(|v| v.chars().count() > 64) {
                    return Err(FlowError::Invalid(format!("Scope {n} lists 1 to 1000 codes of at most 64 characters")));
                }
                scopes.push((kind, Some(serde_json::to_string(&values).unwrap_or_default()), None, None));
            }
            "BEST_BY" | "RECEIVED" => {
                let (from, to) = (day(&s.date_from, "dateFrom", n)?, day(&s.date_to, "dateTo", n)?);
                if to < from {
                    return Err(FlowError::Invalid(format!("Scope {n}: dateTo is on or after dateFrom")));
                }
                scopes.push((kind, None, Some(from), Some(to)));
            }
            _ => return Err(FlowError::Invalid(format!("Scope {n}: a scope is one of {}", SCOPES.join(", ")))),
        }
    }
    let external_ref = clean(dto.external_ref.as_deref(), 64, "The reference")?;
    let note = clean(dto.note.as_deref(), 512, "The note")?;
    let id = match id {
        Some(id) => {
            let done = query(
                "UPDATE recalls SET sku = ?, warehouse_id = ?, source = ?, severity = ?, reason = ?, disposition = ?, external_ref = ?, note = ?, updated_by = ?,
                    updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'DRAFT' AND active",
            )
            .bind(sku)
            .bind(warehouse_id)
            .bind(&source)
            .bind(&severity)
            .bind(&reason)
            .bind(&disposition)
            .bind(&external_ref)
            .bind(&note)
            .bind(user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
            if done.rows_affected() == 0 {
                let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM recalls WHERE id = ? AND active)").bind(id).fetch_one(&mut *conn).await?;
                return Err(if exists { FlowError::Conflict(format!("Recall {id} is no longer a draft")) } else { FlowError::NotFound(format!("Recall {id}")) });
            }
            query("DELETE FROM recall_scopes WHERE recall_id = ?").bind(id).execute(&mut *conn).await?;
            id
        }
        None => {
            let id = sqlx::query_scalar::<_, i64>(
                "INSERT INTO recalls (recall_number, sku, warehouse_id, source, severity, reason, disposition, external_ref, note, created_by, updated_by)
                 VALUES ('RCL-NEW-' || hex(randomblob(8)), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
            )
            .bind(sku)
            .bind(warehouse_id)
            .bind(&source)
            .bind(&severity)
            .bind(&reason)
            .bind(&disposition)
            .bind(&external_ref)
            .bind(&note)
            .bind(user_id)
            .bind(user_id)
            .fetch_one(&mut *conn)
            .await?
            ;
            query("UPDATE recalls SET recall_number = printf('RCL-%05d', id) WHERE id = ?").bind(id).execute(&mut *conn).await?;
            id
        }
    };
    for (kind, vals, from, to) in scopes {
        query("INSERT INTO recall_scopes (recall_id, scope_type, vals, date_from, date_to) VALUES (?, ?, ?, ?, ?)")
            .bind(id)
            .bind(kind)
            .bind(vals)
            .bind(from)
            .bind(to)
            .execute(&mut *conn)
            .await?;
    }
    Ok(id)
}

/// The lots a recall covers, in any status (on hand, in transit, shipped), and the kit lots
/// built from them. (lot id, is a kit)
pub async fn matching_lots(conn: &mut SqliteConnection, recall_id: i64) -> FlowResult<Vec<(i64, bool)>> {
    let direct: Vec<i64> = query_scalar(
        "SELECT DISTINCT l.id FROM lots l JOIN recalls r ON r.id = ? JOIN recall_scopes s ON s.recall_id = r.id
         WHERE l.sku = r.sku AND l.active AND (r.warehouse_id = 0 OR l.warehouse_id = r.warehouse_id OR l.status = 'IN_TRANSIT')
           AND ((s.scope_type = 'LOT_CODES' AND l.scan_code IN (SELECT value FROM json_each(s.vals)))
             OR (s.scope_type = 'BEST_BY' AND l.item_best_by_date IS NOT NULL AND date(l.item_best_by_date) BETWEEN s.date_from AND s.date_to)
             OR (s.scope_type = 'RECEIVED' AND date((SELECT v.received_at FROM lot_received_v v WHERE v.lot_id = l.id)) BETWEEN s.date_from AND s.date_to)
             OR (s.scope_type = 'SERIALS' AND l.id IN (SELECT x.lot_id FROM serials x WHERE x.sku = r.sku AND x.serial IN (SELECT value FROM json_each(s.vals)))))
         ORDER BY l.id",
    )
    .bind(recall_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut out: Vec<(i64, bool)> = direct.iter().map(|id| (*id, false)).collect();
    if direct.is_empty() {
        return Ok(out);
    }
    // Kits built from a recalled lot (the work order's ledger rows), and the lots split off them.
    let kits: Vec<i64> = query_scalar(
        "SELECT DISTINCT k.id FROM lots k
         WHERE k.active AND k.scan_code IN (
            SELECT kl.scan_code FROM inventory_transactions c JOIN inventory_transactions t ON t.ref_type = 'KIT_WORK_ORDER' AND t.ref_id = c.ref_id
                AND t.txn_type = 'KIT_BUILD' AND t.qty_delta > 0
            JOIN lots kl ON kl.id = t.lot_id
            WHERE c.txn_type = 'KIT_BUILD' AND c.ref_type = 'KIT_WORK_ORDER' AND c.qty_delta < 0 AND c.lot_id IN (SELECT value FROM json_each(?)))
           AND k.sku IN (SELECT kl.sku FROM inventory_transactions t JOIN lots kl ON kl.id = t.lot_id WHERE t.txn_type = 'KIT_BUILD' AND t.qty_delta > 0)
         ORDER BY k.id",
    )
    .bind(ids_json(&direct))
    .fetch_all(&mut *conn)
    .await?;
    out.extend(kits.into_iter().filter(|k| !direct.contains(k)).map(|k| (k, true)));
    Ok(out)
}

// ------------------------------------------------------------------------------ trace

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TraceLot {
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub sku: String,
    pub warehouse_id: Option<i64>,
    pub warehouse: Option<String>,
    pub storage_name: Option<String>,
    pub pallet_scan_code: Option<String>,
    pub status: String,
    pub qty: i64,
    pub value: Option<f64>,
    pub best_by: Option<DateTime<Utc>>,
    /// Under a hold of this recall
    pub held: bool,
    /// A kit built from a recalled lot
    #[sqlx(default)]
    pub kit: bool,
    /// In transit: the transfer or load
    pub transfer_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TraceShipment {
    pub customer_id: Option<i64>,
    pub customer_name: Option<String>,
    pub order_id: Option<i64>,
    pub order_number: Option<String>,
    pub order_line_id: Option<i64>,
    pub load_id: i64,
    pub ship_date: Option<DateTime<Utc>>,
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub sku: String,
    pub qty: i64,
    #[sqlx(default)]
    pub kit: bool,
    #[sqlx(skip)]
    pub serials: Vec<String>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TraceHandled {
    /// RETURNED, SENT_TO_VENDOR or DISPOSED
    pub kind: String,
    /// The RMA, vendor return or adjustment
    pub reference: Option<String>,
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub qty: i64,
    pub at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Trace {
    pub on_hand: Vec<TraceLot>,
    pub in_transit: Vec<TraceLot>,
    /// Kit lots on hand built from recalled lots (shipped kits are under shipped)
    pub kits: Vec<TraceLot>,
    pub shipped: Vec<TraceShipment>,
    pub handled: Vec<TraceHandled>,
    pub progress: Progress,
}

/// Where everything a recall covers is.
pub async fn trace(conn: &mut SqliteConnection, recall_id: i64) -> FlowResult<Trace> {
    let lots = matching_lots(&mut *conn, recall_id).await?;
    let all: Vec<i64> = lots.iter().map(|l| l.0).collect();
    let kits: Vec<i64> = lots.iter().filter(|l| l.1).map(|l| l.0).collect();
    let json = ids_json(&all);
    let mut stock: Vec<TraceLot> = query_as(
        "SELECT l.id AS lot_id, l.scan_code AS lot_code, l.sku, l.warehouse_id, w.name AS warehouse, ss.name AS storage_name, p.scan_code AS pallet_scan_code,
            l.status, l.item_qty AS qty, ROUND(l.item_qty * lc.unit_cost, 2) AS value, l.item_best_by_date AS best_by,
            EXISTS (SELECT 1 FROM lot_holds_v v JOIN inventory_holds h ON h.id = v.hold_id WHERE v.lot_id = l.id AND h.recall_id = ?) AS held,
            (SELECT ld.transfer_id FROM loads ld WHERE ld.id = p.load_id) AS transfer_id
         FROM lots l LEFT JOIN warehouses w ON w.id = l.warehouse_id LEFT JOIN storage_space ss ON ss.id = l.storage_id LEFT JOIN pallets p ON p.id = l.pallet_id
         LEFT JOIN lot_costs_v lc ON lc.lot_id = l.id
         WHERE l.id IN (SELECT value FROM json_each(?)) AND l.status IN ('INCOMING', 'RECEIVED', 'STORED', 'PICKED', 'IN_TRANSIT') AND l.item_qty > 0
         ORDER BY w.name, ss.name, l.id",
    )
    .bind(recall_id)
    .bind(&json)
    .fetch_all(&mut *conn)
    .await?;
    for s in stock.iter_mut() {
        s.kit = kits.contains(&s.lot_id);
    }
    let (in_transit, rest): (Vec<TraceLot>, Vec<TraceLot>) = stock.into_iter().partition(|l| l.status == "IN_TRANSIT" || l.status == "INCOMING");
    let (kit_lots, on_hand): (Vec<TraceLot>, Vec<TraceLot>) = rest.into_iter().partition(|l| l.kit);

    let mut shipped: Vec<TraceShipment> = query_as(
        "SELECT o.customer_company_id AS customer_id, COALESCE(c.name, o.ship_to_name) AS customer_name, o.id AS order_id, o.order_number, p.order_line_id,
            p.load_id, ld.completed_at AS ship_date, l.id AS lot_id, l.scan_code AS lot_code, l.sku, p.qty
         FROM picks p JOIN loads ld ON ld.id = p.load_id JOIN lots l ON l.id = p.picked_lot_id
         LEFT JOIN order_lines ol ON ol.id = p.order_line_id LEFT JOIN orders o ON o.id = ol.order_id LEFT JOIN companies c ON c.id = o.customer_company_id
         WHERE p.status = 'PICKED' AND p.active AND ld.status = 'COMPLETED' AND ld.load_type = 'SHIPPING' AND ld.transfer_id IS NULL AND ld.vendor_return_id IS NULL
           AND l.id IN (SELECT value FROM json_each(?))
         ORDER BY customer_name, o.order_number, ld.completed_at, l.id",
    )
    .bind(&json)
    .fetch_all(&mut *conn)
    .await?;
    for s in shipped.iter_mut() {
        s.kit = kits.contains(&s.lot_id);
        s.serials = query_scalar("SELECT serial FROM serials WHERE lot_id = ? ORDER BY serial").bind(s.lot_id).fetch_all(&mut *conn).await?;
    }

    let handled: Vec<TraceHandled> = query_as(
        "SELECT * FROM (
            SELECT 'RETURNED' AS kind, r.rma_number AS reference, x.lot_id, l.scan_code AS lot_code, x.qty, x.received_at AS at
            FROM rma_receipts x JOIN rma_lines rl ON rl.id = x.rma_line_id JOIN rmas r ON r.id = rl.rma_id JOIN lots l ON l.id = x.lot_id
            WHERE x.original_lot_id IN (SELECT value FROM json_each(?1)) OR x.lot_id IN (SELECT value FROM json_each(?1)) OR r.recall_id = ?2
            UNION ALL
            SELECT 'SENT_TO_VENDOR', v.rtv_number, t.lot_id, l.scan_code, -t.qty_delta, t.created_at
            FROM inventory_transactions t JOIN vendor_returns v ON v.id = t.ref_id JOIN lots l ON l.id = t.lot_id
            WHERE t.txn_type = 'RTV' AND t.lot_id IN (SELECT value FROM json_each(?1))
            UNION ALL
            SELECT 'DISPOSED', 'Adjustment ' || t.ref_id, t.lot_id, l.scan_code, -t.qty_delta, t.created_at
            FROM inventory_transactions t JOIN lots l ON l.id = t.lot_id
            WHERE t.txn_type IN ('ADJUST', 'DISPOSE') AND t.qty_delta < 0 AND t.lot_id IN (SELECT value FROM json_each(?1))
         ) ORDER BY at, lot_id",
    )
    .bind(&json)
    .bind(recall_id)
    .fetch_all(&mut *conn)
    .await?;

    let direct: Vec<i64> = lots.iter().filter(|l| !l.1).map(|l| l.0).collect();
    let affected: i64 = query_scalar(
        "SELECT COALESCE(SUM(qty_delta), 0) FROM inventory_transactions
         WHERE qty_delta > 0 AND txn_type IN ('RECEIVE', 'TRANSFER_IN', 'RETURN') AND lot_id IN (SELECT value FROM json_each(?))",
    )
    .bind(ids_json(&direct))
    .fetch_one(&mut *conn)
    .await?;
    let customers = customers(&mut *conn, recall_id).await?;
    let sum = |v: &[TraceLot]| v.iter().map(|l| l.qty).sum::<i64>();
    let kind = |k: &str| handled.iter().filter(|h| h.kind == k).map(|h| h.qty).sum::<i64>();
    let progress = Progress {
        affected,
        on_hand: sum(&on_hand) + sum(&kit_lots),
        in_transit: sum(&in_transit),
        shipped: shipped.iter().map(|s| s.qty).sum(),
        recovered: kind("RETURNED"),
        sent_to_vendor: kind("SENT_TO_VENDOR"),
        disposed: kind("DISPOSED"),
        with_customers: customers.iter().filter(|c| c.status != "WRITTEN_OFF").map(|c| (c.qty_shipped - c.qty_recovered).max(0)).sum(),
    };
    Ok(Trace { on_hand, in_transit, kits: kit_lots, shipped, handled, progress })
}

pub fn trace_csv(r: &Recall, t: &Trace) -> String {
    use crate::reports::csv_row;
    let mut out = csv_row(&["Recall", "Where", "Warehouse or customer", "Location or order", "Lot", "Lot code", "SKU", "Quantity", "Value", "Date", "Detail"].map(String::from));
    let n = |v: Option<String>| v.unwrap_or_default();
    for (label, lots) in [("ON_HAND", &t.on_hand), ("IN_TRANSIT", &t.in_transit), ("KIT", &t.kits)] {
        for l in lots {
            out.push_str(&csv_row(&[
                r.recall_number.clone(),
                label.to_string(),
                n(l.warehouse.clone()),
                n(l.storage_name.clone()),
                l.lot_id.to_string(),
                n(l.lot_code.clone()),
                l.sku.clone(),
                l.qty.to_string(),
                l.value.map(|v| format!("{v:.2}")).unwrap_or_default(),
                l.best_by.map(|d| d.date_naive().to_string()).unwrap_or_default(),
                format!("{}{}", l.status, if l.held { ", held" } else { "" }),
            ]));
        }
    }
    for s in &t.shipped {
        out.push_str(&csv_row(&[
            r.recall_number.clone(),
            "SHIPPED".to_string(),
            n(s.customer_name.clone()),
            n(s.order_number.clone()),
            s.lot_id.to_string(),
            n(s.lot_code.clone()),
            s.sku.clone(),
            s.qty.to_string(),
            String::new(),
            s.ship_date.map(|d| d.date_naive().to_string()).unwrap_or_default(),
            format!("Load {}{}", s.load_id, if s.serials.is_empty() { String::new() } else { format!("; serials {}", s.serials.join(" ")) }),
        ]));
    }
    for h in &t.handled {
        out.push_str(&csv_row(&[
            r.recall_number.clone(),
            h.kind.clone(),
            String::new(),
            n(h.reference.clone()),
            h.lot_id.to_string(),
            n(h.lot_code.clone()),
            r.sku.clone(),
            h.qty.to_string(),
            String::new(),
            h.at.map(|d| d.date_naive().to_string()).unwrap_or_default(),
            String::new(),
        ]));
    }
    out
}

/// What a draft would cover, before it is saved or activated: the trace of the draft inside a
/// transaction that is rolled back.
pub async fn preview(app: &AppState, dto: &RecallDto, user_id: i64) -> FlowResult<Trace> {
    // A write transaction (KI-115), never committed.
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let id = save(&mut trans, None, dto, user_id).await?;
    let t = trace(&mut trans, id).await?;
    trans.rollback().await?;
    Ok(t)
}

// ------------------------------------------------------------------------------ activation

/// What activating did, for after the commit.
pub struct Activated {
    pub recall_id: i64,
    pub holds: Vec<i64>,
    pub rmas: Vec<i64>,
    pub warehouses: Vec<i64>,
}

/// Places a RECALL hold, or does nothing when the same one is in force.
async fn hold(conn: &mut SqliteConnection, dto: &HoldDto, user_id: i64, holds: &mut Vec<i64>) -> FlowResult<()> {
    match crate::quality::service::place_in(&mut *conn, dto, None, user_id).await {
        Ok(id) => {
            holds.push(id);
            Ok(())
        }
        Err(FlowError::Conflict(_)) => Ok(()),
        Err(e) => Err(e),
    }
}

/// DRAFT → ACTIVE or RECOVERING, inside the caller's transaction.
pub async fn activate_in(app: &AppState, conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<Activated> {
    let r = find_recall(&mut *conn, id).await?;
    if r.status != status::DRAFT {
        return Err(FlowError::Conflict(format!("{} is {}; only a draft is activated", r.recall_number, r.status)));
    }
    let note = format!("Recall {}: {}", r.recall_number, r.reason);
    let note = note.chars().take(500).collect::<String>();
    let mut holds = Vec::new();
    let base = HoldDto {
        sku: Some(r.sku.clone()),
        warehouse_id: Some(r.warehouse_id),
        reason: RECALL.to_string(),
        note: Some(note.clone()),
        recall_id: Some(id),
        ..Default::default()
    };
    for s in &r.scopes {
        match s.scope_type.as_str() {
            "LOT_CODES" => {
                for code in &s.values {
                    let dto = HoldDto { scope_type: scope::SKU_LOT_CODE.to_string(), lot_code: Some(code.clone()), ..base.clone() };
                    hold(&mut *conn, &dto, user_id, &mut holds).await?;
                }
            }
            "BEST_BY" | "RECEIVED" => {
                let dto = HoldDto {
                    scope_type: scope::SKU_DATE_RANGE.to_string(),
                    date_field: Some(if s.scope_type == "BEST_BY" { "BEST_BY" } else { "RECEIVED" }.to_string()),
                    date_from: s.date_from.clone(),
                    date_to: s.date_to.clone(),
                    ..base.clone()
                };
                hold(&mut *conn, &dto, user_id, &mut holds).await?;
            }
            _ => {}
        }
    }
    // Lots holding named serials, and kits built from recalled lots: LOT holds on what is on hand.
    let serial_lots: Vec<i64> = query_scalar(
        "SELECT DISTINCT x.lot_id FROM serials x JOIN recall_scopes s ON s.recall_id = ? AND s.scope_type = 'SERIALS' JOIN lots l ON l.id = x.lot_id
         WHERE x.sku = ? AND x.serial IN (SELECT value FROM json_each(s.vals)) AND l.active AND l.status IN ('RECEIVED', 'STORED', 'PICKED')
           AND (? = 0 OR l.warehouse_id = ?)",
    )
    .bind(id)
    .bind(&r.sku)
    .bind(r.warehouse_id)
    .bind(r.warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    let lots = matching_lots(&mut *conn, id).await?;
    let mut lot_holds: Vec<(i64, String)> = serial_lots.into_iter().map(|l| (l, note.clone())).collect();
    for (lot, is_kit) in &lots {
        if *is_kit {
            lot_holds.push((*lot, format!("Kit built from a lot of recall {}", r.recall_number)));
        }
    }
    for (lot, note) in lot_holds {
        let on_hand: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM lots WHERE id = ? AND active AND status IN ('RECEIVED', 'STORED', 'PICKED'))").bind(lot).fetch_one(&mut *conn).await?;
        if on_hand {
            let dto = HoldDto { scope_type: scope::LOT.to_string(), scope_id: Some(lot), sku: None, warehouse_id: None, note: Some(note), ..base.clone() };
            hold(&mut *conn, &dto, user_id, &mut holds).await?;
        }
    }

    // Who received it.
    let t = trace(&mut *conn, id).await?;
    let mut lines: Vec<(Option<i64>, Option<i64>, i64, Option<String>, i64)> = Vec::new();
    for s in t.shipped.iter().filter(|s| s.order_line_id.is_some()) {
        match lines.iter_mut().find(|l| l.2 == s.order_line_id.unwrap_or_default()) {
            Some(l) => l.4 += s.qty,
            None => lines.push((s.customer_id, s.order_id, s.order_line_id.unwrap_or_default(), s.customer_name.clone(), s.qty)),
        }
    }
    for (customer, order, line, name, qty) in &lines {
        query(
            "INSERT INTO recall_customers (recall_id, customer_id, order_id, order_line_id, customer_name, qty_shipped, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (recall_id, order_line_id) DO UPDATE SET qty_shipped = excluded.qty_shipped",
        )
        .bind(id)
        .bind(customer)
        .bind(order)
        .bind(line)
        .bind(name)
        .bind(qty)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    }

    // RECALL RMAs, one per order, when the setting is on.
    let mut rmas = Vec::new();
    let mut orders: Vec<i64> = lines.iter().filter_map(|l| l.1).collect();
    orders.sort();
    orders.dedup();
    for order in orders {
        let (wh, customer): (i64, Option<i64>) = query_as("SELECT warehouse_id, customer_company_id FROM orders WHERE id = ?").bind(order).fetch_one(&mut *conn).await?;
        if !(app.get_setting_as_string_or_default(wh, "recall_auto_rma", "false") == "true") {
            continue;
        }
        let mut rma_lines = Vec::new();
        for (_, _, line, _, qty) in lines.iter().filter(|l| l.1 == Some(order)) {
            let (shipped, authorized) = super::rma::returnable_qty(&mut *conn, *line, None).await?;
            let qty = (*qty).min(shipped - authorized);
            if qty > 0 {
                rma_lines.push(super::rma::RmaLineDto { order_line_id: Some(*line), qty, return_reason: "RECALL".to_string(), ..Default::default() });
            }
        }
        if rma_lines.is_empty() || customer.is_none() {
            continue;
        }
        let dto = super::rma::RmaDto {
            warehouse_id: wh,
            order_id: Some(order),
            customer_reference: Some(r.recall_number.clone()),
            note: Some(format!("Recall {}", r.recall_number)),
            lines: rma_lines,
            ..Default::default()
        };
        let rma = super::rma::create_in(app, &mut *conn, &dto, super::rma::Origin { recall_id: Some(id), unauthorized: false }, user_id).await?;
        query("UPDATE recall_customers SET rma_id = ? WHERE recall_id = ? AND order_id = ?").bind(rma).bind(id).bind(order).execute(&mut *conn).await?;
        rmas.push(rma);
    }

    let to = if lines.is_empty() { status::ACTIVE } else { status::RECOVERING };
    query("UPDATE recalls SET status = ?, opened_by = ?, opened_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(to)
        .bind(user_id)
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    let mut warehouses: Vec<i64> = if r.warehouse_id > 0 {
        vec![r.warehouse_id]
    } else {
        let mut w: Vec<i64> = t.on_hand.iter().chain(t.kits.iter()).chain(t.in_transit.iter()).filter_map(|l| l.warehouse_id).collect();
        if w.is_empty() {
            w = query_scalar("SELECT id FROM warehouses WHERE active ORDER BY id").fetch_all(&mut *conn).await?;
        }
        w
    };
    warehouses.sort();
    warehouses.dedup();
    Ok(Activated { recall_id: id, holds, rmas, warehouses })
}

/// After activation commits: the holds' follow-up (exception 19 on pending picks, hold events),
/// the RMAs' events, exception 33 in each affected warehouse (level 0: every subscriber hears),
/// and `recall.activated`.
pub async fn after_activated(app: &AppState, a: &Activated, user_id: i64) -> FlowResult<Recall> {
    for h in &a.holds {
        crate::quality::service::after_placed(app, *h).await?;
    }
    let mut conn = app.pool.acquire().await?;
    for id in &a.rmas {
        let rma = super::rma::find_rma(&mut conn, *id).await?;
        super::rma::emit_authorized(app, &rma);
    }
    let r = find_recall(&mut conn, a.recall_id).await?;
    drop(conn);
    for wh in &a.warehouses {
        let mut ex = ExceptionDto::new(
            format!("Recall {} of {} ({}): {}", r.recall_number, r.sku, r.severity, r.reason),
            *wh,
            ExceptionLevel::Error,
            ExceptionCode::RecallActivated,
            r.id,
        );
        ex.created_by = Some(user_id);
        crate::exceptions::add_unique_exception(ex, app).await?;
    }
    integrations::emit(app, event::RECALL_ACTIVATED, recall_json(&r));
    Ok(r)
}

fn recall_json(r: &Recall) -> serde_json::Value {
    serde_json::json!({
        "schemaVersion": SCHEMA_VERSION, "recallId": r.id, "recallNumber": r.recall_number, "sku": r.sku, "warehouseId": r.warehouse_id,
        "source": r.source, "severity": r.severity, "reason": r.reason, "disposition": r.disposition, "externalRef": r.external_ref,
        "status": r.status, "openedAt": r.opened_at, "closedAt": r.closed_at, "scopes": r.scopes, "progress": r.progress,
        "customers": r.customers.iter().map(|c| serde_json::json!({
            "customerId": c.customer_id, "customerName": c.customer_name, "orderId": c.order_id, "orderNumber": c.order_number,
            "qtyShipped": c.qty_shipped, "qtyRecovered": c.qty_recovered, "rmaId": c.rma_id, "status": c.status,
        })).collect::<Vec<_>>(),
    })
}

/// A status change (`PUT /recalls/{id}/status`): ACTIVE (activates a draft) or CLOSED.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecallStatusDto {
    pub status: String,
    /// CLOSED with customer lines still open: close anyway (needs a note)
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub note: Option<String>,
}

/// Closes a recall: nothing of it left on hand (or all of it on its way out: on an open vendor
/// return or a scrap waiting for approval) and every customer line RECOVERED or WRITTEN_OFF,
/// unless forced with a note. The holds stay.
pub async fn close(app: &AppState, id: i64, dto: &RecallStatusDto, user_id: i64) -> FlowResult<Recall> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let r = find_recall(&mut trans, id).await?;
    if r.status != status::ACTIVE && r.status != status::RECOVERING {
        return Err(FlowError::Conflict(format!("{} is {}", r.recall_number, r.status)));
    }
    let t = trace(&mut trans, id).await?;
    let mut left = 0;
    for l in t.on_hand.iter().chain(t.kits.iter()).chain(t.in_transit.iter()) {
        let leaving: bool = query_scalar(
            "SELECT EXISTS(SELECT 1 FROM vendor_return_lines vl JOIN vendor_returns v ON v.id = vl.vendor_return_id WHERE vl.lot_id = ? AND v.status IN ('DRAFT', 'PICKING'))
                OR EXISTS(SELECT 1 FROM adjustments a WHERE a.lot_id = ? AND a.reason_code = 'RETURN_SCRAP' AND a.status = 'PENDING_APPROVAL')",
        )
        .bind(l.lot_id)
        .bind(l.lot_id)
        .fetch_one(&mut *trans)
        .await?;
        if !leaving {
            left += l.qty;
        }
    }
    if left > 0 {
        return Err(FlowError::Conflict(format!("{left} units of {} are still in stock: send them back or dispose of them first", r.recall_number)));
    }
    let open = r.customers.iter().filter(|c| c.status != "RECOVERED" && c.status != "WRITTEN_OFF").count();
    let note = clean(dto.note.as_deref(), 512, "The note")?;
    if open > 0 && !(dto.force && note.is_some()) {
        return Err(FlowError::Invalid(format!("{open} customer lines aren't recovered or written off: close anyway with force and a note")));
    }
    query("UPDATE recalls SET status = 'CLOSED', closed_by = ?, closed_at = CURRENT_TIMESTAMP, close_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user_id)
        .bind(&note)
        .bind(user_id)
        .bind(id)
        .execute(&mut *trans)
        .await?;
    super::disposition::close_exception(&mut trans, ExceptionCode::RecallActivated, id, "Recall closed", user_id).await?;
    trans.commit().await?;
    let mut conn = app.pool.acquire().await?;
    let r = find_recall(&mut conn, id).await?;
    drop(conn);
    integrations::emit(app, event::RECALL_CLOSED, recall_json(&r));
    Ok(r)
}

/// A customer line's follow-up (`PUT /recalls/{id}/customers/{lineId}`).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecallCustomerDto {
    /// They were told
    #[serde(default)]
    pub notified: Option<bool>,
    /// What's left with them won't come back
    #[serde(default)]
    pub written_off: Option<bool>,
    #[serde(default)]
    pub note: Option<String>,
}

pub async fn update_customer(conn: &mut SqliteConnection, recall_id: i64, line_id: i64, dto: &RecallCustomerDto, user_id: i64) -> FlowResult<RecallCustomer> {
    let current: Option<(String, i64, i64)> = query_as("SELECT status, qty_shipped, qty_recovered FROM recall_customers WHERE id = ? AND recall_id = ?")
        .bind(line_id)
        .bind(recall_id)
        .fetch_optional(&mut *conn)
        .await?;
    let (mut st, shipped, recovered) = current.ok_or_else(|| FlowError::NotFound(format!("Customer line {line_id} of recall {recall_id}")))?;
    let recall_status: String = query_scalar("SELECT status FROM recalls WHERE id = ?").bind(recall_id).fetch_one(&mut *conn).await?;
    if recall_status == status::CLOSED || recall_status == status::DRAFT {
        return Err(FlowError::Conflict(format!("Recall {recall_id} is {recall_status}")));
    }
    let note = clean(dto.note.as_deref(), 255, "The note")?;
    if dto.notified == Some(true) && st == "TO_NOTIFY" {
        st = "NOTIFIED".to_string();
        query("UPDATE recall_customers SET notified_at = CURRENT_TIMESTAMP, notified_by = ? WHERE id = ?").bind(user_id).bind(line_id).execute(&mut *conn).await?;
    }
    match dto.written_off {
        Some(true) => {
            if note.is_none() {
                return Err(FlowError::Invalid("Say why it is written off".to_string()));
            }
            st = "WRITTEN_OFF".to_string();
        }
        Some(false) if st == "WRITTEN_OFF" => st = if recovered >= shipped { "RECOVERED" } else { "NOTIFIED" }.to_string(),
        _ => {}
    }
    query("UPDATE recall_customers SET status = ?, note = COALESCE(?, note), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(&st)
        .bind(&note)
        .bind(user_id)
        .bind(line_id)
        .execute(&mut *conn)
        .await?;
    customers(&mut *conn, recall_id).await?.into_iter().find(|c| c.id == line_id).ok_or_else(|| FlowError::NotFound(format!("Customer line {line_id}")))
}

// ------------------------------------------------------------------------------ hooks

/// Returns received (inside the receiving transaction): units that came back on an order line
/// a recall in force follows count as recovered, when the RMA is that recall's or the lot it
/// shipped from is one the recall covers.
pub async fn on_return(conn: &mut SqliteConnection, receipt_ids: &[i64]) -> FlowResult<()> {
    for receipt in receipt_ids {
        let row: Option<(i64, Option<i64>, Option<i64>, Option<i64>, i64)> = query_as(
            "SELECT x.qty, rl.order_line_id, r.recall_id, x.original_lot_id, x.lot_id FROM rma_receipts x JOIN rma_lines rl ON rl.id = x.rma_line_id
             JOIN rmas r ON r.id = rl.rma_id WHERE x.id = ?",
        )
        .bind(receipt)
        .fetch_optional(&mut *conn)
        .await?;
        let Some((qty, Some(line), rma_recall, original, lot)) = row else { continue };
        let lines: Vec<(i64, i64)> = query_as(
            "SELECT c.id, c.recall_id FROM recall_customers c JOIN recalls rc ON rc.id = c.recall_id
             WHERE c.order_line_id = ? AND rc.status IN ('ACTIVE', 'RECOVERING') AND c.status <> 'WRITTEN_OFF'",
        )
        .bind(line)
        .fetch_all(&mut *conn)
        .await?;
        for (id, recall) in lines {
            let covered = rma_recall == Some(recall) || {
                let lots = matching_lots(&mut *conn, recall).await?;
                lots.iter().any(|(l, _)| Some(*l) == original || *l == lot)
            };
            if !covered {
                continue;
            }
            query(
                "UPDATE recall_customers SET qty_recovered = qty_recovered + ?,
                    status = CASE WHEN qty_recovered + ? >= qty_shipped THEN 'RECOVERED' ELSE status END, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
            )
            .bind(qty)
            .bind(qty)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}

/// Recalled stock moved somewhere other than quarantine (from the move, in its transaction):
/// exception 25. It should never happen; it is the guard. Subscribers hear of it once the move
/// commits (`exception_outbox`).
pub async fn guard_moved(conn: &mut SqliteConnection, lot_id: i64, warehouse_id: i64, to: &str, user_id: i64) -> FlowResult<()> {
    let recalls = for_lot(&mut *conn, lot_id).await?;
    let names: Vec<String> = recalls.iter().map(|r| r.1.clone()).collect();
    let mut ex = ExceptionDto::new(
        format!("Recalled lot {lot_id} ({}) was moved to {to}, not to quarantine", if names.is_empty() { "recall".to_string() } else { names.join(", ") }),
        warehouse_id,
        ExceptionLevel::Error,
        ExceptionCode::RecallStockMoved,
        lot_id,
    );
    ex.created_by = Some(user_id);
    crate::exceptions::add_unique_in(&mut *conn, &ex).await?;
    Ok(())
}
