//! Shipping: FEFO pick lists, pallet build and load out (agent_docs/design.md §13).
//!
//! A shipping load has lines (SKU and quantity). Allocation turns each line's unallocated
//! quantity into picks from stored or received lots in the load's warehouse, first expiring
//! first (lots with no best-by date last, expired lots never). Confirming a pick moves the
//! quantity onto an outbound pallet on the load, splitting the lot when only part of it is
//! taken. Completing the load (`PUT /api/loads/{id}/status`) ships the lots on its pallets.

use serde::Serialize;
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::inventory::ledger;
use crate::loads::status::{LoadStatus, SHIPPING};
use crate::loads::{find_load, insert_pallet, lot_status, Load, Pallet};

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadLine {
    pub id: i64,
    pub load_id: i64,
    pub sku: String,
    /// The item's name
    pub name: Option<String>,
    pub qty: i64,
    /// Quantity in pending or picked picks
    pub allocated: i64,
    /// Quantity picked onto pallets
    pub picked: i64,
    /// The order line this load line ships, if it was planned from an order (design.md §17.2)
    pub order_line_id: Option<i64>,
    pub order_id: Option<i64>,
    pub order_number: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    pub id: i64,
    pub load_id: i64,
    pub load_line_id: i64,
    pub lot_id: i64,
    pub sku: String,
    pub qty: i64,
    /// PENDING, PICKED or CANCELLED
    pub status: String,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    /// Where to pick from
    pub storage_name: Option<String>,
    pub storage_scan_code: Option<String>,
    /// The pallet the lot is on now (before the pick, the source pallet)
    pub from_pallet_scan_code: Option<String>,
    /// The outbound pallet, once picked
    pub pallet_scan_code: Option<String>,
    pub picked_at: Option<chrono::DateTime<chrono::Utc>>,
    /// The pick's task on the handheld (design.md §17.3)
    pub task_id: Option<i64>,
    /// OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
    pub task_status: Option<String>,
    /// Who has the task
    pub assigned_to_name: Option<String>,
    /// Made from stock cross-docked from receiving (design.md §17.8)
    pub cross_docked: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Shortage {
    pub sku: String,
    /// How much of the line couldn't be allocated
    pub qty: i64,
    pub load_line_id: i64,
    /// The order the line is for, if any
    pub order_id: Option<i64>,
    pub order_number: Option<String>,
    /// Why nothing was allocated, when it isn't simply a lack of stock (e.g. the order is on hold)
    pub reason: Option<String>,
    /// The line was shortened to what was allocated; the rest of the order line can be planned again
    pub backordered: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    /// Picks made by this allocation
    pub picks: Vec<Pick>,
    /// Lines that couldn't be fully allocated
    pub shortages: Vec<Shortage>,
}

/// An order line's rules for which lots may be picked.
#[derive(Debug, FromRow)]
struct LineRules {
    order_status: String,
    lot_scan_code: Option<String>,
    min_days_to_expiry: Option<i64>,
}

const PICK_SELECT: &str = "SELECT p.id, p.load_id, p.load_line_id, p.lot_id, l.sku, p.qty, p.status, l.item_best_by_date,
        ss.name AS storage_name, ss.scan_code AS storage_scan_code,
        src.scan_code AS from_pallet_scan_code, dst.scan_code AS pallet_scan_code, p.picked_at,
        t.id AS task_id, t.status AS task_status, CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS assigned_to_name,
        p.cross_docked
    FROM picks p
    JOIN lots l ON l.id = p.lot_id
    LEFT JOIN work_tasks t ON t.pick_id = p.id AND t.kind = 'PICK' AND t.active
    LEFT JOIN users u ON u.id = t.assigned_to
    LEFT JOIN storage_space ss ON ss.id = l.storage_id
    LEFT JOIN pallets src ON src.id = l.pallet_id
    LEFT JOIN pallets dst ON dst.id = p.pallet_id";

pub async fn find_lines(load_id: i64, conn: &mut SqliteConnection) -> Result<Vec<LoadLine>, sqlx::Error> {
    query_as("SELECT ll.id, ll.load_id, ll.sku, i.name, ll.qty,
            COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.load_line_id = ll.id AND p.status IN ('PENDING', 'PICKED')), 0) AS allocated,
            COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.load_line_id = ll.id AND p.status = 'PICKED'), 0) AS picked,
            ll.order_line_id, ol.order_id, o.order_number
        FROM load_lines ll LEFT JOIN items i ON i.sku = ll.sku
        LEFT JOIN order_lines ol ON ol.id = ll.order_line_id LEFT JOIN orders o ON o.id = ol.order_id
        WHERE ll.load_id = ? AND ll.active ORDER BY ll.id")
        .bind(load_id)
        .fetch_all(conn)
        .await
}

pub async fn find_picks(load_id: i64, conn: &mut SqliteConnection) -> Result<Vec<Pick>, sqlx::Error> {
    query_as(sqlx::AssertSqlSafe(format!(
        "{PICK_SELECT} WHERE p.load_id = ? AND p.active ORDER BY p.status = 'CANCELLED', l.item_best_by_date IS NULL, l.item_best_by_date, p.id"
    )))
    .bind(load_id)
    .fetch_all(conn)
    .await
}

pub async fn find_pick(pick_id: i64, conn: &mut SqliteConnection) -> Result<Option<Pick>, sqlx::Error> {
    query_as(sqlx::AssertSqlSafe(format!("{PICK_SELECT} WHERE p.id = ? AND p.active")))
        .bind(pick_id)
        .fetch_optional(conn)
        .await
}

/// The load, checked to be an open shipping load.
async fn open_shipping_load(load_id: i64, conn: &mut SqliteConnection) -> FlowResult<Load> {
    let load = find_load(load_id, conn).await?;
    if load.load_type != SHIPPING {
        return Err(FlowError::Invalid(format!("Load {load_id} is a {} load; only shipping loads are picked", load.load_type)));
    }
    let status: LoadStatus = load.status.parse().unwrap_or(LoadStatus::Scheduled);
    if status.is_final() {
        return Err(FlowError::Invalid(format!("Load {load_id} is {status}")));
    }
    Ok(load)
}

/// Moves a scheduled load to `PICKING` once picking starts.
async fn start_picking(load_id: i64, user: &AuthenticatedUser, conn: &mut SqliteConnection) -> Result<(), sqlx::Error> {
    query("UPDATE loads SET status = 'PICKING', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'SCHEDULED'")
        .bind(user.user_id)
        .bind(load_id)
        .execute(conn)
        .await?;
    Ok(())
}

#[derive(Debug, FromRow)]
struct AvailableLot {
    id: i64,
    available: i64,
}

/// Allocates every line's unallocated quantity to lots, first expiring first, and returns the
/// new picks and any shortfall. Running it again only allocates what is still missing (for
/// example after stock arrives or a pick is cancelled).
///
/// Lines planned from an order follow its lot requirement (a specific lot, or a minimum shelf
/// life left), and aren't allocated while the order is on hold or cancelled. With `backorder`,
/// an order's line that is short is cut to what was allocated, so the rest can be planned onto
/// another load (design.md §17.2).
pub async fn allocate_picks(load_id: i64, backorder: bool, user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<Allocation> {
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let allocation = allocate_in(&mut trans, load_id, backorder, &[], None, user).await?;
    let changes = crate::orders::service::refresh_load_orders(&mut trans, load_id, user.user_id).await?;
    trans.commit().await?;
    crate::orders::service::emit_changes(app_state, &changes);
    Ok(allocation)
}

/// [`allocate_picks`] inside the caller's transaction, never taking lots in `exclude_lots` (a
/// lot found short) and, with `only_orders`, only for those orders' lines (a wave). Creates the
/// new picks' tasks; the caller refreshes the orders.
pub async fn allocate_in(
    conn: &mut SqliteConnection,
    load_id: i64,
    backorder: bool,
    exclude_lots: &[i64],
    only_orders: Option<&[i64]>,
    user: &AuthenticatedUser,
) -> FlowResult<Allocation> {
    let load = open_shipping_load(load_id, &mut *conn).await?;
    if crate::returns::vendor::of_load(&mut *conn, load_id).await?.is_some() {
        return Err(FlowError::Invalid(format!("Load {load_id} ships a vendor return: it picks only the lots the vendor return names")));
    }
    let excluded = format!(",{},", exclude_lots.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(","));
    let lines = find_lines(load_id, &mut *conn).await?;
    // Lines this large come from reserve first; smaller ones from pick faces (design.md §16.6).
    let reserve_threshold: i64 = query_scalar(
        "SELECT CAST(value AS INTEGER) FROM settings WHERE name = 'pick_from_reserve_threshold' AND warehouse_id IN (?, 0) ORDER BY warehouse_id DESC LIMIT 1",
    )
    .bind(load.warehouse_id)
    .fetch_optional(&mut *conn)
    .await?
    .unwrap_or(0);

    let mut new_picks = Vec::new();
    let mut shortages = Vec::new();
    for line in lines {
        let mut needed = line.qty - line.allocated;
        if needed <= 0 || only_orders.is_some_and(|only| !line.order_id.is_some_and(|o| only.contains(&o))) {
            continue;
        }
        let rules: Option<LineRules> = match line.order_line_id {
            Some(id) => {
                query_as("SELECT o.status AS order_status, ol.lot_scan_code, ol.min_days_to_expiry FROM order_lines ol JOIN orders o ON o.id = ol.order_id WHERE ol.id = ?")
                    .bind(id)
                    .fetch_optional(&mut *conn)
                    .await?
            }
            None => None,
        };
        let shortage = |qty: i64, reason: Option<String>| Shortage {
            sku: line.sku.clone(),
            qty,
            load_line_id: line.id,
            order_id: line.order_id,
            order_number: line.order_number.clone(),
            reason,
            backordered: false,
        };
        if let Some(r) = rules.as_ref().filter(|r| r.order_status == "ON_HOLD" || r.order_status == "CANCELLED") {
            let status = if r.order_status == "ON_HOLD" { "on hold" } else { "cancelled" };
            shortages.push(shortage(needed, Some(format!("Order {} is {status}", line.order_number.clone().unwrap_or_default()))));
            continue;
        }
        let lot_code = rules.as_ref().and_then(|r| r.lot_scan_code.clone());
        let min_days = rules.as_ref().and_then(|r| r.min_days_to_expiry);
        let lots: Vec<AvailableLot> = query_as("SELECT l.id,
                l.item_qty - COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.lot_id = l.id AND p.status = 'PENDING'), 0)
                    -- Being moved by a live move, replenish or kit task (design.md §16.5)
                    - COALESCE((SELECT SUM(COALESCE(t.qty, l.item_qty)) FROM work_tasks t WHERE t.lot_id = l.id AND t.kind IN ('MOVE', 'REPLENISH')
                        AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND t.active
                        -- Clearing a cross-dock lane yields until someone starts on it (§17.8)
                        AND NOT (t.status = 'OPEN' AND COALESCE(t.ref_type, '') = 'CROSS_DOCK')), 0)
                    -- On a pallet a live move takes whole: all of it (KI-81)
                    - CASE WHEN EXISTS (SELECT 1 FROM work_tasks t WHERE t.lot_id IS NULL AND t.pallet_id IS NOT NULL AND t.kind = 'MOVE'
                        AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND t.active
                        AND l.pallet_id IN (SELECT pt.pallet_id FROM pallet_tree_v pt WHERE pt.root_id = t.pallet_id)) THEN l.item_qty ELSE 0 END
                    -- Needed by a live kit work order at its assembly location (KI-86)
                    - COALESCE((SELECT SUM(k.qty) FROM kit_reserved_v k WHERE k.lot_id = l.id), 0)
                    -- Reported missing by a short pick, until the location is counted (design.md §17.3)
                    - COALESCE((SELECT SUM(t.short_qty) FROM work_tasks t WHERE t.lot_id = l.id AND t.status = 'SHORT' AND t.active
                        AND NOT EXISTS (SELECT 1 FROM cycle_counts c WHERE c.storage_id = l.storage_id AND c.status = 'COUNTED'
                            AND datetime(c.counted_at) >= datetime(t.finished_at))), 0) AS available
            FROM lots l
            WHERE l.warehouse_id = ? AND l.sku = ? AND l.status IN (?, ?) AND l.active
              AND (l.item_best_by_date IS NULL OR datetime(l.item_best_by_date) > datetime('now'))
              AND (? IS NULL OR l.scan_code = ?) AND instr(?, ',' || l.id || ',') = 0
              -- Held stock isn't allocated (design.md §16.4)
              AND NOT EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = l.id)
              AND (? IS NULL OR (l.item_best_by_date IS NOT NULL AND datetime(l.item_best_by_date) >= datetime('now', '+' || ? || ' days')))
            ORDER BY CASE WHEN EXISTS (SELECT 1 FROM pick_faces f WHERE f.storage_id = l.storage_id AND f.sku = l.sku AND f.active) THEN ? ELSE 1 END,
                l.item_best_by_date IS NULL, datetime(l.item_best_by_date), l.status <> ?, l.id")
            .bind(load.warehouse_id)
            .bind(&line.sku)
            .bind(lot_status::STORED)
            .bind(lot_status::RECEIVED)
            .bind(&lot_code)
            .bind(&lot_code)
            .bind(&excluded)
            .bind(min_days)
            .bind(min_days)
            .bind(if reserve_threshold > 0 && needed >= reserve_threshold { 2 } else { 0 })
            .bind(lot_status::STORED)
            .fetch_all(&mut *conn)
            .await?;

        for lot in lots.into_iter().filter(|lot| lot.available > 0) {
            let qty = needed.min(lot.available);
            let result = query("INSERT INTO picks (load_id, load_line_id, lot_id, qty, status, order_line_id, created_by, updated_by) VALUES (?, ?, ?, ?, 'PENDING', ?, ?, ?)")
                .bind(load_id)
                .bind(line.id)
                .bind(lot.id)
                .bind(qty)
                .bind(line.order_line_id)
                .bind(user.user_id)
                .bind(user.user_id)
                .execute(&mut *conn)
                .await?;
            new_picks.push(result.last_insert_rowid());
            needed -= qty;
            if needed == 0 {
                break;
            }
        }
        if needed > 0 {
            let held = crate::quality::service::held_units(&mut *conn, load.warehouse_id, &line.sku).await?;
            let mut short = shortage(needed, (held > 0).then(|| format!("{held} {} on hold", line.sku)));
            if backorder && line.order_line_id.is_some() {
                let keep = line.qty - needed;
                query("UPDATE load_lines SET qty = CASE WHEN ? > 0 THEN ? ELSE qty END, active = ? > 0, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                    .bind(keep)
                    .bind(keep)
                    .bind(keep)
                    .bind(user.user_id)
                    .bind(line.id)
                    .execute(&mut *conn)
                    .await?;
                short.backordered = true;
            }
            shortages.push(short);
        }
    }

    if !new_picks.is_empty() {
        start_picking(load_id, user, &mut *conn).await?;
    }
    crate::tasks::service::sync_pick_tasks(&mut *conn, user.user_id).await?;
    let mut picks = Vec::new();
    for id in new_picks {
        picks.extend(find_pick(id, &mut *conn).await?);
    }
    Ok(Allocation { picks, shortages })
}

/// What is physically in the pallet or tote with this scan code (any case), in any use of the
/// code: "10 SKU for order N, ...", or None when it is empty. Stock packed in a carton has left it,
/// though its lot stays on it until the load ships; shipped stock has too (KI-75).
pub async fn held_in(conn: &mut SqliteConnection, scan_code: &str) -> FlowResult<Option<String>> {
    let stock: Vec<(i64, String, Option<String>)> = query_as(
        "SELECT SUM(s.qty), s.sku, s.order_number FROM (
            SELECT l.sku,
                l.item_qty - COALESCE((SELECT SUM(cc.qty) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id
                    WHERE cc.lot_id = l.id AND c.active AND c.status <> 'CANCELLED'), 0) AS qty,
                (SELECT MIN(o.order_number) FROM picks p JOIN order_lines ol ON ol.id = p.order_line_id JOIN orders o ON o.id = ol.order_id
                    WHERE p.picked_lot_id = l.id AND p.status = 'PICKED' AND p.active) AS order_number
            FROM pallets pa JOIN pallet_tree_v t ON t.root_id = pa.id JOIN lots l ON l.pallet_id = t.pallet_id
            WHERE UPPER(pa.scan_code) = UPPER(?) AND pa.active AND l.active AND l.item_qty > 0
              AND l.status IN ('INCOMING', 'RECEIVED', 'STORED', 'PICKED', 'IN_TRANSIT')) s
         WHERE s.qty > 0 GROUP BY s.sku, s.order_number ORDER BY s.sku, s.order_number",
    )
    .bind(scan_code.trim())
    .fetch_all(&mut *conn)
    .await?;
    if stock.is_empty() {
        return Ok(None);
    }
    let more = if stock.len() > 3 { format!(" and {} more", stock.len() - 3) } else { String::new() };
    let what: Vec<String> = stock
        .iter()
        .take(3)
        .map(|(qty, sku, order)| format!("{qty} {sku}{}", order.as_deref().map(|o| format!(" for order {o}")).unwrap_or_default()))
        .collect();
    Ok(Some(format!("{}{more}", what.join(", "))))
}

/// Whether a pick still to make goes into this tote of a picker's cluster.
async fn is_cluster_tote(conn: &mut SqliteConnection, scan_code: &str) -> FlowResult<bool> {
    Ok(query_scalar("SELECT EXISTS(SELECT 1 FROM work_tasks t JOIN picks p ON p.id = t.pick_id WHERE t.tote_scan_code = ? AND t.active AND p.status = 'PENDING' AND p.active)")
        .bind(scan_code)
        .fetch_one(&mut *conn)
        .await?)
}

/// The outbound pallet with this scan code on the load, created if it doesn't exist yet. An empty
/// cluster tote goes round again (KI-75): one never used joins the load, and one used before gets
/// a new record, so what it carried stays with its earlier load.
async fn outbound_pallet(load: &Load, scan_code: &str, user: &AuthenticatedUser, conn: &mut SqliteConnection) -> FlowResult<i64> {
    let scan_code = scan_code.trim();
    if scan_code.is_empty() {
        return Err(FlowError::Invalid("Scan the pallet the pick goes onto".to_string()));
    }
    let existing: Option<Pallet> = query_as("SELECT * FROM pallets WHERE scan_code = ? AND active ORDER BY id DESC LIMIT 1")
        .bind(scan_code)
        .fetch_optional(&mut *conn)
        .await?;
    match existing {
        Some(pallet) if pallet.load_id == load.id => Ok(pallet.id.unwrap_or_default()),
        Some(pallet) if !is_cluster_tote(&mut *conn, scan_code).await? || held_in(&mut *conn, scan_code).await?.is_some() => {
            Err(FlowError::Conflict(format!("Pallet {} belongs to another load", pallet.scan_code)))
        }
        Some(pallet) if pallet.load_id.is_none() && pallet.warehouse_id == Some(load.warehouse_id) && never_used(&mut *conn, pallet.id).await? => {
            query("UPDATE pallets SET load_id = ?, parent_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(load.id)
                .bind(user.user_id)
                .bind(pallet.id)
                .execute(&mut *conn)
                .await?;
            Ok(pallet.id.unwrap_or_default())
        }
        _ => {
            let pallet = Pallet {
                id: None,
                scan_code: scan_code.to_string(),
                load_id: load.id,
                warehouse_id: Some(load.warehouse_id),
                created_at: None,
                updated_at: None,
                created_by: None,
                updated_by: None,
                active: None,
            };
            Ok(insert_pallet(user, &pallet, conn).await?)
        }
    }
}

/// Whether no lot was ever on a pallet.
async fn never_used(conn: &mut SqliteConnection, pallet_id: Option<i64>) -> FlowResult<bool> {
    Ok(query_scalar("SELECT NOT EXISTS(SELECT 1 FROM lots WHERE pallet_id = ?)").bind(pallet_id).fetch_one(&mut *conn).await?)
}

/// Confirms a pending pick onto the outbound pallet with `pallet_scan_code` (created on the
/// load if new). A whole lot moves to the pallet; part of a lot is split off into a new lot.
pub async fn confirm_pick(load_id: i64, pick_id: i64, pallet_scan_code: &str, serials: &[String], user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<Pick> {
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let mut serials = serials.to_vec();
    let pick = confirm_in(&mut trans, load_id, pick_id, pallet_scan_code, &mut serials, user).await?;
    crate::serials::service::refuse_leftovers(&serials)?;
    let changes = crate::orders::service::refresh_load_orders(&mut trans, load_id, user.user_id).await?;
    trans.commit().await?;
    crate::orders::service::emit_changes(app_state, &changes);
    Ok(pick)
}

/// [`confirm_pick`] inside the caller's transaction; closes the pick's task. The caller
/// refreshes the orders. A serialized item's serials are taken from `serials` (design.md
/// §16.8); the caller refuses any left over.
pub async fn confirm_in(conn: &mut SqliteConnection, load_id: i64, pick_id: i64, pallet_scan_code: &str, serials: &mut Vec<String>, user: &AuthenticatedUser) -> FlowResult<Pick> {
    let load = open_shipping_load(load_id, &mut *conn).await?;
    let pick = find_pick(pick_id, &mut *conn)
        .await?
        .filter(|pick| pick.load_id == load_id)
        .ok_or_else(|| FlowError::NotFound(format!("Pick {pick_id} on load {load_id}")))?;
    if pick.status != "PENDING" {
        return Err(FlowError::Invalid(format!("Pick {pick_id} is {}", pick.status)));
    }

    let (lot_qty, lot_status_now, from_storage, sku): (i64, String, Option<i64>, String) = query_as("SELECT item_qty, status, storage_id, sku FROM lots WHERE id = ?")
        .bind(pick.lot_id)
        .fetch_one(&mut *conn)
        .await?;
    // Held stock is picked only for a vendor return that names it (design.md §18.3).
    crate::returns::vendor::refuse_held_on(&mut *conn, load_id, &[pick.lot_id], "picked").await?;
    if lot_qty < pick.qty || (lot_status_now != lot_status::STORED && lot_status_now != lot_status::RECEIVED) {
        return Err(FlowError::Invalid(format!(
            "Lot {} no longer has {} to pick ({} {}); cancel the pick and allocate again",
            pick.lot_id, pick.qty, lot_qty, lot_status_now
        )));
    }

    let pallet_id = outbound_pallet(&load, pallet_scan_code, user, &mut *conn).await?;
    let before = ledger::snapshot(&mut *conn, &[pick.lot_id]).await?;
    let holds = crate::quality::service::place_holds(&mut *conn, &[pick.lot_id]).await?;
    let picked_lot_id = if lot_qty == pick.qty {
        query("UPDATE lots SET pallet_id = ?, storage_id = NULL, status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(pallet_id)
            .bind(lot_status::PICKED)
            .bind(user.user_id)
            .bind(pick.lot_id)
            .execute(&mut *conn)
            .await?;
        pick.lot_id
    } else {
        query("UPDATE lots SET item_qty = item_qty - ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(pick.qty)
            .bind(user.user_id)
            .bind(pick.lot_id)
            .execute(&mut *conn)
            .await?;
        // The picked part keeps the lot's received time, for recalls by received date (KI-124)
        sqlx::query_scalar::<_, i64>("INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, created_by, updated_by, unit_cost, received_at)
            SELECT ?, warehouse_id, sku, item_best_by_date, ?, scan_code, ?, ?, ?, unit_cost, (SELECT v.received_at FROM lot_received_v v WHERE v.lot_id = lots.id)
            FROM lots WHERE id = ? RETURNING id")
            .bind(lot_status::PICKED)
            .bind(pick.qty)
            .bind(pallet_id)
            .bind(user.user_id)
            .bind(user.user_id)
            .bind(pick.lot_id)
            .fetch_one(&mut *conn)
            .await?
            
    };
    // Held stock picked for a vendor return stays held until it ships (design.md §16.4)
    crate::quality::service::keep_holds(&mut *conn, &holds, &[(pick.lot_id, picked_lot_id)], user.user_id).await?;

    let order_id: Option<i64> = query_scalar("SELECT ol.order_id FROM picks p JOIN order_lines ol ON ol.id = p.order_line_id WHERE p.id = ?")
        .bind(pick_id)
        .fetch_optional(&mut *conn)
        .await?;
    crate::serials::service::on_pick(&mut *conn, &sku, pick.lot_id, picked_lot_id, pick.qty, (pick_id, load_id, order_id), serials, user.user_id).await?;
    let after = ledger::snapshot(&mut *conn, &[pick.lot_id, picked_lot_id]).await?;
    let mut cause = ledger::Cause::new(ledger::txn_type::PICK, ledger::ref_type::PICK, pick_id, user.user_id).note(format!("Load {load_id}"));
    if picked_lot_id != pick.lot_id {
        cause = cause.note(format!("Load {load_id}; split from lot {} into lot {picked_lot_id}", pick.lot_id));
    }
    ledger::record(&mut *conn, &cause, &before, &after).await?;

    query("UPDATE picks SET status = 'PICKED', pallet_id = ?, picked_lot_id = ?, picked_by = ?, picked_at = CURRENT_TIMESTAMP,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(pallet_id)
        .bind(picked_lot_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(pick_id)
        .execute(&mut *conn)
        .await?;
    start_picking(load_id, user, &mut *conn).await?;

    let pick = find_pick(pick_id, &mut *conn).await?.ok_or_else(|| FlowError::NotFound(format!("Pick {pick_id}")))?;
    crate::tasks::service::sync_pick_tasks(&mut *conn, user.user_id).await?;
    // A face that fell below min is refilled (design.md §16.6).
    crate::replenishment::service::after_pick(&mut *conn, from_storage, &sku, user.user_id).await?;
    Ok(pick)
}

/// Puts a picked pick back (KI-67): its stock comes off the outbound pallet onto a new pallet in
/// the location scanned, STORED again, and the pick is CANCELLED, so the order no longer counts it
/// as picked (and can be cancelled or picked again). Refused once the load has shipped, while the
/// pick is packed in a carton (take it out first), or where the stock can't go (room,
/// temperature, size, holds). Works on a cancelled load too, whose picked stock had nowhere to go.
pub async fn unpick(load_id: i64, pick_id: i64, to_storage_scan_code: &str, user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<Pick> {
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let pick = unpick_in(&mut trans, load_id, pick_id, to_storage_scan_code, user).await?;
    let changes = crate::orders::service::refresh_load_orders(&mut trans, load_id, user.user_id).await?;
    trans.commit().await?;
    crate::orders::service::emit_changes(app_state, &changes);
    Ok(pick)
}

/// [`unpick`] in the caller's transaction; the caller refreshes the orders.
pub async fn unpick_in(conn: &mut SqliteConnection, load_id: i64, pick_id: i64, to_storage_scan_code: &str, user: &AuthenticatedUser) -> FlowResult<Pick> {
    use crate::receiving::service::{is_quarantine, item_needs, unfit_reason};
    let load = find_load(load_id, &mut *conn).await?;
    if load.load_type != SHIPPING {
        return Err(FlowError::Invalid(format!("Load {load_id} is a {} load; only shipping loads are picked", load.load_type)));
    }
    if load.status == LoadStatus::Completed.as_str() {
        return Err(FlowError::Invalid(format!("Load {load_id} has shipped; take the stock back as a return")));
    }
    let row: Option<(String, i64, Option<i64>)> = query_as("SELECT status, qty, picked_lot_id FROM picks WHERE id = ? AND load_id = ? AND active")
        .bind(pick_id)
        .bind(load_id)
        .fetch_optional(&mut *conn)
        .await?;
    let (status, qty, picked_lot) = row.ok_or_else(|| FlowError::NotFound(format!("Pick {pick_id} on load {load_id}")))?;
    if status != "PICKED" {
        return Err(FlowError::Invalid(format!("Pick {pick_id} is {status}; only a picked pick is put back")));
    }
    let lot_id = picked_lot.ok_or_else(|| FlowError::Invalid(format!("Pick {pick_id} has no picked lot")))?;
    let packed: Option<String> = query_scalar(
        "SELECT COALESCE(c.scan_code, 'carton ' || c.id) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id WHERE cc.pick_id = ? LIMIT 1",
    )
    .bind(pick_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(carton) = packed {
        return Err(FlowError::Conflict(format!("Pick {pick_id} is packed in {carton}; take it out of the carton first")));
    }
    let (lot_qty, lot_status_now, warehouse_id, sku): (i64, String, Option<i64>, String) =
        query_as("SELECT item_qty, status, warehouse_id, sku FROM lots WHERE id = ? AND active").bind(lot_id).fetch_one(&mut *conn).await?;
    let sharing: i64 = query_scalar("SELECT COUNT(*) FROM picks WHERE picked_lot_id = ? AND status = 'PICKED' AND active AND id <> ?")
        .bind(lot_id)
        .bind(pick_id)
        .fetch_one(&mut *conn)
        .await?;
    if lot_status_now != lot_status::PICKED || lot_qty != qty || sharing > 0 {
        return Err(FlowError::Invalid(format!(
            "Lot {lot_id} no longer holds just this pick ({lot_qty} {lot_status_now}); fix it with a cycle count"
        )));
    }
    let warehouse_id = warehouse_id.unwrap_or(load.warehouse_id);
    let dest = crate::moves::service::location_by_scan(&mut *conn, warehouse_id, to_storage_scan_code).await?;
    if dest.space_type.as_deref() == Some("CROSS_DOCK") {
        return Err(FlowError::Invalid(format!("{} is a cross-dock lane: it takes only cross-docked stock", dest.name)));
    }
    // Room for one more pallet, the temperature and the size
    let needs = item_needs(&[sku.clone()], &mut *conn).await?;
    if let Some(reason) = unfit_reason(&dest, &needs) {
        return Err(FlowError::Invalid(format!("It can't go there: {reason}")));
    }
    // Held stock (a vendor return's) goes back to quarantine; other stock doesn't
    let held = !crate::quality::service::held_reasons(&mut *conn, &[lot_id]).await?.is_empty();
    if held && !is_quarantine(&dest) && crate::quality::service::has_quarantine(&mut *conn, warehouse_id).await? {
        return Err(FlowError::Conflict("It is on hold: it can only go back to a quarantine location".to_string()));
    }
    if !held && is_quarantine(&dest) {
        return Err(FlowError::Invalid(format!("{} is a quarantine location: only held stock goes there", dest.name)));
    }

    let before = ledger::snapshot(&mut *conn, &[lot_id]).await?;
    let holds = crate::quality::service::place_holds(&mut *conn, &[lot_id]).await?;
    let (pallet_id, pallet_code) = crate::moves::service::new_pallet(&mut *conn, warehouse_id, "UP", user).await?;
    query("UPDATE lots SET status = ?, pallet_id = ?, storage_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(lot_status::STORED)
        .bind(pallet_id)
        .bind(dest.id)
        .bind(user.user_id)
        .bind(lot_id)
        .execute(&mut *conn)
        .await?;
    // Off a held outbound pallet, it stays held (design.md §16.4)
    crate::quality::service::keep_holds(&mut *conn, &holds, &[(lot_id, lot_id)], user.user_id).await?;
    // Its serials are in stock again, no longer the order's
    let serials: Vec<i64> = query_scalar("SELECT id FROM serials WHERE lot_id = ? AND status = 'PICKED'").bind(lot_id).fetch_all(&mut *conn).await?;
    for id in serials {
        query("UPDATE serials SET status = 'IN_STOCK', load_id = NULL, order_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(user.user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        crate::serials::service::record_event(&mut *conn, id, "UNPICKED", Some(lot_id), ("PICK", pick_id), user.user_id).await?;
    }
    query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(pick_id)
        .execute(&mut *conn)
        .await?;
    let after = ledger::snapshot(&mut *conn, &[lot_id]).await?;
    let cause = ledger::Cause::new(ledger::txn_type::UNPICK, ledger::ref_type::PICK, pick_id, user.user_id)
        .note(format!("Load {load_id}; put back in {} on pallet {pallet_code}", dest.name));
    ledger::record(&mut *conn, &cause, &before, &after).await?;
    crate::tasks::service::sync_pick_tasks(&mut *conn, user.user_id).await?;
    find_pick(pick_id, &mut *conn).await?.ok_or_else(|| FlowError::NotFound(format!("Pick {pick_id}")))
}

/// Cancels a pending pick, releasing its stock for other loads.
pub async fn cancel_pick(load_id: i64, pick_id: i64, user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<()> {
    let pool = &app_state.pool;
    let mut trans = crate::db::begin_write(&pool).await?;
    let result = query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE id = ? AND load_id = ? AND status = 'PENDING' AND active")
        .bind(user.user_id)
        .bind(pick_id)
        .bind(load_id)
        .execute(&mut *trans)
        .await?;
    if result.rows_affected() == 1 {
        crate::tasks::service::sync_pick_tasks(&mut trans, user.user_id).await?;
        let changes = crate::orders::service::refresh_load_orders(&mut trans, load_id, user.user_id).await?;
        trans.commit().await?;
        crate::orders::service::emit_changes(app_state, &changes);
        return Ok(());
    }
    drop(trans);
    let status: Option<String> = query_scalar("SELECT status FROM picks WHERE id = ? AND load_id = ? AND active")
        .bind(pick_id)
        .bind(load_id)
        .fetch_optional(pool)
        .await?;
    match status {
        None => Err(FlowError::NotFound(format!("Pick {pick_id} on load {load_id}"))),
        Some(status) => Err(FlowError::Invalid(format!("Pick {pick_id} is {status}; only pending picks can be cancelled"))),
    }
}
