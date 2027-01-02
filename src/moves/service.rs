//! Moves and move tasks (agent_docs/design.md §16.5).
//!
//! A move takes stored stock somewhere else in the same warehouse: one lot (all of it, or part of
//! it, which splits the lot), a whole pallet, or everything in a location. The destination is
//! checked as putaway checks it (room, temperature, size) and against holds: held stock goes only
//! to a quarantine location when the warehouse has one, and only held stock goes there. Each move
//! writes MOVE ledger rows.
//!
//! A move asked for on the web becomes a MOVE task in `work_tasks` that a worker claims and
//! confirms by scanning the destination. Replenishment (B6) makes REPLENISH tasks the same way.

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::inventory::ledger;
use crate::loads::{insert_pallet, lot_status, Pallet};
use crate::receiving::service::{is_quarantine, item_needs, unfit_reason, StorageLocation, LOCATION_SELECT};

/// `work_tasks.kind` values handled here.
pub mod task_kind {
    pub const MOVE: &str = "MOVE";
    pub const REPLENISH: &str = "REPLENISH";
}

/// Statuses of a task still to be done.
const LIVE: &str = "('OPEN', 'ASSIGNED', 'IN_PROGRESS')";

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

/// A move done at once (`POST /inventory/moves`). Give exactly one of `lotId`, `palletId` or
/// `storageId` (everything stored in that location).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MoveDto {
    pub lot_id: Option<i64>,
    pub pallet_id: Option<i64>,
    /// Move everything stored in this location
    pub storage_id: Option<i64>,
    /// Where it goes
    pub to_storage_scan_code: String,
    /// For a lot: how much (base units); the whole lot when left out. Part of a lot is split off.
    pub qty: Option<i64>,
    /// For a lot: put it onto this pallet, already in the destination (else a new pallet, unless
    /// the lot moves whole and is alone on its pallet)
    pub to_pallet_scan_code: Option<String>,
    /// For serialized items (design.md §16.8): the serials moved, when part of a lot moves
    pub serials: Option<Vec<String>>,
    pub note: Option<String>,
}

/// What a move is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    Lot { id: i64, qty: Option<i64> },
    Pallet(i64),
    Location(i64),
}

impl MoveDto {
    pub fn source(&self) -> FlowResult<Source> {
        match (self.lot_id, self.pallet_id, self.storage_id) {
            (Some(id), None, None) => Ok(Source::Lot { id, qty: self.qty }),
            (None, Some(id), None) => Ok(Source::Pallet(id)),
            (None, None, Some(id)) => Ok(Source::Location(id)),
            _ => Err(FlowError::Invalid("Give one of lotId, palletId or storageId".to_string())),
        }
    }
}

/// A lot after a move.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MovedLot {
    pub lot_id: i64,
    pub sku: String,
    pub qty: i64,
    pub pallet_id: i64,
    pub pallet_scan_code: Option<String>,
}

/// The result of a move.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MoveResult {
    /// The lots now in the destination (a split lot under its new id)
    pub lots: Vec<MovedLot>,
    pub to: StorageLocation,
}

/// How a move is recorded and checked.
pub struct MoveOpts<'a> {
    pub ref_type: &'a str,
    /// What the ledger rows point at (the first lot moved when left out)
    pub ref_id: Option<i64>,
    pub reason: Option<&'a str>,
    pub note: Option<String>,
    /// Don't check the destination's pallet capacity (a pick face is sized by its min/max)
    pub skip_capacity: bool,
    pub to_pallet_scan_code: Option<String>,
    /// The task doing the move: its own quantity doesn't count as taken
    pub task_id: Option<i64>,
    pub serials: Option<Vec<String>>,
    pub user: &'a AuthenticatedUser,
}

impl<'a> MoveOpts<'a> {
    pub fn new(ref_type: &'a str, user: &'a AuthenticatedUser) -> Self {
        Self { ref_type, ref_id: None, reason: None, note: None, skip_capacity: false, to_pallet_scan_code: None, task_id: None, serials: None, user }
    }
}

#[derive(Debug, Clone, FromRow)]
struct LotRow {
    id: i64,
    sku: String,
    item_qty: i64,
    status: String,
    storage_id: Option<i64>,
    pallet_id: i64,
    warehouse_id: Option<i64>,
}

const LOT_ROW: &str = "SELECT id, sku, item_qty, status, storage_id, pallet_id, warehouse_id FROM lots";

/// The lots a move is about, checked to be stored.
async fn source_lots(conn: &mut SqliteConnection, source: Source) -> FlowResult<Vec<LotRow>> {
    let lots: Vec<LotRow> = match source {
        Source::Lot { id, .. } => query_as(sql(format!("{LOT_ROW} WHERE id = ? AND active"))).bind(id).fetch_all(&mut *conn).await?,
        Source::Pallet(id) => {
            // With the containers in it (design.md §16.7).
            query_as(sql(format!("{LOT_ROW} WHERE active AND item_qty > 0 AND pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) ORDER BY id"))).bind(id).fetch_all(&mut *conn).await?
        }
        Source::Location(id) => {
            query_as(sql(format!("{LOT_ROW} WHERE storage_id = ? AND status = ? AND active AND item_qty > 0 ORDER BY id")))
                .bind(id)
                .bind(lot_status::STORED)
                .fetch_all(&mut *conn)
                .await?
        }
    };
    let what = match source {
        Source::Lot { id, .. } => format!("Lot {id}"),
        Source::Pallet(id) => format!("Pallet {id}"),
        Source::Location(id) => format!("Storage location {id}"),
    };
    if lots.is_empty() {
        return Err(match source {
            Source::Lot { .. } => FlowError::NotFound(what),
            _ => FlowError::Invalid(format!("{what} has no stored stock to move")),
        });
    }
    if let Some(lot) = lots.iter().find(|l| l.status != lot_status::STORED) {
        return Err(FlowError::Invalid(format!(
            "Lot {} is {}: only stored stock is moved (put received stock away first)",
            lot.id, lot.status
        )));
    }
    Ok(lots)
}

/// How much of a lot is taken: pending picks and live move or replenish tasks (except `task_id`),
/// all of it while a live move takes its pallet whole (KI-81), and what live kit work orders at
/// its location need (KI-86). An open task clearing a cross-dock lane takes nothing: it yields.
pub async fn reserved_qty(conn: &mut SqliteConnection, lot_id: i64, task_id: Option<i64>) -> FlowResult<i64> {
    reserved_qty_except(conn, lot_id, task_id, None).await
}

/// What kit work orders reserve of a lot, leaving out `except_work_order`'s own reservation.
pub async fn kit_reserved_qty(conn: &mut SqliteConnection, lot_id: i64, except_work_order: Option<i64>) -> FlowResult<(i64, Option<i64>)> {
    Ok(query_as("SELECT COALESCE(SUM(qty), 0), MIN(work_order_id) FROM kit_reserved_v WHERE lot_id = ? AND work_order_id IS NOT ?")
        .bind(lot_id)
        .bind(except_work_order)
        .fetch_one(conn)
        .await?)
}

/// A pallet or location moved whole takes every lot on it: none may be reserved for a kit (KI-86).
async fn refuse_kit_reserved(conn: &mut SqliteConnection, lots: &[LotRow]) -> FlowResult<()> {
    for lot in lots {
        let (kit, work_order) = kit_reserved_qty(&mut *conn, lot.id, None).await?;
        if let Some(wo) = work_order.filter(|_| kit > 0) {
            return Err(FlowError::Conflict(format!("{kit} of lot {} are reserved for kit work order {wo} at this location; move the rest lot by lot", lot.id)));
        }
    }
    Ok(())
}

/// [reserved_qty], not counting what kit work order `except_work_order` reserves for itself.
pub async fn reserved_qty_except(conn: &mut SqliteConnection, lot_id: i64, task_id: Option<i64>, except_work_order: Option<i64>) -> FlowResult<i64> {
    let (kit, _) = kit_reserved_qty(&mut *conn, lot_id, except_work_order).await?;
    let others: i64 = query_scalar(sql(format!(
        "SELECT COALESCE((SELECT SUM(qty) FROM picks WHERE lot_id = ? AND status = 'PENDING' AND active), 0)
              + COALESCE((SELECT SUM(COALESCE(t.qty, 0)) FROM work_tasks t WHERE t.lot_id = ? AND t.kind IN ('MOVE', 'REPLENISH')
                    AND t.status IN {LIVE} AND t.active AND t.id IS NOT ?
                    AND NOT (t.status = 'OPEN' AND COALESCE(t.ref_type, '') = 'CROSS_DOCK')), 0)
              + COALESCE((SELECT l.item_qty FROM lots l WHERE l.id = ? AND EXISTS (
                    SELECT 1 FROM work_tasks t WHERE t.lot_id IS NULL AND t.pallet_id IS NOT NULL AND t.kind = 'MOVE'
                      AND t.status IN {LIVE} AND t.active AND t.id IS NOT ?
                      AND l.pallet_id IN (SELECT pt.pallet_id FROM pallet_tree_v pt WHERE pt.root_id = t.pallet_id))), 0)"
    )))
    .bind(lot_id)
    .bind(lot_id)
    .bind(task_id)
    .bind(lot_id)
    .bind(task_id)
    .fetch_one(conn)
    .await?;
    Ok(others + kit)
}

/// A storage location by id, with its occupancy not counting `except_pallet`.
pub async fn location(conn: &mut SqliteConnection, id: i64, except_pallet: Option<i64>) -> FlowResult<StorageLocation> {
    let loc: Option<StorageLocation> = query_as(sql(format!("{LOCATION_SELECT} WHERE ss.id = ? AND ss.active")))
        .bind(except_pallet)
        .bind(id)
        .fetch_optional(conn)
        .await?;
    loc.ok_or_else(|| FlowError::NotFound(format!("Storage location {id}")))
}

/// A storage location by scan code in the warehouse.
pub async fn location_by_scan(conn: &mut SqliteConnection, warehouse_id: i64, scan_code: &str) -> FlowResult<StorageLocation> {
    let id: Option<i64> = query_scalar("SELECT id FROM storage_space WHERE warehouse_id = ? AND scan_code = ? AND active")
        .bind(warehouse_id)
        .bind(scan_code.trim())
        .fetch_optional(&mut *conn)
        .await?;
    let id = id.ok_or_else(|| FlowError::NotFound(format!("Storage location {} in warehouse {warehouse_id}", scan_code.trim())))?;
    location(conn, id, None).await
}

/// A new, empty pallet in the warehouse, for stock split off a lot. Its scan code is `MV-<id>`.
pub async fn new_pallet(conn: &mut SqliteConnection, warehouse_id: i64, prefix: &str, user: &AuthenticatedUser) -> FlowResult<(i64, String)> {
    let pallet = Pallet {
        id: None,
        scan_code: format!("{prefix}-pending-{}", uuid::Uuid::new_v4()),
        load_id: None,
        warehouse_id: Some(warehouse_id),
        created_at: None,
        updated_at: None,
        created_by: None,
        updated_by: None,
        active: None,
    };
    let id = insert_pallet(user, &pallet, conn).await?;
    let scan_code = format!("{prefix}-{id}");
    query("UPDATE pallets SET scan_code = ? WHERE id = ?").bind(&scan_code).bind(id).execute(&mut *conn).await?;
    Ok((id, scan_code))
}

/// Splits `qty` off a lot into a new lot with the given status, pallet and location; returns the
/// new lot's id. The new lot keeps the lot code, best-by date, cost and received time (KI-124).
pub async fn split_lot(
    conn: &mut SqliteConnection,
    lot_id: i64,
    qty: i64,
    status: &str,
    pallet_id: i64,
    storage_id: Option<i64>,
    user_id: i64,
) -> FlowResult<i64> {
    let taken = query("UPDATE lots SET item_qty = item_qty - ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND item_qty > ?")
        .bind(qty)
        .bind(user_id)
        .bind(lot_id)
        .bind(qty)
        .execute(&mut *conn)
        .await?;
    if taken.rows_affected() == 0 {
        return Err(FlowError::Conflict(format!("Lot {lot_id} no longer has more than {qty}")));
    }
    let new_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, storage_id, created_by, updated_by, unit_cost, rma_receipt_id, received_at)
         SELECT ?, warehouse_id, sku, item_best_by_date, ?, scan_code, ?, ?, ?, ?, unit_cost, rma_receipt_id,
             (SELECT v.received_at FROM lot_received_v v WHERE v.lot_id = lots.id)
         FROM lots WHERE id = ? RETURNING id",
    )
    .bind(status)
    .bind(qty)
    .bind(pallet_id)
    .bind(storage_id)
    .bind(user_id)
    .bind(user_id)
    .bind(lot_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    // The lot's own holds go with the part split off: a held lot can't shed its hold by being
    // split (design.md §18.2).
    query(
        "INSERT INTO inventory_holds (scope_type, scope_id, warehouse_id, reason, note, status, qc_rule_id, recall_id, placed_by, placed_at, created_by, updated_by)
         SELECT 'LOT', ?, warehouse_id, reason, note, 'ACTIVE', qc_rule_id, recall_id, placed_by, placed_at, ?, ?
         FROM inventory_holds WHERE scope_type = 'LOT' AND scope_id = ? AND status = 'ACTIVE' AND active ORDER BY id",
    )
    .bind(new_id)
    .bind(user_id)
    .bind(user_id)
    .bind(lot_id)
    .execute(&mut *conn)
    .await?;
    Ok(new_id)
}

/// Where a lot goes when it leaves its pallet.
enum Target {
    /// It stays on its pallet
    Same,
    /// An existing pallet already in the destination (or empty)
    Pallet(i64),
    /// A new pallet
    New,
}

/// Moves stock to `to_storage_id` in the caller's transaction.
pub async fn move_in(conn: &mut SqliteConnection, source: Source, to_storage_id: i64, opts: &MoveOpts<'_>) -> FlowResult<MoveResult> {
    let lots = source_lots(&mut *conn, source).await?;
    let warehouse_id = lots[0].warehouse_id.unwrap_or_default();
    let mut dest = location(&mut *conn, to_storage_id, None).await?;
    if dest.warehouse_id != warehouse_id {
        return Err(FlowError::Invalid(format!("{} is in another warehouse; send stock there with a transfer", dest.name)));
    }
    if dest.space_type.as_deref() == Some("CROSS_DOCK") {
        return Err(FlowError::Invalid(format!("{} is a cross-dock lane: it takes only cross-docked stock", dest.name)));
    }
    if lots.iter().all(|l| l.storage_id == Some(dest.id)) {
        return Err(FlowError::Invalid(format!("It is already in {}", dest.name)));
    }

    // How much, and onto which pallet.
    let mut target = Target::Same;
    let mut split_qty = None;
    let slots: i64;
    match source {
        Source::Lot { id, qty } => {
            let lot = &lots[0];
            let qty = qty.unwrap_or(lot.item_qty);
            if qty <= 0 || qty > lot.item_qty {
                return Err(FlowError::Invalid(format!("Lot {id} has {}; move between 1 and {}", lot.item_qty, lot.item_qty)));
            }
            let reserved = reserved_qty(&mut *conn, id, opts.task_id).await?;
            let whole = qty == lot.item_qty;
            // A kit's reservation stays at its assembly location (KI-86): the stock can't leave it
            let (kit, work_order) = kit_reserved_qty(&mut *conn, id, None).await?;
            if let Some(wo) = work_order.filter(|_| kit > 0 && qty > lot.item_qty - kit) {
                return Err(FlowError::Conflict(format!(
                    "{kit} of lot {id} are reserved for kit work order {wo} at this location; {} are free to move",
                    (lot.item_qty - kit).max(0)
                )));
            }
            if !whole && qty > lot.item_qty - reserved {
                return Err(FlowError::Conflict(format!(
                    "Only {} of lot {id} are free to move ({reserved} are allocated or being moved)",
                    (lot.item_qty - reserved).max(0)
                )));
            }
            let pallet_lots: i64 = query_scalar("SELECT COUNT(*) FROM lots WHERE pallet_id = ? AND active AND item_qty > 0 AND id <> ?")
                .bind(lot.pallet_id)
                .bind(id)
                .fetch_one(&mut *conn)
                .await?;
            if let Some(code) = opts.to_pallet_scan_code.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                let pallet: Option<(i64, Option<i64>)> = query_as("SELECT id, warehouse_id FROM pallets WHERE scan_code = ? AND active ORDER BY id DESC LIMIT 1")
                    .bind(code)
                    .fetch_optional(&mut *conn)
                    .await?;
                let (pallet_id, pallet_wh) = pallet.ok_or_else(|| FlowError::NotFound(format!("Pallet {code}")))?;
                if pallet_id == lot.pallet_id {
                    return Err(FlowError::Invalid(format!("Lot {id} is already on pallet {code}")));
                }
                let elsewhere: i64 = query_scalar("SELECT COUNT(*) FROM lots WHERE pallet_id = ? AND active AND item_qty > 0 AND (storage_id IS NOT ? OR status <> 'STORED')")
                    .bind(pallet_id)
                    .bind(dest.id)
                    .fetch_one(&mut *conn)
                    .await?;
                if pallet_wh.is_some_and(|w| w != warehouse_id) || elsewhere > 0 {
                    return Err(FlowError::Invalid(format!("Pallet {code} isn't in {}", dest.name)));
                }
                let used: i64 = query_scalar("SELECT COUNT(*) FROM lots WHERE pallet_id = ? AND active AND item_qty > 0").bind(pallet_id).fetch_one(&mut *conn).await?;
                slots = if used == 0 { 1 } else { 0 };
                target = Target::Pallet(pallet_id);
            } else if whole && pallet_lots == 0 {
                dest = location(&mut *conn, dest.id, Some(lot.pallet_id)).await?;
                slots = 1;
            } else {
                target = Target::New;
                slots = 1;
            }
            if !whole {
                split_qty = Some(qty);
            }
        }
        Source::Pallet(id) => {
            refuse_kit_reserved(&mut *conn, &lots).await?;
            dest = location(&mut *conn, dest.id, Some(id)).await?;
            slots = 1;
        }
        Source::Location(from) => {
            refuse_kit_reserved(&mut *conn, &lots).await?;
            // One slot per outermost container (design.md §16.7).
            slots = query_scalar(
                "SELECT COUNT(DISTINCT COALESCE(p.parent_id, l.pallet_id)) FROM lots l LEFT JOIN pallets p ON p.id = l.pallet_id
                 WHERE l.storage_id = ? AND l.status = 'STORED' AND l.active AND l.item_qty > 0",
            )
            .bind(from)
            .fetch_one(&mut *conn)
            .await?;
        }
    }

    // Room, temperature and size.
    let mut skus: Vec<String> = lots.iter().map(|l| l.sku.clone()).collect();
    skus.sort();
    skus.dedup();
    let needs = item_needs(&skus, &mut *conn).await?;
    let mut probe = dest.clone();
    probe.occupied = if opts.skip_capacity || slots == 0 { 0 } else { dest.occupied + slots - 1 };
    if opts.skip_capacity || slots == 0 {
        probe.capacity = probe.capacity.max(1);
    }
    if let Some(reason) = unfit_reason(&probe, &needs) {
        return Err(FlowError::Invalid(format!("It can't go there: {reason}")));
    }

    // Holds (design.md §16.4).
    let ids: Vec<i64> = lots.iter().map(|l| l.id).collect();
    let reasons = crate::quality::service::held_reasons(&mut *conn, &ids).await?;
    let held = !reasons.is_empty();
    // Returns waiting for a disposition may also go to a returns area, and stock being
    // refurbished to a refurbish area (design.md §18.2).
    let only = |r: &str| reasons.values().all(|rs| rs.iter().all(|x| x == r));
    let space = dest.space_type.as_deref().unwrap_or_default();
    let allowed = is_quarantine(&dest)
        || (space == crate::returns::rma::RETURNS_SPACE && only(crate::returns::rma::RETURN_PENDING))
        || (space == crate::returns::disposition::REFURBISH_SPACE && only(crate::returns::disposition::REFURBISH_HOLD));
    if held && !allowed && crate::quality::service::has_quarantine(&mut *conn, warehouse_id).await? {
        return Err(FlowError::Conflict("It is on hold: it can only go to a quarantine location".to_string()));
    }
    // Recalled stock moved anywhere but quarantine: the guard (exception 25, design.md §18.4).
    if !is_quarantine(&dest) {
        for (lot, rs) in &reasons {
            if rs.iter().any(|r| r == crate::quality::service::RECALL) {
                crate::returns::recalls::guard_moved(&mut *conn, *lot, warehouse_id, &dest.name, opts.user.user_id).await?;
            }
        }
    }
    if !held && is_quarantine(&dest) {
        return Err(FlowError::Invalid(format!("{} is a quarantine location: only held stock goes there", dest.name)));
    }

    let before = ledger::snapshot(&mut *conn, &ids).await?;
    let holds = crate::quality::service::place_holds(&mut *conn, &ids).await?;
    let user_id = opts.user.user_id;
    let mut moved_ids = ids.clone();
    match source {
        Source::Lot { id, .. } => {
            let pallet_id = match target {
                Target::Same => lots[0].pallet_id,
                Target::Pallet(p) => p,
                Target::New => new_pallet(&mut *conn, warehouse_id, "MV", opts.user).await?.0,
            };
            if let Some(qty) = split_qty {
                let new_id = split_lot(&mut *conn, id, qty, lot_status::STORED, pallet_id, Some(dest.id), user_id).await?;
                // The serials named go with the part moved (design.md §16.8).
                crate::serials::service::follow_split(&mut *conn, id, new_id, qty, opts.serials.as_deref(), user_id).await?;
                moved_ids = vec![new_id];
            } else {
                query("UPDATE lots SET storage_id = ?, pallet_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                    .bind(dest.id)
                    .bind(pallet_id)
                    .bind(user_id)
                    .bind(id)
                    .execute(&mut *conn)
                    .await?;
            }
        }
        _ => {
            for id in &ids {
                query("UPDATE lots SET storage_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                    .bind(dest.id)
                    .bind(user_id)
                    .bind(id)
                    .execute(&mut *conn)
                    .await?;
            }
        }
    }
    let mut all = ids.clone();
    all.extend(moved_ids.iter().filter(|id| !ids.contains(id)));
    let after = ledger::snapshot(&mut *conn, &all).await?;
    let mut cause = ledger::Cause::new(ledger::txn_type::MOVE, opts.ref_type, opts.ref_id.unwrap_or(ids[0]), user_id);
    if let Some(reason) = opts.reason {
        cause = cause.reason(reason);
    }
    let mut note = opts.note.clone().unwrap_or_default();
    if split_qty.is_some() {
        let split = format!("split from lot {} into lot {}", ids[0], moved_ids[0]);
        note = if note.is_empty() { split } else { format!("{note}; {split}") };
    }
    if !note.is_empty() {
        cause = cause.note(note);
    }
    ledger::record(&mut *conn, &cause, &before, &after).await?;

    // Pick tasks on lots that moved whole now start from the new place.
    for id in moved_ids.iter().filter(|id| ids.contains(id)) {
        query(sql(format!(
            "UPDATE work_tasks SET from_storage_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE kind = 'PICK' AND lot_id = ? AND status IN {LIVE}"
        )))
        .bind(dest.id)
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    }

    // A container taken out of the one it was in is no longer nested (design.md §16.7).
    if let Source::Pallet(id) = source {
        query("UPDATE pallets SET parent_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND parent_id IS NOT NULL")
            .bind(user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    // Held stock stays held when it leaves the held location or pallet (design.md §16.4).
    let stock: Vec<(i64, i64)> = if split_qty.is_some() { vec![(ids[0], moved_ids[0])] } else { ids.iter().map(|id| (*id, *id)).collect() };
    crate::quality::service::keep_holds(&mut *conn, &holds, &stock, user_id).await?;

    let mut lots_after = Vec::new();
    for id in &moved_ids {
        let lot: Option<MovedLot> = query_as(
            "SELECT l.id AS lot_id, l.sku, l.item_qty AS qty, l.pallet_id, p.scan_code AS pallet_scan_code FROM lots l LEFT JOIN pallets p ON p.id = l.pallet_id WHERE l.id = ?",
        )
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        lots_after.extend(lot);
    }
    let to = location(&mut *conn, dest.id, None).await?;
    if opts.task_id.is_none() {
        // Moved by hand, so a task to clear its cross-dock lane may have less to do (§17.8)
        crate::receiving::cross_dock::clear_lanes(&mut *conn, user_id).await?;
    }
    Ok(MoveResult { lots: lots_after, to })
}

// ------------------------------------------------------------------------------ tasks

/// A MOVE or REPLENISH task.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MoveTask {
    pub id: i64,
    pub warehouse_id: i64,
    /// MOVE or REPLENISH
    pub kind: String,
    /// OPEN, ASSIGNED, IN_PROGRESS, DONE or CANCELLED
    pub status: String,
    pub lot_id: Option<i64>,
    /// For a whole-pallet move
    pub pallet_id: Option<i64>,
    pub sku: Option<String>,
    pub lot_scan_code: Option<String>,
    /// The pallet to take (the lot's, or the one moved whole)
    pub pallet_scan_code: Option<String>,
    /// Base units, for a lot (the whole lot when it was created without one)
    pub qty: Option<i64>,
    pub from_storage_id: Option<i64>,
    pub from_storage_name: Option<String>,
    pub from_storage_scan_code: Option<String>,
    /// Where it goes; empty = wherever the worker scans
    pub to_storage_id: Option<i64>,
    pub to_storage_name: Option<String>,
    pub to_storage_scan_code: Option<String>,
    /// 1 (most urgent) to 5
    pub priority: i64,
    pub assigned_to: Option<i64>,
    pub assigned_to_name: Option<String>,
    /// PICK_FACE (replenishment), KIT_WORK_ORDER or CROSS_DOCK (clearing a lane)
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub note: Option<String>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub finished_at: Option<chrono::DateTime<chrono::Utc>>,
}

const TASK_SELECT: &str = "SELECT t.id, t.warehouse_id, t.kind, t.status, t.lot_id, t.pallet_id, lo.sku, lo.scan_code AS lot_scan_code,
        p.scan_code AS pallet_scan_code, t.qty, t.from_storage_id, f.name AS from_storage_name, f.scan_code AS from_storage_scan_code,
        t.to_storage_id, d.name AS to_storage_name, d.scan_code AS to_storage_scan_code, t.priority, t.assigned_to,
        CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS assigned_to_name,
        t.ref_type, t.ref_id, t.note, t.created_at, t.finished_at
    FROM work_tasks t
    LEFT JOIN lots lo ON lo.id = t.lot_id
    LEFT JOIN pallets p ON p.id = COALESCE(t.pallet_id, lo.pallet_id)
    LEFT JOIN storage_space f ON f.id = t.from_storage_id
    LEFT JOIN storage_space d ON d.id = t.to_storage_id
    LEFT JOIN users u ON u.id = t.assigned_to
    WHERE t.kind IN ('MOVE', 'REPLENISH') AND t.active";

/// A move task to create (`POST /tasks/moves`). Give `lotId` or `palletId`.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MoveTaskDto {
    pub lot_id: Option<i64>,
    pub pallet_id: Option<i64>,
    /// Where it goes; left out, the worker chooses
    pub to_storage_id: Option<i64>,
    /// For a lot, base units (the whole lot when left out)
    pub qty: Option<i64>,
    /// 1 (most urgent) to 5; 3 when left out
    pub priority: Option<i64>,
    pub note: Option<String>,
}

/// Confirming a move task: scan where it went.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmMoveTaskDto {
    pub to_storage_scan_code: String,
    /// Less than the task's quantity when that is all there was
    pub qty: Option<i64>,
    pub to_pallet_scan_code: Option<String>,
    /// For serialized items: the serials moved
    pub serials: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default)]
pub struct TaskFilter {
    pub warehouse_id: Option<i64>,
    pub kind: Option<String>,
    pub statuses: Vec<String>,
    pub assigned_to: Option<i64>,
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
}

pub async fn find_task(conn: &mut SqliteConnection, id: i64) -> FlowResult<MoveTask> {
    let task: Option<MoveTask> = query_as(sql(format!("{TASK_SELECT} AND t.id = ?"))).bind(id).fetch_optional(conn).await?;
    task.ok_or_else(|| FlowError::NotFound(format!("Move task {id}")))
}

pub async fn find_tasks(conn: &mut SqliteConnection, filter: &TaskFilter) -> FlowResult<Vec<MoveTask>> {
    let statuses = filter.statuses.join(",");
    Ok(query_as(sql(format!(
        "{TASK_SELECT} AND (? IS NULL OR t.warehouse_id = ?) AND (? IS NULL OR t.kind = ?) AND (? = '' OR instr(',' || ? || ',', ',' || t.status || ',') > 0)
           AND (? IS NULL OR t.assigned_to = ?) AND (? IS NULL OR t.ref_type = ?) AND (? IS NULL OR t.ref_id = ?)
         ORDER BY t.status NOT IN {LIVE}, t.priority, t.id DESC LIMIT 500"
    )))
    .bind(filter.warehouse_id)
    .bind(filter.warehouse_id)
    .bind(&filter.kind)
    .bind(&filter.kind)
    .bind(&statuses)
    .bind(&statuses)
    .bind(filter.assigned_to)
    .bind(filter.assigned_to)
    .bind(&filter.ref_type)
    .bind(&filter.ref_type)
    .bind(filter.ref_id)
    .bind(filter.ref_id)
    .fetch_all(conn)
    .await?)
}

/// Creates a MOVE or REPLENISH task; returns its id.
pub async fn create_task(conn: &mut SqliteConnection, kind: &str, dto: &MoveTaskDto, reference: (Option<&str>, Option<i64>), user_id: i64) -> FlowResult<i64> {
    let source = match (dto.lot_id, dto.pallet_id) {
        (Some(id), None) => Source::Lot { id, qty: dto.qty },
        (None, Some(id)) => Source::Pallet(id),
        _ => return Err(FlowError::Invalid("Give lotId or palletId".to_string())),
    };
    let priority = dto.priority.unwrap_or(3);
    if !(1..=5).contains(&priority) {
        return Err(FlowError::Invalid("priority is 1 (most urgent) to 5".to_string()));
    }
    let lots = source_lots(&mut *conn, source).await?;
    let warehouse_id = lots[0].warehouse_id.unwrap_or_default();
    let mut qty = None;
    if let Source::Lot { id, qty: wanted } = source {
        let q = wanted.unwrap_or(lots[0].item_qty);
        let free = lots[0].item_qty - reserved_qty(&mut *conn, id, None).await?;
        if q <= 0 || q > free {
            return Err(FlowError::Conflict(format!("Only {} of lot {id} are free to move", free.max(0))));
        }
        qty = Some(q);
    }
    if let Some(to) = dto.to_storage_id {
        let loc = location(&mut *conn, to, None).await?;
        if loc.warehouse_id != warehouse_id {
            return Err(FlowError::Invalid(format!("{} is in another warehouse", loc.name)));
        }
        // One someone asks for; a face's refill or a slotting leg checks for itself (KI-80)
        if reference.0.is_none() && crate::quality::service::location_held(&mut *conn, to).await? {
            return Err(FlowError::Invalid(format!("{} is on hold: nothing new goes there", loc.name)));
        }
    }
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO work_tasks (warehouse_id, kind, status, lot_id, pallet_id, qty, from_storage_id, to_storage_id, priority, ref_type, ref_id, note, created_by, updated_by)
         VALUES (?, ?, 'OPEN', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(warehouse_id)
    .bind(kind)
    .bind(dto.lot_id)
    .bind(dto.pallet_id)
    .bind(qty)
    .bind(lots[0].storage_id)
    .bind(dto.to_storage_id)
    .bind(priority)
    .bind(reference.0)
    .bind(reference.1)
    .bind(dto.note.as_deref().map(str::trim).filter(|n| !n.is_empty()))
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    )
}

async fn live(conn: &mut SqliteConnection, id: i64, user_id: Option<i64>) -> FlowResult<MoveTask> {
    let task = find_task(conn, id).await?;
    if !["OPEN", "ASSIGNED", "IN_PROGRESS"].contains(&task.status.as_str()) {
        return Err(FlowError::Conflict(format!("Move task {id} is {}", task.status)));
    }
    if let Some(user_id) = user_id
        && task.assigned_to.is_some_and(|a| a != user_id)
    {
        return Err(FlowError::Conflict(format!("Move task {id} is assigned to {}", task.assigned_to_name.clone().unwrap_or_else(|| "someone else".to_string()))));
    }
    Ok(task)
}

/// Does a move task: the stock goes where the worker scanned (the task's destination, when it
/// has one). Returns the done task and the move.
pub async fn confirm_task(conn: &mut SqliteConnection, id: i64, dto: &ConfirmMoveTaskDto, user: &AuthenticatedUser) -> FlowResult<(MoveTask, MoveResult)> {
    let task = live(&mut *conn, id, Some(user.user_id)).await?;
    let dest = location_by_scan(&mut *conn, task.warehouse_id, &dto.to_storage_scan_code).await?;
    if task.to_storage_id.is_some_and(|to| to != dest.id) {
        return Err(FlowError::Invalid(format!(
            "Take it to {} ({}), not {}",
            task.to_storage_name.clone().unwrap_or_default(),
            task.to_storage_scan_code.clone().unwrap_or_default(),
            dest.name
        )));
    }
    let source = match (task.lot_id, task.pallet_id) {
        (Some(lot), _) => {
            let qty = dto.qty.or(task.qty);
            if let (Some(q), Some(max)) = (qty, task.qty)
                && (q <= 0 || q > max)
            {
                return Err(FlowError::Invalid(format!("Move between 1 and {max}")));
            }
            Source::Lot { id: lot, qty }
        }
        (None, Some(pallet)) => Source::Pallet(pallet),
        _ => return Err(FlowError::Invalid(format!("Move task {id} has nothing to move"))),
    };
    let mut opts = MoveOpts::new(ledger::ref_type::WORK_TASK, user);
    opts.ref_id = Some(id);
    opts.task_id = Some(id);
    opts.to_pallet_scan_code = dto.to_pallet_scan_code.clone();
    opts.serials = dto.serials.clone();
    if task.kind == task_kind::REPLENISH {
        opts.reason = Some("REPLENISH");
        opts.skip_capacity = true;
        if opts.to_pallet_scan_code.is_none() {
            // Onto the stock already in the face, if there is a pallet there.
            opts.to_pallet_scan_code = query_scalar("SELECT p.scan_code FROM lots l JOIN pallets p ON p.id = l.pallet_id
                    WHERE l.storage_id = ? AND l.status = 'STORED' AND l.active AND l.item_qty > 0 AND l.pallet_id <> COALESCE((SELECT pallet_id FROM lots WHERE id = ?), 0)
                    ORDER BY l.id DESC LIMIT 1")
                .bind(dest.id)
                .bind(task.lot_id)
                .fetch_optional(&mut *conn)
                .await?;
        }
    }
    let result = move_in(&mut *conn, source, dest.id, &opts).await?;
    let moved: i64 = result.lots.iter().map(|l| l.qty).sum();
    query("UPDATE work_tasks SET status = 'DONE', assigned_to = COALESCE(assigned_to, ?), to_storage_id = ?, qty = CASE WHEN lot_id IS NULL THEN qty ELSE ? END,
            started_at = COALESCE(started_at, CURRENT_TIMESTAMP), finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE id = ?")
        .bind(user.user_id)
        .bind(dest.id)
        .bind(moved)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    // A slotting move goes on to its next leg, and its pick face follows (design.md §20.3)
    if task.ref_type.as_deref() == Some(crate::slotting::service::TASK_REF)
        && let Some(move_id) = task.ref_id
    {
        crate::slotting::service::advance(&mut *conn, move_id, user.user_id).await?;
    }
    Ok((find_task(conn, id).await?, result))
}

/// Cancels a live move task.
pub async fn cancel_task(conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<MoveTask> {
    let task = live(&mut *conn, id, None).await?;
    query("UPDATE work_tasks SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if task.ref_type.as_deref() == Some(crate::slotting::service::TASK_REF)
        && let Some(move_id) = task.ref_id
    {
        crate::slotting::service::task_cancelled(&mut *conn, move_id, id).await?;
    }
    find_task(conn, id).await
}
