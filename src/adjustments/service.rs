//! Stock adjustments with reason codes and approval (agent_docs/design.md §16.3).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::integrations::{self, event};
use crate::inventory::ledger;

/// The reason given to an accepted cycle-count variance.
pub const COUNT_VARIANCE: &str = "COUNT_VARIANCE";
/// The reason given to a disposed-of expired lot.
pub const EXPIRED: &str = "EXPIRED";

// ------------------------------------------------------------------------------ reasons

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentReason {
    pub code: String,
    pub description: String,
    /// IN (gains only), OUT (losses only) or BOTH
    pub direction: String,
    /// Every adjustment with this reason waits for approval
    #[serde(default)]
    pub requires_approval: bool,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

pub async fn find_reasons(conn: &mut SqliteConnection, include_inactive: bool) -> FlowResult<Vec<AdjustmentReason>> {
    Ok(query_as("SELECT code, description, direction, requires_approval, active FROM adjustment_reasons WHERE active OR ? ORDER BY code")
        .bind(include_inactive)
        .fetch_all(&mut *conn)
        .await?)
}

async fn find_reason(conn: &mut SqliteConnection, code: &str) -> FlowResult<AdjustmentReason> {
    let r: Option<AdjustmentReason> = query_as("SELECT code, description, direction, requires_approval, active FROM adjustment_reasons WHERE code = ?")
        .bind(code)
        .fetch_optional(&mut *conn)
        .await?;
    r.ok_or_else(|| FlowError::Invalid(format!("{code} isn't an adjustment reason")))
}

/// Adds a reason, or changes one (by its code). Codes are UPPER_SNAKE_CASE.
pub async fn save_reason(conn: &mut SqliteConnection, dto: &AdjustmentReason, user_id: i64) -> FlowResult<AdjustmentReason> {
    let code = dto.code.trim().to_uppercase();
    if code.is_empty() || code.len() > 32 || !code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
        return Err(FlowError::Invalid("A reason code is 1 to 32 letters, digits or _, e.g. DAMAGED".to_string()));
    }
    let description = dto.description.trim();
    if description.is_empty() || description.chars().count() > 256 {
        return Err(FlowError::Invalid("Describe the reason in 1 to 256 characters".to_string()));
    }
    if !["IN", "OUT", "BOTH"].contains(&dto.direction.as_str()) {
        return Err(FlowError::Invalid("The direction is IN, OUT or BOTH".to_string()));
    }
    if [COUNT_VARIANCE, EXPIRED].contains(&code.as_str()) && (!dto.active || dto.direction != find_reason(conn, &code).await?.direction) {
        return Err(FlowError::Invalid(format!("{code} is used by cycle counts and disposals: its direction stays and it can't be retired")));
    }
    query(
        "INSERT INTO adjustment_reasons (code, description, direction, requires_approval, active, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (code) DO UPDATE SET description = excluded.description, direction = excluded.direction,
            requires_approval = excluded.requires_approval, active = excluded.active, updated_by = excluded.updated_by, updated_at = CURRENT_TIMESTAMP",
    )
    .bind(&code)
    .bind(description)
    .bind(&dto.direction)
    .bind(dto.requires_approval)
    .bind(dto.active)
    .bind(user_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    find_reason(conn, &code).await
}

// ------------------------------------------------------------------------------ adjustments

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Adjustment {
    pub id: i64,
    pub warehouse_id: i64,
    pub lot_id: i64,
    pub lot_scan_code: Option<String>,
    pub sku: String,
    pub item_name: Option<String>,
    pub storage_id: Option<i64>,
    pub storage_name: Option<String>,
    /// Base units
    pub qty_before: i64,
    pub qty_delta: i64,
    /// Once posted
    pub qty_after: Option<i64>,
    pub unit_cost: Option<f64>,
    /// |qtyDelta| × unit cost
    pub value: Option<f64>,
    pub reason_code: String,
    pub note: Option<String>,
    /// PENDING_APPROVAL, POSTED or REJECTED
    pub status: String,
    /// CYCLE_COUNT or EXCEPTION, when it came from a count or a disposal
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub requested_by: i64,
    pub requested_by_name: Option<String>,
    pub decided_by_name: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub decision_note: Option<String>,
    pub posted_at: Option<DateTime<Utc>>,
    pub has_photo: bool,
    /// The serials named for it; once posted, those it added or removed (design.md §16.8)
    #[sqlx(skip)]
    pub serials: Vec<String>,
    #[serde(skip)]
    #[schema(ignore)]
    pub serials_json: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

const ADJUSTMENT_SELECT: &str = "SELECT a.id, a.warehouse_id, a.lot_id, l.scan_code AS lot_scan_code, a.sku, i.name AS item_name, a.storage_id,
        ss.name AS storage_name, a.qty_before, a.qty_delta, a.qty_after, CAST(a.unit_cost AS REAL) AS unit_cost,
        CAST(ABS(a.qty_delta) * a.unit_cost AS REAL) AS value, a.reason_code, a.note, a.status, a.ref_type, a.ref_id, a.requested_by,
        ru.first_name || ' ' || ru.last_name AS requested_by_name, du.first_name || ' ' || du.last_name AS decided_by_name,
        a.decided_at, a.decision_note, a.posted_at, a.photo_data IS NOT NULL AS has_photo, a.serials AS serials_json, a.created_at
    FROM adjustments a JOIN lots l ON l.id = a.lot_id LEFT JOIN items i ON i.sku = a.sku AND i.active
    LEFT JOIN storage_space ss ON ss.id = a.storage_id LEFT JOIN users ru ON ru.id = a.requested_by LEFT JOIN users du ON du.id = a.decided_by
    WHERE a.active";

pub async fn find_adjustment(conn: &mut SqliteConnection, id: i64) -> FlowResult<Adjustment> {
    let a: Option<Adjustment> = query_as(sqlx::AssertSqlSafe(format!("{ADJUSTMENT_SELECT} AND a.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    a.map(Adjustment::with_serials).ok_or_else(|| FlowError::NotFound(format!("Adjustment {id}")))
}

impl Adjustment {
    fn with_serials(mut self) -> Self {
        self.serials = self.serials_json.as_deref().map(parse_serials).unwrap_or_default();
        self
    }
}

pub fn parse_serials(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

/// Keeps the serials an adjustment changed with it.
pub async fn save_serials(conn: &mut SqliteConnection, id: i64, serials: &[String]) -> FlowResult<()> {
    if !serials.is_empty() {
        query("UPDATE adjustments SET serials = ? WHERE id = ?").bind(serde_json::json!(serials).to_string()).bind(id).execute(&mut *conn).await?;
    }
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct AdjustmentFilter {
    pub warehouse_id: Option<i64>,
    pub status: Option<String>,
    pub lot_id: Option<i64>,
    pub sku: Option<String>,
}

/// Newest first, at most 500.
pub async fn find_adjustments(conn: &mut SqliteConnection, f: &AdjustmentFilter) -> FlowResult<Vec<Adjustment>> {
    let rows: Vec<Adjustment> = query_as(sqlx::AssertSqlSafe(format!(
        "{ADJUSTMENT_SELECT} AND (? IS NULL OR a.warehouse_id = ?) AND (? IS NULL OR a.status = ?) AND (? IS NULL OR a.lot_id = ?)
           AND (? IS NULL OR a.sku = ?) ORDER BY a.id DESC LIMIT 500"
    )))
    .bind(f.warehouse_id)
    .bind(f.warehouse_id)
    .bind(&f.status)
    .bind(&f.status)
    .bind(f.lot_id)
    .bind(f.lot_id)
    .bind(&f.sku)
    .bind(&f.sku)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(Adjustment::with_serials).collect())
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentDto {
    pub lot_id: i64,
    /// Base units: positive adds stock, negative removes it
    pub qty_delta: i64,
    pub reason_code: String,
    #[serde(default)]
    pub note: Option<String>,
    /// For items tracked by serial from receipt (FULL): the units added or removed. Not needed
    /// when the whole lot is removed.
    #[serde(default)]
    pub serials: Option<Vec<String>>,
}

#[derive(FromRow)]
struct LotRow {
    warehouse_id: i64,
    sku: String,
    status: String,
    item_qty: i64,
    storage_id: Option<i64>,
    unit_cost: Option<f64>,
    allocated: i64,
}

async fn lot_row(conn: &mut SqliteConnection, lot_id: i64) -> FlowResult<LotRow> {
    let l: Option<LotRow> = query_as(
        "SELECT l.warehouse_id, l.sku, l.status, l.item_qty, l.storage_id, (SELECT c.unit_cost FROM lot_costs_v c WHERE c.lot_id = l.id) AS unit_cost,
            (SELECT COALESCE(SUM(p.qty), 0) FROM picks p WHERE p.lot_id = l.id AND p.status = 'PENDING' AND p.active) AS allocated
         FROM lots l LEFT JOIN items i ON i.sku = l.sku AND i.active WHERE l.id = ? AND l.active",
    )
    .bind(lot_id)
    .fetch_optional(&mut *conn)
    .await?;
    l.ok_or_else(|| FlowError::NotFound(format!("Lot {lot_id}")))
}

/// Whether an adjustment must wait for approval: its reason says so, or it is over
/// `adjustment_approval_units` or `adjustment_approval_value` (0 turns either off).
pub fn needs_approval(reason_requires: bool, qty_delta: i64, unit_cost: Option<f64>, max_units: i64, max_value: i64) -> bool {
    let units = qty_delta.abs();
    reason_requires || (max_units > 0 && units > max_units) || (max_value > 0 && unit_cost.is_some_and(|c| units as f64 * c > max_value as f64))
}

/// Changes the lot by the adjustment, if the stock allows: never below 0 or below what is
/// allocated to pending picks. A lot brought to 0 is REMOVED. Writes the ADJUST ledger row.
async fn post(conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<()> {
    let (lot_id, delta, reason, note, named): (i64, i64, String, Option<String>, Option<String>) =
        query_as("SELECT lot_id, qty_delta, reason_code, note, serials FROM adjustments WHERE id = ?").bind(id).fetch_one(&mut *conn).await?;
    let lot = lot_row(conn, lot_id).await?;
    if !["RECEIVED", "STORED"].contains(&lot.status.as_str()) {
        return Err(FlowError::Conflict(format!("Lot {lot_id} is {}: only received or stored stock is adjusted", lot.status)));
    }
    let after = lot.item_qty + delta;
    if after < lot.allocated {
        return Err(FlowError::Conflict(if lot.allocated > 0 {
            format!("Lot {lot_id} has {} with {} allocated to picks: it can't go below {}", lot.item_qty, lot.allocated, lot.allocated)
        } else {
            format!("Lot {lot_id} has only {}", lot.item_qty)
        }));
    }
    let before = ledger::snapshot(conn, &[lot_id]).await?;
    // Conditional on what was read, so two adjustments can't both spend the same stock.
    let done = query(
        "UPDATE lots SET item_qty = ?, status = CASE WHEN ? = 0 THEN 'REMOVED' ELSE status END, storage_id = CASE WHEN ? = 0 THEN NULL ELSE storage_id END,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND item_qty = ? AND status = ?",
    )
    .bind(after)
    .bind(after)
    .bind(after)
    .bind(user_id)
    .bind(lot_id)
    .bind(lot.item_qty)
    .bind(&lot.status)
    .execute(&mut *conn)
    .await?;
    if done.rows_affected() != 1 {
        return Err(FlowError::Conflict(format!("Lot {lot_id} changed while adjusting it: try again")));
    }
    let after_snapshot = ledger::snapshot(conn, &[lot_id]).await?;
    let mut cause = ledger::Cause::new(ledger::txn_type::ADJUST, ledger::ref_type::ADJUSTMENT, id, user_id).reason(&reason);
    if let Some(n) = note {
        cause = cause.note(n);
    }
    ledger::record(conn, &cause, &before, &after_snapshot).await?;
    query("UPDATE adjustments SET status = 'POSTED', qty_after = ?, posted_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(after)
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    // Its serials follow (design.md §16.8), checked against the stock as it is now.
    let named = named.as_deref().map(parse_serials).unwrap_or_default();
    let cause = (ledger::ref_type::ADJUSTMENT, id);
    if delta < 0 {
        let out = crate::serials::service::leaving(&mut *conn, lot_id, -delta, after, &named).await?;
        let what = if reason == crate::returns::disposition::RETURN_SCRAP { "SCRAPPED" } else { "REMOVED" };
        crate::serials::service::take_out(&mut *conn, &out, what, lot_id, cause, user_id).await?;
        save_serials(&mut *conn, id, &out.into_iter().map(|s| s.1).collect::<Vec<_>>()).await?;
    } else {
        let added = crate::serials::service::arriving(&mut *conn, lot_id, delta, lot.item_qty, &named).await?;
        crate::serials::service::put_in(&mut *conn, &added, lot_id, cause, user_id).await?;
    }
    // A scrapped return: its holds close (design.md §18.2).
    if reason == crate::returns::disposition::RETURN_SCRAP {
        crate::returns::disposition::on_scrapped(&mut *conn, lot_id, id, after, user_id).await?;
    }
    Ok(())
}

/// Sends `inventory.adjusted` for a posted adjustment.
pub fn emit_adjusted(app: &AppState, a: &Adjustment) {
    integrations::emit(
        app,
        event::INVENTORY_ADJUSTED,
        serde_json::json!({
            "adjustmentId": a.id, "warehouseId": a.warehouse_id, "lotId": a.lot_id, "lotScanCode": a.lot_scan_code, "sku": a.sku,
            "qtyDelta": a.qty_delta, "qtyAfter": a.qty_after, "reasonCode": a.reason_code, "note": a.note, "refType": a.ref_type, "refId": a.ref_id, "serials": a.serials,
            "postedAt": a.posted_at, "requestedBy": a.requested_by_name, "approvedBy": a.decided_by_name,
        }),
    );
}

/// Requests an adjustment: posted at once, or PENDING_APPROVAL (with exception 18) when it is
/// large or its reason needs approval.
pub async fn request(app: &AppState, dto: &AdjustmentDto, user_id: i64) -> FlowResult<Adjustment> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let (id, pending) = request_in(app, &mut trans, dto, None, user_id).await?;
    trans.commit().await?;
    after_request(app, id, pending, user_id).await
}

/// [`request`] inside the caller's transaction, recording what asked for it (`reference`: a
/// ref type and id, e.g. a return disposition). Returns the adjustment's id and whether it waits
/// for approval; once committed, call [`after_request`].
pub async fn request_in(app: &AppState, conn: &mut SqliteConnection, dto: &AdjustmentDto, reference: Option<(&str, i64)>, user_id: i64) -> FlowResult<(i64, bool)> {
    if dto.qty_delta == 0 {
        return Err(FlowError::Invalid("The change can't be 0".to_string()));
    }
    let note = dto.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
    if note.is_some_and(|n| n.chars().count() > 512) {
        return Err(FlowError::Invalid("The note is at most 512 characters".to_string()));
    }
    let reason = find_reason(&mut *conn, dto.reason_code.trim()).await?;
    if !reason.active {
        return Err(FlowError::Invalid(format!("{} is retired", reason.code)));
    }
    if (reason.direction == "IN" && dto.qty_delta < 0) || (reason.direction == "OUT" && dto.qty_delta > 0) {
        return Err(FlowError::Invalid(format!("{} only {} stock", reason.code, if reason.direction == "IN" { "adds" } else { "removes" })));
    }
    let lot = lot_row(&mut *conn, dto.lot_id).await?;
    let pending = needs_approval(
        reason.requires_approval,
        dto.qty_delta,
        lot.unit_cost,
        app.get_setting_as_i64_or_default(lot.warehouse_id, "adjustment_approval_units", 100),
        app.get_setting_as_i64_or_default(lot.warehouse_id, "adjustment_approval_value", 1000),
    );
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO adjustments (warehouse_id, lot_id, sku, storage_id, qty_before, qty_delta, unit_cost, reason_code, note, status, ref_type, ref_id,
            requested_by, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'PENDING_APPROVAL', ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(lot.warehouse_id)
    .bind(dto.lot_id)
    .bind(&lot.sku)
    .bind(lot.storage_id)
    .bind(lot.item_qty)
    .bind(dto.qty_delta)
    .bind(lot.unit_cost)
    .bind(&reason.code)
    .bind(note)
    .bind(reference.map(|r| r.0))
    .bind(reference.map(|r| r.1))
    .bind(user_id)
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    save_serials(&mut *conn, id, dto.serials.as_deref().unwrap_or_default()).await?;
    if pending {
        // The stock must allow it now too; it is checked again when approved.
        if lot.item_qty + dto.qty_delta < lot.allocated || !["RECEIVED", "STORED"].contains(&lot.status.as_str()) {
            return Err(FlowError::Conflict(format!("Lot {} can't go to {} ({} allocated, {})", dto.lot_id, lot.item_qty + dto.qty_delta, lot.allocated, lot.status)));
        }
        check_serials(&mut *conn, dto, lot.item_qty).await?;
    } else {
        post(&mut *conn, id, user_id).await?;
    }
    Ok((id, pending))
}

/// Whether the serials an adjustment names fit the lot, which has `qty` units now.
pub async fn check_serials(conn: &mut SqliteConnection, dto: &AdjustmentDto, qty: i64) -> FlowResult<()> {
    let named = dto.serials.as_deref().unwrap_or_default();
    if dto.qty_delta < 0 {
        crate::serials::service::leaving(conn, dto.lot_id, -dto.qty_delta, qty + dto.qty_delta, named).await?;
    } else {
        crate::serials::service::arriving(conn, dto.lot_id, dto.qty_delta, qty, named).await?;
    }
    Ok(())
}

/// After a requested adjustment commits: exception 18 when it waits for approval, else
/// `inventory.adjusted`.
pub async fn after_request(app: &AppState, id: i64, pending: bool, user_id: i64) -> FlowResult<Adjustment> {
    let mut conn = app.pool.acquire().await?;
    let a = find_adjustment(&mut conn, id).await?;
    drop(conn);
    if pending {
        let message = format!(
            "{} asks to adjust {} (lot {}) by {} for {}: it needs approval",
            a.requested_by_name.as_deref().unwrap_or("Someone"),
            a.sku,
            a.lot_scan_code.as_deref().unwrap_or("?"),
            a.qty_delta,
            a.reason_code
        );
        let mut ex = ExceptionDto::new(message, a.warehouse_id, ExceptionLevel::Warning, ExceptionCode::AdjustmentApproval, id);
        ex.created_by = Some(user_id);
        add_unique_exception(ex, app).await?;
    } else {
        emit_adjusted(app, &a);
    }
    Ok(a)
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DecisionDto {
    #[serde(default)]
    pub note: Option<String>,
}

async fn close_exception(conn: &mut SqliteConnection, id: i64, text: &str, user_id: i64) -> FlowResult<()> {
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active")
        .bind(text)
        .bind(user_id)
        .bind(ExceptionCode::AdjustmentApproval as i32)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Approves (and posts) or rejects a pending adjustment. A second person decides: the
/// requester can't (409). Closes its approval exception.
pub async fn decide(app: &AppState, id: i64, approve: bool, dto: &DecisionDto, user_id: i64) -> FlowResult<Adjustment> {
    let note = dto.note.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().take(512).collect::<String>());
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let a = find_adjustment(&mut trans, id).await?;
    if a.status != "PENDING_APPROVAL" {
        return Err(FlowError::Conflict(format!("Adjustment {id} is already {}", a.status.to_lowercase().replace('_', " "))));
    }
    if a.requested_by == user_id {
        return Err(FlowError::Conflict("Someone other than the requester must approve or reject it".to_string()));
    }
    let claimed = query(
        "UPDATE adjustments SET status = ?, decided_by = ?, decided_at = CURRENT_TIMESTAMP, decision_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND status = 'PENDING_APPROVAL'",
    )
    .bind(if approve { "APPROVED" } else { "REJECTED" })
    .bind(user_id)
    .bind(&note)
    .bind(user_id)
    .bind(id)
    .execute(&mut *trans)
    .await?;
    if claimed.rows_affected() != 1 {
        return Err(FlowError::Conflict(format!("Adjustment {id} was just decided by someone else")));
    }
    if approve {
        post(&mut trans, id, user_id).await?;
    }
    let text = format!("{} adjustment {id}{}", if approve { "Approved" } else { "Rejected" }, note.as_deref().map(|n| format!(": {n}")).unwrap_or_default());
    close_exception(&mut trans, id, &text, user_id).await?;
    let a = find_adjustment(&mut trans, id).await?;
    trans.commit().await?;
    if approve {
        emit_adjusted(app, &a);
    }
    Ok(a)
}

/// Records a change already made by a cycle count or a disposal as a POSTED adjustment (no
/// approval: resolving the exception was the decision). Returns its id. The serials of a lot
/// with nothing left go with it; those of a lot only counted short are the count's to name.
#[allow(clippy::too_many_arguments)]
pub async fn record_posted(
    conn: &mut SqliteConnection,
    lot_id: i64,
    storage_id: Option<i64>,
    qty_before: i64,
    qty_delta: i64,
    reason_code: &str,
    ref_type: &str,
    ref_id: i64,
    user_id: i64,
) -> FlowResult<Option<i64>> {
    if qty_delta == 0 {
        return Ok(None);
    }
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO adjustments (warehouse_id, lot_id, sku, storage_id, qty_before, qty_delta, qty_after, unit_cost, reason_code, status,
            ref_type, ref_id, requested_by, decided_by, decided_at, posted_at, created_by, updated_by)
         SELECT l.warehouse_id, l.id, l.sku, ?, ?, ?, ?, (SELECT c.unit_cost FROM lot_costs_v c WHERE c.lot_id = l.id), ?, 'POSTED',
            ?, ?, ?, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP, ?, ?
         FROM lots l LEFT JOIN items i ON i.sku = l.sku AND i.active WHERE l.id = ? RETURNING id",
    )
    .bind(storage_id)
    .bind(qty_before)
    .bind(qty_delta)
    .bind(qty_before + qty_delta)
    .bind(reason_code)
    .bind(ref_type)
    .bind(ref_id)
    .bind(user_id)
    .bind(user_id)
    .bind(user_id)
    .bind(user_id)
    .bind(lot_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    if qty_before + qty_delta == 0 {
        let out = crate::serials::service::leaving(&mut *conn, lot_id, qty_before, 0, &[]).await?;
        crate::serials::service::take_out(&mut *conn, &out, "REMOVED", lot_id, (ledger::ref_type::ADJUSTMENT, id), user_id).await?;
        save_serials(&mut *conn, id, &out.into_iter().map(|s| s.1).collect::<Vec<_>>()).await?;
    }
    Ok(Some(id))
}

/// Sends `inventory.adjusted` for the adjustments a count or disposal recorded.
pub async fn emit_recorded(app: &AppState, ref_type: &str, ref_id: i64) {
    let Ok(mut conn) = app.pool.acquire().await else { return };
    let ids: Vec<i64> = query_scalar("SELECT id FROM adjustments WHERE ref_type = ? AND ref_id = ? AND status = 'POSTED'")
        .bind(ref_type)
        .bind(ref_id)
        .fetch_all(&mut *conn)
        .await
        .unwrap_or_default();
    for id in ids {
        if let Ok(a) = find_adjustment(&mut conn, id).await {
            emit_adjusted(app, &a);
        }
    }
}

// ------------------------------------------------------------------------------ photo

/// Photo types an adjustment accepts (as for maintenance issues).
pub const PHOTO_TYPES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];

pub async fn save_photo(conn: &mut SqliteConnection, id: i64, content_type: &str, data: &[u8], user_id: i64) -> FlowResult<()> {
    find_adjustment(conn, id).await?;
    if !PHOTO_TYPES.contains(&content_type) {
        return Err(FlowError::Invalid(format!("A photo is {}", PHOTO_TYPES.join(", "))));
    }
    if data.is_empty() {
        return Err(FlowError::Invalid("The photo is empty".to_string()));
    }
    query("UPDATE adjustments SET photo_content_type = ?, photo_data = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(content_type)
        .bind(data)
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn find_photo(conn: &mut SqliteConnection, id: i64) -> FlowResult<(String, Vec<u8>)> {
    let p: Option<(Option<String>, Option<Vec<u8>>)> = query_as("SELECT photo_content_type, photo_data FROM adjustments WHERE id = ? AND active").bind(id).fetch_optional(&mut *conn).await?;
    match p {
        Some((Some(t), Some(d))) => Ok((t, d)),
        _ => Err(FlowError::NotFound(format!("A photo of adjustment {id}"))),
    }
}

// ------------------------------------------------------------------------------ report

/// Posted adjustments in a period, by reason, SKU and person.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentReportRow {
    pub reason_code: String,
    pub sku: String,
    pub item_name: Option<String>,
    pub user_name: Option<String>,
    pub adjustments: i64,
    pub units_in: i64,
    pub units_out: i64,
    pub net_units: i64,
    /// Net units × unit cost; null when the item has no cost
    pub net_value: Option<f64>,
}

pub async fn report(conn: &mut SqliteConnection, warehouse_id: i64, start: &str, end: &str) -> FlowResult<Vec<AdjustmentReportRow>> {
    Ok(query_as(
        "SELECT a.reason_code, a.sku, MAX(i.name) AS item_name, u.first_name || ' ' || u.last_name AS user_name, COUNT(*) AS adjustments,
            SUM(CASE WHEN a.qty_delta > 0 THEN a.qty_delta ELSE 0 END) AS units_in,
            SUM(CASE WHEN a.qty_delta < 0 THEN -a.qty_delta ELSE 0 END) AS units_out,
            SUM(a.qty_delta) AS net_units,
            CAST(SUM(a.qty_delta * a.unit_cost) AS REAL) AS net_value
         FROM adjustments a LEFT JOIN items i ON i.sku = a.sku AND i.active LEFT JOIN users u ON u.id = a.requested_by
         WHERE a.active AND a.status = 'POSTED' AND (? = 0 OR a.warehouse_id = ?)
           AND date(a.posted_at) >= date(?) AND date(a.posted_at) <= date(?)
         GROUP BY a.reason_code, a.sku, a.requested_by ORDER BY a.reason_code, a.sku, user_name",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(start)
    .bind(end)
    .fetch_all(&mut *conn)
    .await?)
}

/// The report as CSV.
pub fn report_csv(rows: &[AdjustmentReportRow]) -> String {
    let field = |s: &str| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = String::from("reason,sku,item,user,adjustments,units_in,units_out,net_units,net_value\n");
    for r in rows {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            field(&r.reason_code),
            field(&r.sku),
            field(r.item_name.as_deref().unwrap_or("")),
            field(r.user_name.as_deref().unwrap_or("")),
            r.adjustments,
            r.units_in,
            r.units_out,
            r.net_units,
            r.net_value.map(|v| format!("{v:.2}")).unwrap_or_default()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_or_flagged_adjustments_wait_for_approval() {
        assert!(!needs_approval(false, -10, Some(2.0), 100, 1000));
        assert!(needs_approval(true, -1, None, 100, 1000), "the reason says so");
        assert!(needs_approval(false, -101, None, 100, 1000), "over the units");
        assert!(needs_approval(false, 60, Some(20.0), 100, 1000), "over the value: 1200");
        assert!(!needs_approval(false, 500, Some(20.0), 0, 0), "0 turns both off");
        assert!(!needs_approval(false, 60, None, 100, 1000), "no cost, no value check");
    }

    #[test]
    fn the_report_csv_quotes_what_needs_it() {
        let row = AdjustmentReportRow {
            reason_code: "DAMAGED".into(),
            sku: "S-1".into(),
            item_name: Some("Box, large".into()),
            user_name: Some("A B".into()),
            adjustments: 2,
            units_in: 0,
            units_out: 5,
            net_units: -5,
            net_value: Some(-12.5),
        };
        assert_eq!(report_csv(&[row]).lines().nth(1).unwrap(), "DAMAGED,S-1,\"Box, large\",A B,2,0,5,-5,-12.50");
    }
}
