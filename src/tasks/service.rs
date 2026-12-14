//! Floor work as stored tasks (agent_docs/design.md §17.3). Only PICK tasks so far: one per
//! pick, created when the pick is allocated and closed when it is made or cancelled.
//!
//! Pickers get their next task from `GET /mobile/tasks/next`, which claims it with a conditional
//! update so two pickers never get the same one. Confirming checks the scans (location, then
//! item, lot or GTIN) and runs the normal pick confirmation. A short pick confirms what was
//! found, allocates the rest from other lots and raises a SHORT_PICK exception.

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::inventory::uom;
use crate::picking::{Allocation, Pick};

pub mod task_status {
    pub const OPEN: &str = "OPEN";
    pub const ASSIGNED: &str = "ASSIGNED";
    pub const IN_PROGRESS: &str = "IN_PROGRESS";
    pub const DONE: &str = "DONE";
    pub const SHORT: &str = "SHORT";
    pub const CANCELLED: &str = "CANCELLED";
    pub const ALL: [&str; 6] = [OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT, CANCELLED];
    /// Still to be done
    pub const LIVE: [&str; 3] = [OPEN, ASSIGNED, IN_PROGRESS];
}

/// Creates a task for every pending pick without one, and closes the live tasks whose pick was
/// made (DONE) or cancelled (CANCELLED). Call in the same transaction as any change to picks.
pub async fn sync_pick_tasks(conn: &mut SqliteConnection, user_id: i64) -> Result<(), sqlx::Error> {
    query(
        "INSERT INTO work_tasks (warehouse_id, kind, status, pick_id, lot_id, load_id, order_id, wave_id, priority, from_storage_id, created_by, updated_by)
         SELECT l.warehouse_id, 'PICK', 'OPEN', p.id, p.lot_id, p.load_id, ol.order_id,
                (SELECT w.id FROM wave_orders wo JOIN waves w ON w.id = wo.wave_id
                 WHERE wo.order_id = ol.order_id AND w.status IN ('RELEASED', 'PICKING') AND w.active ORDER BY w.id DESC LIMIT 1),
                COALESCE((SELECT o.priority FROM orders o WHERE o.id = ol.order_id), 3),
                lo.storage_id, ?, ?
         FROM picks p JOIN loads l ON l.id = p.load_id JOIN lots lo ON lo.id = p.lot_id LEFT JOIN order_lines ol ON ol.id = p.order_line_id
         WHERE p.status = 'PENDING' AND p.active
           AND NOT EXISTS (SELECT 1 FROM work_tasks t WHERE t.pick_id = p.id AND t.kind = 'PICK' AND t.active)",
    )
    .bind(user_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    query(
        "UPDATE work_tasks SET
            status = CASE (SELECT p.status FROM picks p WHERE p.id = work_tasks.pick_id) WHEN 'PICKED' THEN 'DONE' ELSE 'CANCELLED' END,
            finished_at = COALESCE(finished_at, CURRENT_TIMESTAMP), updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'PICK' AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')
           AND (SELECT p.status FROM picks p WHERE p.id = work_tasks.pick_id) <> 'PENDING'",
    )
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    // A new task of an order already in someone's cluster goes into that picker's tote.
    query(
        "UPDATE work_tasks SET
            tote_scan_code = (SELECT t2.tote_scan_code FROM work_tasks t2 WHERE t2.wave_id = work_tasks.wave_id AND t2.order_id = work_tasks.order_id
                AND t2.tote_scan_code IS NOT NULL AND t2.id <> work_tasks.id ORDER BY t2.id DESC LIMIT 1),
            assigned_to = (SELECT t2.assigned_to FROM work_tasks t2 WHERE t2.wave_id = work_tasks.wave_id AND t2.order_id = work_tasks.order_id
                AND t2.tote_scan_code IS NOT NULL AND t2.id <> work_tasks.id ORDER BY t2.id DESC LIMIT 1),
            status = 'ASSIGNED'
         WHERE kind = 'PICK' AND active AND status = 'OPEN' AND tote_scan_code IS NULL AND wave_id IS NOT NULL
           AND EXISTS (SELECT 1 FROM work_tasks t2 WHERE t2.wave_id = work_tasks.wave_id AND t2.order_id = work_tasks.order_id
                AND t2.tote_scan_code IS NOT NULL AND t2.id <> work_tasks.id)",
    )
    .execute(&mut *conn)
    .await?;
    crate::waves::service::refresh_waves(conn).await?;
    Ok(())
}

// ------------------------------------------------------------------------------ reading

/// A pick task with everything a picker needs to see.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PickTask {
    pub id: i64,
    pub warehouse_id: i64,
    /// OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
    pub status: String,
    /// 1 (most urgent) to 5
    pub priority: i64,
    pub pick_id: i64,
    pub load_id: i64,
    pub load_reference: Option<String>,
    pub load_expected: Option<chrono::DateTime<chrono::Utc>>,
    /// The order the pick is for, if any
    pub order_number: Option<String>,
    pub sku: String,
    pub item_name: Option<String>,
    /// NONE, OUTBOUND or FULL: scan one serial per unit when not NONE (design.md §16.8)
    pub serial_tracking: Option<String>,
    /// Base units to pick
    pub qty: i64,
    pub lot_id: i64,
    /// The lot's own code, when it has one
    pub lot_scan_code: Option<String>,
    pub best_by: Option<chrono::DateTime<chrono::Utc>>,
    /// Where to pick from: a storage location, or (for stock not yet put away) the pallet
    pub storage_id: Option<i64>,
    pub storage_name: Option<String>,
    pub storage_scan_code: Option<String>,
    pub storage_region: Option<String>,
    /// The pallet the lot is on
    pub pallet_scan_code: Option<String>,
    pub assigned_to: Option<i64>,
    pub assigned_to_name: Option<String>,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    pub finished_at: Option<chrono::DateTime<chrono::Utc>>,
    pub short_qty: Option<i64>,
    pub short_reason: Option<String>,
    pub order_id: Option<i64>,
    /// The wave the task was released in (design.md §17.6)
    pub wave_id: Option<i64>,
    pub wave_name: Option<String>,
    /// DISCRETE, BATCH, CLUSTER or ZONE
    pub wave_strategy: Option<String>,
    /// BATCH: the tasks picked together share the lead task's id
    pub group_id: Option<i64>,
    /// BATCH: the total to pick for the group, and how many orders it is for
    pub group_qty: Option<i64>,
    pub group_orders: Option<i64>,
    /// CLUSTER: the tote this order's picks go into
    pub tote_scan_code: Option<String>,
    /// The quantity in the item's units, e.g. "1 PL + 2 CS"
    #[sqlx(skip)]
    #[serde(default)]
    pub qty_display: Option<String>,
}

const TASK_SELECT: &str = "SELECT t.id, t.warehouse_id, t.status, t.priority, t.pick_id, t.load_id,
        ld.reference_number AS load_reference, ld.expected_delivery AS load_expected, o.order_number,
        lo.sku, i.name AS item_name, i.serial_tracking, p.qty, p.lot_id, lo.scan_code AS lot_scan_code, lo.item_best_by_date AS best_by,
        ss.id AS storage_id, ss.name AS storage_name, ss.scan_code AS storage_scan_code, ss.storage_region,
        pa.scan_code AS pallet_scan_code, t.assigned_to,
        CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS assigned_to_name,
        t.started_at, t.finished_at, t.short_qty, t.short_reason, t.order_id, t.wave_id, w.name AS wave_name, w.strategy AS wave_strategy,
        t.group_id,
        CASE WHEN t.group_id IS NULL THEN NULL ELSE (SELECT SUM(p2.qty) FROM work_tasks t2 JOIN picks p2 ON p2.id = t2.pick_id
            WHERE t2.group_id = t.group_id AND t2.active AND t2.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) END AS group_qty,
        CASE WHEN t.group_id IS NULL THEN NULL ELSE (SELECT COUNT(DISTINCT t2.order_id) FROM work_tasks t2
            WHERE t2.group_id = t.group_id AND t2.active AND t2.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) END AS group_orders,
        t.tote_scan_code
    FROM work_tasks t
    JOIN picks p ON p.id = t.pick_id
    JOIN lots lo ON lo.id = p.lot_id
    JOIN loads ld ON ld.id = t.load_id
    LEFT JOIN items i ON i.sku = lo.sku
    LEFT JOIN storage_space ss ON ss.id = COALESCE(lo.storage_id, t.from_storage_id)
    LEFT JOIN pallets pa ON pa.id = lo.pallet_id
    LEFT JOIN order_lines ol ON ol.id = p.order_line_id
    LEFT JOIN orders o ON o.id = ol.order_id
    LEFT JOIN users u ON u.id = t.assigned_to
    LEFT JOIN waves w ON w.id = t.wave_id
    WHERE t.kind = 'PICK' AND t.active";

/// The order pickers work in: most urgent, then the load due first, then the walk (region,
/// the location's pick sequence, its name).
const WALK_ORDER: &str = "t.priority, datetime(ld.expected_delivery), COALESCE(ss.storage_region, ''),
    ss.pick_sequence IS NULL, ss.pick_sequence, ss.name, t.id";

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

async fn with_display(conn: &mut SqliteConnection, mut tasks: Vec<PickTask>) -> FlowResult<Vec<PickTask>> {
    let book = uom::units_for_skus(conn, tasks.iter().map(|t| t.sku.clone())).await?;
    for t in tasks.iter_mut() {
        t.qty_display = Some(uom::display(book.get(&t.sku).map(Vec::as_slice).unwrap_or(&[]), t.qty));
    }
    Ok(tasks)
}

#[derive(Debug, Clone, Default)]
pub struct TaskFilter {
    pub warehouse_id: i64,
    pub load_id: Option<i64>,
    pub statuses: Vec<String>,
    pub assigned_to: Option<i64>,
    pub wave_id: Option<i64>,
}

pub async fn find_tasks(conn: &mut SqliteConnection, filter: &TaskFilter) -> FlowResult<Vec<PickTask>> {
    let mut wheres = String::new();
    if filter.warehouse_id > 0 {
        wheres.push_str(&format!(" AND t.warehouse_id = {}", filter.warehouse_id));
    }
    if let Some(l) = filter.load_id {
        wheres.push_str(&format!(" AND t.load_id = {l}"));
    }
    if let Some(w) = filter.wave_id {
        wheres.push_str(&format!(" AND t.wave_id = {w}"));
    }
    if let Some(u) = filter.assigned_to {
        wheres.push_str(&format!(" AND t.assigned_to = {u}"));
    }
    if !filter.statuses.is_empty() {
        // Checked against task_status::ALL by the handler.
        let list = filter.statuses.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(", ");
        wheres.push_str(&format!(" AND t.status IN ({list})"));
    }
    let tasks = query_as(sql(format!("{TASK_SELECT}{wheres} ORDER BY t.status NOT IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS'), {WALK_ORDER} LIMIT 500")))
        .fetch_all(&mut *conn)
        .await?;
    with_display(conn, tasks).await
}

pub async fn find_task(conn: &mut SqliteConnection, id: i64) -> FlowResult<PickTask> {
    let task: Option<PickTask> = query_as(sql(format!("{TASK_SELECT} AND t.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    let task = task.ok_or_else(|| FlowError::NotFound(format!("Pick task {id}")))?;
    Ok(with_display(conn, vec![task]).await?.remove(0))
}

// ------------------------------------------------------------------------------ claiming

/// The picker's next task: one already assigned to them, or else the first open one in walk
/// order, claimed for them (with the rest of its BATCH group). Tasks in `skip` (by their key:
/// the group's lead task, or the task) are passed over, and handed back to the queue if they
/// were only assigned. With `zone`, only open tasks in that storage region are claimed. Open
/// tasks of CLUSTER waves are handed out only by [`crate::waves::service::start_cluster`].
/// Returns the task id (the lead's, for a group).
pub async fn next_pick_task(conn: &mut SqliteConnection, user_id: i64, warehouse_id: i64, skip: &[i64], zone: Option<&str>) -> FlowResult<Option<i64>> {
    let skipped = format!(",{},", skip.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(","));
    query("UPDATE work_tasks SET status = 'OPEN', assigned_to = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE kind = 'PICK' AND active AND status = 'ASSIGNED' AND assigned_to = ? AND tote_scan_code IS NULL
          AND instr(?, ',' || COALESCE(group_id, id) || ',') > 0")
        .bind(user_id)
        .bind(user_id)
        .bind(&skipped)
        .execute(&mut *conn)
        .await?;

    let candidates = |mine: bool| {
        format!(
            "SELECT COALESCE(t.group_id, t.id) FROM work_tasks t JOIN loads ld ON ld.id = t.load_id LEFT JOIN storage_space ss ON ss.id = t.from_storage_id
             WHERE t.kind = 'PICK' AND t.active AND t.warehouse_id = ? AND instr(?, ',' || COALESCE(t.group_id, t.id) || ',') = 0 AND {}
             ORDER BY {WALK_ORDER} LIMIT 50",
            if mine {
                "t.status IN ('ASSIGNED', 'IN_PROGRESS') AND t.assigned_to = ? AND ? IS NULL"
            } else {
                "t.status = 'OPEN' AND ? IS NOT NULL AND (? IS NULL OR ss.storage_region = ?)
                 AND NOT EXISTS (SELECT 1 FROM waves w WHERE w.id = t.wave_id AND w.strategy = 'CLUSTER')"
            }
        )
    };
    let mine: Option<i64> = query_scalar(sql(candidates(true)))
        .bind(warehouse_id)
        .bind(&skipped)
        .bind(user_id)
        .bind(None::<String>)
        .fetch_optional(&mut *conn)
        .await?;
    if mine.is_some() {
        return Ok(mine);
    }
    let open: Vec<i64> = query_scalar(sql(candidates(false)))
        .bind(warehouse_id)
        .bind(&skipped)
        .bind(user_id)
        .bind(zone)
        .bind(zone)
        .fetch_all(&mut *conn)
        .await?;
    for id in open {
        // Another picker may have claimed it since the read: only OPEN tasks are taken.
        let claimed = query("UPDATE work_tasks SET status = 'ASSIGNED', assigned_to = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
            WHERE (id = ? OR group_id = ?) AND status = 'OPEN'")
            .bind(user_id)
            .bind(user_id)
            .bind(id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        if claimed.rows_affected() > 0 {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// The task, checked to be live and not someone else's.
async fn live_task(conn: &mut SqliteConnection, id: i64, user: &AuthenticatedUser) -> FlowResult<PickTask> {
    let task = find_task(conn, id).await?;
    if !task_status::LIVE.contains(&task.status.as_str()) {
        return Err(FlowError::Conflict(format!("Pick task {id} is {}", task.status)));
    }
    if task.assigned_to.is_some_and(|a| a != user.user_id) {
        return Err(FlowError::Conflict(format!(
            "Pick task {id} is assigned to {}",
            task.assigned_to_name.clone().unwrap_or_else(|| "someone else".to_string())
        )));
    }
    Ok(task)
}

/// Starts a task: it is the caller's and IN_PROGRESS.
pub async fn start(conn: &mut SqliteConnection, id: i64, user: &AuthenticatedUser) -> FlowResult<PickTask> {
    live_task(conn, id, user).await?;
    query("UPDATE work_tasks SET status = 'IN_PROGRESS', assigned_to = ?, started_at = COALESCE(started_at, CURRENT_TIMESTAMP),
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    find_task(conn, id).await
}

// ------------------------------------------------------------------------------ doing

/// What the picker scanned.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmTaskDto {
    /// The location's scan code (or the pallet's, for stock not yet put away)
    pub location_scan: String,
    /// The SKU, a GTIN of the item, or the lot's code
    pub item_scan: String,
    /// Base units picked; must be the full quantity (use a short pick otherwise). Default: all.
    #[serde(default)]
    pub qty: Option<i64>,
    /// The outbound pallet or tote the pick goes onto
    pub to_scan_code: String,
    /// For a serialized item (design.md §16.8): one serial per unit
    #[serde(default)]
    pub serials: Vec<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Checks the location and item scans against the task.
async fn check_scans(conn: &mut SqliteConnection, task: &PickTask, location_scan: &str, item_scan: &str) -> FlowResult<()> {
    let expected = task.storage_scan_code.as_deref().or(task.pallet_scan_code.as_deref()).unwrap_or_default();
    if !same(location_scan, expected) {
        let place = match (&task.storage_name, &task.storage_scan_code) {
            (Some(name), Some(code)) => format!("{name} ({code})"),
            _ => format!("pallet {expected}"),
        };
        return Err(FlowError::Invalid(format!("Wrong location: you scanned {}; go to {place}", location_scan.trim())));
    }
    let scanned = item_scan.trim();
    if task.lot_scan_code.as_deref().is_some_and(|code| same(code, scanned)) || same(scanned, &task.sku) {
        return Ok(());
    }
    if let Some(found) = uom::find_gtin(conn, scanned).await? {
        return if found.sku == task.sku {
            Ok(())
        } else {
            Err(FlowError::Invalid(format!("Wrong item: {scanned} is {}; pick {}", found.sku, task.sku)))
        };
    }
    let lot_sku: Option<String> = query_scalar("SELECT sku FROM lots WHERE scan_code = ? AND active AND id <> ? LIMIT 1")
        .bind(scanned)
        .bind(task.lot_id)
        .fetch_optional(&mut *conn)
        .await?;
    match lot_sku {
        Some(sku) if sku == task.sku => Err(FlowError::Invalid(format!(
            "Wrong lot: you scanned lot {scanned}; pick lot {}",
            task.lot_scan_code.clone().unwrap_or_else(|| task.lot_id.to_string())
        ))),
        Some(sku) => Err(FlowError::Invalid(format!("Wrong item: lot {scanned} is {sku}; pick {}", task.sku))),
        None => Err(FlowError::Invalid(format!("Wrong item: {scanned} isn't {}, one of its GTINs or its lot", task.sku))),
    }
}

/// Confirms a task after checking the scans: the pick goes onto the scanned pallet or tote.
/// A BATCH task confirms every live task of its group (the quantity is the group's total); a
/// CLUSTER task must go into its order's tote. Returns the task and the picks made.
pub async fn confirm(conn: &mut SqliteConnection, id: i64, dto: &ConfirmTaskDto, user: &AuthenticatedUser) -> FlowResult<(PickTask, Vec<Pick>)> {
    let task = live_task(conn, id, user).await?;
    check_scans(conn, &task, &dto.location_scan, &dto.item_scan).await?;
    if let Some(tote) = task.tote_scan_code.as_deref().filter(|tote| !same(tote, &dto.to_scan_code)) {
        return Err(FlowError::Invalid(format!(
            "Wrong tote: you scanned {}; put order {}'s pick in tote {tote}",
            dto.to_scan_code.trim(),
            task.order_number.clone().unwrap_or_default()
        )));
    }
    let members: Vec<i64> = match task.group_id {
        Some(group) => query_scalar("SELECT id FROM work_tasks WHERE group_id = ? AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') ORDER BY id")
            .bind(group)
            .fetch_all(&mut *conn)
            .await?,
        None => vec![id],
    };
    let total = task.group_qty.unwrap_or(task.qty);
    if let Some(qty) = dto.qty.filter(|q| *q != total) {
        return Err(FlowError::Invalid(format!("Pick all {total} (you entered {qty}), or report a short pick")));
    }
    let mut picks = Vec::new();
    let mut serials = dto.serials.clone();
    for member in members {
        let t = live_task(conn, member, user).await?;
        query("UPDATE work_tasks SET assigned_to = ?, started_at = COALESCE(started_at, CURRENT_TIMESTAMP) WHERE id = ?")
            .bind(user.user_id)
            .bind(member)
            .execute(&mut *conn)
            .await?;
        picks.push(crate::picking::confirm_in(conn, t.load_id, t.pick_id, &dto.to_scan_code, &mut serials, user).await?);
    }
    crate::serials::service::refuse_leftovers(&serials)?;
    Ok((find_task(conn, id).await?, picks))
}

/// Less was found than the task asks for.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShortTaskDto {
    /// Base units found and picked (0 to one less than the task's quantity)
    pub qty: i64,
    /// Why (e.g. "Location empty", "Damaged")
    pub reason: String,
    /// Where the found quantity goes; needed when `qty` is above 0
    #[serde(default)]
    pub to_scan_code: Option<String>,
    /// The location's scan code, checked as for a confirm
    pub location_scan: String,
    /// Also schedule a count of the location today
    #[serde(default)]
    pub recount: bool,
    /// For a serialized item: the serials of the units found
    #[serde(default)]
    pub serials: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShortPickResult {
    pub task: PickTask,
    /// How much was found and picked
    pub found_qty: i64,
    /// How much was missing
    pub short_qty: i64,
    /// New picks (and tasks) for the missing quantity from other lots
    pub reallocated: Vec<Pick>,
    /// What still couldn't be allocated on the load
    pub still_short: i64,
}

/// Records a short pick: what was found is picked, the task is SHORT, and the rest is allocated
/// again from other lots (never the short one). The caller raises the exception.
pub async fn short(conn: &mut SqliteConnection, id: i64, dto: &ShortTaskDto, user: &AuthenticatedUser) -> FlowResult<ShortPickResult> {
    // A short pick is per order: a BATCH group comes apart, and its other tasks stay the picker's.
    let grouped: Option<i64> = query_scalar("SELECT group_id FROM work_tasks WHERE id = ?").bind(id).fetch_optional(&mut *conn).await?.flatten();
    if let Some(group) = grouped {
        query("UPDATE work_tasks SET group_id = NULL WHERE group_id = ?").bind(group).execute(&mut *conn).await?;
    }
    let task = live_task(conn, id, user).await?;
    let reason = dto.reason.trim();
    if reason.is_empty() || reason.chars().count() > 256 {
        return Err(FlowError::Invalid("Give a reason for the short pick (up to 256 characters)".to_string()));
    }
    if dto.qty < 0 || dto.qty >= task.qty {
        return Err(FlowError::Invalid(format!("A short pick finds 0 to {} of the {}", task.qty - 1, task.qty)));
    }
    let to_scan = dto.to_scan_code.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if dto.qty > 0 && to_scan.is_none() {
        return Err(FlowError::Invalid("Scan the pallet or tote the found quantity goes onto".to_string()));
    }
    // The item isn't checked: there may be nothing there to scan.
    let expected = task.storage_scan_code.as_deref().or(task.pallet_scan_code.as_deref()).unwrap_or_default();
    if !same(&dto.location_scan, expected) {
        return Err(FlowError::Invalid(format!("Wrong location: you scanned {}; the task is at {expected}", dto.location_scan.trim())));
    }

    let short_qty = task.qty - dto.qty;
    query("UPDATE work_tasks SET status = 'SHORT', short_qty = ?, short_reason = ?, assigned_to = ?,
            started_at = COALESCE(started_at, CURRENT_TIMESTAMP), finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?")
        .bind(short_qty)
        .bind(reason)
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if dto.qty > 0 {
        query("UPDATE picks SET qty = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(dto.qty)
            .bind(user.user_id)
            .bind(task.pick_id)
            .execute(&mut *conn)
            .await?;
        let mut serials = dto.serials.clone();
        crate::picking::confirm_in(conn, task.load_id, task.pick_id, to_scan.unwrap_or_default(), &mut serials, user).await?;
        crate::serials::service::refuse_leftovers(&serials)?;
    } else {
        query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(user.user_id)
            .bind(task.pick_id)
            .execute(&mut *conn)
            .await?;
    }
    // The face (if it is one) is refilled at once (design.md §16.6).
    let (warehouse_id, sku, storage_id): (i64, String, Option<i64>) =
        query_as("SELECT COALESCE(l.warehouse_id, 0), l.sku, t.from_storage_id FROM work_tasks t JOIN lots l ON l.id = ? WHERE t.id = ?")
            .bind(task.lot_id)
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
    if storage_id.is_some() {
        crate::replenishment::service::on_short(&mut *conn, warehouse_id, &sku, storage_id, user.user_id).await?;
    }
    let Allocation { picks, shortages } = crate::picking::allocate_in(conn, task.load_id, false, &[task.lot_id], None, user).await?;
    let line_id: i64 = query_scalar("SELECT load_line_id FROM picks WHERE id = ?").bind(task.pick_id).fetch_one(&mut *conn).await?;
    let still_short = shortages.iter().filter(|s| s.load_line_id == line_id).map(|s| s.qty).sum();
    Ok(ShortPickResult { task: find_task(conn, id).await?, found_qty: dto.qty, short_qty, reallocated: picks, still_short })
}

/// Someone who can be given pick tasks.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Picker {
    pub id: i64,
    pub name: String,
    /// Live pick tasks they have now
    pub open_tasks: i64,
}

/// Active users who can do floor work: a role with FLOOR_WORK, or a worker record.
pub async fn find_pickers(conn: &mut SqliteConnection) -> FlowResult<Vec<Picker>> {
    use crate::auth::rbac::{Permission, ROLES};
    let roles = ROLES.iter().filter(|(_, _, p)| p.contains(&Permission::FloorWork)).map(|(r, _, _)| format!("'{r}'")).collect::<Vec<_>>().join(", ");
    let pickers = query_as(sql(format!(
        "SELECT u.id, u.first_name || ' ' || u.last_name AS name,
            (SELECT COUNT(*) FROM work_tasks t WHERE t.assigned_to = u.id AND t.active AND t.status IN ('ASSIGNED', 'IN_PROGRESS')) AS open_tasks
         FROM users u WHERE u.active AND (u.role IN ({roles}) OR EXISTS (SELECT 1 FROM workers w WHERE w.user_id = u.id AND w.active))
         ORDER BY u.first_name, u.last_name"
    )))
    .fetch_all(&mut *conn)
    .await?;
    Ok(pickers)
}

/// Assigns a live task to a user (or back to the queue with `None`).
pub async fn assign(conn: &mut SqliteConnection, id: i64, to: Option<i64>, by: i64) -> FlowResult<PickTask> {
    let task = find_task(conn, id).await?;
    if !task_status::LIVE.contains(&task.status.as_str()) {
        return Err(FlowError::Conflict(format!("Pick task {id} is {}", task.status)));
    }
    if let Some(user_id) = to {
        let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = ? AND active)").bind(user_id).fetch_one(&mut *conn).await?;
        if !exists {
            return Err(FlowError::Invalid(format!("Unknown user {user_id}")));
        }
    }
    let status = match (to, task.status.as_str()) {
        (None, _) => task_status::OPEN,
        (Some(_), task_status::IN_PROGRESS) if task.assigned_to == to => task_status::IN_PROGRESS,
        (Some(_), _) => task_status::ASSIGNED,
    };
    query("UPDATE work_tasks SET status = ?, assigned_to = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(status)
        .bind(to)
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    find_task(conn, id).await
}

pub async fn set_priority(conn: &mut SqliteConnection, id: i64, priority: i64, by: i64) -> FlowResult<PickTask> {
    if !(1..=5).contains(&priority) {
        return Err(FlowError::Invalid(format!("The priority must be 1 to 5: {priority}")));
    }
    let changed = query("UPDATE work_tasks SET priority = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND kind = 'PICK' AND active")
        .bind(priority)
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(FlowError::NotFound(format!("Pick task {id}")));
    }
    find_task(conn, id).await
}
