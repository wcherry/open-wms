//! Shipping: FEFO pick lists, pallet build and load out (agent_docs/design.md §13).
//!
//! A shipping load has lines (SKU and quantity). Allocation turns each line's unallocated
//! quantity into picks from stored or received lots in the load's warehouse, first expiring
//! first (lots with no best-by date last, expired lots never). Confirming a pick moves the
//! quantity onto an outbound pallet on the load, splitting the lot when only part of it is
//! taken. Completing the load (`PUT /api/loads/{id}/status`) ships the lots on its pallets.

use serde::Serialize;
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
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
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Shortage {
    pub sku: String,
    /// How much of the line couldn't be allocated
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    /// Picks made by this allocation
    pub picks: Vec<Pick>,
    /// Lines that couldn't be fully allocated
    pub shortages: Vec<Shortage>,
}

const PICK_SELECT: &str = "SELECT p.id, p.load_id, p.load_line_id, p.lot_id, l.sku, p.qty, p.status, l.item_best_by_date,
        ss.name AS storage_name, ss.scan_code AS storage_scan_code,
        src.scan_code AS from_pallet_scan_code, dst.scan_code AS pallet_scan_code, p.picked_at
    FROM picks p
    JOIN lots l ON l.id = p.lot_id
    LEFT JOIN storage_space ss ON ss.id = l.storage_id
    LEFT JOIN pallets src ON src.id = l.pallet_id
    LEFT JOIN pallets dst ON dst.id = p.pallet_id";

pub async fn find_lines(load_id: i64, conn: &mut SqliteConnection) -> Result<Vec<LoadLine>, sqlx::Error> {
    query_as("SELECT ll.id, ll.load_id, ll.sku, i.name, ll.qty,
            COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.load_line_id = ll.id AND p.status IN ('PENDING', 'PICKED')), 0) AS allocated,
            COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.load_line_id = ll.id AND p.status = 'PICKED'), 0) AS picked
        FROM load_lines ll LEFT JOIN items i ON i.sku = ll.sku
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

async fn find_pick(pick_id: i64, conn: &mut SqliteConnection) -> Result<Option<Pick>, sqlx::Error> {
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
pub async fn allocate_picks(load_id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<Allocation> {
    let mut trans = pool.begin().await?;
    let load = open_shipping_load(load_id, &mut trans).await?;
    let lines = find_lines(load_id, &mut trans).await?;

    let mut new_picks = Vec::new();
    let mut shortages = Vec::new();
    for line in lines {
        let mut needed = line.qty - line.allocated;
        if needed <= 0 {
            continue;
        }
        let lots: Vec<AvailableLot> = query_as("SELECT l.id,
                l.item_qty - COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.lot_id = l.id AND p.status = 'PENDING'), 0) AS available
            FROM lots l
            WHERE l.warehouse_id = ? AND l.sku = ? AND l.status IN (?, ?) AND l.active
              AND (l.item_best_by_date IS NULL OR datetime(l.item_best_by_date) > datetime('now'))
            ORDER BY l.item_best_by_date IS NULL, datetime(l.item_best_by_date), l.status <> ?, l.id")
            .bind(load.warehouse_id)
            .bind(&line.sku)
            .bind(lot_status::STORED)
            .bind(lot_status::RECEIVED)
            .bind(lot_status::STORED)
            .fetch_all(&mut *trans)
            .await?;

        for lot in lots.into_iter().filter(|lot| lot.available > 0) {
            let qty = needed.min(lot.available);
            let result = query("INSERT INTO picks (load_id, load_line_id, lot_id, qty, status, created_by, updated_by) VALUES (?, ?, ?, ?, 'PENDING', ?, ?)")
                .bind(load_id)
                .bind(line.id)
                .bind(lot.id)
                .bind(qty)
                .bind(user.user_id)
                .bind(user.user_id)
                .execute(&mut *trans)
                .await?;
            new_picks.push(result.last_insert_rowid());
            needed -= qty;
            if needed == 0 {
                break;
            }
        }
        if needed > 0 {
            shortages.push(Shortage { sku: line.sku.clone(), qty: needed });
        }
    }

    if !new_picks.is_empty() {
        start_picking(load_id, user, &mut trans).await?;
    }
    let mut picks = Vec::new();
    for id in new_picks {
        picks.extend(find_pick(id, &mut trans).await?);
    }
    trans.commit().await?;
    Ok(Allocation { picks, shortages })
}

/// The outbound pallet with this scan code on the load, created if it doesn't exist yet.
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
        Some(_) => Err(FlowError::Conflict(format!("Pallet {scan_code} belongs to another load"))),
        None => {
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

/// Confirms a pending pick onto the outbound pallet with `pallet_scan_code` (created on the
/// load if new). A whole lot moves to the pallet; part of a lot is split off into a new lot.
pub async fn confirm_pick(load_id: i64, pick_id: i64, pallet_scan_code: &str, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<Pick> {
    let mut trans = pool.begin().await?;
    let load = open_shipping_load(load_id, &mut trans).await?;
    let pick = find_pick(pick_id, &mut trans)
        .await?
        .filter(|pick| pick.load_id == load_id)
        .ok_or_else(|| FlowError::NotFound(format!("Pick {pick_id} on load {load_id}")))?;
    if pick.status != "PENDING" {
        return Err(FlowError::Invalid(format!("Pick {pick_id} is {}", pick.status)));
    }

    let (lot_qty, lot_status_now): (i64, String) = query_as("SELECT item_qty, status FROM lots WHERE id = ?")
        .bind(pick.lot_id)
        .fetch_one(&mut *trans)
        .await?;
    if lot_qty < pick.qty || (lot_status_now != lot_status::STORED && lot_status_now != lot_status::RECEIVED) {
        return Err(FlowError::Invalid(format!(
            "Lot {} no longer has {} to pick ({} {}); cancel the pick and allocate again",
            pick.lot_id, pick.qty, lot_qty, lot_status_now
        )));
    }

    let pallet_id = outbound_pallet(&load, pallet_scan_code, user, &mut trans).await?;
    let before = ledger::snapshot(&mut trans, &[pick.lot_id]).await?;
    let picked_lot_id = if lot_qty == pick.qty {
        query("UPDATE lots SET pallet_id = ?, storage_id = NULL, status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(pallet_id)
            .bind(lot_status::PICKED)
            .bind(user.user_id)
            .bind(pick.lot_id)
            .execute(&mut *trans)
            .await?;
        pick.lot_id
    } else {
        query("UPDATE lots SET item_qty = item_qty - ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(pick.qty)
            .bind(user.user_id)
            .bind(pick.lot_id)
            .execute(&mut *trans)
            .await?;
        query("INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, created_by, updated_by)
            SELECT ?, warehouse_id, sku, item_best_by_date, ?, scan_code, ?, ?, ? FROM lots WHERE id = ?")
            .bind(lot_status::PICKED)
            .bind(pick.qty)
            .bind(pallet_id)
            .bind(user.user_id)
            .bind(user.user_id)
            .bind(pick.lot_id)
            .execute(&mut *trans)
            .await?
            .last_insert_rowid()
    };

    let after = ledger::snapshot(&mut trans, &[pick.lot_id, picked_lot_id]).await?;
    let mut cause = ledger::Cause::new(ledger::txn_type::PICK, ledger::ref_type::PICK, pick_id, user.user_id).note(format!("Load {load_id}"));
    if picked_lot_id != pick.lot_id {
        cause = cause.note(format!("Load {load_id}; split from lot {} into lot {picked_lot_id}", pick.lot_id));
    }
    ledger::record(&mut trans, &cause, &before, &after).await?;

    query("UPDATE picks SET status = 'PICKED', pallet_id = ?, picked_lot_id = ?, picked_by = ?, picked_at = CURRENT_TIMESTAMP,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(pallet_id)
        .bind(picked_lot_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(pick_id)
        .execute(&mut *trans)
        .await?;
    start_picking(load_id, user, &mut trans).await?;

    let pick = find_pick(pick_id, &mut trans).await?.ok_or_else(|| FlowError::NotFound(format!("Pick {pick_id}")))?;
    trans.commit().await?;
    Ok(pick)
}

/// Cancels a pending pick, releasing its stock for other loads.
pub async fn cancel_pick(load_id: i64, pick_id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<()> {
    let result = query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE id = ? AND load_id = ? AND status = 'PENDING' AND active")
        .bind(user.user_id)
        .bind(pick_id)
        .bind(load_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 1 {
        return Ok(());
    }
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
