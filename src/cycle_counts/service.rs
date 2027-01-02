//! Cycle counting (agent_docs/design.md §14.6).
//!
//! A count checks one storage location. While it is PENDING its lines are the lots stored there
//! now; submitting it saves what the system expected and what was counted for every lot, and any
//! difference raises a "cycle count variance" exception. Accepting the counted quantities (an
//! exception resolve action) corrects the lots.

use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::inventory::ledger;
use crate::loads::lot_status;

pub mod count_status {
    pub const PENDING: &str = "PENDING";
    pub const COUNTED: &str = "COUNTED";
    pub const CANCELLED: &str = "CANCELLED";
}

/// A cycle count of one location.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleCount {
    pub id: i64,
    pub warehouse_id: i64,
    pub storage_id: i64,
    pub storage_name: String,
    pub storage_scan_code: String,
    /// YYYY-MM-DD
    pub scheduled_for: String,
    /// PENDING, COUNTED or CANCELLED
    pub status: String,
    pub counted_by: Option<i64>,
    pub counted_by_name: Option<String>,
    pub counted_at: Option<chrono::DateTime<Utc>>,
    pub notes: Option<String>,
    /// Lots whose counted quantity differs from the expected one (0 until counted)
    pub variances: i64,
}

/// One lot in a count.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleCountLine {
    pub lot_id: i64,
    pub sku: String,
    pub name: Option<String>,
    pub pallet_scan_code: Option<String>,
    pub lot_scan_code: Option<String>,
    pub expected_qty: i64,
    /// `None` until the count is submitted
    pub counted_qty: Option<i64>,
    /// The item's serial tracking: NONE, OUTBOUND or FULL
    pub serial_tracking: String,
    /// How many serials the lot has in stock now. A FULL lot needs the serials found in it when
    /// it is counted over, or below this.
    pub serials_on_hand: i64,
    /// The serials found, when given
    #[sqlx(skip)]
    pub serials: Vec<String>,
    #[serde(skip)]
    #[schema(ignore)]
    pub serials_json: Option<String>,
}

/// A count with its lines.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleCountDetail {
    #[serde(flatten)]
    pub count: CycleCount,
    pub lines: Vec<CycleCountLine>,
}

/// Counts to schedule.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleCountsDto {
    pub warehouse_id: i64,
    pub storage_ids: Vec<i64>,
    /// YYYY-MM-DD; today when left out
    pub scheduled_for: Option<NaiveDate>,
}

/// What was scheduled.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledCounts {
    pub created: Vec<i64>,
    /// Locations skipped because they already have a pending count
    pub skipped: Vec<i64>,
}

/// One counted lot.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CountedLotDto {
    pub lot_id: i64,
    /// In `uom`, or the item's base unit
    pub counted_qty: i64,
    /// The unit counted in (e.g. CS); absent means the base unit
    #[serde(default)]
    pub uom: Option<String>,
    /// For items tracked by serial from receipt (FULL), when the count is off: the serials of
    /// the units found. Ignored when the count matches.
    #[serde(default)]
    pub serials: Option<Vec<String>>,
}

/// A submitted count: every lot in the location, counted.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SubmitCountDto {
    pub lines: Vec<CountedLotDto>,
    pub notes: Option<String>,
}

/// A count line's serial columns, of lot `l` and item `i`.
const LINE_SERIALS: &str = "COALESCE(i.serial_tracking, 'NONE') AS serial_tracking,
            (SELECT COUNT(*) FROM serials s WHERE s.lot_id = l.id AND s.status IN ('IN_STOCK', 'RETURNED')) AS serials_on_hand";

const COUNT_SELECT: &str = "SELECT cc.id, cc.warehouse_id, cc.storage_id, ss.name AS storage_name, ss.scan_code AS storage_scan_code,
        cc.scheduled_for, cc.status, cc.counted_by,
        CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS counted_by_name,
        cc.counted_at, cc.notes,
        (SELECT COUNT(*) FROM cycle_count_lines l WHERE l.cycle_count_id = cc.id AND l.counted_qty <> l.expected_qty) AS variances
    FROM cycle_counts cc
    JOIN storage_space ss ON ss.id = cc.storage_id
    LEFT JOIN users u ON u.id = cc.counted_by";

/// Counts in a warehouse (0 = all) with a status (`ALL` = any), the next due first.
pub async fn find_counts(warehouse_id: i64, status: &str, pool: &SqlitePool) -> Result<Vec<CycleCount>, sqlx::Error> {
    query_as(sqlx::AssertSqlSafe(format!(
        "{COUNT_SELECT} WHERE cc.active AND (? = 0 OR cc.warehouse_id = ?) AND (? = 'ALL' OR cc.status = ?)
         ORDER BY CASE cc.status WHEN 'PENDING' THEN 0 ELSE 1 END, cc.scheduled_for, cc.id"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(status)
    .bind(status)
    .fetch_all(pool)
    .await
}

async fn find_count(id: i64, conn: &mut SqliteConnection) -> FlowResult<CycleCount> {
    let count: Option<CycleCount> = query_as(sqlx::AssertSqlSafe(format!("{COUNT_SELECT} WHERE cc.id = ? AND cc.active")))
        .bind(id)
        .fetch_optional(conn)
        .await?;
    count.ok_or_else(|| FlowError::NotFound(format!("Cycle count {id}")))
}

/// The lots stored in a location now, as count lines.
async fn current_lines(storage_id: i64, conn: &mut SqliteConnection) -> Result<Vec<CycleCountLine>, sqlx::Error> {
    query_as(sqlx::AssertSqlSafe(format!("SELECT l.id AS lot_id, l.sku, i.name, p.scan_code AS pallet_scan_code, l.scan_code AS lot_scan_code,
            l.item_qty AS expected_qty, NULL AS counted_qty, NULL AS serials_json, {LINE_SERIALS}
        FROM lots l
        LEFT JOIN items i ON i.sku = l.sku
        LEFT JOIN pallets p ON p.id = l.pallet_id
        WHERE l.storage_id = ? AND l.status = 'STORED' AND l.active
        ORDER BY l.sku, l.id")))
        .bind(storage_id)
        .fetch_all(conn)
        .await
}

async fn saved_lines(count_id: i64, conn: &mut SqliteConnection) -> Result<Vec<CycleCountLine>, sqlx::Error> {
    let mut lines: Vec<CycleCountLine> = query_as(sqlx::AssertSqlSafe(format!("SELECT c.lot_id, c.sku, i.name, p.scan_code AS pallet_scan_code, l.scan_code AS lot_scan_code,
            c.expected_qty, c.counted_qty, c.serials AS serials_json, {LINE_SERIALS}
        FROM cycle_count_lines c
        LEFT JOIN lots l ON l.id = c.lot_id
        LEFT JOIN items i ON i.sku = c.sku
        LEFT JOIN pallets p ON p.id = l.pallet_id
        WHERE c.cycle_count_id = ?
        ORDER BY c.sku, c.lot_id")))
        .bind(count_id)
        .fetch_all(conn)
        .await?;
    for l in &mut lines {
        l.serials = l.serials_json.as_deref().map(crate::adjustments::service::parse_serials).unwrap_or_default();
    }
    Ok(lines)
}

/// A count with its lines: the lots there now while pending, else what was counted.
pub async fn find_count_detail(id: i64, pool: &SqlitePool) -> FlowResult<CycleCountDetail> {
    let mut conn = pool.acquire().await?;
    let count = find_count(id, &mut conn).await?;
    let lines = if count.status == count_status::PENDING {
        current_lines(count.storage_id, &mut conn).await?
    } else {
        saved_lines(id, &mut conn).await?
    };
    Ok(CycleCountDetail { count, lines })
}

async fn has_pending_count(storage_id: i64, conn: &mut SqliteConnection) -> Result<bool, sqlx::Error> {
    query_scalar("SELECT EXISTS(SELECT 1 FROM cycle_counts WHERE storage_id = ? AND status = 'PENDING' AND active)")
        .bind(storage_id)
        .fetch_one(conn)
        .await
}

async fn insert_count(warehouse_id: i64, storage_id: i64, date: NaiveDate, user_id: i64, conn: &mut SqliteConnection) -> Result<i64, sqlx::Error> {
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO cycle_counts (warehouse_id, storage_id, scheduled_for, status, created_by, updated_by) VALUES (?, ?, ?, 'PENDING', ?, ?) RETURNING id")
        .bind(warehouse_id)
        .bind(storage_id)
        .bind(date.format("%Y-%m-%d").to_string())
        .bind(user_id)
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?
        ;
    // Its COUNT task (design.md §21.1)
    crate::tasks::floor::sync_floor_tasks(conn, Some(warehouse_id), user_id).await?;
    Ok(id)
}

/// Schedules a count of each location; a location that already has a pending count is skipped.
pub async fn schedule_counts(dto: &ScheduleCountsDto, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<ScheduledCounts> {
    if dto.storage_ids.is_empty() {
        return Err(FlowError::Invalid("Choose at least one storage location to count".to_string()));
    }
    let date = dto.scheduled_for.unwrap_or_else(|| Utc::now().date_naive());
    let mut trans = crate::db::begin_write(&pool).await?;
    let mut result = ScheduledCounts { created: Vec::new(), skipped: Vec::new() };
    for &storage_id in &dto.storage_ids {
        let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM storage_space WHERE id = ? AND warehouse_id = ? AND active)")
            .bind(storage_id)
            .bind(dto.warehouse_id)
            .fetch_one(&mut *trans)
            .await?;
        if !known {
            return Err(FlowError::NotFound(format!("Storage location {storage_id} in warehouse {}", dto.warehouse_id)));
        }
        if has_pending_count(storage_id, &mut trans).await? {
            result.skipped.push(storage_id);
        } else {
            result.created.push(insert_count(dto.warehouse_id, storage_id, date, user.user_id, &mut trans).await?);
        }
    }
    trans.commit().await?;
    Ok(result)
}

/// Records a count. Every lot stored in the location must be counted, and nothing else; any
/// difference raises a cycle count variance exception.
pub async fn submit_count(id: i64, dto: &SubmitCountDto, user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<CycleCountDetail> {
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let count = find_count(id, &mut trans).await?;
    if count.status != count_status::PENDING {
        return Err(FlowError::Conflict(format!("Cycle count {id} is {}; only pending counts can be submitted", count.status)));
    }
    if let Some(bad) = dto.lines.iter().find(|l| l.counted_qty < 0) {
        return Err(FlowError::Invalid(format!("The count for lot {} can't be below 0", bad.lot_id)));
    }
    let expected = current_lines(count.storage_id, &mut trans).await?;
    let missing: Vec<String> = expected
        .iter()
        .filter(|e| !dto.lines.iter().any(|l| l.lot_id == e.lot_id))
        .map(|e| e.lot_id.to_string())
        .collect();
    if !missing.is_empty() {
        return Err(FlowError::Invalid(format!("Count every lot in {}: lots {} are missing", count.storage_name, missing.join(", "))));
    }
    let extra: Vec<String> = dto
        .lines
        .iter()
        .filter(|l| !expected.iter().any(|e| e.lot_id == l.lot_id))
        .map(|l| l.lot_id.to_string())
        .collect();
    if !extra.is_empty() {
        return Err(FlowError::Invalid(format!("Lots {} aren't stored in {}", extra.join(", "), count.storage_name)));
    }

    let mut variances = Vec::new();
    for line in &expected {
        let sent = dto.lines.iter().find(|l| l.lot_id == line.lot_id);
        let counted = match sent {
            Some(l) => crate::inventory::uom::to_base(&mut trans, &line.sku, None, l.uom.as_deref(), l.counted_qty).await?.1,
            None => 0,
        };
        // Serials are only looked at when the count is off (design.md §16.8).
        let found = sent.and_then(|l| l.serials.as_deref()).unwrap_or_default();
        crate::serials::service::counted(&mut trans, line.lot_id, line.expected_qty, counted, found).await?;
        query("INSERT INTO cycle_count_lines (cycle_count_id, lot_id, sku, expected_qty, counted_qty, serials) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(id)
            .bind(line.lot_id)
            .bind(&line.sku)
            .bind(line.expected_qty)
            .bind(counted)
            .bind((!found.is_empty()).then(|| serde_json::json!(found).to_string()))
            .execute(&mut *trans)
            .await?;
        if counted != line.expected_qty {
            variances.push(format!("lot {} ({}) {} → {}", line.lot_id, line.sku, line.expected_qty, counted));
        }
    }
    query("UPDATE cycle_counts SET status = 'COUNTED', counted_by = ?, counted_at = CURRENT_TIMESTAMP, notes = ?,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(dto.notes.as_deref().map(str::trim).filter(|n| !n.is_empty()))
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *trans)
        .await?;
    crate::tasks::floor::sync_floor_tasks(&mut trans, Some(count.warehouse_id), user.user_id).await?;
    trans.commit().await?;

    if !variances.is_empty() {
        let message = format!("Cycle count {id} of {} found differences: {}", count.storage_name, variances.join("; "));
        // By characters: it has arrows in it, which a byte limit could split.
        let message: String = message.chars().take(250).collect();
        let ex = ExceptionDto::new(message, count.warehouse_id, ExceptionLevel::Warning, ExceptionCode::CycleCountVariance, id).created_by(user.user_id);
        add_unique_exception(ex, app_state).await?;
    }
    find_count_detail(id, &app_state.pool).await
}

/// Cancels a pending count.
pub async fn cancel_count(id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<()> {
    let mut conn = pool.acquire().await?;
    let count = find_count(id, &mut conn).await?;
    if count.status != count_status::PENDING {
        return Err(FlowError::Invalid(format!("Cycle count {id} is {}; only pending counts can be cancelled", count.status)));
    }
    query("UPDATE cycle_counts SET status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(count_status::CANCELLED)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    crate::tasks::floor::sync_floor_tasks(&mut conn, Some(count.warehouse_id), user.user_id).await?;
    Ok(())
}

/// Corrects the lots to the counted quantities; a lot counted at 0 is removed from stock. A lot
/// that changed since the count (moved, picked or already corrected) is left alone. Returns how
/// many lots were corrected.
pub async fn accept_count(id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<u64> {
    let mut trans = crate::db::begin_write(&pool).await?;
    let count = find_count(id, &mut trans).await?;
    if count.status != count_status::COUNTED {
        return Err(FlowError::Invalid(format!("Cycle count {id} is {}; only counted counts can be accepted", count.status)));
    }
    let lines = saved_lines(id, &mut trans).await?;
    let lot_ids: Vec<i64> = lines.iter().map(|l| l.lot_id).collect();
    let before = ledger::snapshot(&mut trans, &lot_ids).await?;
    let mut corrected = 0;
    for line in lines.iter().filter(|l| l.counted_qty != Some(l.expected_qty)) {
        let counted = line.counted_qty.unwrap_or_default();
        let result = query("UPDATE lots SET item_qty = ?,
                status = CASE WHEN ? = 0 THEN ? ELSE status END,
                storage_id = CASE WHEN ? = 0 THEN NULL ELSE storage_id END,
                updated_by = ?, updated_at = CURRENT_TIMESTAMP
            WHERE id = ? AND storage_id = ? AND status = ? AND item_qty = ?")
            .bind(counted)
            .bind(counted)
            .bind(lot_status::REMOVED)
            .bind(counted)
            .bind(user.user_id)
            .bind(line.lot_id)
            .bind(count.storage_id)
            .bind(lot_status::STORED)
            .bind(line.expected_qty)
            .execute(&mut *trans)
            .await?;
        if result.rows_affected() == 1 {
            // Every accepted variance is also an adjustment, so all variances are in one report.
            let adjustment = crate::adjustments::service::record_posted(
                &mut trans,
                line.lot_id,
                Some(count.storage_id),
                line.expected_qty,
                counted - line.expected_qty,
                crate::adjustments::service::COUNT_VARIANCE,
                ledger::ref_type::CYCLE_COUNT,
                id,
                user.user_id,
            )
            .await?;
            // The units gone take their serials out, and the extra ones bring theirs in.
            if let Some(a) = adjustment.filter(|_| !line.serials.is_empty()) {
                let (gone, extra) = crate::serials::service::counted(&mut trans, line.lot_id, line.expected_qty, counted, &line.serials).await?;
                let reference = (ledger::ref_type::ADJUSTMENT, a);
                crate::serials::service::take_out(&mut trans, &gone, "REMOVED", line.lot_id, reference, user.user_id).await?;
                crate::serials::service::put_in(&mut trans, &extra, line.lot_id, reference, user.user_id).await?;
                let changed: Vec<String> = gone.into_iter().map(|s| s.1).chain(extra).collect();
                crate::adjustments::service::save_serials(&mut trans, a, &changed).await?;
            }
        }
        corrected += result.rows_affected();
    }
    let after = ledger::snapshot(&mut trans, &lot_ids).await?;
    let cause = ledger::Cause::new(ledger::txn_type::COUNT, ledger::ref_type::CYCLE_COUNT, id, user.user_id).reason(crate::adjustments::service::COUNT_VARIANCE);
    ledger::record(&mut trans, &cause, &before, &after).await?;
    trans.commit().await?;
    Ok(corrected)
}

/// Schedules a new count of the same location for today.
pub async fn schedule_recount(id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<i64> {
    let mut trans = crate::db::begin_write(&pool).await?;
    let count = find_count(id, &mut trans).await?;
    if has_pending_count(count.storage_id, &mut trans).await? {
        return Err(FlowError::Conflict(format!("{} already has a pending count", count.storage_name)));
    }
    let new_id = insert_count(count.warehouse_id, count.storage_id, Utc::now().date_naive(), user.user_id, &mut trans).await?;
    trans.commit().await?;
    Ok(new_id)
}

/// Schedules a count for today of every location holding stock that hasn't been counted within
/// its interval (one never counted, within the interval since it was made) and has no pending count. The interval is the shortest of the ABC classes of
/// the SKUs stored there (`cycle_count_interval_days_a`, `_b`, `_c`, design.md §20.1; 0 leaves a
/// class out); SKUs without a class, or class N, use `cycle_count_interval_days`, which at 0 turns
/// counting off for the warehouse. Returns how many counts were scheduled.
pub async fn schedule_due_counts(app_state: &AppState) -> Result<u64, sqlx::Error> {
    let warehouses: Vec<i64> = query_scalar("SELECT id FROM warehouses WHERE active").fetch_all(&app_state.pool).await?;
    let today = Utc::now().date_naive();
    let mut scheduled = 0;
    for warehouse_id in warehouses {
        let interval = app_state.get_setting_as_i64_or_default(warehouse_id, "cycle_count_interval_days", 30);
        if interval <= 0 {
            continue;
        }
        let by_class: std::collections::HashMap<&str, i64> = [("A", "_a"), ("B", "_b"), ("C", "_c")]
            .into_iter()
            .map(|(c, suffix)| (c, app_state.get_setting_as_i64_or_default(warehouse_id, &format!("cycle_count_interval_days{suffix}"), interval)))
            .collect();
        // Each location with stock: the classes there and the days since its last count
        let age = crate::sql::hours_between("ss.created_at", crate::sql::NOW);
        let candidates: Vec<(i64, Option<String>, Option<i64>)> = query_as(sqlx::AssertSqlSafe(format!(
            "SELECT ss.id,
                (SELECT GROUP_CONCAT(DISTINCT COALESCE(v.abc_class, 'N')) FROM lots l
                 LEFT JOIN item_velocity v ON v.warehouse_id = ss.warehouse_id AND v.sku = l.sku
                 WHERE l.storage_id = ss.id AND l.status = 'STORED' AND l.active),
                -- Never counted: since the location was made, so a new one waits an interval (KI-121)
                COALESCE((SELECT CAST(julianday(date('now')) - julianday(date(MAX(cc.counted_at))) AS INTEGER) FROM cycle_counts cc
                 WHERE cc.storage_id = ss.id AND cc.active AND cc.status = 'COUNTED'),
                 {age} / 24)
            FROM storage_space ss
            WHERE ss.warehouse_id = ? AND ss.active
              AND EXISTS (SELECT 1 FROM lots l WHERE l.storage_id = ss.id AND l.status = 'STORED' AND l.active)
              AND NOT EXISTS (SELECT 1 FROM cycle_counts cc WHERE cc.storage_id = ss.id AND cc.active AND cc.status = 'PENDING')
            ORDER BY ss.id"
        )))
        .bind(warehouse_id)
        .fetch_all(&app_state.pool)
        .await?;
        let due: Vec<i64> = candidates
            .into_iter()
            .filter(|(_, classes, since)| {
                let classes: Vec<String> = classes.as_deref().unwrap_or("").split(',').filter(|c| !c.is_empty()).map(String::from).collect();
                match crate::velocity::service::interval_for(&classes, interval, &by_class) {
                    Some(days) => since.is_none_or(|s| s >= days),
                    None => false,
                }
            })
            .map(|(id, _, _)| id)
            .collect();
        let mut conn = app_state.pool.acquire().await?;
        for storage_id in due {
            insert_count(warehouse_id, storage_id, today, 0, &mut conn).await?;
            scheduled += 1;
        }
    }
    Ok(scheduled)
}
