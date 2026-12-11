use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, DbError, IdResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::model::ScheduleLoad;
use crate::storage::Storage;
use crate::warehouses::Dock;
use sqlx::{query, query_as, query_scalar, SqlitePool};

use super::{CreateLoadDto, LoadDto};
use super::domain::{Load, Lot, Pallet};

/// Each load's pallet count comes from `pallets.load_id`.
const LOAD_COLUMNS: &str = "loads.*, (SELECT COUNT(*) FROM pallets p WHERE p.load_id = loads.id) AS number_of_pallets";

pub async fn find_all_loads(pool: &SqlitePool) -> Result<Vec<Load>, DbError> {
    let loads = query_as(sqlx::AssertSqlSafe(format!("SELECT {LOAD_COLUMNS} FROM loads"))).fetch_all(pool).await?;
    Ok(loads)
}

pub async fn find_pallet_by_load_id_and_scan_code(load_id: i64, scan_code: String, pool: &SqlitePool) -> Result<Pallet, DbError> {
    let pallet = query_as("SELECT id, scan_code, warehouse_id, load_id, created_at, updated_at, created_by, updated_by, active FROM pallets WHERE scan_code = ? AND load_id = ?")
    .bind(&scan_code).bind(&load_id)
        .fetch_one(pool).await?;
    Ok(pallet)
}

pub async fn find_all_pallets_for_load(load_id: i64, pool: &SqlitePool) -> Result<Vec<Pallet>, DbError> {
    let pallets = query_as("SELECT * FROM pallets WHERE load_id = ?")
        .bind(&load_id)
        .fetch_all(pool).await?;
    Ok(pallets)
}

pub async fn find_lots_for_pallet(pallet_id: i64, pool: &SqlitePool) -> Result<Vec<Lot>, DbError> {
    let lots = query_as("SELECT * FROM lots WHERE pallet_id = ?")
        .bind(&pallet_id)
        .fetch_all(pool).await?;
    Ok(lots)
}

pub async fn find_lots_for_pallets(pallet_ids: Vec<i64>, pool: &SqlitePool) -> Result<Vec<Lot>, DbError> {
    let id_in = pallet_ids.iter().map(|id| id.to_string()).collect::<Vec<String>>().join(",");
    let lots = query_as(sqlx::AssertSqlSafe(format!("SELECT * FROM lots WHERE pallet_id IN ({})", id_in)))
        .fetch_all(pool).await?;

    //FORNOW: In the future SQLx will support binding arrays as a comma-separated list for every database
    // ref: https://github.com/launchbadge/sqlx/blob/main/FAQ.md#how-can-i-do-a-select--where-foo-in--query
    // let lots = query_as("SELECT * FROM lots WHERE pallet_id IN (?)")
    //     .bind(pallet_ids)
    //     .fetch_all(pool).await?;
    Ok(lots)
}

/// Loads in the warehouse expected between `start` and `end` (inclusive), read on `conn` so a
/// load inserted earlier in the same transaction is included.
async fn find_loads_expected_between(
    warehouse_id: i64,
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
    conn: &mut sqlx::SqliteConnection,
) -> Result<Vec<Load>, DbError> {
    let loads = query_as(sqlx::AssertSqlSafe(format!("SELECT {LOAD_COLUMNS} FROM loads
        WHERE loads.warehouse_id = ? AND datetime(loads.expected_delivery) BETWEEN datetime(?) AND datetime(?)")))
        .bind(warehouse_id)
        .bind(db_time(start))
        .bind(db_time(end))
        .fetch_all(conn)
        .await?;
    Ok(loads)
}

fn db_time(time: chrono::DateTime<chrono::Utc>) -> String {
    time.format("%Y-%m-%d %H:%M:%S").to_string()
}

pub async fn insert_load(user: &AuthenticatedUser, load: &Load, conn: &mut sqlx::SqliteConnection) -> Result<i64, DbError> {
    let result = query("INSERT INTO loads (load_type, status, warehouse_id, customer_address_id, dock_id, reference_number, expected_delivery, created_by, updated_by) VALUES (?,?,?,?,?,?,?,?,?)")
        .bind(&load.load_type)
        .bind(&load.status)
        .bind(load.warehouse_id)
        .bind(load.customer_address_id)
        .bind(&load.dock_id)
        .bind(&load.reference_number)
        .bind(load.expected_delivery)
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(conn).await?;

    Ok(result.last_insert_rowid())
}

// pub async fn get_item_by_sku(sku: &str, conn: &SqlitePool) -> Result<Option<Item>, DbError> {
//     let item: Option<Item> = query_as("SELECT * FROM items WHERE sku = ?")
//         .bind(sku)
//         .fetch_optional(conn)
//         .await?;

//     Ok(item)
// }

pub async fn find_pallet_by_scan_code(scan_code: &String, conn: &SqlitePool) -> Result<Pallet, DbError> {
    let pallet: Pallet = query_as("SELECT * FROM pallets WHERE scan_code = ?")
        .bind(scan_code)
        .fetch_one(conn)
        .await?;

    Ok(pallet)
}

pub async fn insert_pallet(user: &AuthenticatedUser, pallet: &Pallet, conn: &mut sqlx::SqliteConnection) -> IdResult {
    let result = query("INSERT INTO pallets (scan_code, load_id, warehouse_id, created_by, updated_by) VALUES (?,?,?,?,?)")
        .bind(&pallet.scan_code)
        .bind(&pallet.load_id)
        .bind(&pallet.warehouse_id)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(conn)
        .await?;

    Ok(result.last_insert_rowid())
}

/// Saves the load with its pallets and lots and assigns a free dock, all in one transaction.
/// If no dock is free, the load is saved without one and a "no dock available" exception is
/// raised after the transaction commits.
pub async fn save_load(user: &AuthenticatedUser, create: CreateLoadDto, app_state: &AppState) -> Result<(i64, Option<i64>), DbError> {
    let mut load: Load = LoadDto::into(create.load);
    load.number_of_pallets = Some(create.pallets.len() as i64);
    let mut trans: sqlx::Transaction<'_, sqlx::Sqlite> = app_state.pool.begin().await?;

    let load_id = insert_load(&user, &load, &mut trans).await?;
    load.id = Some(load_id);

    // create pallets
    for mut pallet in create.pallets {
        pallet.warehouse_id = Some(load.warehouse_id);
        pallet.load_id = Some(load_id);
        let pallet_id = insert_pallet(&user, &pallet.clone().into(), &mut trans).await?;
        // add items to inventory checking that they exist
        let lots = &pallet.lots;
        for lot in lots.into_iter() {
            let mut lot = lot.clone();
            lot.pallet_id = Some(pallet_id);
            lot.warehouse_id = Some(load.warehouse_id);
            save_lot(&user, &lot, &mut trans).await?;
        }
    }

    let dock_id = compute_dock_for_load(&load, app_state, &mut trans).await?;
    if let Some(dock_id) = dock_id {
        load.dock_id = Some(dock_id);
        query("UPDATE loads SET dock_id = ?, updated_by = ? WHERE id = ?")
            .bind(dock_id)
            .bind(user.user_id)
            .bind(load_id)
            .execute(&mut *trans)
            .await?;
    }

    trans.commit().await?;

    if dock_id.is_none() {
        let ex = ExceptionDto::new(
            format!("No dock available for load {}", load_id),
            load.warehouse_id,
            ExceptionLevel::Error,
            ExceptionCode::NoDockAvailable,
            load_id,
        )
        .created_by(user.user_id);
        add_unique_exception(ex, &app_state).await?;
    }

    Ok((load_id, dock_id))
}

async fn save_lot(user: &AuthenticatedUser, lot: &super::LotDto, conn: &mut sqlx::SqliteConnection) -> IdResult {
    let result = query("INSERT INTO lots
    (warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, created_by, updated_by)
    VALUES(?,?,?,?,?,?,?,?);")
        .bind(&lot.warehouse_id)
        .bind(&lot.sku)
        .bind(&lot.item_best_by_date)
        .bind(&lot.item_qty)
        .bind(&lot.scan_code)
        .bind(&lot.pallet_id)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(conn)
        .await?;

    Ok(result.last_insert_rowid())
}

/// How long a load occupies a dock: `pallet_unload_time_min` per pallet, capped at
/// `max_load_unload_time_min`, which is also used when the pallet count is unknown or zero.
fn dock_minutes(load: &Load, app_state: &AppState) -> i64 {
    let per_pallet = app_state.get_setting_as_i64_or_default(load.warehouse_id, "pallet_unload_time_min", 10);
    let max = app_state.get_setting_as_i64_or_default(load.warehouse_id, "max_load_unload_time_min", 240);
    match load.number_of_pallets {
        Some(pallets) if pallets > 0 => (pallets * per_pallet).min(max),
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

/// The first dock in the load's warehouse with no other load overlapping this one, read on the
/// load's transaction.
pub async fn compute_dock_for_load(
    load: &Load,
    app_state: &AppState,
    conn: &mut sqlx::SqliteConnection,
) -> Result<Option<i64>, DbError> {
    let docks: Vec<Dock> = query_as("SELECT * FROM docks WHERE warehouse_id = ? ORDER BY id")
        .bind(load.warehouse_id)
        .fetch_all(&mut *conn)
        .await?;

    // Any load that could overlap starts no more than the longest dock time before this one.
    let max = chrono::Duration::minutes(app_state.get_setting_as_i64_or_default(load.warehouse_id, "max_load_unload_time_min", 240));
    let (start, end) = dock_window(load, app_state);
    let nearby = find_loads_expected_between(load.warehouse_id, start - max, end, conn).await?;

    for dock in docks {
        let taken = nearby
            .iter()
            .any(|other| other.dock_id == Some(dock.id) && compute_overlapping_delivery_windows(other, load, app_state));
        if !taken {
            return Ok(Some(dock.id));
        }
    }
    Ok(None)
}

#[derive(Debug, sqlx::FromRow)]
struct ShiftWindow {
    id: i64,
    start_time: chrono::DateTime<chrono::Utc>,
    end_time: chrono::DateTime<chrono::Utc>,
}

/// Loads in the warehouse expected during `[start, end)`, earliest first.
pub async fn find_loads_for_warehouse_during_shift(
    warehouse_id: i64,
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
    pool: &SqlitePool,
) -> Result<Vec<Load>, DbError> {
    let loads = query_as(sqlx::AssertSqlSafe(format!("SELECT {LOAD_COLUMNS} FROM loads
        WHERE loads.warehouse_id = ? AND datetime(loads.expected_delivery) >= datetime(?) AND datetime(loads.expected_delivery) < datetime(?)
        ORDER BY datetime(loads.expected_delivery) ASC")))
        .bind(warehouse_id)
        .bind(db_time(start))
        .bind(db_time(end))
        .fetch_all(pool)
        .await?;
    Ok(loads)
}

/// The `shift_workers` ids of the workers assigned to a shift.
pub async fn find_workers_for_warehouse_during_shift(shift: i64, pool: &SqlitePool) -> Result<Vec<i64>, DbError> {
    Ok(query_scalar("SELECT id FROM shift_workers WHERE shift_id = ? AND active ORDER BY worker_id")
        .bind(shift)
        .fetch_all(pool)
        .await?)
}

/// Given all loads due during a shift, compute the schedule for the loads.
/// Loads may span multiple shifts.
/// 1. get all loads due during the shift
/// 2. compute the number of workers needed for each load
/// 3. compute the number of workers available for each shift
/// 4. once a worker starts loading/unloading a load, they are not available for another load
///
/// `shift_id` is the shift's code, `YYYY-MM-DD-N`, in `shifts` (design.md §12). Unfinished:
/// the schedule is computed but not saved yet. Returns the computed schedule.
pub async fn build_schedule_for_loads(warehouse_id: i64, shift_id: &str, app_state: &AppState) -> Result<Vec<ScheduleLoad>, DbError> {
    // TODO: start by deleting the previous schedule for the shift
    // make sure that if a load spans multiple shifts, that the schedule is deleted for subsequent shift

    // TODO: Compute the number of workers needed for each shift
    // workers needed = number of pallets / 10

    let shift: ShiftWindow = query_as("SELECT id, start_time, end_time FROM shifts WHERE warehouse_id = ? AND shift_id = ?")
        .bind(warehouse_id)
        .bind(shift_id)
        .fetch_optional(&app_state.pool)
        .await?
        .ok_or_else(|| DbError::from(format!("No shift {shift_id} in warehouse {warehouse_id}")))?;

    let loads = find_loads_for_warehouse_during_shift(warehouse_id, shift.start_time, shift.end_time, &app_state.pool).await?;

    //TODO: Assumes all workers can load or unload any load
    let workers = find_workers_for_warehouse_during_shift(shift.id, &app_state.pool).await?;
    if workers.is_empty() {
        return Err(DbError::from(format!("No workers are assigned to shift {shift_id}")));
    }
    let num_workers = workers.len() as i64;

    let mut schedule = Vec::new();
    let mut start_time = shift.start_time;
    for load in loads {
        // The crew splits the load's dock time.
        let unload_time = (dock_minutes(&load, app_state) + num_workers - 1) / num_workers;
        //TODO: round the unload time to a 10 minute interval

        let unload_start_date = std::cmp::max(start_time, load.expected_delivery);
        let unload_end_date = unload_start_date + chrono::Duration::minutes(unload_time);
        for shift_worker_id in workers.iter() {
            // TODO: save schedule
            schedule.push(ScheduleLoad::new(*shift_worker_id, load.id.unwrap(), unload_start_date, unload_end_date));
        }
        start_time = unload_end_date;
    }
    //TODO: need to handle loads that span multiple shifts

    Ok(schedule)
}

/// Given a load, compute the storage location for each pallet
pub async fn compute_storage_location_for_scaned_item(scan_code : &String, app_state: &AppState) -> Result<Option<Storage>, DbError>{
    let pallet = find_pallet_by_scan_code(scan_code, &app_state.pool).await?;
    let lots = find_lots_for_pallet(pallet.id.unwrap(),&app_state.pool).await?;
    
    let mut storage_location = None;
    for lot in lots {
        storage_location = Some(compute_storage_location_for_lot(&lot, &app_state).await?);
    }
    Ok(storage_location)
}

async fn compute_storage_location_for_lot(lot: &Lot, app_state: &AppState) -> Result<Storage, DbError> {
    // find the preferred storage region from the item, if not available, then find the storage region from the previous lot
    // default to the default storage region for the company
    let storage_region = find_preferred_storage_region_for_item_by_sku(&lot.sku, &app_state.pool).await?;
    let storage_region = match storage_region {
        Some(storage_region) => storage_region,
        None => match find_storage_region_from_previous_lot(&lot.sku, &app_state.pool).await? {
            Some(storage_region) => storage_region,
            None => app_state.get_setting_as_string_or_default(lot.warehouse_id.unwrap_or(0), "default_storage_region", "A1")
        }
    };

    // get the next available storage location in the preferred storage region
    // if no storage location is available, then find the next available location
    let storage_location = find_next_available_storage_location_in_region(&storage_region, &app_state.pool).await?;

    Ok(storage_location)
}

/// Putaway isn't implemented yet: this always fails instead of panicking.
async fn find_next_available_storage_location_in_region(preferred_storage_region: &str, _pool: &SqlitePool) -> Result<Storage, DbError> {
    Err(DbError::from(format!(
        "Putaway is not implemented yet: can't pick a storage location in region {preferred_storage_region}"
    )))
}

async fn find_preferred_storage_region_for_item_by_sku(sku: &str, pool: &SqlitePool) -> Result<Option<String>, DbError> {
    let region: Option<Option<String>> = query_scalar("SELECT prefered_storage_region FROM items WHERE sku = ?")
        .bind(sku)
        .fetch_optional(pool)
        .await?;
    Ok(region.flatten())
}

/// The region where the most recent stored lot of this SKU went.
async fn find_storage_region_from_previous_lot(sku: &str, pool: &SqlitePool) -> Result<Option<String>, DbError> {
    let region: Option<Option<String>> = query_scalar("SELECT ss.storage_region FROM lots
        JOIN storage_space ss ON lots.storage_id = ss.id
        WHERE lots.sku = ?
        ORDER BY lots.id DESC LIMIT 1")
        .bind(sku)
        .fetch_optional(pool)
        .await?;
    Ok(region.flatten())
}

/// Marks every lot on the pallet `RECEIVED`. Returns how many lots changed, or `None` if the
/// pallet isn't on that load.
pub async fn receive_pallet_for_load(load_id: i64, pallet_id: i64, user_id: i64, pool: &SqlitePool) -> Result<Option<u64>, DbError> {
    let on_load: i64 = query_scalar("SELECT COUNT(*) FROM pallets WHERE id = ? AND load_id = ?")
        .bind(pallet_id)
        .bind(load_id)
        .fetch_one(pool)
        .await?;
    if on_load == 0 {
        return Ok(None);
    }
    // SQLite doesn't allow a table-qualified column in SET.
    let result = query("UPDATE lots
    SET status = 'RECEIVED',
        updated_by = ?,
        updated_at = CURRENT_TIMESTAMP
    WHERE pallet_id IN (
        SELECT pallets.id
        FROM pallets
        WHERE pallets.id = ? AND pallets.load_id = ?
    )")
        .bind(user_id)
        .bind(pallet_id)
        .bind(load_id)
        .execute(pool)
        .await?;
    Ok(Some(result.rows_affected()))
}