//! Cross-docking (agent_docs/design.md §17.8): received stock that open orders need soon goes
//! from the inbound dock to a cross-dock lane and is picked from there, skipping storage.
//!
//! - A lane is a storage location with `space_type` CROSS_DOCK; normal putaway never suggests
//!   one.
//! - Demand is load lines of open shipping loads in the warehouse, for orders that aren't held,
//!   cancelled or shipped, with quantity not yet allocated, shipping within
//!   `cross_dock_window_hours` (the order's requested ship date, else the load's due time).
//! - Off unless `cross_dock_enabled` is `true` for the warehouse.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::inventory::ledger;
use crate::loads::lot_status;
use crate::orders::service::OrderChange;

use super::service::{item_needs, unfit_reason, StorageLocation, LOCATION_SELECT};

pub const LANE: &str = "CROSS_DOCK";
/// The `ref_type` of a MOVE task that takes stock no longer needed out of a lane (`ref_id` = the
/// cancelled pick). While OPEN it yields: the stock can still be allocated or moved by hand.
pub const TASK_REF: &str = "CROSS_DOCK";

/// Keeps one MOVE task for each cross-docked lot left in a lane without a pick (KI-77), sized to
/// what no pick or other move needs, and closes it once nothing is left to move. Nobody has to
/// wait for it: a task a person cancelled isn't made again until another pick of the lot is
/// cancelled. Called whenever picks change.
pub async fn clear_lanes(conn: &mut SqliteConnection, user_id: i64) -> Result<(), sqlx::Error> {
    const LIVE: &str = "('OPEN', 'ASSIGNED', 'IN_PROGRESS')";
    // Of lot `l`: not picked, not in another move, and not reported missing by a short pick
    let free = format!(
        "(CASE WHEN EXISTS (SELECT 1 FROM work_tasks w WHERE w.lot_id IS NULL AND w.pallet_id IS NOT NULL AND w.kind = 'MOVE' AND w.status IN {LIVE} AND w.active
                AND l.pallet_id IN (SELECT pt.pallet_id FROM pallet_tree_v pt WHERE pt.root_id = w.pallet_id)) THEN 0
          ELSE l.item_qty
            - COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.lot_id = l.id AND p.status = 'PENDING' AND p.active), 0)
            - COALESCE((SELECT SUM(w.qty) FROM work_tasks w WHERE w.lot_id = l.id AND w.kind IN ('MOVE', 'REPLENISH') AND w.status IN {LIVE} AND w.active
                AND NOT (w.status = 'OPEN' AND COALESCE(w.ref_type, '') = '{TASK_REF}')), 0)
            - COALESCE((SELECT SUM(w.short_qty) FROM work_tasks w WHERE w.lot_id = l.id AND w.status = 'SHORT' AND w.active
                AND NOT EXISTS (SELECT 1 FROM cycle_counts c WHERE c.storage_id = l.storage_id AND c.status = 'COUNTED' AND c.counted_at >= w.finished_at)), 0) END)"
    );
    let left = format!(
        "SELECT l.id AS lot_id, l.warehouse_id, l.storage_id, {free} AS qty,
            (SELECT MAX(p.id) FROM picks p WHERE p.lot_id = l.id AND p.status = 'CANCELLED') AS pick_id
         FROM lots l JOIN storage_space ss ON ss.id = l.storage_id
         WHERE ss.space_type = '{LANE}' AND l.status = 'STORED' AND l.active AND l.item_qty > 0
           AND EXISTS (SELECT 1 FROM cross_docks cd WHERE cd.lot_id = l.id)"
    );
    query(sqlx::AssertSqlSafe(format!(
        "UPDATE work_tasks SET qty = (SELECT x.qty FROM ({left}) x WHERE x.lot_id = work_tasks.lot_id), updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'MOVE' AND ref_type = '{TASK_REF}' AND status = 'OPEN' AND active
           AND EXISTS (SELECT 1 FROM ({left}) x WHERE x.lot_id = work_tasks.lot_id AND x.qty > 0 AND x.qty <> work_tasks.qty)"
    )))
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    query(sqlx::AssertSqlSafe(format!(
        "UPDATE work_tasks SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'MOVE' AND ref_type = '{TASK_REF}' AND status = 'OPEN' AND active
           AND NOT EXISTS (SELECT 1 FROM ({left}) x WHERE x.lot_id = work_tasks.lot_id AND x.qty > 0)"
    )))
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO work_tasks (warehouse_id, kind, status, lot_id, qty, from_storage_id, priority, ref_type, ref_id, note, created_by, updated_by)
         SELECT x.warehouse_id, 'MOVE', 'OPEN', x.lot_id, x.qty, x.storage_id, 2, '{TASK_REF}', x.pick_id, 'Put away from the cross-dock lane: its pick was cancelled', ?, ?
         FROM ({left}) x
         WHERE x.qty > 0 AND x.pick_id IS NOT NULL
           AND NOT EXISTS (SELECT 1 FROM work_tasks t WHERE t.lot_id = x.lot_id AND t.ref_type = '{TASK_REF}' AND t.active
                AND (t.status IN {LIVE} OR (t.status = 'CANCELLED' AND t.ref_id = x.pick_id)))"
    )))
    .bind(user_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// A part of a received lot that goes to a load line.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CrossDockMove {
    pub lot_id: i64,
    pub sku: String,
    pub qty: i64,
    pub load_id: i64,
    pub load_line_id: i64,
    pub load_reference: Option<String>,
    /// The outbound load's dock, if it has one
    pub dock_name: Option<String>,
    pub order_line_id: i64,
    pub order_number: String,
}

/// Where a received pallet's needed stock should go instead of storage.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CrossDockPlan {
    pub lane: StorageLocation,
    pub moves: Vec<CrossDockMove>,
    /// Units going to the lane
    pub qty: i64,
    /// Units left on the pallet for normal putaway; 0 when the whole pallet goes
    pub remainder: i64,
    /// For the handheld, e.g. "Cross-dock 10 to XD-1 for order SO-1 (load OUT-5, Door 4)"
    pub summary: String,
}

#[derive(Debug, Clone, FromRow)]
struct ReceivedLot {
    id: i64,
    warehouse_id: i64,
    sku: String,
    item_qty: i64,
    scan_code: Option<String>,
    best_by: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, FromRow)]
struct Demand {
    load_line_id: i64,
    load_id: i64,
    load_reference: Option<String>,
    dock_name: Option<String>,
    order_line_id: i64,
    order_number: String,
    lot_scan_code: Option<String>,
    min_days_to_expiry: Option<i64>,
    open_qty: i64,
}

/// Load lines for `sku` that need stock soon, most urgent first.
async fn demand(conn: &mut SqliteConnection, warehouse_id: i64, sku: &str, window_hours: i64) -> FlowResult<Vec<Demand>> {
    Ok(query_as(
        "SELECT * FROM (
            SELECT ll.id AS load_line_id, ll.load_id, ld.reference_number AS load_reference, d.name AS dock_name, ol.id AS order_line_id,
                o.order_number, ol.lot_scan_code, ol.min_days_to_expiry, o.priority,
                COALESCE(o.requested_ship_date, ld.expected_delivery) AS ship_at,
                ll.qty - COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.load_line_id = ll.id AND p.active AND p.status IN ('PENDING', 'PICKED')), 0) AS open_qty
            FROM load_lines ll JOIN loads ld ON ld.id = ll.load_id JOIN order_lines ol ON ol.id = ll.order_line_id JOIN orders o ON o.id = ol.order_id
            LEFT JOIN docks d ON d.id = ld.dock_id
            WHERE ll.active AND ld.active AND ol.active AND ld.load_type = 'SHIPPING' AND ld.status NOT IN ('COMPLETED', 'CANCELLED')
              AND ld.warehouse_id = ? AND ll.sku = ? AND o.status NOT IN ('ON_HOLD', 'CANCELLED', 'SHIPPED'))
         WHERE open_qty > 0 AND ship_at IS NOT NULL AND datetime(ship_at) <= datetime('now', '+' || ? || ' hours')
         ORDER BY datetime(ship_at), priority, load_line_id",
    )
    .bind(warehouse_id)
    .bind(sku)
    .bind(window_hours)
    .fetch_all(&mut *conn)
    .await?)
}

/// The lane with the most room that suits the stock: cold enough, shelves big enough (KI-77),
/// if one has any. A scanned lane that doesn't suit it is a 400 with the reason.
async fn lane(conn: &mut SqliteConnection, warehouse_id: i64, scan_code: Option<&str>, skus: &[String]) -> FlowResult<Option<StorageLocation>> {
    let lanes: Vec<StorageLocation> = query_as(sqlx::AssertSqlSafe(format!(
        "{LOCATION_SELECT} WHERE ss.warehouse_id = ? AND ss.active AND ss.space_type = '{LANE}' AND (? IS NULL OR ss.scan_code = ?) ORDER BY ss.id"
    )))
    .bind(None::<i64>)
    .bind(warehouse_id)
    .bind(scan_code)
    .bind(scan_code)
    .fetch_all(&mut *conn)
    .await?;
    let needs = item_needs(skus, &mut *conn).await?;
    if let (Some(code), [only]) = (scan_code, lanes.as_slice()) {
        if let Some(why) = unfit_reason(only, &needs) {
            return Err(FlowError::Invalid(format!("Can't cross-dock to {code}: {why}")));
        }
    }
    Ok(lanes.into_iter().filter(|l| unfit_reason(l, &needs).is_none()).max_by_key(|l| (l.capacity - l.occupied, -l.id)))
}

fn enabled(app: &AppState, warehouse_id: i64) -> bool {
    app.get_setting_as_string_or_default(warehouse_id, "cross_dock_enabled", "false").trim().eq_ignore_ascii_case("true")
}

/// What of a received pallet should be cross-docked, if anything: None when cross-docking is
/// off, nothing needs the stock soon, the pallet isn't received, or no lane has room.
pub async fn plan(conn: &mut SqliteConnection, app: &AppState, pallet_id: i64, lane_scan: Option<&str>) -> FlowResult<Option<CrossDockPlan>> {
    let lots: Vec<ReceivedLot> = query_as(
        "SELECT id, warehouse_id, sku, item_qty, scan_code, item_best_by_date AS best_by FROM lots
         WHERE pallet_id = ? AND active AND status = 'RECEIVED' AND item_qty > 0
           -- Held stock isn't cross-docked (design.md §16.4)
           AND NOT EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = lots.id)
         ORDER BY item_best_by_date IS NULL, item_best_by_date, id",
    )
    .bind(pallet_id)
    .fetch_all(&mut *conn)
    .await?;
    let Some(warehouse_id) = lots.first().map(|l| l.warehouse_id) else { return Ok(None) };
    if !enabled(app, warehouse_id) {
        return Ok(None);
    }
    let window = app.get_setting_as_i64_or_default(warehouse_id, "cross_dock_window_hours", 24);
    let now = chrono::Utc::now();
    let mut moves: Vec<CrossDockMove> = Vec::new();
    // Each SKU's demand is loaded once and used up across that SKU's lots.
    let mut needs: HashMap<String, Vec<Demand>> = HashMap::new();
    for lot in &lots {
        if !needs.contains_key(&lot.sku) {
            needs.insert(lot.sku.clone(), demand(conn, warehouse_id, &lot.sku, window).await?);
        }
        let mut left = lot.item_qty;
        for d in needs.get_mut(&lot.sku).into_iter().flatten() {
            if left == 0 {
                break;
            }
            if d.open_qty == 0 || d.lot_scan_code.as_deref().is_some_and(|code| lot.scan_code.as_deref() != Some(code)) {
                continue;
            }
            if d.min_days_to_expiry.is_some_and(|days| lot.best_by.is_none_or(|b| b < now + chrono::Duration::days(days))) {
                continue;
            }
            let qty = left.min(d.open_qty);
            left -= qty;
            d.open_qty -= qty;
            moves.push(CrossDockMove {
                lot_id: lot.id,
                sku: lot.sku.clone(),
                qty,
                load_id: d.load_id,
                load_line_id: d.load_line_id,
                load_reference: d.load_reference.clone(),
                dock_name: d.dock_name.clone(),
                order_line_id: d.order_line_id,
                order_number: d.order_number.clone(),
            });
        }
    }
    if moves.is_empty() {
        return Ok(None);
    }
    let mut skus: Vec<String> = moves.iter().map(|m| m.sku.clone()).collect();
    skus.sort();
    skus.dedup();
    let Some(lane) = lane(conn, warehouse_id, lane_scan, &skus).await? else { return Ok(None) };
    let qty: i64 = moves.iter().map(|m| m.qty).sum();
    let remainder = lots.iter().map(|l| l.item_qty).sum::<i64>() - qty;
    let mut orders: Vec<&str> = Vec::new();
    for m in &moves {
        if !orders.contains(&m.order_number.as_str()) {
            orders.push(&m.order_number);
        }
    }
    let first = &moves[0];
    let summary = format!(
        "Cross-dock {qty} to {} for order{} {} (load {}{}){}",
        lane.name,
        if orders.len() > 1 { "s" } else { "" },
        orders.join(", "),
        first.load_reference.clone().unwrap_or_else(|| first.load_id.to_string()),
        first.dock_name.as_deref().map(|d| format!(", {d}")).unwrap_or_default(),
        if remainder > 0 { format!("; put the other {remainder} away") } else { String::new() },
    );
    Ok(Some(CrossDockPlan { lane, moves, qty, remainder, summary }))
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CrossDockDto {
    /// The lane it was put in; default: the suggested one
    #[serde(default)]
    pub storage_scan_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CrossDockResult {
    pub plan: CrossDockPlan,
    /// The pallet now in the lane: the received one, or a new one split off it
    pub lane_pallet_id: i64,
    pub lane_pallet_scan_code: String,
    /// The picks made from the lane
    pub pick_ids: Vec<i64>,
}

/// Moves the needed stock of a received pallet to a lane and makes its picks. A lot needed
/// whole moves; part of a lot is split onto a new pallet (`XD-` + the pallet's code) and the
/// rest stays for putaway. 400 when nothing on the pallet is needed now (or no lane has room).
pub async fn cross_dock(conn: &mut SqliteConnection, app: &AppState, pallet_id: i64, dto: &CrossDockDto, user: &AuthenticatedUser) -> FlowResult<(CrossDockResult, Vec<OrderChange>)> {
    let lane_scan = dto.storage_scan_code.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let Some(plan) = plan(conn, app, pallet_id, lane_scan).await? else {
        return Err(FlowError::Invalid(match lane_scan {
            Some(s) => format!("Pallet {pallet_id} has nothing to cross-dock to {s}: it isn't a cross-dock lane with room, or nothing needs the stock now"),
            None => format!("Pallet {pallet_id} has nothing to cross-dock: put it away"),
        }));
    };
    let (scan_code, warehouse_id): (String, i64) = query_as("SELECT scan_code, warehouse_id FROM pallets WHERE id = ?").bind(pallet_id).fetch_one(&mut *conn).await?;
    let mut lot_ids: Vec<i64> = plan.moves.iter().map(|m| m.lot_id).collect();
    lot_ids.dedup();
    let before = ledger::snapshot(conn, &lot_ids).await?;

    let whole = plan.remainder == 0;
    let lane_pallet = if whole {
        pallet_id
    } else {
        query("INSERT INTO pallets (scan_code, warehouse_id, load_id, created_by, updated_by) SELECT ?, warehouse_id, load_id, ?, ? FROM pallets WHERE id = ?")
            .bind(format!("XD-{scan_code}"))
            .bind(user.user_id)
            .bind(user.user_id)
            .bind(pallet_id)
            .execute(&mut *conn)
            .await?
            .last_insert_rowid()
    };
    let mut after_ids = lot_ids.clone();
    let mut lane_lot = HashMap::new();
    for lot_id in &lot_ids {
        let taken: i64 = plan.moves.iter().filter(|m| m.lot_id == *lot_id).map(|m| m.qty).sum();
        let (qty,): (i64,) = query_as("SELECT item_qty FROM lots WHERE id = ?").bind(lot_id).fetch_one(&mut *conn).await?;
        let id = if taken == qty {
            query("UPDATE lots SET status = ?, storage_id = ?, pallet_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(lot_status::STORED)
                .bind(plan.lane.id)
                .bind(lane_pallet)
                .bind(user.user_id)
                .bind(lot_id)
                .execute(&mut *conn)
                .await?;
            *lot_id
        } else {
            query("UPDATE lots SET item_qty = item_qty - ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(taken)
                .bind(user.user_id)
                .bind(lot_id)
                .execute(&mut *conn)
                .await?;
            let id = sqlx::query_scalar::<_, i64>(
                "INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, storage_id, created_by, updated_by, unit_cost)
                 SELECT ?, warehouse_id, sku, item_best_by_date, ?, scan_code, ?, ?, ?, ?, unit_cost FROM lots WHERE id = ? RETURNING id",
            )
            .bind(lot_status::STORED)
            .bind(taken)
            .bind(lane_pallet)
            .bind(plan.lane.id)
            .bind(user.user_id)
            .bind(user.user_id)
            .bind(lot_id)
            .fetch_one(&mut *conn)
            .await?
            ;
            after_ids.push(id);
            id
        };
        lane_lot.insert(*lot_id, id);
    }
    let after = ledger::snapshot(conn, &after_ids).await?;
    let cause = ledger::Cause::new(ledger::txn_type::PUTAWAY, ledger::ref_type::PALLET, pallet_id, user.user_id)
        .note(format!("Cross-docked to {} for load {}", plan.lane.name, plan.moves[0].load_id));
    ledger::record(conn, &cause, &before, &after).await?;

    let mut pick_ids = Vec::new();
    for m in &plan.moves {
        let lot = lane_lot[&m.lot_id];
        let pick = sqlx::query_scalar::<_, i64>(
            "INSERT INTO picks (load_id, load_line_id, lot_id, qty, status, order_line_id, cross_docked, created_by, updated_by)
             VALUES (?, ?, ?, ?, 'PENDING', ?, true, ?, ?) RETURNING id",
        )
        .bind(m.load_id)
        .bind(m.load_line_id)
        .bind(lot)
        .bind(m.qty)
        .bind(m.order_line_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .fetch_one(&mut *conn)
        .await?
        ;
        query("INSERT INTO cross_docks (warehouse_id, pallet_id, lot_id, storage_id, load_id, order_line_id, pick_id, qty, created_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(warehouse_id)
            .bind(pallet_id)
            .bind(lot)
            .bind(plan.lane.id)
            .bind(m.load_id)
            .bind(m.order_line_id)
            .bind(pick)
            .bind(m.qty)
            .bind(user.user_id)
            .execute(&mut *conn)
            .await?;
        pick_ids.push(pick);
    }
    crate::tasks::service::sync_pick_tasks(conn, user.user_id).await?;
    crate::tasks::floor::sync_floor_tasks(conn, None, user.user_id).await?;
    let mut loads: Vec<i64> = plan.moves.iter().map(|m| m.load_id).collect();
    loads.sort();
    loads.dedup();
    let mut changes = Vec::new();
    for load in loads {
        changes.extend(crate::orders::service::refresh_load_orders(conn, load, user.user_id).await?);
    }
    let lane_pallet_scan_code = if whole { scan_code } else { format!("XD-{scan_code}") };
    Ok((CrossDockResult { plan, lane_pallet_id: lane_pallet, lane_pallet_scan_code, pick_ids }, changes))
}
