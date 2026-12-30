//! Labor productivity (agent_docs/design.md §21.2, Group F's F2).
//!
//! - **Settling.** When a task finishes, [`settle`] records who did it, its units and lines, the
//!   metres walked, the standard it is measured against (frozen then, so changing a standard
//!   never changes past results) and its actual time from its events, pauses left out. It runs
//!   at the end of `tasks::floor::sync_floor_tasks`, so every way a task ends is covered.
//! - **Standards.** ENGINEERED standards (entered by a manager) win over HISTORICAL ones (the
//!   median of recent tasks, refreshed weekly by [`refresh_historical`]); a warehouse's own over
//!   the all-warehouse one (warehouse 0).
//! - **Measures.** [`performance`] works out performance (earned standard time ÷ direct time)
//!   and utilization (direct time ÷ clocked time) from settled tasks, punches (`timeclock`) and
//!   indirect activities, on demand. Days are UTC days; a task counts on the day it finished.
//! - **Idle workers.** [`idle_workers`] finds those clocked in with nothing going on, for the
//!   WORKER_IDLE rule (exception 32).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{FlowError, FlowResult};
use crate::tasks::floor::{self, kind};

/// The activities that aren't tasks.
pub const ACTIVITIES: [&str; 7] = ["MEETING", "TRAINING", "CLEANING", "EQUIPMENT", "WAITING", "BREAK", "OTHER"];

/// HISTORICAL standards need at least this many timed tasks of a kind.
pub const MIN_SAMPLES: usize = 10;

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

/// `YYYY-MM-DD HH:MM:SS`, as times are stored.
fn db_time(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%d %H:%M:%S").to_string()
}

// ------------------------------------------------------------------------------ standards

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LaborStandard {
    pub id: i64,
    /// 0: every warehouse
    pub warehouse_id: i64,
    pub kind: String,
    pub base_seconds: f64,
    pub per_unit_seconds: f64,
    pub per_line_seconds: f64,
    /// Seconds per metre walked
    pub per_distance_seconds: f64,
    /// ENGINEERED or HISTORICAL
    pub source: String,
    /// HISTORICAL: the tasks it was worked out from; 0 for a starting point
    pub samples: i64,
    pub effective_from: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

const STANDARD_COLUMNS: &str =
    "id, warehouse_id, kind, base_seconds, per_unit_seconds, per_line_seconds, per_distance_seconds, source, samples, effective_from, ended_at";

impl LaborStandard {
    pub fn seconds(&self, units: i64, lines: i64, distance_m: f64) -> f64 {
        self.base_seconds + self.per_unit_seconds * units as f64 + self.per_line_seconds * lines as f64 + self.per_distance_seconds * distance_m
    }
}

/// The standard a task of `kind` in the warehouse is measured against now.
pub async fn standard_for(conn: &mut SqliteConnection, warehouse_id: i64, task_kind: &str) -> Result<Option<LaborStandard>, sqlx::Error> {
    query_as(sql(format!(
        "SELECT {STANDARD_COLUMNS} FROM labor_standards
         WHERE active AND ended_at IS NULL AND kind = ? AND warehouse_id IN (?, 0)
         ORDER BY source = 'ENGINEERED' DESC, warehouse_id DESC, effective_from DESC, id DESC LIMIT 1"
    )))
    .bind(task_kind)
    .bind(warehouse_id)
    .fetch_optional(conn)
    .await
}

/// The standards for a warehouse: the one in use for each kind, and every one there has been
/// (its own and the all-warehouse ones), newest first.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LaborStandards {
    pub warehouse_id: i64,
    pub in_use: Vec<LaborStandard>,
    pub history: Vec<LaborStandard>,
}

pub async fn find_standards(conn: &mut SqliteConnection, warehouse_id: i64) -> Result<LaborStandards, sqlx::Error> {
    let mut in_use = Vec::new();
    for k in kind::ALL {
        if let Some(s) = standard_for(conn, warehouse_id, k).await? {
            in_use.push(s);
        }
    }
    let history = query_as(sql(format!(
        "SELECT {STANDARD_COLUMNS} FROM labor_standards WHERE active AND warehouse_id IN (?, 0)
         ORDER BY effective_from DESC, id DESC LIMIT 200"
    )))
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(LaborStandards { warehouse_id, in_use, history })
}

/// A manager's (ENGINEERED) standard for a kind (`PUT /labor/standards`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LaborStandardDto {
    /// 0: every warehouse
    #[serde(default)]
    pub warehouse_id: i64,
    pub kind: String,
    #[serde(default)]
    pub base_seconds: f64,
    #[serde(default)]
    pub per_unit_seconds: f64,
    #[serde(default)]
    pub per_line_seconds: f64,
    #[serde(default)]
    pub per_distance_seconds: f64,
    /// Remove the engineered standard: the historical one applies again
    #[serde(default)]
    pub clear: bool,
}

/// Sets (or clears) the engineered standard. Tasks already finished are settled first, so they
/// keep the standard they were done under.
pub async fn set_standard(conn: &mut SqliteConnection, dto: &LaborStandardDto, by: i64) -> FlowResult<LaborStandards> {
    let k = dto.kind.trim().to_uppercase();
    if !kind::ALL.contains(&k.as_str()) {
        return Err(FlowError::Invalid(format!("Unknown task kind {k}; use {}", kind::ALL.join(", "))));
    }
    let values = [dto.base_seconds, dto.per_unit_seconds, dto.per_line_seconds, dto.per_distance_seconds];
    if values.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(FlowError::Invalid("Standard times can't be negative".to_string()));
    }
    if !dto.clear && values.iter().all(|v| *v == 0.0) {
        return Err(FlowError::Invalid("Give at least one time, or clear the standard".to_string()));
    }
    if dto.warehouse_id != 0 {
        let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)").bind(dto.warehouse_id).fetch_one(&mut *conn).await?;
        if !exists {
            return Err(FlowError::NotFound(format!("Warehouse {}", dto.warehouse_id)));
        }
    }
    settle(conn).await?;
    query("UPDATE labor_standards SET ended_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE active AND ended_at IS NULL AND source = 'ENGINEERED' AND warehouse_id = ? AND kind = ?")
        .bind(by)
        .bind(dto.warehouse_id)
        .bind(&k)
        .execute(&mut *conn)
        .await?;
    if !dto.clear {
        query(
            "INSERT INTO labor_standards (warehouse_id, kind, base_seconds, per_unit_seconds, per_line_seconds, per_distance_seconds, source, created_by, updated_by)
             VALUES (?, ?, ?, ?, ?, ?, 'ENGINEERED', ?, ?)",
        )
        .bind(dto.warehouse_id)
        .bind(&k)
        .bind(dto.base_seconds)
        .bind(dto.per_unit_seconds)
        .bind(dto.per_line_seconds)
        .bind(dto.per_distance_seconds)
        .bind(by)
        .bind(by)
        .execute(&mut *conn)
        .await?;
    }
    Ok(find_standards(conn, dto.warehouse_id).await?)
}

/// The median of `values` (sorted in place).
pub fn median(values: &mut [i64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 0 { (values[mid - 1] + values[mid]) as f64 / 2.0 } else { values[mid] as f64 })
}

/// Works out each warehouse's HISTORICAL standards: for each kind with at least
/// [`MIN_SAMPLES`] timed tasks in the last `labor_history_days`, the median time of a task.
/// A kind's standard is refreshed when the last one worked out is a week old. Returns how many
/// were made.
pub async fn refresh_historical(conn: &mut SqliteConnection, days_for: impl Fn(i64) -> i64) -> Result<usize, sqlx::Error> {
    let warehouses: Vec<i64> = query_scalar("SELECT id FROM warehouses WHERE active").fetch_all(&mut *conn).await?;
    let mut made = 0;
    for wh in warehouses {
        let days = days_for(wh).max(1);
        let rows: Vec<(String, i64)> = query_as(
            "SELECT kind, actual_seconds FROM work_tasks
             WHERE active AND warehouse_id = ? AND status = 'DONE' AND actual_seconds > 0 AND finished_at >= datetime('now', '-' || ? || ' days')",
        )
        .bind(wh)
        .bind(days)
        .fetch_all(&mut *conn)
        .await?;
        let mut by_kind: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        for (k, seconds) in rows {
            by_kind.entry(k).or_default().push(seconds);
        }
        for (k, mut seconds) in by_kind {
            if seconds.len() < MIN_SAMPLES {
                continue;
            }
            let fresh: bool = query_scalar(
                "SELECT EXISTS(SELECT 1 FROM labor_standards WHERE active AND ended_at IS NULL AND source = 'HISTORICAL'
                    AND warehouse_id = ? AND kind = ? AND samples > 0 AND effective_from > datetime('now', '-7 days'))",
            )
            .bind(wh)
            .bind(&k)
            .fetch_one(&mut *conn)
            .await?;
            if fresh {
                continue;
            }
            let samples = seconds.len() as i64;
            let base = median(&mut seconds).unwrap_or_default();
            // Tasks done so far keep the standard they were done under.
            settle(conn).await?;
            query("UPDATE labor_standards SET ended_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
                WHERE active AND ended_at IS NULL AND source = 'HISTORICAL' AND warehouse_id = ? AND kind = ?")
                .bind(wh)
                .bind(&k)
                .execute(&mut *conn)
                .await?;
            query("INSERT INTO labor_standards (warehouse_id, kind, base_seconds, source, samples) VALUES (?, ?, ?, 'HISTORICAL', ?)")
                .bind(wh)
                .bind(&k)
                .bind(base)
                .bind(samples)
                .execute(&mut *conn)
                .await?;
            made += 1;
        }
    }
    Ok(made)
}

// ------------------------------------------------------------------------------ settling tasks

/// A task's units (items handled) and lines, as SQL on `work_tasks AS t`.
pub(crate) const UNITS_SQL: &str = "CASE
    WHEN t.kind = 'PICK' THEN MAX(0, COALESCE((SELECT p.qty FROM picks p WHERE p.id = t.pick_id), 0)
        - CASE WHEN t.status = 'SHORT' THEN COALESCE(t.short_qty, 0) ELSE 0 END)
    WHEN t.kind IN ('MOVE', 'REPLENISH') THEN COALESCE(t.qty, (SELECT SUM(l.item_qty) FROM lots l WHERE l.pallet_id = t.pallet_id AND l.active), 0)
    WHEN t.kind IN ('RECEIVE', 'PUTAWAY') THEN COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.pallet_id = t.pallet_id AND l.active), 0)
    WHEN t.kind = 'COUNT' THEN COALESCE((SELECT SUM(c.counted_qty) FROM cycle_count_lines c WHERE c.cycle_count_id = t.cycle_count_id), 0)
    ELSE 0 END";
pub(crate) const LINES_SQL: &str = "CASE
    WHEN t.kind IN ('RECEIVE', 'PUTAWAY') THEN MAX(1, (SELECT COUNT(*) FROM lots l WHERE l.pallet_id = t.pallet_id AND l.active))
    WHEN t.kind = 'COUNT' THEN (SELECT COUNT(*) FROM cycle_count_lines c WHERE c.cycle_count_id = t.cycle_count_id)
    ELSE 1 END";
/// A location's point on the aisle (or its centre), in floor millimetres.
const X: &str = "COALESCE({s}.access_x, {s}.pos_x)";
const Y: &str = "COALESCE({s}.access_y, {s}.pos_y)";

fn xy(alias: &str) -> (String, String) {
    (X.replace("{s}", alias), Y.replace("{s}", alias))
}

#[derive(FromRow)]
struct Unsettled {
    id: i64,
    warehouse_id: i64,
    kind: String,
    lead: i64,
    done_by: Option<i64>,
    units: i64,
    lines: i64,
    finished_at: Option<DateTime<Utc>>,
    from_x: Option<i64>,
    from_y: Option<i64>,
    to_x: Option<i64>,
    to_y: Option<i64>,
}

/// Seconds worked on a task from its events: from each STARTED or RESUMED to the next PAUSED,
/// SKIPPED, REASSIGNED or finish (or `end`). None if it was never started.
pub fn worked_seconds(events: &[(String, DateTime<Utc>)], end: Option<DateTime<Utc>>) -> Option<i64> {
    let mut open: Option<DateTime<Utc>> = None;
    let mut started = false;
    let mut total = 0i64;
    for (e, at) in events {
        match e.as_str() {
            "STARTED" | "RESUMED" => {
                started = true;
                open = open.or(Some(*at));
            }
            "PAUSED" | "SKIPPED" | "REASSIGNED" | "DONE" | "SHORT" | "CANCELLED" => {
                if let Some(from) = open.take() {
                    total += (*at - from).num_seconds().max(0);
                }
            }
            _ => {}
        }
    }
    if let (Some(from), Some(end)) = (open, end) {
        total += (end - from).num_seconds().max(0);
    }
    started.then_some(total)
}

/// Settles finished tasks not yet settled (see the module docs). Returns how many.
pub async fn settle(conn: &mut SqliteConnection) -> Result<usize, sqlx::Error> {
    let pending: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM work_tasks WHERE active AND status IN ('DONE', 'SHORT') AND standard_seconds IS NULL)")
        .fetch_one(&mut *conn)
        .await?;
    if !pending {
        return Ok(0);
    }
    query(sql(format!(
        "UPDATE work_tasks AS t SET done_by = COALESCE(t.assigned_to, NULLIF(t.updated_by, 0)), units = {UNITS_SQL}, lines = {LINES_SQL}
         WHERE t.active AND t.status IN ('DONE', 'SHORT') AND t.standard_seconds IS NULL"
    )))
    .execute(&mut *conn)
    .await?;
    let (fx, fy) = xy("f");
    let (dx, dy) = xy("d");
    let tasks: Vec<Unsettled> = query_as(sql(format!(
        "SELECT t.id, t.warehouse_id, t.kind, COALESCE(t.group_id, t.id) AS lead, t.done_by, COALESCE(t.units, 0) AS units,
            COALESCE(t.lines, 1) AS lines, t.finished_at, {fx} AS from_x, {fy} AS from_y, {dx} AS to_x, {dy} AS to_y
         FROM work_tasks t
         LEFT JOIN picks p ON p.id = t.pick_id
         LEFT JOIN lots lo ON lo.id = COALESCE(t.lot_id, p.lot_id)
         LEFT JOIN storage_space f ON f.id = COALESCE(t.from_storage_id, CASE WHEN t.kind = 'PICK' THEN lo.storage_id END)
         LEFT JOIN storage_space d ON d.id = t.to_storage_id
         WHERE t.active AND t.status IN ('DONE', 'SHORT') AND t.standard_seconds IS NULL
         ORDER BY t.finished_at, t.id LIMIT 5000"
    )))
    .fetch_all(&mut *conn)
    .await?;
    let mut standards: HashMap<(i64, String), Option<LaborStandard>> = HashMap::new();
    for t in &tasks {
        let start = t.from_x.zip(t.from_y).or(t.to_x.zip(t.to_y));
        let mut mm = 0i64;
        if let (Some(user), Some((sx, sy))) = (t.done_by, start) {
            // Where they finished their task before this one
            let prev: Option<(Option<i64>, Option<i64>)> = query_as(sql(format!(
                "SELECT CASE WHEN d.pos_x IS NOT NULL THEN {dx} ELSE {fx} END, CASE WHEN d.pos_x IS NOT NULL THEN {dy} ELSE {fy} END
                 FROM work_tasks t LEFT JOIN storage_space f ON f.id = t.from_storage_id LEFT JOIN storage_space d ON d.id = t.to_storage_id
                 WHERE t.done_by = ? AND t.id <> ? AND t.active AND t.status IN ('DONE', 'SHORT') AND t.finished_at <= ?
                   AND COALESCE(d.pos_x, f.pos_x) IS NOT NULL
                 ORDER BY t.finished_at DESC, t.id DESC LIMIT 1"
            )))
            .bind(user)
            .bind(t.id)
            .bind(t.finished_at.map(db_time))
            .fetch_optional(&mut *conn)
            .await?;
            if let Some((Some(px), Some(py))) = prev {
                mm += (sx - px).abs() + (sy - py).abs();
            }
        }
        if let (Some((ax, ay)), Some((bx, by))) = (t.from_x.zip(t.from_y), t.to_x.zip(t.to_y)) {
            mm += (bx - ax).abs() + (by - ay).abs();
        }
        let distance_m = mm as f64 / 1000.0;

        let key = (t.warehouse_id, t.kind.clone());
        if !standards.contains_key(&key) {
            let s = standard_for(conn, t.warehouse_id, &t.kind).await?;
            standards.insert(key.clone(), s);
        }
        let standard = standards[&key].as_ref();
        let seconds = standard.map(|s| s.seconds(t.units, t.lines, distance_m)).unwrap_or(0.0);

        // A batch's events are on its lead task; its time is shared between the tasks.
        let events: Vec<(String, DateTime<Utc>)> = query_as("SELECT event, at FROM work_task_events WHERE task_id = ? ORDER BY at, id")
            .bind(t.lead)
            .fetch_all(&mut *conn)
            .await?;
        let group: i64 = query_scalar("SELECT COUNT(*) FROM work_tasks WHERE active AND (id = ? OR group_id = ?)").bind(t.lead).bind(t.lead).fetch_one(&mut *conn).await?;
        let actual = worked_seconds(&events, t.finished_at).map(|s| (s as f64 / group.max(1) as f64).round() as i64);

        query("UPDATE work_tasks SET distance_m = ?, standard_id = ?, standard_seconds = ?, actual_seconds = ? WHERE id = ?")
            .bind(distance_m)
            .bind(standard.map(|s| s.id))
            .bind(seconds)
            .bind(actual)
            .bind(t.id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(tasks.len())
}

/// How long a live task should take, by the standard in use now (no walking counted).
pub async fn estimate(conn: &mut SqliteConnection, task_id: i64) -> Result<Option<f64>, sqlx::Error> {
    let row: Option<(i64, String, i64, i64)> = query_as(sql(format!("SELECT t.warehouse_id, t.kind, {UNITS_SQL}, {LINES_SQL} FROM work_tasks t WHERE t.id = ?")))
        .bind(task_id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some((wh, k, units, lines)) = row else { return Ok(None) };
    Ok(standard_for(conn, wh, &k).await?.map(|s| s.seconds(units, lines, 0.0)))
}

// ------------------------------------------------------------------------------ indirect work

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IndirectActivity {
    pub id: i64,
    pub user_id: i64,
    pub warehouse_id: i64,
    /// MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK or OTHER
    pub activity: String,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub note: Option<String>,
}

const ACTIVITY_COLUMNS: &str = "id, user_id, warehouse_id, activity, started_at, ended_at, note";

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IndirectDto {
    pub activity: String,
    pub note: Option<String>,
    /// Default: the worker's warehouse
    pub warehouse_id: Option<i64>,
}

fn activity(value: &str) -> FlowResult<String> {
    let a = value.trim().to_uppercase();
    if ACTIVITIES.contains(&a.as_str()) {
        Ok(a)
    } else {
        Err(FlowError::Invalid(format!("Unknown activity {a}; use {}", ACTIVITIES.join(", "))))
    }
}

pub async fn current_activity(conn: &mut SqliteConnection, user_id: i64) -> Result<Option<IndirectActivity>, sqlx::Error> {
    query_as(sql(format!(
        "SELECT {ACTIVITY_COLUMNS} FROM indirect_activities WHERE user_id = ? AND active AND ended_at IS NULL ORDER BY started_at DESC, id DESC LIMIT 1"
    )))
    .bind(user_id)
    .fetch_optional(conn)
    .await
}

async fn find_activity(conn: &mut SqliteConnection, id: i64) -> FlowResult<IndirectActivity> {
    query_as(sql(format!("SELECT {ACTIVITY_COLUMNS} FROM indirect_activities WHERE id = ? AND active")))
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Indirect activity {id}")))
}

/// The worker is busy again: their open indirect activity ends (unless `keep`), and their
/// WORKER_IDLE exception closes. Called when they start a task or an activity.
pub async fn back_at_work(conn: &mut SqliteConnection, user_id: i64, keep: Option<i64>) -> Result<(), sqlx::Error> {
    query("UPDATE indirect_activities SET ended_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE user_id = ? AND active AND ended_at IS NULL AND id IS NOT ?")
        .bind(user_id)
        .bind(user_id)
        .bind(keep)
        .execute(&mut *conn)
        .await?;
    close_idle(conn, user_id, "Back at work").await
}

/// Closes the user's open WORKER_IDLE exception.
pub async fn close_idle(conn: &mut SqliteConnection, user_id: i64, note: &str) -> Result<(), sqlx::Error> {
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_at = CURRENT_TIMESTAMP
        WHERE code = ? AND status = 'NEW' AND active AND ref_id = ?")
        .bind(note)
        .bind(crate::exceptions::ExceptionCode::WorkerIdle as i32)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Starts an indirect activity for the user: their task in progress is paused, and their open
/// activity ends.
pub async fn start_activity(conn: &mut SqliteConnection, user: &crate::auth::jwt_auth::AuthenticatedUser, dto: &IndirectDto) -> FlowResult<IndirectActivity> {
    let a = activity(&dto.activity)?;
    let warehouse_id = match dto.warehouse_id {
        Some(id) => id,
        None => query_scalar("SELECT default_warehouse_id FROM workers WHERE user_id = ? AND active")
            .bind(user.user_id)
            .fetch_optional(&mut *conn)
            .await?
            .flatten()
            .unwrap_or(0),
    };
    let busy: Vec<i64> = query_scalar("SELECT id FROM work_tasks WHERE assigned_to = ? AND active AND status = 'IN_PROGRESS'").bind(user.user_id).fetch_all(&mut *conn).await?;
    for id in busy {
        floor::pause(conn, id, user).await?;
    }
    let note = dto.note.as_ref().map(|n| n.trim().chars().take(255).collect::<String>()).filter(|n| !n.is_empty());
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO indirect_activities (user_id, warehouse_id, activity, note, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(user.user_id)
        .bind(warehouse_id)
        .bind(&a)
        .bind(&note)
        .bind(user.user_id)
        .bind(user.user_id)
        .fetch_one(&mut *conn)
        .await?
        ;
    back_at_work(conn, user.user_id, Some(id)).await?;
    find_activity(conn, id).await
}

/// Ends an indirect activity: the worker's own, or anyone's for `manage`.
pub async fn end_activity(conn: &mut SqliteConnection, id: i64, user_id: i64, manage: bool) -> FlowResult<IndirectActivity> {
    let a = find_activity(conn, id).await?;
    if a.user_id != user_id && !manage {
        return Err(FlowError::NotFound(format!("Indirect activity {id}")));
    }
    if a.ended_at.is_some() {
        return Err(FlowError::Conflict(format!("Indirect activity {id} has already ended")));
    }
    query("UPDATE indirect_activities SET ended_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    find_activity(conn, id).await
}

/// Records time already spent as an indirect activity (from the WORKER_IDLE exception).
pub async fn record_activity(conn: &mut SqliteConnection, user_id: i64, warehouse_id: i64, a: &str, from: DateTime<Utc>, note: &str, by: i64) -> FlowResult<i64> {
    let a = activity(a)?;
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO indirect_activities (user_id, warehouse_id, activity, started_at, ended_at, note, created_by, updated_by)
         VALUES (?, ?, ?, ?, CURRENT_TIMESTAMP, ?, ?, ?) RETURNING id",
    )
    .bind(user_id)
    .bind(warehouse_id)
    .bind(&a)
    .bind(db_time(from))
    .bind(note)
    .bind(by)
    .bind(by)
    .fetch_one(&mut *conn)
    .await?
    )
}

// ------------------------------------------------------------------------------ idle workers

/// A worker clocked in with no task in progress, no indirect activity and nothing recorded
/// since `since`.
#[derive(Debug, Clone, FromRow)]
pub struct IdleWorker {
    pub user_id: i64,
    pub warehouse_id: Option<i64>,
    pub name: String,
    pub since: DateTime<Utc>,
    pub minutes: i64,
}

/// Everyone clocked in with nothing going on: no task in progress, no open indirect activity.
/// `since` is the last thing they did (clocked in, a task event, an activity ending).
pub async fn idle_workers(conn: &mut SqliteConnection) -> Result<Vec<IdleWorker>, sqlx::Error> {
    query_as(
        "SELECT user_id, warehouse_id, name, since, CAST((julianday('now') - julianday(since)) * 1440 AS INTEGER) AS minutes FROM (
            SELECT c.user_id, COALESCE(s.warehouse_id, w.default_warehouse_id) AS warehouse_id, u.first_name || ' ' || u.last_name AS name,
                MAX(c.clock_in,
                    COALESCE((SELECT MAX(e.at) FROM work_task_events e WHERE e.user_id = c.user_id), ''),
                    COALESCE((SELECT MAX(i.ended_at) FROM indirect_activities i WHERE i.user_id = c.user_id AND i.active), '')) AS since
            FROM timeclock c
            JOIN users u ON u.id = c.user_id
            LEFT JOIN shift_workers sw ON sw.id = c.shift_worker_id
            LEFT JOIN shifts s ON s.id = sw.shift_id
            LEFT JOIN workers w ON w.user_id = c.user_id AND w.active
            WHERE c.clock_out IS NULL AND u.active
              AND NOT EXISTS (SELECT 1 FROM work_tasks t WHERE t.assigned_to = c.user_id AND t.active AND t.status = 'IN_PROGRESS')
              AND NOT EXISTS (SELECT 1 FROM indirect_activities i WHERE i.user_id = c.user_id AND i.active AND i.ended_at IS NULL)
            GROUP BY c.user_id)",
    )
    .fetch_all(conn)
    .await
}

// ------------------------------------------------------------------------------ measures

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum GroupBy {
    Worker,
    Team,
    Kind,
    Day,
}

impl GroupBy {
    pub fn parse(value: &str) -> FlowResult<GroupBy> {
        match value.trim().to_lowercase().as_str() {
            "" | "worker" => Ok(GroupBy::Worker),
            "team" => Ok(GroupBy::Team),
            "kind" => Ok(GroupBy::Kind),
            "day" => Ok(GroupBy::Day),
            other => Err(FlowError::Invalid(format!("Unknown groupBy {other}; use worker, team, kind or day"))),
        }
    }
}

/// Productivity of one worker, team, kind of work or day.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceRow {
    /// The user id, shift number, task kind or date
    pub key: String,
    pub label: String,
    pub tasks: i64,
    pub units: i64,
    pub lines: i64,
    /// Tasks that ended short
    pub shorts: i64,
    /// Scans the server refused while confirming (a wrong location, item or pallet)
    pub refused_scans: i64,
    /// Tasks timed on a handheld, the ones performance is measured on
    pub timed_tasks: i64,
    /// Standard seconds earned by the timed tasks
    pub earned_seconds: f64,
    /// Seconds spent on the timed tasks
    pub direct_seconds: i64,
    /// Seconds clocked in; none when grouped by kind
    pub clocked_seconds: Option<i64>,
    pub indirect_seconds: Option<i64>,
    /// Clocked time that is neither a task nor an indirect activity
    pub unaccounted_seconds: Option<i64>,
    /// Earned ÷ direct, as a percentage; 100 is at standard
    pub performance: Option<f64>,
    /// Direct ÷ clocked, as a percentage
    pub utilization: Option<f64>,
    /// Per hour clocked in (per hour on tasks when grouped by kind)
    pub units_per_hour: Option<f64>,
    pub lines_per_hour: Option<f64>,
    pub tasks_per_hour: Option<f64>,
}

impl PerformanceRow {
    fn add(&mut self, other: &PerformanceRow) {
        self.tasks += other.tasks;
        self.units += other.units;
        self.lines += other.lines;
        self.shorts += other.shorts;
        self.refused_scans += other.refused_scans;
        self.timed_tasks += other.timed_tasks;
        self.earned_seconds += other.earned_seconds;
        self.direct_seconds += other.direct_seconds;
    }

    fn finish(&mut self, clocked: Option<i64>, indirect: Option<i64>) {
        self.clocked_seconds = clocked;
        self.indirect_seconds = indirect;
        self.unaccounted_seconds = clocked.map(|c| (c - self.direct_seconds - indirect.unwrap_or(0)).max(0));
        let pct = |a: f64, b: f64| (b > 0.0).then(|| (a / b * 1000.0).round() / 10.0);
        self.performance = pct(self.earned_seconds, self.direct_seconds as f64);
        self.utilization = clocked.and_then(|c| pct(self.direct_seconds as f64, c as f64));
        let hours = clocked.unwrap_or(self.direct_seconds) as f64 / 3600.0;
        let rate = |n: i64| (hours > 0.0).then(|| (n as f64 / hours * 10.0).round() / 10.0);
        self.units_per_hour = rate(self.units);
        self.lines_per_hour = rate(self.lines);
        self.tasks_per_hour = rate(self.tasks);
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceReport {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// worker, team, kind or day
    pub group_by: String,
    pub rows: Vec<PerformanceRow>,
    pub total: PerformanceRow,
}

pub struct PerformanceQuery {
    /// 0: every warehouse
    pub warehouse_id: i64,
    pub from: NaiveDate,
    /// The last day, included
    pub to: NaiveDate,
    pub group_by: GroupBy,
    pub user_id: Option<i64>,
}

/// Seconds of `[start, end)` falling on each UTC day of `[from, to]`.
fn split_by_day(start: DateTime<Utc>, end: DateTime<Utc>, from: NaiveDate, to: NaiveDate) -> Vec<(NaiveDate, i64)> {
    let mut out = Vec::new();
    let mut day = start.date_naive().max(from);
    while day <= to {
        let day_start = day.and_hms_opt(0, 0, 0).unwrap().and_utc();
        let day_end = day_start + Duration::days(1);
        if day_start >= end {
            break;
        }
        let seconds = (end.min(day_end) - start.max(day_start)).num_seconds();
        if seconds > 0 {
            out.push((day, seconds));
        }
        day += Duration::days(1);
    }
    out
}

type Fact = (i64, NaiveDate, String);

/// Productivity for the period, grouped as asked (see the module docs).
pub async fn performance(conn: &mut SqliteConnection, q: &PerformanceQuery) -> FlowResult<PerformanceReport> {
    if q.to < q.from {
        return Err(FlowError::Invalid("to is before from".to_string()));
    }
    if (q.to - q.from).num_days() > 366 {
        return Err(FlowError::Invalid("Ask for a year at most".to_string()));
    }
    settle(conn).await?;
    let from = q.from.format("%Y-%m-%d").to_string();
    let to = q.to.format("%Y-%m-%d").to_string();
    let start = db_time(q.from.and_hms_opt(0, 0, 0).unwrap().and_utc());
    let end = db_time((q.to + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap().and_utc());

    // Work done, per worker, day and kind
    let mut facts: BTreeMap<Fact, PerformanceRow> = BTreeMap::new();
    let tasks: Vec<(i64, String, String, i64, i64, i64, i64, f64, i64, i64)> = query_as(
        "SELECT t.done_by, date(t.finished_at), t.kind, COUNT(*), COALESCE(SUM(t.units), 0), COALESCE(SUM(t.lines), 0), SUM(t.status = 'SHORT'),
            COALESCE(SUM(CASE WHEN t.actual_seconds IS NOT NULL AND t.standard_id IS NOT NULL THEN t.standard_seconds END), 0.0),
            COALESCE(SUM(CASE WHEN t.actual_seconds IS NOT NULL AND t.standard_id IS NOT NULL THEN t.actual_seconds END), 0),
            SUM(t.actual_seconds IS NOT NULL AND t.standard_id IS NOT NULL)
         FROM work_tasks t
         WHERE t.active AND t.status IN ('DONE', 'SHORT') AND t.standard_seconds IS NOT NULL AND t.done_by IS NOT NULL
           AND (? = 0 OR t.warehouse_id = ?) AND (? IS NULL OR t.done_by = ?) AND date(t.finished_at) BETWEEN ? AND ?
         GROUP BY 1, 2, 3",
    )
    .bind(q.warehouse_id)
    .bind(q.warehouse_id)
    .bind(q.user_id)
    .bind(q.user_id)
    .bind(&from)
    .bind(&to)
    .fetch_all(&mut *conn)
    .await?;
    let date = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|e| FlowError::Invalid(e.to_string()));
    for (user, day, k, n, units, lines, shorts, earned, direct, timed) in tasks {
        let row = facts.entry((user, date(&day)?, k)).or_default();
        row.tasks += n;
        row.units += units;
        row.lines += lines;
        row.shorts += shorts;
        row.earned_seconds += earned;
        row.direct_seconds += direct;
        row.timed_tasks += timed;
    }
    let refused: Vec<(i64, String, String, i64)> = query_as(
        "SELECT e.user_id, date(e.at), t.kind, COUNT(*) FROM work_task_events e JOIN work_tasks t ON t.id = e.task_id
         WHERE e.event = 'REFUSED' AND e.user_id IS NOT NULL AND (? = 0 OR t.warehouse_id = ?) AND (? IS NULL OR e.user_id = ?)
           AND e.at >= ? AND e.at < ?
         GROUP BY 1, 2, 3",
    )
    .bind(q.warehouse_id)
    .bind(q.warehouse_id)
    .bind(q.user_id)
    .bind(q.user_id)
    .bind(&start)
    .bind(&end)
    .fetch_all(&mut *conn)
    .await?;
    for (user, day, k, n) in refused {
        facts.entry((user, date(&day)?, k)).or_default().refused_scans += n;
    }

    // Time clocked in and on indirect work, per worker and day
    let punches: Vec<(i64, DateTime<Utc>, DateTime<Utc>)> = query_as(
        "SELECT c.user_id, c.clock_in, COALESCE(c.clock_out, datetime('now')) FROM timeclock c
         LEFT JOIN shift_workers sw ON sw.id = c.shift_worker_id
         LEFT JOIN shifts s ON s.id = sw.shift_id
         LEFT JOIN workers w ON w.user_id = c.user_id AND w.active
         WHERE (? = 0 OR COALESCE(s.warehouse_id, w.default_warehouse_id) = ?) AND (? IS NULL OR c.user_id = ?)
           AND c.clock_in < ? AND COALESCE(c.clock_out, datetime('now')) > ?",
    )
    .bind(q.warehouse_id)
    .bind(q.warehouse_id)
    .bind(q.user_id)
    .bind(q.user_id)
    .bind(&end)
    .bind(&start)
    .fetch_all(&mut *conn)
    .await?;
    let activities: Vec<(i64, DateTime<Utc>, DateTime<Utc>)> = query_as(
        "SELECT user_id, started_at, COALESCE(ended_at, datetime('now')) FROM indirect_activities
         WHERE active AND (? = 0 OR warehouse_id IN (?, 0)) AND (? IS NULL OR user_id = ?)
           AND started_at < ? AND COALESCE(ended_at, datetime('now')) > ?",
    )
    .bind(q.warehouse_id)
    .bind(q.warehouse_id)
    .bind(q.user_id)
    .bind(q.user_id)
    .bind(&end)
    .bind(&start)
    .fetch_all(&mut *conn)
    .await?;
    let mut clocked: BTreeMap<(i64, NaiveDate), i64> = BTreeMap::new();
    let mut indirect: BTreeMap<(i64, NaiveDate), i64> = BTreeMap::new();
    for (user, a, b) in punches {
        for (day, s) in split_by_day(a, b, q.from, q.to) {
            *clocked.entry((user, day)).or_default() += s;
        }
    }
    for (user, a, b) in activities {
        for (day, s) in split_by_day(a, b, q.from, q.to) {
            *indirect.entry((user, day)).or_default() += s;
        }
    }

    // Names and teams
    let people: Vec<(i64, String, Option<i64>)> = query_as(
        "SELECT u.id, u.first_name || ' ' || u.last_name, w.default_shift_number FROM users u LEFT JOIN workers w ON w.user_id = u.id AND w.active",
    )
    .fetch_all(&mut *conn)
    .await?;
    let people: HashMap<i64, (String, Option<i64>)> = people.into_iter().map(|(id, name, shift)| (id, (name, shift))).collect();
    let group_key = |user: i64, day: NaiveDate, k: &str| -> (String, String) {
        match q.group_by {
            GroupBy::Worker => (user.to_string(), people.get(&user).map(|p| p.0.clone()).unwrap_or_else(|| format!("User {user}"))),
            GroupBy::Team => match people.get(&user).and_then(|p| p.1) {
                Some(shift) => (shift.to_string(), format!("Shift {shift}")),
                None => (String::new(), "No shift".to_string()),
            },
            GroupBy::Kind => (k.to_string(), k.to_string()),
            GroupBy::Day => (day.to_string(), day.to_string()),
        }
    };

    let mut rows: BTreeMap<String, PerformanceRow> = BTreeMap::new();
    let mut total = PerformanceRow { key: "total".to_string(), label: "Total".to_string(), ..Default::default() };
    for ((user, day, k), fact) in &facts {
        let (key, label) = group_key(*user, *day, k);
        let row = rows.entry(key.clone()).or_insert_with(|| PerformanceRow { key, label, ..Default::default() });
        row.add(fact);
        total.add(fact);
    }
    let by_kind = q.group_by == GroupBy::Kind;
    let mut row_clocked: HashMap<String, i64> = HashMap::new();
    let mut row_indirect: HashMap<String, i64> = HashMap::new();
    let (mut total_clocked, mut total_indirect) = (0, 0);
    if !by_kind {
        for ((user, day), s) in &clocked {
            let (key, label) = group_key(*user, *day, "");
            rows.entry(key.clone()).or_insert_with(|| PerformanceRow { key: key.clone(), label, ..Default::default() });
            *row_clocked.entry(key).or_default() += s;
            total_clocked += s;
        }
        for ((user, day), s) in &indirect {
            let (key, label) = group_key(*user, *day, "");
            rows.entry(key.clone()).or_insert_with(|| PerformanceRow { key: key.clone(), label, ..Default::default() });
            *row_indirect.entry(key).or_default() += s;
            total_indirect += s;
        }
    }
    let mut rows: Vec<PerformanceRow> = rows.into_values().collect();
    for row in rows.iter_mut() {
        if by_kind {
            row.finish(None, None);
        } else {
            row.finish(Some(row_clocked.get(&row.key).copied().unwrap_or(0)), Some(row_indirect.get(&row.key).copied().unwrap_or(0)));
        }
    }
    if by_kind {
        total.finish(None, None);
    } else {
        total.finish(Some(total_clocked), Some(total_indirect));
    }
    match q.group_by {
        GroupBy::Day => rows.sort_by(|a, b| a.key.cmp(&b.key)),
        _ => rows.sort_by(|a, b| a.label.cmp(&b.label)),
    }
    let group_by = match q.group_by {
        GroupBy::Worker => "worker",
        GroupBy::Team => "team",
        GroupBy::Kind => "kind",
        GroupBy::Day => "day",
    };
    Ok(PerformanceReport { from: q.from, to: q.to, group_by: group_by.to_string(), rows, total })
}

// ------------------------------------------------------------------------------ live view

/// Who is doing what right now.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LiveWorker {
    pub user_id: i64,
    pub name: String,
    /// Clocked in since; none when not clocked in (but working)
    pub clocked_in_at: Option<DateTime<Utc>>,
    pub task_id: Option<i64>,
    pub task_kind: Option<String>,
    pub task_title: Option<String>,
    /// When they started (or resumed) it
    pub task_since: Option<DateTime<Utc>>,
    /// How long it should take, by the standard in use
    pub task_standard_seconds: Option<f64>,
    pub activity: Option<IndirectActivity>,
    /// Their last task event, or when they clocked in or ended an activity
    pub last_event_at: Option<DateTime<Utc>>,
    /// Minutes with nothing going on; none while busy
    pub idle_minutes: Option<i64>,
    /// Today so far
    pub today: PerformanceRow,
}

pub async fn live(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<LiveWorker>> {
    let wh = (warehouse_id != 0).then_some(warehouse_id);
    let workers = floor::find_workers(conn, wh).await?;
    let idle: HashMap<i64, IdleWorker> = idle_workers(conn).await?.into_iter().map(|w| (w.user_id, w)).collect();
    let today = Utc::now().date_naive();
    let report = performance(conn, &PerformanceQuery { warehouse_id, from: today, to: today, group_by: GroupBy::Worker, user_id: None }).await?;
    let mut today_rows: HashMap<String, PerformanceRow> = report.rows.into_iter().map(|r| (r.key.clone(), r)).collect();
    let mut out = Vec::new();
    for w in workers {
        let activity = current_activity(conn, w.id).await?;
        if !w.clocked_in && w.current_task_id.is_none() && activity.is_none() {
            continue;
        }
        let clocked_in_at: Option<DateTime<Utc>> = query_scalar("SELECT clock_in FROM timeclock WHERE user_id = ? AND clock_out IS NULL ORDER BY clock_in DESC LIMIT 1")
            .bind(w.id)
            .fetch_optional(&mut *conn)
            .await?;
        let last_event_at: Option<DateTime<Utc>> = query_scalar("SELECT MAX(at) FROM work_task_events WHERE user_id = ?").bind(w.id).fetch_one(&mut *conn).await?;
        let task_standard_seconds = match w.current_task_id {
            Some(id) => estimate(conn, id).await?,
            None => None,
        };
        let idle_minutes = idle.get(&w.id).map(|i| i.minutes);
        out.push(LiveWorker {
            user_id: w.id,
            today: today_rows.remove(&w.id.to_string()).unwrap_or_else(|| PerformanceRow { key: w.id.to_string(), label: w.name.clone(), ..Default::default() }),
            name: w.name,
            clocked_in_at,
            task_id: w.current_task_id,
            task_kind: w.current_kind,
            task_title: w.current_title,
            task_since: w.current_since,
            task_standard_seconds,
            activity,
            last_event_at: last_event_at.max(idle.get(&w.id).map(|i| i.since)),
            idle_minutes,
        });
    }
    Ok(out)
}

/// A task the worker finished today.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FinishedTask {
    pub id: i64,
    pub kind: String,
    #[sqlx(skip)]
    pub title: String,
    pub status: String,
    pub finished_at: Option<DateTime<Utc>>,
    pub units: Option<i64>,
    pub standard_seconds: Option<f64>,
    pub actual_seconds: Option<i64>,
}

/// "My day" on the handheld: today's numbers, the activity going on and the tasks finished.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MyDay {
    pub clocked_in_at: Option<DateTime<Utc>>,
    pub activity: Option<IndirectActivity>,
    pub today: PerformanceRow,
    /// The latest first, at most 50
    pub finished: Vec<FinishedTask>,
}

pub async fn my_day(conn: &mut SqliteConnection, user_id: i64) -> FlowResult<MyDay> {
    let today = Utc::now().date_naive();
    let report = performance(conn, &PerformanceQuery { warehouse_id: 0, from: today, to: today, group_by: GroupBy::Worker, user_id: Some(user_id) }).await?;
    let today_row = report.total;
    let mut finished: Vec<FinishedTask> = query_as(
        "SELECT id, kind, status, finished_at, units, standard_seconds, actual_seconds FROM work_tasks
         WHERE done_by = ? AND active AND status IN ('DONE', 'SHORT') AND date(finished_at) = date('now')
         ORDER BY finished_at DESC, id DESC LIMIT 50",
    )
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await?;
    for t in finished.iter_mut() {
        t.title = floor::find_task(conn, t.id).await.map(|x| x.title).unwrap_or_else(|_| t.kind.clone());
    }
    let clocked_in_at = query_scalar("SELECT clock_in FROM timeclock WHERE user_id = ? AND clock_out IS NULL ORDER BY clock_in DESC LIMIT 1")
        .bind(user_id)
        .fetch_optional(&mut *conn)
        .await?;
    Ok(MyDay { clocked_in_at, activity: current_activity(conn, user_id).await?, today: today_row, finished })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<Utc> {
        chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap().and_utc()
    }

    #[test]
    fn worked_time_leaves_out_pauses() {
        let events = vec![
            ("CLAIMED".to_string(), at("2026-12-01 08:00:00")),
            ("STARTED".to_string(), at("2026-12-01 08:01:00")),
            ("PAUSED".to_string(), at("2026-12-01 08:03:00")),
            ("RESUMED".to_string(), at("2026-12-01 08:10:00")),
            ("DONE".to_string(), at("2026-12-01 08:11:30")),
        ];
        assert_eq!(worked_seconds(&events, None), Some(210));
        assert_eq!(worked_seconds(&events[..1], None), None);
        // Still open at the end: up to the finish
        assert_eq!(worked_seconds(&events[..2], Some(at("2026-12-01 08:02:00"))), Some(60));
    }

    #[test]
    fn medians_and_days() {
        assert_eq!(median(&mut [5, 1, 3]), Some(3.0));
        assert_eq!(median(&mut [4, 1, 3, 2]), Some(2.5));
        assert_eq!(median(&mut []), None);
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let split = split_by_day(at("2026-12-01 22:00:00"), at("2026-12-02 02:00:00"), d("2026-12-01"), d("2026-12-02"));
        assert_eq!(split, vec![(d("2026-12-01"), 7200), (d("2026-12-02"), 7200)]);
        assert_eq!(split_by_day(at("2026-12-01 22:00:00"), at("2026-12-02 02:00:00"), d("2026-12-02"), d("2026-12-02")), vec![(d("2026-12-02"), 7200)]);
    }
}
