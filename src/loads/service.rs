use std::collections::HashSet;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{db_time, AppState, DbError, FlowError, FlowResult, IdResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::inventory::ledger;
use crate::warehouses::Dock;
use sqlx::{query, query_as, query_scalar, SqliteConnection, SqlitePool};

use super::domain::{lot_status, Load, Lot, Pallet};
use super::status::{LoadStatus, RECEIVING, SHIPPING};
use super::{CreateLoadDto, LoadDto};

/// Each load's pallet count comes from `pallets.load_id`.
pub const LOAD_COLUMNS: &str = "loads.*,
    (SELECT COUNT(*) FROM pallets p WHERE p.load_id = loads.id) AS number_of_pallets,
    (SELECT d.name FROM docks d WHERE d.id = loads.dock_id) AS dock_name,
    (SELECT c.name FROM companies c WHERE c.id = loads.carrier_company_id) AS carrier_name,
    (SELECT c.name FROM companies c WHERE c.id = loads.vendor_company_id) AS vendor_name";

pub async fn find_all_loads(pool: &SqlitePool) -> Result<Vec<Load>, DbError> {
    let loads: Vec<Load> = query_as(sqlx::AssertSqlSafe(format!("SELECT {LOAD_COLUMNS} FROM loads WHERE loads.active ORDER BY datetime(loads.expected_delivery), loads.id")))
        .fetch_all(pool)
        .await?;
    Ok(loads.into_iter().map(Load::with_next_statuses).collect())
}

pub async fn find_load(load_id: i64, conn: &mut SqliteConnection) -> FlowResult<Load> {
    let load: Option<Load> = query_as(sqlx::AssertSqlSafe(format!("SELECT {LOAD_COLUMNS} FROM loads WHERE loads.id = ? AND loads.active")))
        .bind(load_id)
        .fetch_optional(conn)
        .await?;
    load.map(Load::with_next_statuses).ok_or_else(|| FlowError::NotFound(format!("Load {load_id}")))
}

pub async fn find_pallet_by_load_id_and_scan_code(load_id: i64, scan_code: String, pool: &SqlitePool) -> FlowResult<Pallet> {
    let scan_code = crate::labels::service::lpn_from_scan(&scan_code);
    let pallet: Option<Pallet> = query_as("SELECT id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active FROM pallets WHERE scan_code = ? AND load_id = ?")
        .bind(&scan_code)
        .bind(load_id)
        .fetch_optional(pool)
        .await?;
    pallet.ok_or_else(|| FlowError::NotFound(format!("Pallet {scan_code} on load {load_id}")))
}

pub async fn find_all_pallets_for_load(load_id: i64, pool: &SqlitePool) -> Result<Vec<Pallet>, DbError> {
    let pallets = query_as("SELECT * FROM pallets WHERE load_id = ? ORDER BY id")
        .bind(load_id)
        .fetch_all(pool)
        .await?;
    Ok(pallets)
}

pub async fn find_lots_for_pallet(pallet_id: i64, pool: &SqlitePool) -> Result<Vec<Lot>, DbError> {
    // With the containers in it (design.md §16.7).
    let lots = query_as("SELECT * FROM lots WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) ORDER BY id")
        .bind(pallet_id)
        .fetch_all(pool)
        .await?;
    Ok(lots)
}

pub async fn find_lots_for_pallets(pallet_ids: Vec<i64>, pool: &SqlitePool) -> Result<Vec<Lot>, DbError> {
    if pallet_ids.is_empty() {
        return Ok(vec![]);
    }
    // The ids are numbers, so building the list into the SQL is safe.
    let id_in = pallet_ids.iter().map(|id| id.to_string()).collect::<Vec<String>>().join(",");
    let lots = query_as(sqlx::AssertSqlSafe(format!("SELECT * FROM lots WHERE pallet_id IN ({id_in}) ORDER BY id")))
        .fetch_all(pool)
        .await?;
    Ok(lots)
}

/// Loads in the warehouse expected between `start` and `end` (inclusive), read on `conn` so a
/// load inserted earlier in the same transaction is included. Finished loads don't hold a dock.
async fn find_loads_expected_between(
    warehouse_id: i64,
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
    conn: &mut SqliteConnection,
) -> Result<Vec<Load>, DbError> {
    let loads = query_as(sqlx::AssertSqlSafe(format!("SELECT {LOAD_COLUMNS} FROM loads
        WHERE loads.warehouse_id = ? AND loads.active AND loads.status NOT IN ('COMPLETED', 'CANCELLED')
          AND datetime(loads.expected_delivery) BETWEEN datetime(?) AND datetime(?)")))
        .bind(warehouse_id)
        .bind(db_time(start))
        .bind(db_time(end))
        .fetch_all(conn)
        .await?;
    Ok(loads)
}

pub async fn insert_load(user: &AuthenticatedUser, load: &Load, conn: &mut SqliteConnection) -> Result<i64, DbError> {
    let result = query("INSERT INTO loads (load_type, status, warehouse_id, customer_address_id, dock_id, reference_number, expected_delivery, carrier_company_id, vendor_company_id, created_by, updated_by) VALUES (?,?,?,?,?,?,?,?,?,?,?)")
        .bind(&load.load_type)
        .bind(&load.status)
        .bind(load.warehouse_id)
        .bind(load.customer_address_id)
        .bind(load.dock_id)
        .bind(&load.reference_number)
        .bind(load.expected_delivery)
        .bind(load.carrier_company_id)
        .bind(load.vendor_company_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(conn)
        .await?;

    Ok(result.last_insert_rowid())
}

pub async fn insert_pallet(user: &AuthenticatedUser, pallet: &Pallet, conn: &mut SqliteConnection) -> IdResult {
    let result = query("INSERT INTO pallets (scan_code, load_id, warehouse_id, created_by, updated_by) VALUES (?,?,?,?,?)")
        .bind(&pallet.scan_code)
        .bind(pallet.load_id)
        .bind(pallet.warehouse_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(conn)
        .await?;

    Ok(result.last_insert_rowid())
}

/// The SKUs in `skus` that aren't in `items`, each once, in the order given.
pub async fn unknown_skus<'a>(skus: impl IntoIterator<Item = &'a str>, conn: &mut SqliteConnection) -> Result<Vec<String>, DbError> {
    let mut unknown: Vec<String> = Vec::new();
    for sku in skus {
        let sku = sku.trim();
        let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)")
            .bind(sku)
            .fetch_one(&mut *conn)
            .await?;
        if !known && !unknown.iter().any(|it| it == sku) {
            unknown.push(sku.to_string());
        }
    }
    Ok(unknown)
}

/// Whether an active pallet already has this scan code.
pub async fn pallet_scan_code_in_use(scan_code: &str, conn: &mut SqliteConnection) -> Result<bool, DbError> {
    Ok(query_scalar("SELECT EXISTS(SELECT 1 FROM pallets WHERE scan_code = ? AND active)")
        .bind(scan_code)
        .fetch_one(conn)
        .await?)
}

/// Converts every lot and line quantity sent in another unit, or by GTIN, to the item's SKU
/// and base units (design.md §16.2), before the load is checked.
async fn to_base_units(create: &mut CreateLoadDto, conn: &mut SqliteConnection) -> FlowResult<()> {
    for lot in create.pallets.iter_mut().flat_map(|p| p.lots.iter_mut()) {
        let (sku, qty) = crate::inventory::uom::to_base(conn, &lot.sku, lot.gtin.as_deref(), lot.uom.as_deref(), lot.item_qty).await?;
        (lot.sku, lot.item_qty, lot.gtin, lot.uom) = (sku, qty, None, None);
    }
    for line in create.lines.iter_mut() {
        let (sku, qty) = crate::inventory::uom::to_base(conn, &line.sku, line.gtin.as_deref(), line.uom.as_deref(), line.qty).await?;
        (line.sku, line.qty, line.gtin, line.uom) = (sku, qty, None, None);
    }
    Ok(())
}

/// Checks a new load before anything is saved.
async fn validate_new_load(create: &CreateLoadDto, conn: &mut SqliteConnection) -> FlowResult<()> {
    let load = &create.load;
    if load.load_type != RECEIVING && load.load_type != SHIPPING {
        return Err(FlowError::Invalid(format!("Load type must be {RECEIVING} or {SHIPPING}, not {:?}", load.load_type)));
    }
    let warehouse: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)")
        .bind(load.warehouse_id)
        .fetch_one(&mut *conn)
        .await?;
    if !warehouse {
        return Err(FlowError::Invalid(format!("Unknown warehouse {}", load.warehouse_id)));
    }
    if let Some(carrier) = load.carrier_company_id {
        let is_carrier: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND is_carrier AND active)")
            .bind(carrier)
            .fetch_one(&mut *conn)
            .await?;
        if !is_carrier {
            return Err(FlowError::Invalid(format!("Company {carrier} isn't a carrier")));
        }
    }
    if let Some(vendor) = load.vendor_company_id {
        if load.load_type != RECEIVING {
            return Err(FlowError::Invalid("Only a receiving load has a vendor".to_string()));
        }
        crate::receipts::service::check_vendor(conn, vendor).await?;
    }

    let skus: Vec<&str> = if load.load_type == RECEIVING {
        if !create.lines.is_empty() {
            return Err(FlowError::Invalid("A receiving load lists its pallets, not lines".to_string()));
        }
        let mut seen = HashSet::new();
        for pallet in &create.pallets {
            let code = pallet.scan_code.trim();
            if code.is_empty() {
                return Err(FlowError::Invalid("Every pallet needs a scan code".to_string()));
            }
            if !seen.insert(code) {
                return Err(FlowError::Invalid(format!("Pallet {code} is listed twice")));
            }
            if pallet_scan_code_in_use(code, conn).await? {
                return Err(FlowError::Conflict(format!("Pallet {code} already exists")));
            }
            if let Some(lot) = pallet.lots.iter().find(|lot| lot.item_qty <= 0) {
                return Err(FlowError::Invalid(format!("Lot of {} on pallet {code} needs a quantity above 0", lot.sku)));
            }
        }
        create.pallets.iter().flat_map(|p| p.lots.iter().map(|lot| lot.sku.as_str())).collect()
    } else {
        if !create.pallets.is_empty() {
            return Err(FlowError::Invalid("A shipping load lists lines; its pallets are built by picking".to_string()));
        }
        if create.lines.is_empty() {
            return Err(FlowError::Invalid("A shipping load needs at least one line".to_string()));
        }
        if let Some(line) = create.lines.iter().find(|line| line.qty <= 0) {
            return Err(FlowError::Invalid(format!("Line for {} needs a quantity above 0", line.sku)));
        }
        create.lines.iter().map(|line| line.sku.as_str()).collect()
    };

    let unknown = unknown_skus(skus, conn).await?;
    if !unknown.is_empty() {
        return Err(FlowError::Invalid(format!("Unknown SKUs: {}", unknown.join(", "))));
    }
    Ok(())
}

/// Saves the load with its pallets and lots (receiving) or lines (shipping) and assigns a free
/// dock, all in one transaction. New loads are `SCHEDULED`. If no dock is free, the load is
/// saved without one and a "no dock available" exception is raised after the commit.
pub async fn save_load(user: &AuthenticatedUser, create: CreateLoadDto, app_state: &AppState) -> FlowResult<(i64, Option<i64>)> {
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let saved = save_load_in(user, create, app_state, &mut trans).await?;
    trans.commit().await?;
    announce_new_load(user, &saved, app_state).await?;
    Ok((saved.load.id.unwrap_or_default(), saved.dock_id))
}

/// A load made by [`save_load_in`], for [`announce_new_load`] once its transaction commits.
pub struct SavedLoad {
    pub load: Load,
    pub dock_id: Option<i64>,
}

/// [`save_load`] inside the caller's transaction: the load, its pallets, lots and lines, and its
/// dock. Call [`announce_new_load`] after the commit.
pub async fn save_load_in(user: &AuthenticatedUser, mut create: CreateLoadDto, app_state: &AppState, trans: &mut SqliteConnection) -> FlowResult<SavedLoad> {
    create.load.load_type = create.load.load_type.trim().to_ascii_uppercase();
    to_base_units(&mut create, &mut *trans).await?;
    validate_new_load(&create, &mut *trans).await?;

    let mut load: Load = LoadDto::into(create.load);
    load.status = LoadStatus::Scheduled.to_string();
    load.dock_id = None;
    load.number_of_pallets = Some(create.pallets.len() as i64);

    let load_id = insert_load(user, &load, &mut *trans).await?;
    load.id = Some(load_id);

    for mut pallet in create.pallets {
        pallet.scan_code = pallet.scan_code.trim().to_string();
        pallet.warehouse_id = Some(load.warehouse_id);
        pallet.load_id = Some(load_id);
        let pallet_id = insert_pallet(user, &pallet.clone().into(), &mut *trans).await?;
        for lot in &pallet.lots {
            let mut lot = lot.clone();
            lot.pallet_id = Some(pallet_id);
            lot.warehouse_id = Some(load.warehouse_id);
            save_lot(user, &lot, &mut *trans).await?;
        }
    }

    for line in &create.lines {
        query("INSERT INTO load_lines (load_id, sku, qty, order_line_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(load_id)
            .bind(line.sku.trim())
            .bind(line.qty)
            .bind(line.order_line_id)
            .bind(user.user_id)
            .bind(user.user_id)
            .execute(&mut *trans)
            .await?;
    }

    let dock_id = compute_dock_for_load(&load, app_state, &mut *trans).await?;
    if let Some(dock_id) = dock_id {
        load.dock_id = Some(dock_id);
        query("UPDATE loads SET dock_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(dock_id)
            .bind(user.user_id)
            .bind(load_id)
            .execute(&mut *trans)
            .await?;
    }
    Ok(SavedLoad { load, dock_id })
}

/// What follows a new load once it has committed: the no-dock exception and the integration event.
pub async fn announce_new_load(user: &AuthenticatedUser, saved: &SavedLoad, app_state: &AppState) -> FlowResult<()> {
    let (load, dock_id) = (&saved.load, saved.dock_id);
    let load_id = load.id.unwrap_or_default();
    if dock_id.is_none() {
        let ex = ExceptionDto::new(
            format!("No dock available for load {}", load_id),
            load.warehouse_id,
            ExceptionLevel::Error,
            ExceptionCode::NoDockAvailable,
            load_id,
        )
        .created_by(user.user_id);
        add_unique_exception(ex, app_state).await?;
    }

    crate::integrations::emit(app_state, crate::integrations::event::LOAD_CREATED, serde_json::json!({
        "loadId": load_id, "type": load.load_type, "warehouseId": load.warehouse_id, "referenceNumber": load.reference_number,
        "expectedDelivery": load.expected_delivery, "dockId": dock_id, "carrierCompanyId": load.carrier_company_id,
    }));
    Ok(())
}

async fn save_lot(user: &AuthenticatedUser, lot: &super::LotDto, conn: &mut SqliteConnection) -> IdResult {
    if lot.unit_cost.is_some_and(|c| !c.is_finite() || c < 0.0) {
        return Err(format!("{}: the unit cost can't be below 0", lot.sku.trim()).into());
    }
    let result = query("INSERT INTO lots
    (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, created_by, updated_by, unit_cost)
    VALUES(?,?,?,?,?,?,?,?,?,?);")
        .bind(lot_status::INCOMING)
        .bind(lot.warehouse_id)
        .bind(lot.sku.trim())
        .bind(lot.item_best_by_date)
        .bind(lot.item_qty)
        .bind(&lot.scan_code)
        .bind(lot.pallet_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(lot.unit_cost)
        .execute(conn)
        .await?;

    Ok(result.last_insert_rowid())
}

/// Minutes to unload (receiving) or load (shipping) one pallet.
pub fn pallet_minutes(load: &Load, app_state: &AppState) -> i64 {
    if load.load_type == SHIPPING {
        app_state.get_setting_as_i64_or_default(load.warehouse_id, "pallet_load_time_min", 10)
    } else {
        app_state.get_setting_as_i64_or_default(load.warehouse_id, "pallet_unload_time_min", 10)
    }
}

/// The most time a load may hold a dock.
fn max_dock_minutes(load: &Load, app_state: &AppState) -> i64 {
    if load.load_type == SHIPPING {
        app_state.get_setting_as_i64_or_default(load.warehouse_id, "max_load_load_time_min", 240)
    } else {
        app_state.get_setting_as_i64_or_default(load.warehouse_id, "max_load_unload_time_min", 240)
    }
}

/// How long a load occupies a dock: `pallet_minutes` per pallet, capped at the maximum, which
/// is also used when the pallet count is unknown or zero.
pub fn dock_minutes(load: &Load, app_state: &AppState) -> i64 {
    let max = max_dock_minutes(load, app_state);
    match load.number_of_pallets {
        Some(pallets) if pallets > 0 => (pallets * pallet_minutes(load, app_state)).min(max),
        _ => max,
    }
}

/// The time a load occupies its dock: from its expected delivery for `dock_minutes`.
fn dock_window(load: &Load, app_state: &AppState) -> (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>) {
    (load.expected_delivery, load.expected_delivery + chrono::Duration::minutes(dock_minutes(load, app_state)))
}

/// Whether two different loads in the same warehouse need a dock at the same time. Windows
/// are half-open, so a load may arrive exactly when the previous one is done.
fn compute_overlapping_delivery_windows(load1: &Load, load2: &Load, app_state: &AppState) -> bool {
    if load1.id.is_some() && load1.id == load2.id || load1.warehouse_id != load2.warehouse_id {
        return false;
    }
    let (start1, end1) = dock_window(load1, app_state);
    let (start2, end2) = dock_window(load2, app_state);
    start1 < end2 && start2 < end1
}

/// The first active dock in the load's warehouse with no other open load overlapping this
/// one, read on the load's transaction.
pub async fn compute_dock_for_load(
    load: &Load,
    app_state: &AppState,
    conn: &mut SqliteConnection,
) -> Result<Option<i64>, DbError> {
    let docks: Vec<Dock> = query_as("SELECT * FROM docks WHERE warehouse_id = ? AND active ORDER BY id")
        .bind(load.warehouse_id)
        .fetch_all(&mut *conn)
        .await?;

    // Any load that could overlap starts no more than the longest dock time before this one.
    let longest = app_state
        .get_setting_as_i64_or_default(load.warehouse_id, "max_load_unload_time_min", 240)
        .max(app_state.get_setting_as_i64_or_default(load.warehouse_id, "max_load_load_time_min", 240));
    let (start, end) = dock_window(load, app_state);
    let nearby = find_loads_expected_between(load.warehouse_id, start - chrono::Duration::minutes(longest), end, conn).await?;

    let direction = crate::appointments::service::direction_of(&load.load_type);
    for dock in docks {
        // A dock for the other direction, or booked by an appointment then, is taken (design.md §19.1)
        let direction_ok: String = query_scalar("SELECT direction FROM docks WHERE id = ?").bind(dock.id).fetch_one(&mut *conn).await?;
        if !crate::appointments::service::takes(&direction_ok, direction) {
            continue;
        }
        if crate::appointments::service::appointment_overlaps(conn, dock.id, start, end, None).await?.is_some() {
            continue;
        }
        let taken = nearby
            .iter()
            .any(|other| other.dock_id == Some(dock.id) && compute_overlapping_delivery_windows(other, load, app_state));
        if !taken {
            return Ok(Some(dock.id));
        }
    }
    Ok(None)
}

/// Moves a load to `to` if its lifecycle allows it, and returns the updated load.
///
/// - Arriving (`AT_DOCK` or later) sets `actual_delivery`, once; `COMPLETED` sets `completed_at`.
/// - Completing a receiving load records pallets never received as short and builds its receipt
///   report (design.md §19.2).
/// - A shipping load completes only when no picks are pending; its lots become `SHIPPED`.
/// - Cancelling a load cancels its pending picks.
/// - The orders on the load follow (shipped, or back to unplanned when cancelled; design.md §17.2).
pub async fn change_load_status(load_id: i64, to: &str, user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<Load> {
    let to: LoadStatus = to.parse().map_err(FlowError::Invalid)?;
    let mut receipt_email = None;
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let load = find_load(load_id, &mut trans).await?;
    let from: LoadStatus = load.status.parse().unwrap_or(LoadStatus::Scheduled);
    if !from.can_move_to(to, &load.load_type) {
        let next = from.next(&load.load_type);
        let next = if next.is_empty() {
            "nothing; it is finished".to_string()
        } else {
            next.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        };
        return Err(FlowError::Invalid(format!("Load {load_id} is {from}; it can move to {next}")));
    }

    if to == LoadStatus::Completed && load.load_type == SHIPPING {
        if let Some(rtv) = crate::returns::vendor::of_load(&mut trans, load_id).await? {
            return Err(FlowError::Invalid(format!("Load {load_id} ships vendor return {rtv}: ship it from the vendor return")));
        }
        let pending: i64 = query_scalar("SELECT COUNT(*) FROM picks WHERE load_id = ? AND status = 'PENDING' AND active")
            .bind(load_id)
            .fetch_one(&mut *trans)
            .await?;
        if pending > 0 {
            return Err(FlowError::Invalid(format!("Load {load_id} still has {pending} picks to make")));
        }
        let lots: Vec<i64> = query_scalar("SELECT id FROM lots WHERE active AND pallet_id IN (SELECT id FROM pallets WHERE load_id = ?)")
            .bind(load_id)
            .fetch_all(&mut *trans)
            .await?;
        crate::quality::service::refuse_held(&mut trans, &lots, "shipped").await?;
        crate::packing::service::load_cartons(&mut trans, load_id, user.user_id).await?;
        let before = ledger::snapshot_load(&mut trans, load_id).await?;
        query("UPDATE lots SET status = ?, storage_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP
            WHERE pallet_id IN (SELECT id FROM pallets WHERE load_id = ?)")
            .bind(lot_status::SHIPPED)
            .bind(user.user_id)
            .bind(load_id)
            .execute(&mut *trans)
            .await?;
        crate::serials::service::on_ship(&mut trans, load_id, user.user_id).await?;
        let after = ledger::snapshot_load(&mut trans, load_id).await?;
        let cause = ledger::Cause::new(ledger::txn_type::SHIP, ledger::ref_type::LOAD, load_id, user.user_id);
        ledger::record(&mut trans, &cause, &before, &after).await?;
    } else if to == LoadStatus::Completed {
        // Pallets never received are short; the receipt report is built (design.md §19.2).
        receipt_email = Some(crate::receipts::service::on_complete(&mut trans, app_state, load_id, user.user_id).await?);
    } else if to == LoadStatus::Cancelled {
        query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE load_id = ? AND status = 'PENDING'")
            .bind(user.user_id)
            .bind(load_id)
            .execute(&mut *trans)
            .await?;
    }

    let arrived = matches!(to, LoadStatus::AtDock | LoadStatus::Unloading | LoadStatus::Loading | LoadStatus::Completed);
    query("UPDATE loads SET status = ?,
            actual_delivery = CASE WHEN ? AND actual_delivery IS NULL THEN CURRENT_TIMESTAMP ELSE actual_delivery END,
            completed_at = CASE WHEN ? THEN CURRENT_TIMESTAMP ELSE completed_at END,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE id = ?")
        .bind(to.as_str())
        .bind(arrived)
        .bind(to == LoadStatus::Completed)
        .bind(user.user_id)
        .bind(load_id)
        .execute(&mut *trans)
        .await?;

    let load = find_load(load_id, &mut trans).await?;
    // Its dock appointment follows (design.md §19.1)
    crate::appointments::service::on_load_status(&mut trans, load_id, to.as_str(), user.user_id).await?;
    // Its trailer's state follows (design.md §19.3)
    crate::yard::service::on_load_status(&mut trans, load_id, user.user_id).await?;
    crate::tasks::service::sync_pick_tasks(&mut trans, user.user_id).await?;
    // A receiving load at the dock has a RECEIVE task per pallet (design.md §21.1)
    crate::tasks::floor::sync_floor_tasks(&mut trans, Some(load.warehouse_id), user.user_id).await?;
    let changes = crate::orders::service::refresh_load_orders(&mut trans, load_id, user.user_id).await?;
    trans.commit().await?;
    crate::orders::service::emit_changes(app_state, &changes);
    if to == LoadStatus::Completed && load.load_type == SHIPPING {
        crate::shipping::confirm_shipment(app_state, load_id).await;
    }
    if let Some(send) = receipt_email {
        crate::receipts::service::after_complete(app_state, load_id, send, user.user_id).await?;
    }
    Ok(load)
}

/// What receiving a pallet did.
pub struct Receipt {
    /// Lots that changed (0 if the pallet was already received)
    pub lots: u64,
    /// QC and DAMAGE holds placed (design.md §16.4; pass them to `quality::service::after_placed` once committed)
    pub holds: Vec<i64>,
    /// The transfer received in full by this pallet, if any (design.md §16.5)
    pub transfer: Option<i64>,
    /// Damaged lots split off (pass them to `receipts::service::raise_damaged` once committed)
    pub damaged: Vec<crate::receipts::service::Damaged>,
}

/// Receives a pallet: marks its `INCOMING` lots `RECEIVED`, at the counted quantities when
/// `counts` are given (design.md §19.2). The load must be an open receiving load; the first
/// pallet received marks the load arrived and `UNLOADING`.
pub async fn receive_pallet_for_load(app: &AppState, load_id: i64, pallet_id: i64, counts: &[crate::receipts::service::LotCountDto], user_id: i64) -> FlowResult<Receipt> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let on_load: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM pallets WHERE id = ? AND load_id = ?)")
        .bind(pallet_id)
        .bind(load_id)
        .fetch_one(&mut *trans)
        .await?;
    if !on_load {
        return Err(FlowError::NotFound(format!("Pallet {pallet_id} on load {load_id}")));
    }
    let load = find_load(load_id, &mut trans).await?;
    if load.load_type != RECEIVING {
        return Err(FlowError::Invalid(format!("Load {load_id} is a {} load; only receiving loads are received", load.load_type)));
    }
    let status: LoadStatus = load.status.parse().unwrap_or(LoadStatus::Scheduled);
    if status.is_final() {
        return Err(FlowError::Invalid(format!("Load {load_id} is {status}")));
    }

    let incoming: Vec<i64> = query_scalar("SELECT id FROM lots WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) AND status = ? ORDER BY id")
        .bind(pallet_id)
        .bind(lot_status::INCOMING)
        .fetch_all(&mut *trans)
        .await?;
    let transfer: Option<i64> = query_scalar("SELECT transfer_id FROM loads WHERE id = ?").bind(load_id).fetch_one(&mut *trans).await?;
    let before = ledger::snapshot_pallet(&mut trans, pallet_id).await?;
    // The counts: short, damaged and over (design.md §19.2), with a receipt line per lot.
    let counted = crate::receipts::service::count_in(&mut trans, app, load_id, pallet_id, &incoming, counts, transfer.is_some(), user_id).await?;
    // Serial-tracked lots need their serials (design.md §16.8); the damaged split-offs too.
    let receiving: Vec<i64> = query_scalar("SELECT id FROM lots WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) AND status = ? ORDER BY id")
        .bind(pallet_id)
        .bind(lot_status::INCOMING)
        .fetch_all(&mut *trans)
        .await?;
    crate::serials::service::on_receive(&mut trans, &receiving, pallet_id, user_id).await?;
    let result = query("UPDATE lots
        SET status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) AND status = ?")
        .bind(lot_status::RECEIVED)
        .bind(user_id)
        .bind(pallet_id)
        .bind(lot_status::INCOMING)
        .execute(&mut *trans)
        .await?;
    // A lot counted at none was never on hand: no ledger row.
    let after: Vec<_> = ledger::snapshot_pallet(&mut trans, pallet_id).await?.into_iter().filter(|l| !counted.removed.contains(&l.id)).collect();
    // A transferred pallet comes in as TRANSFER_IN (design.md §16.5).
    let (txn, note) = match transfer {
        Some(t) => (ledger::txn_type::TRANSFER_IN, format!("Load {load_id}, transfer {t}")),
        None => (ledger::txn_type::RECEIVE, format!("Load {load_id}")),
    };
    let cause = ledger::Cause::new(txn, ledger::ref_type::PALLET, pallet_id, user_id).note(note);
    ledger::record(&mut trans, &cause, &before, &after).await?;

    query("UPDATE loads SET
            status = CASE WHEN status IN ('SCHEDULED', 'IN_TRANSIT', 'AT_DOCK') THEN 'UNLOADING' ELSE status END,
            actual_delivery = COALESCE(actual_delivery, CURRENT_TIMESTAMP),
            updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE id = ?")
        .bind(user_id)
        .bind(load_id)
        .execute(&mut *trans)
        .await?;
    crate::appointments::service::on_load_status(&mut trans, load_id, "UNLOADING", user_id).await?;
    crate::yard::service::on_load_status(&mut trans, load_id, user_id).await?;

    let mut holds = crate::receipts::service::hold_damaged(&mut trans, &counted.damaged, user_id).await?;
    if result.rows_affected() > 0 {
        holds.extend(crate::quality::service::on_receipt(&mut trans, pallet_id, user_id).await?);
    }
    let received = if transfer.is_some() { crate::transfers::service::after_receipt(&mut trans, load_id, user_id).await? } else { None };
    // The pallet's RECEIVE task is done and its PUTAWAY task made (design.md §21.1)
    let warehouse_id: Option<i64> = sqlx::query_scalar("SELECT warehouse_id FROM loads WHERE id = ?").bind(load_id).fetch_optional(&mut *trans).await?;
    crate::tasks::floor::sync_floor_tasks(&mut trans, warehouse_id, user_id).await?;
    trans.commit().await?;
    Ok(Receipt { lots: result.rows_affected() + counted.removed.len() as u64, holds, transfer: received, damaged: counted.damaged })
}
