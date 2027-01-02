//! Unified task management (agent_docs/design.md §21.1, Group F's F1): every piece of floor work
//! is a stored task, handed out from one queue and controlled from one board.
//!
//! - PICK tasks follow their picks (`service::sync_pick_tasks`); MOVE and REPLENISH tasks are
//!   made by `moves` and `replenishment`.
//! - RECEIVE, PUTAWAY and COUNT tasks follow their cause, reconciled by [`sync_floor_tasks`] in
//!   the same transaction as the change (receiving a pallet, putting it away, scheduling or
//!   submitting a count), before the queue or the board is read, and at startup.
//! - What happens to a task is recorded in `work_task_events`; finishing events are recorded
//!   from the task itself, so every way a task can end is covered.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use super::service::{task_status, PickTask};
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::moves::service::MoveTask;

pub mod kind {
    pub const PICK: &str = "PICK";
    pub const MOVE: &str = "MOVE";
    pub const REPLENISH: &str = "REPLENISH";
    pub const RECEIVE: &str = "RECEIVE";
    pub const PUTAWAY: &str = "PUTAWAY";
    pub const COUNT: &str = "COUNT";
    /// A trailer to a yard spot or a dock (design.md §19.3). Not in any role's order: a worker
    /// gets one when they ask for yard moves (or have it in their own list).
    pub const YARD_MOVE: &str = "YARD_MOVE";
    pub const ALL: [&str; 7] = [PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT, YARD_MOVE];
}

pub mod event {
    pub const CREATED: &str = "CREATED";
    pub const CLAIMED: &str = "CLAIMED";
    pub const STARTED: &str = "STARTED";
    pub const SKIPPED: &str = "SKIPPED";
    pub const PAUSED: &str = "PAUSED";
    pub const RESUMED: &str = "RESUMED";
    pub const REASSIGNED: &str = "REASSIGNED";
    pub const REPRIORITIZED: &str = "REPRIORITIZED";
    pub const HELD: &str = "HELD";
    pub const RELEASED: &str = "RELEASED";
    /// A scan the server refused while confirming (a wrong location, item or pallet): the
    /// quality measure of labor productivity (design.md §21.2)
    pub const REFUSED: &str = "REFUSED";
}

const LIVE: &str = "('OPEN', 'ASSIGNED', 'IN_PROGRESS')";

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

/// The kinds a role works, in the order it works them. Anyone with floor work may do any kind;
/// a worker's own list (`worker_task_kinds`) replaces this.
pub fn order_for(role: &str) -> &'static [&'static str] {
    use kind::*;
    match role {
        "receiver" => &[RECEIVE, PUTAWAY, REPLENISH, MOVE, COUNT, PICK],
        "picker" => &[PICK, REPLENISH, COUNT, MOVE, PUTAWAY, RECEIVE],
        _ => &[PICK, REPLENISH, RECEIVE, PUTAWAY, MOVE, COUNT],
    }
}

// ------------------------------------------------------------------------------ keeping in step

/// Creates the RECEIVE, PUTAWAY and COUNT tasks for work pending without one, and closes those
/// whose work is done (DONE) or gone (CANCELLED). Refreshes every live task's due time and zone,
/// and records the finishing event of tasks that ended since. `warehouse_id` None: every
/// warehouse. `user_id` is who caused the change (0 for the system).
pub async fn sync_floor_tasks(conn: &mut SqliteConnection, warehouse_id: Option<i64>, user_id: i64) -> Result<(), sqlx::Error> {
    // Work that should have a task
    const RECEIVE_SOURCE: &str = "SELECT pa.id AS pallet_id, l.id AS load_id, l.warehouse_id FROM pallets pa JOIN loads l ON l.id = pa.load_id
        WHERE l.load_type = 'RECEIVING' AND l.active AND l.status IN ('AT_DOCK', 'UNLOADING')
          AND EXISTS (SELECT 1 FROM lots WHERE lots.pallet_id = pa.id AND lots.status = 'INCOMING')";
    const PUTAWAY_SOURCE: &str = "SELECT pa.id AS pallet_id, pa.load_id, MIN(lo.warehouse_id) AS warehouse_id FROM pallets pa JOIN lots lo ON lo.pallet_id = pa.id
        WHERE lo.status = 'RECEIVED' AND lo.storage_id IS NULL AND lo.active AND lo.warehouse_id IS NOT NULL GROUP BY pa.id, pa.load_id";
    let wh = "(? IS NULL OR warehouse_id = ?)";

    query(sql(format!(
        "INSERT INTO work_tasks (warehouse_id, kind, status, pallet_id, load_id, created_by, updated_by)
         SELECT s.warehouse_id, 'RECEIVE', 'OPEN', s.pallet_id, s.load_id, ?, ? FROM ({RECEIVE_SOURCE}) s
         WHERE (? IS NULL OR s.warehouse_id = ?)
           AND NOT EXISTS (SELECT 1 FROM work_tasks t WHERE t.kind = 'RECEIVE' AND t.pallet_id = s.pallet_id AND t.active AND t.status IN {LIVE})"
    )))
    .bind(user_id)
    .bind(user_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;
    query(sql(format!(
        "UPDATE work_tasks SET
            status = CASE WHEN EXISTS (SELECT 1 FROM lots WHERE lots.pallet_id = work_tasks.pallet_id AND lots.status = 'INCOMING') THEN 'CANCELLED' ELSE 'DONE' END,
            finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'RECEIVE' AND active AND status IN {LIVE} AND {wh}
           AND pallet_id NOT IN (SELECT pallet_id FROM ({RECEIVE_SOURCE}))"
    )))
    .bind(user_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;

    query(sql(format!(
        "INSERT INTO work_tasks (warehouse_id, kind, status, pallet_id, load_id, created_by, updated_by)
         SELECT s.warehouse_id, 'PUTAWAY', 'OPEN', s.pallet_id, s.load_id, ?, ? FROM ({PUTAWAY_SOURCE}) s
         WHERE (? IS NULL OR s.warehouse_id = ?)
           AND NOT EXISTS (SELECT 1 FROM work_tasks t WHERE t.kind = 'PUTAWAY' AND t.pallet_id = s.pallet_id AND t.active AND t.status IN {LIVE})"
    )))
    .bind(user_id)
    .bind(user_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;
    // Put away (or picked, shipped or cross-docked from the dock): DONE; removed or gone: CANCELLED
    query(sql(format!(
        "UPDATE work_tasks SET
            status = CASE WHEN EXISTS (SELECT 1 FROM lots WHERE lots.pallet_id = work_tasks.pallet_id AND lots.active
                AND (lots.storage_id IS NOT NULL OR lots.status IN ('STORED', 'PICKED', 'SHIPPED'))) THEN 'DONE' ELSE 'CANCELLED' END,
            to_storage_id = COALESCE((SELECT MAX(lots.storage_id) FROM lots WHERE lots.pallet_id = work_tasks.pallet_id AND lots.active), to_storage_id),
            finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'PUTAWAY' AND active AND status IN {LIVE} AND {wh}
           AND pallet_id NOT IN (SELECT pallet_id FROM ({PUTAWAY_SOURCE}))"
    )))
    .bind(user_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;

    query(sql(format!(
        "INSERT INTO work_tasks (warehouse_id, kind, status, cycle_count_id, from_storage_id, created_by, updated_by)
         SELECT c.warehouse_id, 'COUNT', 'OPEN', c.id, c.storage_id, ?, ? FROM cycle_counts c
         WHERE c.status = 'PENDING' AND c.active AND (? IS NULL OR c.warehouse_id = ?)
           AND NOT EXISTS (SELECT 1 FROM work_tasks t WHERE t.kind = 'COUNT' AND t.cycle_count_id = c.id AND t.active)"
    )))
    .bind(user_id)
    .bind(user_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;
    query(sql(format!(
        "UPDATE work_tasks SET
            status = CASE (SELECT c.status FROM cycle_counts c WHERE c.id = work_tasks.cycle_count_id AND c.active) WHEN 'COUNTED' THEN 'DONE' ELSE 'CANCELLED' END,
            assigned_to = COALESCE(assigned_to, (SELECT c.counted_by FROM cycle_counts c WHERE c.id = work_tasks.cycle_count_id)),
            finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'COUNT' AND active AND status IN {LIVE} AND {wh}
           AND NOT EXISTS (SELECT 1 FROM cycle_counts c WHERE c.id = work_tasks.cycle_count_id AND c.status = 'PENDING' AND c.active)"
    )))
    .bind(user_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;

    // Due times and zones follow their sources (a load rescheduled, a wave's cutoff moved).
    query(sql(format!(
        "UPDATE work_tasks SET
            due_at = CASE kind
                WHEN 'PICK' THEN COALESCE((SELECT datetime(w.cutoff_at) FROM waves w WHERE w.id = work_tasks.wave_id),
                                          (SELECT datetime(l.expected_delivery) FROM loads l WHERE l.id = work_tasks.load_id))
                WHEN 'RECEIVE' THEN (SELECT datetime(l.expected_delivery) FROM loads l WHERE l.id = work_tasks.load_id)
                WHEN 'COUNT' THEN (SELECT datetime(c.scheduled_for, '+1 day') FROM cycle_counts c WHERE c.id = work_tasks.cycle_count_id)
                ELSE due_at END,
            zone = COALESCE((SELECT s.storage_region FROM storage_space s WHERE s.id = COALESCE(work_tasks.from_storage_id, work_tasks.to_storage_id)), zone)
         WHERE active AND status IN {LIVE} AND {wh}"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;

    // When each task was made, for every kind (picks and moves are made elsewhere).
    query(sql(format!(
        "INSERT INTO work_task_events (task_id, event, user_id, at)
         SELECT t.id, ?, NULLIF(t.created_by, 0), COALESCE(t.created_at, CURRENT_TIMESTAMP) FROM work_tasks t
         WHERE t.active AND t.created_at >= datetime('now', '-2 days') AND (? IS NULL OR t.warehouse_id = ?)
           AND NOT EXISTS (SELECT 1 FROM work_task_events e WHERE e.task_id = t.id AND e.event = ?)"
    )))
    .bind(event::CREATED)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(event::CREATED)
    .execute(&mut *conn)
    .await?;

    // How each task ended, by whom and when: for every way a task can end.
    query(sql(format!(
        "INSERT INTO work_task_events (task_id, event, user_id, at)
         SELECT t.id, t.status, COALESCE(t.assigned_to, NULLIF(t.updated_by, 0)), COALESCE(t.finished_at, t.updated_at, CURRENT_TIMESTAMP)
         FROM work_tasks t
         WHERE t.status IN ('DONE', 'SHORT', 'CANCELLED') AND t.updated_at >= datetime('now', '-2 days') AND (? IS NULL OR t.warehouse_id = ?)
           AND NOT EXISTS (SELECT 1 FROM work_task_events e WHERE e.task_id = t.id AND e.event IN ('DONE', 'SHORT', 'CANCELLED'))"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .execute(&mut *conn)
    .await?;
    // What finished tasks took against their standard (labor productivity, §21.2)
    crate::labor::service::settle(conn).await?;
    Ok(())
}


pub async fn record(conn: &mut SqliteConnection, task_id: i64, event: &str, user_id: i64, detail: Option<String>) -> Result<(), sqlx::Error> {
    query("INSERT INTO work_task_events (task_id, event, user_id, detail) VALUES (?, ?, ?, ?)")
        .bind(task_id)
        .bind(event)
        .bind(user_id)
        .bind(detail)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

// ------------------------------------------------------------------------------ reading

/// A piece of floor work, of any kind.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub warehouse_id: i64,
    /// PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT or YARD_MOVE
    pub kind: String,
    /// OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
    pub status: String,
    /// 1 (most urgent) to 5
    pub priority: i64,
    /// Paused by a supervisor: not handed out
    pub held: bool,
    /// Past its due time
    pub late: bool,
    /// What to do, e.g. "Pick 12 x 1000-1000-01" or "Count A-01-1"
    pub title: String,
    pub assigned_to: Option<i64>,
    pub assigned_to_name: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub claimed_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub due_at: Option<DateTime<Utc>>,
    /// The storage region of its first location
    pub zone: Option<String>,
    pub sku: Option<String>,
    /// Base units
    pub qty: Option<i64>,
    pub from_storage_id: Option<i64>,
    pub from_location: Option<String>,
    pub from_scan_code: Option<String>,
    pub to_storage_id: Option<i64>,
    /// The destination: a location, or for YARD_MOVE "Dock #1" or "Spot S1"
    pub to_location: Option<String>,
    /// What to scan at the destination
    pub to_scan_code: Option<String>,
    /// YARD_MOVE: the trailer, its destination and where it was (design.md §19.3)
    pub trailer_id: Option<i64>,
    pub trailer_number: Option<String>,
    pub to_dock_id: Option<i64>,
    pub to_yard_spot_id: Option<i64>,
    pub trailer_from: Option<String>,
    pub load_id: Option<i64>,
    pub load_reference: Option<String>,
    pub pallet_id: Option<i64>,
    pub pallet_scan_code: Option<String>,
    pub lot_id: Option<i64>,
    pub lot_scan_code: Option<String>,
    pub pick_id: Option<i64>,
    pub cycle_count_id: Option<i64>,
    pub order_id: Option<i64>,
    pub order_number: Option<String>,
    pub wave_id: Option<i64>,
    pub wave_name: Option<String>,
    /// BATCH: the tasks picked together share the lead task's id
    pub group_id: Option<i64>,
    /// CLUSTER: the tote this pick goes into
    pub tote_scan_code: Option<String>,
    /// PICK_FACE (replenishment), KIT_WORK_ORDER or CROSS_DOCK (clearing a lane)
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub note: Option<String>,
    pub short_qty: Option<i64>,
    pub short_reason: Option<String>,
    /// PICK: everything the picker sees (`GET /tasks/{id}` only)
    #[sqlx(skip)]
    pub pick: Option<PickTask>,
    /// MOVE and REPLENISH: the move (`GET /tasks/{id}` only)
    #[sqlx(skip)]
    #[serde(rename = "move")]
    pub move_task: Option<MoveTask>,
    /// What happened to it, oldest first (`GET /tasks/{id}` only)
    #[sqlx(skip)]
    pub events: Vec<TaskEvent>,
}

/// Something that happened to a task.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TaskEvent {
    /// CREATED, CLAIMED, STARTED, SKIPPED, PAUSED, RESUMED, REASSIGNED, REPRIORITIZED, HELD, RELEASED, DONE, SHORT or CANCELLED
    pub event: String,
    pub user_id: Option<i64>,
    pub user_name: Option<String>,
    pub at: DateTime<Utc>,
    pub detail: Option<String>,
}

const TASK_SELECT: &str = "SELECT t.id, t.warehouse_id, t.kind, t.status, t.priority, t.held,
        (t.due_at IS NOT NULL AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND t.due_at < datetime('now')) AS late,
        COALESCE(CASE t.kind
            WHEN 'PICK' THEN 'Pick ' || p.qty || ' x ' || lo.sku
            WHEN 'MOVE' THEN 'Move ' || COALESCE(t.qty || ' x ' || lo.sku, 'pallet ' || pa.scan_code)
            WHEN 'REPLENISH' THEN 'Replenish ' || COALESCE(d.name, '') || ' with ' || COALESCE(t.qty || ' x ' || lo.sku, 'pallet ' || pa.scan_code)
            WHEN 'RECEIVE' THEN 'Receive pallet ' || pa.scan_code
            WHEN 'PUTAWAY' THEN 'Put away pallet ' || pa.scan_code
            WHEN 'COUNT' THEN 'Count ' || f.name
            WHEN 'YARD_MOVE' THEN 'Move trailer ' || yt.trailer_number || ' to ' || COALESCE('dock ' || td.name, 'spot ' || ts.name) END, t.kind) AS title,
        t.assigned_to, CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS assigned_to_name,
        t.created_at, t.claimed_at, t.started_at, t.finished_at, t.due_at, t.zone, lo.sku,
        CASE t.kind WHEN 'PICK' THEN p.qty ELSE t.qty END AS qty,
        f.id AS from_storage_id, f.name AS from_location, f.scan_code AS from_scan_code,
        t.to_storage_id, COALESCE(d.name, 'Dock ' || td.name, 'Spot ' || ts.name) AS to_location,
        COALESCE(d.scan_code, COALESCE(td.scan_code, td.name), COALESCE(ts.scan_code, ts.name)) AS to_scan_code,
        t.trailer_id, yt.trailer_number, t.to_dock_id, t.to_yard_spot_id,
        CASE WHEN t.from_dock_id IS NOT NULL THEN 'Dock ' || fd.name WHEN t.from_yard_spot_id IS NOT NULL THEN 'Spot ' || fs.name END AS trailer_from,
        t.load_id, ld.reference_number AS load_reference, pa.id AS pallet_id, pa.scan_code AS pallet_scan_code,
        lo.id AS lot_id, lo.scan_code AS lot_scan_code, t.pick_id, t.cycle_count_id, t.order_id, o.order_number,
        t.wave_id, w.name AS wave_name, t.group_id, t.tote_scan_code, t.ref_type, t.ref_id, t.note, t.short_qty, t.short_reason
    FROM work_tasks t
    LEFT JOIN picks p ON p.id = t.pick_id
    LEFT JOIN lots lo ON lo.id = COALESCE(t.lot_id, p.lot_id)
    LEFT JOIN pallets pa ON pa.id = COALESCE(t.pallet_id, lo.pallet_id)
    LEFT JOIN storage_space f ON f.id = COALESCE(t.from_storage_id, CASE WHEN t.kind = 'PICK' THEN lo.storage_id END)
    LEFT JOIN storage_space d ON d.id = t.to_storage_id
    LEFT JOIN loads ld ON ld.id = t.load_id
    LEFT JOIN orders o ON o.id = t.order_id
    LEFT JOIN waves w ON w.id = t.wave_id
    LEFT JOIN users u ON u.id = t.assigned_to
    LEFT JOIN yard_trailers yt ON yt.id = t.trailer_id
    LEFT JOIN docks td ON td.id = t.to_dock_id
    LEFT JOIN yard_spots ts ON ts.id = t.to_yard_spot_id
    LEFT JOIN docks fd ON fd.id = t.from_dock_id
    LEFT JOIN yard_spots fs ON fs.id = t.from_yard_spot_id
    WHERE t.active";

/// The order the board lists live work in, which is the queue's (without a worker's position).
const BOARD_ORDER: &str = "t.status NOT IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS'), t.held, t.priority,
    (t.due_at IS NOT NULL AND t.due_at < datetime('now')) DESC, t.due_at IS NULL, t.due_at,
    COALESCE(f.storage_region, ''), f.pick_sequence IS NULL, f.pick_sequence, f.name, t.id";

/// Which tasks to list.
#[derive(Debug, Clone, Default)]
pub struct TaskFilter {
    pub warehouse_id: Option<i64>,
    pub kinds: Vec<String>,
    /// None: live ones (OPEN, ASSIGNED, IN_PROGRESS)
    pub statuses: Vec<String>,
    pub assigned_to: Option<i64>,
    pub zone: Option<String>,
    /// LATE (past due) or TODAY (due by the end of today)
    pub due: Option<String>,
    pub load_id: Option<i64>,
    pub wave_id: Option<i64>,
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
}

pub async fn find_tasks(conn: &mut SqliteConnection, filter: &TaskFilter) -> FlowResult<Vec<Task>> {
    let statuses = if filter.statuses.is_empty() { task_status::LIVE.join(",") } else { filter.statuses.join(",") };
    let due = match filter.due.as_deref() {
        None => "",
        Some("LATE") => " AND t.due_at IS NOT NULL AND t.due_at < datetime('now')",
        Some("TODAY") => " AND t.due_at IS NOT NULL AND t.due_at < datetime('now', 'start of day', '+1 day')",
        Some(other) => return Err(FlowError::Invalid(format!("due must be LATE or TODAY: {other}"))),
    };
    Ok(query_as(sql(format!(
        "{TASK_SELECT} AND (? IS NULL OR t.warehouse_id = ?) AND (? = '' OR instr(',' || ? || ',', ',' || t.kind || ',') > 0)
           AND instr(',' || ? || ',', ',' || t.status || ',') > 0 AND (? IS NULL OR t.assigned_to = ?) AND (? IS NULL OR t.zone = ?)
           AND (? IS NULL OR t.load_id = ?) AND (? IS NULL OR t.wave_id = ?) AND (? IS NULL OR t.ref_type = ?) AND (? IS NULL OR t.ref_id = ?){due}
         ORDER BY {BOARD_ORDER} LIMIT 500"
    )))
    .bind(filter.warehouse_id)
    .bind(filter.warehouse_id)
    .bind(filter.kinds.join(","))
    .bind(filter.kinds.join(","))
    .bind(&statuses)
    .bind(filter.assigned_to)
    .bind(filter.assigned_to)
    .bind(&filter.zone)
    .bind(&filter.zone)
    .bind(filter.load_id)
    .bind(filter.load_id)
    .bind(filter.wave_id)
    .bind(filter.wave_id)
    .bind(&filter.ref_type)
    .bind(&filter.ref_type)
    .bind(filter.ref_id)
    .bind(filter.ref_id)
    .fetch_all(conn)
    .await?)
}

/// One task, without its details.
pub async fn find_task(conn: &mut SqliteConnection, id: i64) -> FlowResult<Task> {
    let task: Option<Task> = query_as(sql(format!("{TASK_SELECT} AND t.id = ?"))).bind(id).fetch_optional(conn).await?;
    task.ok_or_else(|| FlowError::NotFound(format!("Task {id}")))
}

/// One task with its pick or move and its events.
pub async fn find_detail(conn: &mut SqliteConnection, id: i64) -> FlowResult<Task> {
    let mut task = find_task(conn, id).await?;
    match task.kind.as_str() {
        kind::PICK => task.pick = Some(super::service::find_task(conn, id).await?),
        kind::MOVE | kind::REPLENISH => task.move_task = Some(crate::moves::service::find_task(conn, id).await?),
        _ => {}
    }
    task.events = query_as(
        "SELECT e.event, e.user_id, CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS user_name, e.at, e.detail
         FROM work_task_events e LEFT JOIN users u ON u.id = e.user_id WHERE e.task_id = ? ORDER BY e.at, e.id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(task)
}

/// Gives the PUTAWAY tasks without a destination the best putaway location for their pallet
/// (`receiving::putaway_candidates`), at most `limit` of them. Run outside a transaction: the
/// suggestion reads the warehouse through the pool.
pub async fn suggest_putaways(app: &crate::common::AppState, warehouse_id: Option<i64>, limit: i64) -> FlowResult<()> {
    let tasks: Vec<(i64, i64)> = query_as(
        "SELECT id, pallet_id FROM work_tasks WHERE kind = 'PUTAWAY' AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')
           AND to_storage_id IS NULL AND pallet_id IS NOT NULL AND (? IS NULL OR warehouse_id = ?) ORDER BY id LIMIT ?",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(limit)
    .fetch_all(&app.pool)
    .await?;
    for (id, pallet_id) in tasks {
        let Ok((candidates, _)) = crate::receiving::putaway_candidates(pallet_id, app).await else { continue };
        if let Some(best) = candidates.first() {
            query("UPDATE work_tasks SET to_storage_id = ?, zone = COALESCE(zone, ?) WHERE id = ? AND to_storage_id IS NULL")
                .bind(best.id)
                .bind(&best.storage_region)
                .bind(id)
                .execute(&app.pool)
                .await?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------ the queue

/// The kinds a user may be given, in their order: their own list, else their role's.
pub async fn kinds_for(conn: &mut SqliteConnection, user: &AuthenticatedUser) -> Result<Vec<String>, sqlx::Error> {
    let own: Vec<String> = query_scalar("SELECT kind FROM worker_task_kinds WHERE user_id = ? ORDER BY rank, kind").bind(user.user_id).fetch_all(&mut *conn).await?;
    Ok(if own.is_empty() { order_for(&user.role).iter().map(|k| k.to_string()).collect() } else { own })
}

/// Where the user last finished a task that had a location: its region and floor position.
async fn last_place(conn: &mut SqliteConnection, user_id: i64) -> Result<(Option<String>, Option<i64>, Option<i64>), sqlx::Error> {
    let place: Option<(Option<String>, Option<i64>, Option<i64>)> = query_as(
        "SELECT s.storage_region, COALESCE(s.access_x, s.pos_x), COALESCE(s.access_y, s.pos_y)
         FROM work_task_events e JOIN work_tasks t ON t.id = e.task_id
         JOIN storage_space s ON s.id = CASE WHEN t.kind IN ('PUTAWAY', 'MOVE', 'REPLENISH') THEN t.to_storage_id ELSE t.from_storage_id END
         WHERE e.user_id = ? AND e.event = 'DONE' ORDER BY e.at DESC, e.id DESC LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(place.unwrap_or((None, None, None)))
}

/// The user's next task: one already theirs (not held), or else the best open one they may do,
/// claimed for them with a conditional update (with the rest of its BATCH group), so no two
/// workers get the same task. Returns its id (the group's lead's).
///
/// The best: most urgent priority; then late work, the latest first; then the kind in the
/// worker's order; then the soonest due; then near where they last finished a task (the same
/// region, then the shortest distance on the floor); then walk order. Held tasks, tasks the user
/// skipped in the last `skip_minutes`, those outside their zones (or `zone`), moves to a location
/// on hold (they wait for its release), counts not yet due
/// and the open picks of CLUSTER waves (handed out by starting a cluster) are passed over.
pub async fn next_task(
    conn: &mut SqliteConnection,
    user: &AuthenticatedUser,
    warehouse_id: i64,
    kinds: Option<&[String]>,
    zone: Option<&str>,
    skip_minutes: i64,
) -> FlowResult<Option<i64>> {
    let mut allowed: Vec<String> = kinds_for(conn, user).await?.into_iter().filter(|k| kinds.is_none_or(|ks| ks.iter().any(|x| x == k))).collect();
    // Yard moves go to whoever asks for them (the jockey's handheld), not by role (§19.3)
    if kinds.is_some_and(|ks| ks.iter().any(|k| k == kind::YARD_MOVE)) && !allowed.iter().any(|k| k == kind::YARD_MOVE) {
        allowed.push(kind::YARD_MOVE.to_string());
    }
    if allowed.is_empty() {
        return Ok(None);
    }
    let allowed = allowed.join(",");
    let mine: Vec<(i64, String, Option<String>, Option<String>)> = query_as(sql(format!(
        "SELECT COALESCE(t.group_id, t.id), t.status, t.zone, s.storage_region FROM work_tasks t
         LEFT JOIN storage_space s ON s.id = COALESCE(t.from_storage_id, t.to_storage_id)
         WHERE t.active AND t.warehouse_id = ? AND t.assigned_to = ? AND t.status IN ('ASSIGNED', 'IN_PROGRESS') AND NOT t.held
           AND instr(',' || ? || ',', ',' || t.kind || ',') > 0
         ORDER BY t.status <> 'IN_PROGRESS', t.priority, t.due_at IS NULL, t.due_at, t.id"
    )))
    .bind(warehouse_id)
    .bind(user.user_id)
    .bind(&allowed)
    .fetch_all(&mut *conn)
    .await?;
    for (id, status, task_zone, region) in mine {
        // A task the queue claimed for them outside the zone they now chose, not yet started,
        // goes back to the queue (KI-118); one a supervisor gave them stays theirs.
        let elsewhere = zone.is_some_and(|z| task_zone.as_deref().or(region.as_deref()).is_some_and(|r| r != z));
        if !(elsewhere && status == task_status::ASSIGNED && claimed_by_queue(conn, id, user.user_id).await?) {
            return Ok(Some(id));
        }
        query(
            "UPDATE work_tasks SET status = 'OPEN', assigned_to = NULL, claimed_at = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP
             WHERE (id = ? OR group_id = ?) AND status = 'ASSIGNED' AND assigned_to = ?",
        )
        .bind(user.user_id)
        .bind(id)
        .bind(id)
        .bind(user.user_id)
        .execute(&mut *conn)
        .await?;
        record(conn, id, event::REASSIGNED, user.user_id, Some(format!("Back to the queue: outside zone {}", zone.unwrap_or_default()))).await?;
    }

    let zones: Vec<String> = query_scalar("SELECT region FROM worker_zones WHERE user_id = ?").bind(user.user_id).fetch_all(&mut *conn).await?;
    let (region, x, y) = last_place(conn, user.user_id).await?;
    let open: Vec<i64> = query_scalar(sql(format!(
        "SELECT COALESCE(t.group_id, t.id) FROM work_tasks t LEFT JOIN storage_space s ON s.id = COALESCE(t.from_storage_id, t.to_storage_id)
         WHERE t.active AND t.warehouse_id = ? AND t.status = 'OPEN' AND NOT t.held
           AND instr(',' || ? || ',', ',' || t.kind || ',') > 0
           AND (? = '' OR t.zone IS NULL OR instr(',' || ? || ',', ',' || t.zone || ',') > 0)
           AND (? IS NULL OR s.storage_region = ?)
           AND NOT (t.kind = 'COUNT' AND date(t.due_at, '-1 day') > date('now'))
           AND NOT EXISTS (SELECT 1 FROM waves w WHERE w.id = t.wave_id AND w.strategy = 'CLUSTER')
           AND NOT (t.kind IN ('MOVE', 'REPLENISH') AND EXISTS (SELECT 1 FROM inventory_holds h JOIN storage_space d ON d.id = h.scope_id
                WHERE h.scope_type = 'LOCATION' AND h.scope_id = t.to_storage_id AND h.status = 'ACTIVE' AND h.active AND COALESCE(d.space_type, '') <> 'QUARANTINE'))
           AND NOT EXISTS (SELECT 1 FROM work_task_events e WHERE e.task_id = COALESCE(t.group_id, t.id) AND e.user_id = ? AND e.event = 'SKIPPED'
                AND e.at > datetime('now', '-' || ? || ' minutes'))
         ORDER BY t.priority,
            (t.due_at IS NOT NULL AND t.due_at < datetime('now')) DESC, CASE WHEN t.due_at < datetime('now') THEN t.due_at END,
            instr(',' || ? || ',', ',' || t.kind || ','),
            t.due_at IS NULL, t.due_at,
            (? IS NOT NULL AND s.storage_region = ?) DESC,
            CASE WHEN ? IS NULL OR s.pos_x IS NULL THEN 0 ELSE ABS(COALESCE(s.access_x, s.pos_x) - ?) + ABS(COALESCE(s.access_y, s.pos_y) - ?) END,
            COALESCE(s.storage_region, ''), s.pick_sequence IS NULL, s.pick_sequence, s.name, t.id
         LIMIT 50"
    )))
    .bind(warehouse_id)
    .bind(&allowed)
    .bind(zones.join(","))
    .bind(zones.join(","))
    .bind(zone)
    .bind(zone)
    .bind(user.user_id)
    .bind(skip_minutes)
    .bind(&allowed)
    .bind(&region)
    .bind(&region)
    .bind(x)
    .bind(x)
    .bind(y)
    .fetch_all(&mut *conn)
    .await?;
    for id in open {
        // Someone else may have claimed it since the read: only OPEN tasks are taken.
        let claimed = query(
            "UPDATE work_tasks SET status = 'ASSIGNED', assigned_to = ?, claimed_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
             WHERE (id = ? OR group_id = ?) AND status = 'OPEN' AND NOT held AND active",
        )
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
        if claimed.rows_affected() > 0 {
            record(conn, id, event::CLAIMED, user.user_id, None).await?;
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Whether the task's latest event is the queue claiming it for the user (not a supervisor's
/// assignment).
async fn claimed_by_queue(conn: &mut SqliteConnection, task_id: i64, user_id: i64) -> Result<bool, sqlx::Error> {
    let last: Option<(String, Option<i64>)> = query_as("SELECT event, user_id FROM work_task_events WHERE task_id = ? ORDER BY id DESC LIMIT 1")
        .bind(task_id)
        .fetch_optional(&mut *conn)
        .await?;
    Ok(last.is_some_and(|(e, u)| e == event::CLAIMED && u == Some(user_id)))
}

// ------------------------------------------------------------------------------ changing

/// The task, checked to be live.
async fn live(conn: &mut SqliteConnection, id: i64) -> FlowResult<Task> {
    let task = find_task(conn, id).await?;
    if !task_status::LIVE.contains(&task.status.as_str()) {
        return Err(FlowError::Conflict(format!("Task {id} is {}", task.status)));
    }
    Ok(task)
}

fn not_theirs(task: &Task, user_id: i64) -> Option<FlowError> {
    task.assigned_to.filter(|a| *a != user_id).map(|_| {
        FlowError::Conflict(format!("Task {} is assigned to {}", task.id, task.assigned_to_name.clone().unwrap_or_else(|| "someone else".to_string())))
    })
}

/// Starts (or resumes) a task: it is the caller's and IN_PROGRESS.
pub async fn start(conn: &mut SqliteConnection, id: i64, user: &AuthenticatedUser) -> FlowResult<Task> {
    let task = live(conn, id).await?;
    if let Some(e) = not_theirs(&task, user.user_id) {
        return Err(e);
    }
    if task.held {
        return Err(FlowError::Conflict(format!("Task {id} is held by a supervisor")));
    }
    if task.status == task_status::IN_PROGRESS {
        return Ok(task);
    }
    query("UPDATE work_tasks SET status = 'IN_PROGRESS', assigned_to = ?, claimed_at = COALESCE(claimed_at, CURRENT_TIMESTAMP),
            started_at = COALESCE(started_at, CURRENT_TIMESTAMP), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    record(conn, id, if task.started_at.is_some() { event::RESUMED } else { event::STARTED }, user.user_id, None).await?;
    // Starting a task ends indirect work and closes an idle exception (§21.2).
    crate::labor::service::back_at_work(conn, user.user_id, None).await?;
    find_task(conn, id).await
}

/// Pauses the caller's task: it stays theirs, ASSIGNED.
pub async fn pause(conn: &mut SqliteConnection, id: i64, user: &AuthenticatedUser) -> FlowResult<Task> {
    let task = live(conn, id).await?;
    if task.status != task_status::IN_PROGRESS || task.assigned_to != Some(user.user_id) {
        return Err(FlowError::Conflict(format!("Task {id} isn't in progress for you")));
    }
    query("UPDATE work_tasks SET status = 'ASSIGNED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    record(conn, id, event::PAUSED, user.user_id, None).await?;
    find_task(conn, id).await
}

/// Hands the caller's task (and the rest of its BATCH group) back to the queue for others; the
/// caller isn't given it again for `task_skip_minutes`. A CLUSTER pick can't be skipped: its
/// order's tote is on the caller's cart.
pub async fn skip(conn: &mut SqliteConnection, id: i64, user: &AuthenticatedUser) -> FlowResult<Task> {
    let task = live(conn, id).await?;
    if task.assigned_to.is_some() {
        if let Some(e) = not_theirs(&task, user.user_id) {
            return Err(e);
        }
    }
    if let Some(tote) = &task.tote_scan_code {
        return Err(FlowError::Conflict(format!("Task {id} goes into tote {tote} on your cart; pick it, or report it short")));
    }
    let lead = task.group_id.unwrap_or(id);
    query("UPDATE work_tasks SET status = 'OPEN', assigned_to = NULL, claimed_at = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE (id = ? OR group_id = ?) AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')")
        .bind(user.user_id)
        .bind(lead)
        .bind(lead)
        .execute(&mut *conn)
        .await?;
    record(conn, lead, event::SKIPPED, user.user_id, None).await?;
    find_task(conn, id).await
}

/// Gives a live task to a user, or back to the queue with `None`.
pub async fn assign(conn: &mut SqliteConnection, id: i64, to: Option<i64>, by: i64) -> FlowResult<Task> {
    let task = live(conn, id).await?;
    let name = match to {
        Some(user_id) => {
            let name: Option<String> = query_scalar("SELECT first_name || ' ' || last_name FROM users WHERE id = ? AND active").bind(user_id).fetch_optional(&mut *conn).await?;
            Some(name.ok_or_else(|| FlowError::Invalid(format!("Unknown user {user_id}")))?)
        }
        None => None,
    };
    let status = match (to, task.status.as_str()) {
        (None, _) => task_status::OPEN,
        (Some(_), task_status::IN_PROGRESS) if task.assigned_to == to => task_status::IN_PROGRESS,
        (Some(_), _) => task_status::ASSIGNED,
    };
    query("UPDATE work_tasks SET status = ?, assigned_to = ?, claimed_at = CASE WHEN ? IS NULL THEN NULL ELSE CURRENT_TIMESTAMP END,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(status)
        .bind(to)
        .bind(to)
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if task.assigned_to != to {
        record(conn, id, event::REASSIGNED, by, Some(name.map(|n| format!("To {n}")).unwrap_or_else(|| "Back to the queue".to_string()))).await?;
    }
    find_task(conn, id).await
}

pub async fn set_priority(conn: &mut SqliteConnection, id: i64, priority: i64, by: i64) -> FlowResult<Task> {
    if !(1..=5).contains(&priority) {
        return Err(FlowError::Invalid(format!("The priority must be 1 to 5: {priority}")));
    }
    let task = live(conn, id).await?;
    query("UPDATE work_tasks SET priority = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(priority)
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if task.priority != priority {
        record(conn, id, event::REPRIORITIZED, by, Some(format!("{} to {priority}", task.priority))).await?;
    }
    find_task(conn, id).await
}

/// Holds a task (it isn't handed out) or releases it. A task in progress can't be held.
pub async fn set_held(conn: &mut SqliteConnection, id: i64, held: bool, by: i64) -> FlowResult<Task> {
    let task = live(conn, id).await?;
    if held && task.status == task_status::IN_PROGRESS {
        return Err(FlowError::Conflict(format!("Task {id} is in progress; give it back to the queue first")));
    }
    if task.held != held {
        query("UPDATE work_tasks SET held = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(held)
            .bind(by)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        record(conn, id, if held { event::HELD } else { event::RELEASED }, by, None).await?;
    }
    find_task(conn, id).await
}

/// Cancels a task. Moves and replenishments are cancelled; a count is cancelled with its task.
/// Picks, receiving and putting away follow their cause, so they can't be cancelled here.
pub async fn cancel(conn: &mut SqliteConnection, id: i64, by: i64) -> FlowResult<Task> {
    let task = live(conn, id).await?;
    match task.kind.as_str() {
        kind::MOVE | kind::REPLENISH => {
            crate::moves::service::cancel_task(conn, id, by).await?;
        }
        kind::COUNT => {
            query("UPDATE cycle_counts SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'PENDING'")
                .bind(by)
                .bind(task.cycle_count_id)
                .execute(&mut *conn)
                .await?;
            sync_floor_tasks(conn, Some(task.warehouse_id), by).await?;
        }
        kind::YARD_MOVE => {
            query("UPDATE work_tasks SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(by)
                .bind(id)
                .execute(&mut *conn)
                .await?;
        }
        kind::PICK => return Err(FlowError::Invalid("A pick task follows its pick: cancel the pick on its load, or hold the task".to_string())),
        _ => return Err(FlowError::Invalid(format!("A {} task ends when the pallet is {}; hold it to keep it from being handed out",
            task.kind.to_lowercase(), if task.kind == kind::RECEIVE { "received" } else { "put away" }))),
    }
    find_task(conn, id).await
}

/// One action on several tasks (`PUT /tasks/bulk`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BulkTasksDto {
    pub ids: Vec<i64>,
    /// ASSIGN (with `userId`, or none for the queue), PRIORITY (with `priority`), HOLD or RELEASE
    pub action: String,
    #[serde(default)]
    pub user_id: Option<i64>,
    #[serde(default)]
    pub priority: Option<i64>,
}

/// Does the action on every task, all or nothing.
pub async fn bulk(conn: &mut SqliteConnection, dto: &BulkTasksDto, by: i64) -> FlowResult<Vec<Task>> {
    if dto.ids.is_empty() || dto.ids.len() > 500 {
        return Err(FlowError::Invalid("Give 1 to 500 task ids".to_string()));
    }
    let mut out = Vec::with_capacity(dto.ids.len());
    for id in &dto.ids {
        out.push(match dto.action.trim().to_uppercase().as_str() {
            "ASSIGN" => assign(conn, *id, dto.user_id, by).await?,
            "PRIORITY" => set_priority(conn, *id, dto.priority.ok_or_else(|| FlowError::Invalid("Give the priority".to_string()))?, by).await?,
            "HOLD" => set_held(conn, *id, true, by).await?,
            "RELEASE" => set_held(conn, *id, false, by).await?,
            other => return Err(FlowError::Invalid(format!("action must be ASSIGN, PRIORITY, HOLD or RELEASE: {other}"))),
        });
    }
    Ok(out)
}

// ------------------------------------------------------------------------------ workers

/// Someone who does floor work, and what they are doing.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FloorWorker {
    pub id: i64,
    pub name: String,
    pub role: String,
    /// Clocked in now
    pub clocked_in: bool,
    /// The task in progress, if any
    pub current_task_id: Option<i64>,
    pub current_kind: Option<String>,
    pub current_title: Option<String>,
    /// When they started (or resumed) it
    pub current_since: Option<DateTime<Utc>>,
    /// Tasks claimed or assigned to them, not yet started
    pub queued: i64,
    /// The kinds they may be given, in their order
    #[sqlx(skip)]
    pub kinds: Vec<String>,
    /// The regions they work; empty: all
    #[sqlx(skip)]
    pub zones: Vec<String>,
}

/// Active users who can do floor work (a role with FLOOR_WORK, or a worker record), those
/// clocked in first, with their current task in the warehouse.
pub async fn find_workers(conn: &mut SqliteConnection, warehouse_id: Option<i64>) -> FlowResult<Vec<FloorWorker>> {
    use crate::auth::rbac::{Permission, ROLES};
    let roles = ROLES.iter().filter(|(_, _, p)| p.contains(&Permission::FloorWork)).map(|(r, _, _)| format!("'{r}'")).collect::<Vec<_>>().join(", ");
    let mut workers: Vec<FloorWorker> = query_as(sql(format!(
        "SELECT u.id, u.first_name || ' ' || u.last_name AS name, u.role,
            EXISTS (SELECT 1 FROM timeclock c WHERE c.user_id = u.id AND c.clock_out IS NULL) AS clocked_in,
            cur.id AS current_task_id, cur.kind AS current_kind, NULL AS current_title,
            (SELECT MAX(e.at) FROM work_task_events e WHERE e.task_id = cur.id AND e.event IN ('STARTED', 'RESUMED')) AS current_since,
            (SELECT COUNT(*) FROM work_tasks q WHERE q.assigned_to = u.id AND q.active AND q.status = 'ASSIGNED' AND (? IS NULL OR q.warehouse_id = ?)) AS queued
         FROM users u
         LEFT JOIN work_tasks cur ON cur.id = (SELECT t.id FROM work_tasks t WHERE t.assigned_to = u.id AND t.active AND t.status = 'IN_PROGRESS'
             AND (? IS NULL OR t.warehouse_id = ?) ORDER BY t.started_at DESC LIMIT 1)
         WHERE u.active AND (u.role IN ({roles}) OR EXISTS (SELECT 1 FROM workers w WHERE w.user_id = u.id AND w.active))
         ORDER BY clocked_in DESC, u.first_name, u.last_name"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    for w in workers.iter_mut() {
        if let Some(id) = w.current_task_id {
            let t = find_task(conn, id).await?;
            w.current_since = w.current_since.or(t.started_at);
            w.current_title = Some(t.title);
        }
        let user = AuthenticatedUser { user_id: w.id, role: w.role.clone(), api_key_id: None };
        w.kinds = kinds_for(conn, &user).await?;
        w.zones = query_scalar("SELECT region FROM worker_zones WHERE user_id = ? ORDER BY region").bind(w.id).fetch_all(&mut *conn).await?;
    }
    Ok(workers)
}

/// What a worker may be given (`PUT /tasks/workers/{id}`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkerTasksDto {
    /// The kinds, in the order they get them; empty: by their role
    #[serde(default)]
    pub kinds: Vec<String>,
    /// The storage regions they work; empty: all
    #[serde(default)]
    pub zones: Vec<String>,
}

pub async fn set_worker(conn: &mut SqliteConnection, user_id: i64, dto: &WorkerTasksDto) -> FlowResult<()> {
    let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = ? AND active)").bind(user_id).fetch_one(&mut *conn).await?;
    if !exists {
        return Err(FlowError::NotFound(format!("User {user_id}")));
    }
    let kinds: Vec<String> = dto.kinds.iter().map(|k| k.trim().to_uppercase()).collect();
    if let Some(bad) = kinds.iter().find(|k| !kind::ALL.contains(&k.as_str())) {
        return Err(FlowError::Invalid(format!("Unknown task kind {bad}; use {}", kind::ALL.join(", "))));
    }
    query("DELETE FROM worker_task_kinds WHERE user_id = ?").bind(user_id).execute(&mut *conn).await?;
    query("DELETE FROM worker_zones WHERE user_id = ?").bind(user_id).execute(&mut *conn).await?;
    for (rank, k) in kinds.iter().enumerate() {
        query("INSERT OR IGNORE INTO worker_task_kinds (user_id, kind, rank) VALUES (?, ?, ?)").bind(user_id).bind(k).bind(rank as i64).execute(&mut *conn).await?;
    }
    for z in dto.zones.iter().map(|z| z.trim()).filter(|z| !z.is_empty()) {
        query("INSERT OR IGNORE INTO worker_zones (user_id, region) VALUES (?, ?)").bind(user_id).bind(z).execute(&mut *conn).await?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------ stalled tasks

/// A task held up: in progress, or paused and still the worker's.
pub struct Stalled {
    pub id: i64,
    pub warehouse_id: i64,
    pub title: String,
    pub who: String,
    pub minutes: i64,
    /// Paused (and still claimed) rather than in progress (KI-95)
    pub paused: bool,
}

/// Tasks in progress longer than `task_stalled_minutes` since they were started or resumed, and
/// tasks paused that long and still claimed (KI-95: a worker who pauses and walks away holds the
/// task until someone notices).
pub async fn stalled(conn: &mut SqliteConnection, minutes_for: impl Fn(i64) -> i64) -> Result<Vec<Stalled>, sqlx::Error> {
    let paused_minutes = crate::sql::minutes_between("p.at", crate::sql::NOW);
    let rows: Vec<(i64, i64, String, i64, bool)> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT t.id, t.warehouse_id, COALESCE(u.first_name || ' ' || u.last_name, 'someone'),
            CAST((julianday('now') - julianday(COALESCE((SELECT MAX(e.at) FROM work_task_events e WHERE e.task_id = t.id AND e.event IN ('STARTED', 'RESUMED')),
                t.started_at, t.updated_at))) * 1440 AS INTEGER), 0
         FROM work_tasks t LEFT JOIN users u ON u.id = t.assigned_to
         WHERE t.active AND t.status = 'IN_PROGRESS'
         UNION ALL
         SELECT t.id, t.warehouse_id, COALESCE(u.first_name || ' ' || u.last_name, 'someone'),
            {paused_minutes}, 1
         FROM work_tasks t
         JOIN work_task_events p ON p.id = (SELECT e.id FROM work_task_events e WHERE e.task_id = t.id ORDER BY e.at DESC, e.id DESC LIMIT 1)
         LEFT JOIN users u ON u.id = t.assigned_to
         WHERE t.active AND t.status = 'ASSIGNED' AND t.assigned_to IS NOT NULL AND p.event = 'PAUSED'"
    )))
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::new();
    for (id, warehouse_id, who, minutes, paused) in rows {
        if minutes > minutes_for(warehouse_id) {
            let title = find_task(conn, id).await.map(|t| t.title).unwrap_or_else(|_| format!("Task {id}"));
            out.push(Stalled { id, warehouse_id, title, who, minutes, paused });
        }
    }
    Ok(out)
}
