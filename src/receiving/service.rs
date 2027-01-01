//! Putaway (agent_docs/design.md §13): choosing a storage location for a received pallet and
//! recording that it was stored there.
//!
//! A location can take a pallet when all of these hold:
//! - it has room: fewer stored pallets than its `capacity`;
//! - temperature: for every item on the pallet with a temperature range, the location has a
//!   temperature inside that range (a location with no temperature only takes items without one);
//! - size: every item's unit dimensions fit the shelf's, where both are known.
//!
//! Suggestions prefer the item's preferred region, then the region the SKU was last stored in,
//! then the `default_storage_region` setting, then any region; within that, the lowest id.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::inventory::ledger;
use crate::loads::{find_lots_for_pallet, lot_status, Lot, LotDto, Pallet, PalletDto};

/// A storage space and how full it is.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StorageLocation {
    pub id: i64,
    pub name: String,
    pub storage_region: Option<String>,
    pub scan_code: String,
    pub warehouse_id: i64,
    /// How many pallets it holds
    pub capacity: i64,
    /// How many pallets are stored in it now
    pub occupied: i64,
    pub temperature: Option<f64>,
    /// SHELF, RACK, FLOOR, CROSS_DOCK or QUARANTINE
    pub space_type: Option<String>,
    /// Why the location itself is on hold (its first LOCATION hold's reason), if it is
    #[serde(skip)]
    pub on_hold: Option<String>,
    #[serde(skip)]
    pub width: Option<f64>,
    #[serde(skip)]
    pub height: Option<f64>,
    #[serde(skip)]
    pub depth: Option<f64>,
}

/// What an item needs from a location.
#[derive(Debug, Clone, FromRow)]
pub struct ItemNeeds {
    pub sku: String,
    pub temperture_min: Option<f64>,
    pub temperture_max: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub depth: Option<f64>,
}

/// A pallet found by its scan code, with its lots and load.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScannedPallet {
    #[serde(flatten)]
    pub pallet: PalletDto,
    pub load_type: Option<String>,
    pub load_status: Option<String>,
    /// RECEIVE, PUTAWAY, CROSS_DOCK or NONE: what the floor should do with the pallet next
    pub next_step: String,
    /// Where its lots are stored, if they are
    pub storage: Option<StorageLocation>,
    /// For CROSS_DOCK: where the needed stock goes and for which orders (design.md §17.8)
    pub cross_dock: Option<super::cross_dock::CrossDockPlan>,
    /// When stock on it is held, what the floor should know, e.g. "QC hold: take it to quarantine" (design.md §16.4)
    pub hold_note: Option<String>,
}

/// The result of a putaway.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PutawayResult {
    pub pallet_id: i64,
    pub storage: StorageLocation,
    /// How many lots were stored
    pub lots: u64,
}

/// Stored pallets in each storage space, not counting `except_pallet` (so a pallet being
/// moved doesn't block itself).
pub(crate) const LOCATION_SELECT: &str = "SELECT ss.id, ss.name, ss.storage_region, ss.scan_code, ss.warehouse_id, ss.capacity,
        -- A container inside another takes no slot of its own (design.md §16.7).
        (SELECT COUNT(DISTINCT COALESCE(p.parent_id, l.pallet_id)) FROM lots l LEFT JOIN pallets p ON p.id = l.pallet_id
          WHERE l.storage_id = ss.id AND l.status = 'STORED' AND l.active AND COALESCE(p.parent_id, l.pallet_id) IS NOT ?) AS occupied,
        CAST(ss.temperture AS FLOAT) AS temperature,
        ss.space_type,
        (SELECT h.reason FROM inventory_holds h
          WHERE h.scope_type = 'LOCATION' AND h.scope_id = ss.id AND h.status = 'ACTIVE' AND h.active ORDER BY h.id LIMIT 1) AS on_hold,
        CAST(ss.shelf_width AS FLOAT) AS width,
        CAST(ss.shelf_height AS FLOAT) AS height,
        CAST(ss.shelf_depth AS FLOAT) AS depth
    FROM storage_space ss";

async fn find_locations(warehouse_id: i64, except_pallet: Option<i64>, conn: &mut SqliteConnection) -> Result<Vec<StorageLocation>, sqlx::Error> {
    // Cross-dock lanes take only cross-docked stock (§17.8).
    query_as(sqlx::AssertSqlSafe(format!("{LOCATION_SELECT} WHERE ss.warehouse_id = ? AND ss.active AND ss.space_type <> 'CROSS_DOCK' ORDER BY ss.id")))
        .bind(except_pallet)
        .bind(warehouse_id)
        .fetch_all(conn)
        .await
}

pub(crate) async fn find_location_by_scan_code(warehouse_id: i64, scan_code: &str, except_pallet: Option<i64>, conn: &mut SqliteConnection) -> FlowResult<StorageLocation> {
    let location: Option<StorageLocation> = query_as(sqlx::AssertSqlSafe(format!("{LOCATION_SELECT} WHERE ss.warehouse_id = ? AND ss.scan_code = ? AND ss.active")))
        .bind(except_pallet)
        .bind(warehouse_id)
        .bind(scan_code.trim())
        .fetch_optional(conn)
        .await?;
    location.ok_or_else(|| FlowError::NotFound(format!("Storage location {} in warehouse {warehouse_id}", scan_code.trim())))
}

pub(crate) async fn find_location(id: i64, conn: &mut SqliteConnection) -> Result<Option<StorageLocation>, sqlx::Error> {
    query_as(sqlx::AssertSqlSafe(format!("{LOCATION_SELECT} WHERE ss.id = ?")))
        .bind(None::<i64>)
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub(crate) async fn item_needs(skus: &[String], conn: &mut SqliteConnection) -> Result<Vec<ItemNeeds>, sqlx::Error> {
    let mut needs = Vec::new();
    for sku in skus {
        let item: Option<ItemNeeds> = query_as("SELECT sku,
                CAST(temperture_min AS FLOAT) AS temperture_min, CAST(temperture_max AS FLOAT) AS temperture_max,
                CAST(default_uom_width AS FLOAT) AS width, CAST(default_uom_height AS FLOAT) AS height,
                CAST(default_uom_depth AS FLOAT) AS depth
            FROM items WHERE sku = ?")
            .bind(sku)
            .fetch_optional(&mut *conn)
            .await?;
        needs.extend(item);
    }
    Ok(needs)
}

/// Why `location` can't take a pallet of `items`, or `None` if it can.
pub fn unfit_reason(location: &StorageLocation, items: &[ItemNeeds]) -> Option<String> {
    // Nothing new goes into a held location (KI-80), except a quarantine one: what goes there is
    // held already, and it may have nowhere else to go.
    if let Some(why) = location.on_hold.as_deref().filter(|_| !is_quarantine(location)) {
        return Some(format!("{} is on hold ({why})", location.name));
    }
    if location.occupied >= location.capacity {
        return Some(format!("{} is full ({} of {} pallets)", location.name, location.occupied, location.capacity));
    }
    for item in items {
        if item.temperture_min.is_some() || item.temperture_max.is_some() {
            let min = item.temperture_min.unwrap_or(f64::MIN);
            let max = item.temperture_max.unwrap_or(f64::MAX);
            let range = format!(
                "{}..{}",
                item.temperture_min.map(|t| t.to_string()).unwrap_or_default(),
                item.temperture_max.map(|t| t.to_string()).unwrap_or_default()
            );
            match location.temperature {
                None => return Some(format!("{} needs {range}°, and {} has no temperature", item.sku, location.name)),
                Some(t) if t < min || t > max => {
                    return Some(format!("{} needs {range}°, and {} is {t}°", item.sku, location.name))
                }
                Some(_) => {}
            }
        }
        let fits = |item: Option<f64>, shelf: Option<f64>| match (item, shelf) {
            (Some(item), Some(shelf)) => item <= shelf,
            _ => true,
        };
        if !(fits(item.width, location.width) && fits(item.height, location.height) && fits(item.depth, location.depth)) {
            return Some(format!("{} is too big for {}", item.sku, location.name));
        }
    }
    None
}

/// The region the pallet should go to, if any is preferred.
async fn preferred_region(lots: &[Lot], app_state: &AppState, conn: &mut SqliteConnection) -> Result<Option<String>, sqlx::Error> {
    let Some(lot) = lots.first() else { return Ok(None) };
    let item_region: Option<Option<String>> = query_scalar("SELECT prefered_storage_region FROM items WHERE sku = ?")
        .bind(&lot.sku)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(region) = item_region.flatten().filter(|r| !r.trim().is_empty()) {
        return Ok(Some(region));
    }
    let previous: Option<Option<String>> = query_scalar("SELECT ss.storage_region FROM lots
        JOIN storage_space ss ON lots.storage_id = ss.id
        WHERE lots.sku = ? AND lots.warehouse_id IS ? AND lots.pallet_id <> ?
        ORDER BY lots.updated_at DESC, lots.id DESC LIMIT 1")
        .bind(&lot.sku)
        .bind(lot.warehouse_id)
        .bind(lot.pallet_id)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(region) = previous.flatten().filter(|r| !r.trim().is_empty()) {
        return Ok(Some(region));
    }
    let setting = app_state.get_setting_as_string_or_default(lot.warehouse_id.unwrap_or(0), "default_storage_region", "");
    Ok(Some(setting).filter(|r| !r.trim().is_empty()))
}

async fn find_pallet(pallet_id: i64, conn: &mut SqliteConnection) -> FlowResult<Pallet> {
    let pallet: Option<Pallet> = query_as("SELECT * FROM pallets WHERE id = ? AND active")
        .bind(pallet_id)
        .fetch_optional(conn)
        .await?;
    pallet.ok_or_else(|| FlowError::NotFound(format!("Pallet {pallet_id}")))
}

fn distinct_skus(lots: &[Lot]) -> Vec<String> {
    let mut skus: Vec<String> = lots.iter().map(|lot| lot.sku.clone()).collect();
    skus.sort();
    skus.dedup();
    skus
}

/// The pallet's lots, checked ready for putaway: it has lots, and all are received (or stored,
/// to move it).
fn check_ready_for_putaway(pallet: &Pallet, lots: &[Lot]) -> FlowResult<()> {
    let id = pallet.id.unwrap_or_default();
    if lots.is_empty() {
        return Err(FlowError::Invalid(format!("Pallet {id} has no lots to put away")));
    }
    if lots.iter().any(|lot| lot.status == lot_status::INCOMING) {
        return Err(FlowError::Invalid(format!("Pallet {id} must be received before it is put away")));
    }
    if let Some(lot) = lots.iter().find(|lot| lot.status != lot_status::RECEIVED && lot.status != lot_status::STORED) {
        return Err(FlowError::Invalid(format!("Pallet {id} can't be put away: lot {} is {}", lot.id.unwrap_or_default(), lot.status)));
    }
    Ok(())
}

/// Whether a location is a quarantine location.
pub(crate) fn is_quarantine(loc: &StorageLocation) -> bool {
    loc.space_type.as_deref() == Some(crate::quality::service::QUARANTINE)
}

/// Whether a location is a returns staging area or a refurbish bench (design.md §18): only the
/// returns flow puts stock there, never putaway.
fn is_returns_area(loc: &StorageLocation) -> bool {
    matches!(loc.space_type.as_deref(), Some(crate::returns::rma::RETURNS_SPACE) | Some(crate::returns::disposition::REFURBISH_SPACE))
}

/// Keeps the locations stock may go to (design.md §16.4): held stock only to quarantine
/// locations when the warehouse has any, other stock never to them; returns areas never.
async fn quarantine_rule(conn: &mut SqliteConnection, warehouse_id: i64, held: bool, locations: Vec<StorageLocation>) -> FlowResult<Vec<StorageLocation>> {
    let quarantine = crate::quality::service::has_quarantine(conn, warehouse_id).await?;
    Ok(locations
        .into_iter()
        .filter(|loc| !is_returns_area(loc))
        .filter(|loc| if held && quarantine { is_quarantine(loc) } else { !is_quarantine(loc) })
        .collect())
}

/// Whether any of the lots is held.
async fn any_held(conn: &mut SqliteConnection, lots: &[Lot]) -> FlowResult<bool> {
    let ids: Vec<i64> = lots.iter().filter_map(|l| l.id).collect();
    Ok(!crate::quality::service::held_reasons(conn, &ids).await?.is_empty())
}

/// The locations that can take a received pallet, best first, and why the others can't
/// (each reason with how many locations it applies to).
pub async fn putaway_candidates(pallet_id: i64, app_state: &AppState) -> FlowResult<(Vec<StorageLocation>, HashMap<String, usize>)> {
    let mut conn = app_state.pool.acquire().await?;
    let pallet = find_pallet(pallet_id, &mut conn).await?;
    let lots = find_lots_for_pallet(pallet_id, &app_state.pool).await?;
    check_ready_for_putaway(&pallet, &lots)?;
    let warehouse_id = pallet.warehouse_id.or(lots[0].warehouse_id).unwrap_or_default();

    let skus = distinct_skus(&lots);
    let needs = item_needs(&skus, &mut conn).await?;
    let region = preferred_region(&lots, app_state, &mut conn).await?;
    let held = any_held(&mut conn, &lots).await?;
    let locations = find_locations(warehouse_id, Some(pallet_id), &mut conn).await?;
    let mut locations = quarantine_rule(&mut conn, warehouse_id, held, locations).await?;
    // Preferred region first; the sort is stable, so ids stay in order within each group.
    // A held quarantine location only when no other fits.
    locations.sort_by_key(|loc| (loc.on_hold.is_some(), region.is_none() || loc.storage_region != region));

    let mut fits = Vec::new();
    let mut reasons: HashMap<String, usize> = HashMap::new();
    for location in locations {
        match unfit_reason(&location, &needs) {
            None => fits.push(location),
            Some(reason) => *reasons.entry(reason).or_default() += 1,
        }
    }
    Ok((fits, reasons))
}

/// The best storage location for a received pallet. If none fits, a "no storage available"
/// exception is raised and the error says why the nearest candidates were rejected.
pub async fn suggest_putaway(pallet_id: i64, app_state: &AppState) -> FlowResult<StorageLocation> {
    let (fits, reasons) = putaway_candidates(pallet_id, app_state).await?;
    if let Some(best) = fits.into_iter().next() {
        return Ok(best);
    }
    let mut conn = app_state.pool.acquire().await?;
    let pallet = find_pallet(pallet_id, &mut conn).await?;
    let lots = find_lots_for_pallet(pallet_id, &app_state.pool).await?;
    let warehouse_id = pallet.warehouse_id.or(lots[0].warehouse_id).unwrap_or_default();
    let skus = distinct_skus(&lots);

    let ex = ExceptionDto::new(
        format!("No storage location can take pallet {} ({})", pallet.scan_code, skus.join(", ")),
        warehouse_id,
        ExceptionLevel::Error,
        ExceptionCode::NoStorageAvailable,
        pallet_id,
    );
    add_unique_exception(ex, app_state).await?;
    let mut reasons: Vec<String> = reasons.into_keys().collect();
    reasons.sort();
    reasons.truncate(3);
    Err(FlowError::NotFound(format!(
        "A storage location for pallet {pallet_id} in warehouse {warehouse_id}{}",
        if reasons.is_empty() { String::new() } else { format!(" ({})", reasons.join("; ")) }
    )))
}

/// Stores the pallet's lots in the location with this scan code (the one suggested or any other
/// that fits): they become `STORED` there.
pub async fn put_away_pallet(pallet_id: i64, storage_scan_code: &str, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<PutawayResult> {
    let mut trans = crate::db::begin_write(&pool).await?;
    let pallet = find_pallet(pallet_id, &mut trans).await?;
    // With the containers in it (design.md §16.7).
    let lots: Vec<Lot> = query_as("SELECT * FROM lots WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) ORDER BY id")
        .bind(pallet_id)
        .fetch_all(&mut *trans)
        .await?;
    check_ready_for_putaway(&pallet, &lots)?;
    let warehouse_id = pallet.warehouse_id.or(lots[0].warehouse_id).unwrap_or_default();

    let location = find_location_by_scan_code(warehouse_id, storage_scan_code, Some(pallet_id), &mut trans).await?;
    let skus = distinct_skus(&lots);
    let needs = item_needs(&skus, &mut trans).await?;
    if let Some(reason) = unfit_reason(&location, &needs) {
        return Err(FlowError::Invalid(format!("Pallet {pallet_id} can't go there: {reason}")));
    }
    if any_held(&mut trans, &lots).await? && !is_quarantine(&location) && crate::quality::service::has_quarantine(&mut trans, warehouse_id).await? {
        return Err(FlowError::Conflict(format!("Pallet {pallet_id} is on hold: put it in a quarantine location")));
    }

    let before = ledger::snapshot_pallet(&mut trans, pallet_id).await?;
    let ids: Vec<i64> = lots.iter().filter_map(|l| l.id).collect();
    let holds = crate::quality::service::place_holds(&mut trans, &ids).await?;
    let result = query("UPDATE lots SET storage_id = ?, status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) AND status IN (?, ?)")
        .bind(location.id)
        .bind(lot_status::STORED)
        .bind(user.user_id)
        .bind(pallet_id)
        .bind(lot_status::RECEIVED)
        .bind(lot_status::STORED)
        .execute(&mut *trans)
        .await?;
    // Moved out of a held location, it stays held (design.md §16.4)
    let stock: Vec<(i64, i64)> = ids.iter().map(|id| (*id, *id)).collect();
    crate::quality::service::keep_holds(&mut trans, &holds, &stock, user.user_id).await?;
    let after = ledger::snapshot_pallet(&mut trans, pallet_id).await?;
    let cause = ledger::Cause::new(ledger::txn_type::PUTAWAY, ledger::ref_type::PALLET, pallet_id, user.user_id);
    ledger::record(&mut trans, &cause, &before, &after).await?;
    let storage = find_location(location.id, &mut trans).await?.unwrap_or(location);
    // The pallet's PUTAWAY task is done (design.md §21.1)
    crate::tasks::floor::sync_floor_tasks(&mut trans, Some(storage.warehouse_id), user.user_id).await?;
    trans.commit().await?;
    Ok(PutawayResult { pallet_id, storage, lots: result.rows_affected() })
}

/// The locations in the lot's warehouse that could hold its item instead of where it is now,
/// those with the most room left first.
pub async fn locations_for_lot(lot_id: i64, pool: &SqlitePool) -> FlowResult<Vec<StorageLocation>> {
    let mut conn = pool.acquire().await?;
    let lot: Lot = query_as("SELECT * FROM lots WHERE id = ? AND active")
        .bind(lot_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Lot {lot_id}")))?;
    let needs = item_needs(&[lot.sku.clone()], &mut conn).await?;
    let warehouse_id = lot.warehouse_id.unwrap_or_default();
    let held = any_held(&mut conn, std::slice::from_ref(&lot)).await?;
    let locations = find_locations(warehouse_id, Some(lot.pallet_id), &mut conn).await?;
    let mut fits: Vec<StorageLocation> = quarantine_rule(&mut conn, warehouse_id, held, locations)
        .await?
        .into_iter()
        .filter(|loc| Some(loc.id) != lot.storage_id && unfit_reason(loc, &needs).is_none())
        .collect();
    fits.sort_by_key(|loc| (loc.on_hold.is_some(), std::cmp::Reverse(loc.capacity - loc.occupied)));
    Ok(fits)
}

/// Moves a stored lot to another location that fits it, resolving exception `exception_id`.
pub async fn move_lot(lot_id: i64, storage_id: i64, exception_id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<StorageLocation> {
    let candidates = locations_for_lot(lot_id, pool).await?;
    let Some(location) = candidates.into_iter().find(|loc| loc.id == storage_id) else {
        return Err(FlowError::Invalid(format!("Lot {lot_id} can't be moved to storage location {storage_id}")));
    };
    let mut trans = crate::db::begin_write(&pool).await?;
    let before = ledger::snapshot(&mut trans, &[lot_id]).await?;
    let holds = crate::quality::service::place_holds(&mut trans, &[lot_id]).await?;
    query("UPDATE lots SET storage_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(storage_id)
        .bind(user.user_id)
        .bind(lot_id)
        .execute(&mut *trans)
        .await?;
    crate::quality::service::keep_holds(&mut trans, &holds, &[(lot_id, lot_id)], user.user_id).await?;
    let after = ledger::snapshot(&mut trans, &[lot_id]).await?;
    let cause = ledger::Cause::new(ledger::txn_type::MOVE, ledger::ref_type::EXCEPTION, exception_id, user.user_id);
    ledger::record(&mut trans, &cause, &before, &after).await?;
    trans.commit().await?;
    Ok(location)
}

/// Finds an active pallet by its scan code, with what to do with it next.
pub async fn scan_pallet(scan_code: &str, app: &AppState) -> FlowResult<ScannedPallet> {
    let pool = &app.pool;
    let mut conn = pool.acquire().await?;
    // A GS1-128 scan of an LPN label gives "00" and the SSCC (design.md §19.4)
    let scan_code = crate::labels::service::lpn_from_scan(scan_code);
    let scan_code = scan_code.as_str();
    let pallet: Option<Pallet> = query_as("SELECT * FROM pallets WHERE scan_code = ? AND active ORDER BY id DESC LIMIT 1")
        .bind(scan_code.trim())
        .fetch_optional(&mut *conn)
        .await?;
    let pallet = pallet.ok_or_else(|| FlowError::NotFound(format!("Pallet {}", scan_code.trim())))?;
    let pallet_id = pallet.id.unwrap_or_default();
    let lots = find_lots_for_pallet(pallet_id, pool).await?;
    let load: Option<(String, String)> = query_as("SELECT load_type, status FROM loads WHERE id = ?")
        .bind(pallet.load_id)
        .fetch_optional(&mut *conn)
        .await?;

    let next_step = if lots.iter().any(|lot| lot.status == lot_status::INCOMING) {
        "RECEIVE"
    } else if !lots.is_empty() && lots.iter().all(|lot| lot.status == lot_status::RECEIVED) {
        "PUTAWAY"
    } else {
        "NONE"
    };
    let storage = match lots.iter().find_map(|lot| lot.storage_id.filter(|_| lot.status == lot_status::STORED)) {
        Some(id) => find_location(id, &mut conn).await?,
        None => None,
    };
    let cross_dock = if next_step == "PUTAWAY" { super::cross_dock::plan(&mut conn, app, pallet_id, None).await? } else { None };
    let next_step = if cross_dock.is_some() { "CROSS_DOCK" } else { next_step };
    let (load_type, load_status) = load.unzip();
    let ids: Vec<i64> = lots.iter().filter_map(|l| l.id).collect();
    let mut held = crate::quality::service::held_reasons(&mut conn, &ids).await?;
    let reasons: std::collections::BTreeSet<String> = held.values().flatten().cloned().collect();
    let hold_note = if reasons.is_empty() {
        None
    } else {
        let what = if reasons.contains(crate::quality::service::QC_PENDING) { "QC hold".to_string() } else { format!("On hold ({})", reasons.into_iter().collect::<Vec<_>>().join(", ")) };
        let warehouse_id = pallet.warehouse_id.or(lots.first().and_then(|l| l.warehouse_id)).unwrap_or_default();
        let to = if crate::quality::service::has_quarantine(&mut conn, warehouse_id).await? { ": take it to quarantine" } else { ": don't pick or ship it" };
        Some(format!("{what}{to}"))
    };
    let lots: Vec<LotDto> = lots
        .iter()
        .map(|l| {
            let mut dto = LotDto::from(l);
            dto.holds = l.id.and_then(|id| held.remove(&id));
            dto
        })
        .collect();
    Ok(ScannedPallet {
        cross_dock,
        hold_note,
        pallet: PalletDto::from(&pallet).add_lots(lots),
        load_type,
        load_status,
        next_step: next_step.to_string(),
        storage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(capacity: i64, occupied: i64, temperature: Option<f64>) -> StorageLocation {
        StorageLocation {
            id: 1,
            name: "A".into(),
            storage_region: None,
            scan_code: "A".into(),
            warehouse_id: 1,
            capacity,
            occupied,
            temperature,
            space_type: None,
            on_hold: None,
            width: Some(48.0),
            height: Some(48.0),
            depth: Some(48.0),
        }
    }

    fn item(min: Option<f64>, max: Option<f64>, width: Option<f64>) -> ItemNeeds {
        ItemNeeds { sku: "S".into(), temperture_min: min, temperture_max: max, width, height: None, depth: None }
    }

    #[test]
    fn a_full_location_is_rejected() {
        assert!(unfit_reason(&location(2, 2, None), &[]).unwrap().contains("full"));
        assert!(unfit_reason(&location(2, 1, None), &[]).is_none());
        let held = StorageLocation { on_hold: Some("DAMAGE".into()), ..location(2, 1, None) };
        assert!(unfit_reason(&held, &[]).unwrap().contains("on hold (DAMAGE)"));
        assert!(unfit_reason(&StorageLocation { space_type: Some("QUARANTINE".into()), ..held }, &[]).is_none());
    }

    #[test]
    fn temperature_must_be_in_the_item_range() {
        let cold = item(Some(32.0), Some(40.0), None);
        assert!(unfit_reason(&location(1, 0, Some(36.0)), &[cold.clone()]).is_none());
        assert!(unfit_reason(&location(1, 0, Some(70.0)), &[cold.clone()]).is_some());
        assert!(unfit_reason(&location(1, 0, None), &[cold]).unwrap().contains("no temperature"));
        assert!(unfit_reason(&location(1, 0, None), &[item(None, None, None)]).is_none());
    }

    #[test]
    fn items_must_fit_the_shelf() {
        assert!(unfit_reason(&location(1, 0, None), &[item(None, None, Some(60.0))]).unwrap().contains("too big"));
        assert!(unfit_reason(&location(1, 0, None), &[item(None, None, Some(40.0))]).is_none());
    }
}
