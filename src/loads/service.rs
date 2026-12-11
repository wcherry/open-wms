use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, DbError, IdResult};
use crate::exceptions::{add_unique_exception, ExceptionDto};
use crate::model::ScheduleLoad;
use crate::warehouses::{Dock, Schedule, ScheduleDto, Storage};
use sqlx::{query, query_as, SqlitePool, Row};

use super::{CreateLoadDto, LoadDto};
use super::domain::{Load, Lot, Pallet};

pub async fn find_all_loads(pool: &SqlitePool) -> Result<Vec<Load>, DbError> {
    let loads = query_as("SELECT loads.*, IFNULL(cnt.pallets, 0) number_of_pallets FROM loads LEFT JOIN 
        (SELECT load_id, COUNT(1) pallets FROM load_pallets GROUP BY load_id) cnt ON cnt.load_id = loads.id
    ").fetch_all(pool).await?;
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

/// Find all loads during the maximum time it takes to unload a truck.
/// This is used to determine if a dock is available for a load.
pub async fn find_all_loads_for_warehouse_during_timeframe(warehouse_id: i64, delivery_date: chrono::DateTime<chrono::Utc>, delivery_window: i32, pool: &SqlitePool) -> Result<Vec<Load>, DbError> {
    let window = format!("{}:00:00", delivery_window);
    
    // let loads = query_as("SELECT loads.*, IFNULL(cnt.pallets, 0) number_of_pallets FROM loads LEFT JOIN 
    //     (SELECT load_id, COUNT(1) pallets FROM load_pallets GROUP BY load_id) cnt ON cnt.load_id = loads.id
    //     WHERE loads.expected_delivery between subtime(?, ?) AND addtime(?, ?) AND loads.warehouse_id = ?
    // ")
    let loads = query_as("SELECT loads.*, IFNULL(cnt.pallets, 0) number_of_pallets FROM loads LEFT JOIN 
        (SELECT load_id, COUNT(1) pallets FROM load_pallets GROUP BY load_id) cnt ON cnt.load_id = loads.id
        WHERE loads.expected_delivery between DATETIME(?, ?) AND DATETIME(?, ?) AND loads.warehouse_id = ?
    ")
        .bind(&delivery_date)
        .bind(format!("-{}", &window))
        .bind(&delivery_date)
        .bind(&window)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(loads)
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

pub async fn save_load(user: &AuthenticatedUser, create: CreateLoadDto, app_state: &AppState) -> Result<(i64, Option<i64>), DbError> {
    let mut load: Load = LoadDto::into(create.load);
    let mut trans: sqlx::Transaction<'_, sqlx::Sqlite> = app_state.pool.begin().await?;
    let conn: &mut sqlx::SqliteConnection = &mut trans;

    let load_id = insert_load(&user, &load, conn).await?;

    // create pallets
    for mut pallet in create.pallets {
        pallet.warehouse_id = Some(load.warehouse_id);
        pallet.load_id = Some(load_id);
        let pallet_id = insert_pallet(&user, &pallet.clone().into(), conn).await?;
        // add items to inventory checking that they exist
        let lots = &pallet.lots;
        for lot in lots.into_iter() {
            let mut lot = lot.clone();
            lot.pallet_id = Some(pallet_id);
            lot.warehouse_id = Some(load.warehouse_id);
            save_lot(&user, &lot, conn).await?;
        }
    }

    let dock_id = compute_dock_for_load(&load, app_state).await?;
    if let Some(dock_id) = dock_id {
        load.dock_id = Some(dock_id);
        let _result = query("UPDATE loads SET dock_id = ?, updated_by = ? WHERE id = ?")
            .bind(dock_id)
            .bind(user.user_id)
            .bind(load_id)
            .execute(conn)
            .await?;
    } else {
        let ex = ExceptionDto::new(
            format!(
                "No dock available for load {}",
                load_id
            ),
            load.warehouse_id,
            0,
            1,
            load_id,
        );
        add_unique_exception(ex, &app_state).await?;
    }

    trans.commit().await?;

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

fn compute_overlapping_delivery_windows(load1: &Load, load2: &Load, app_state: &AppState) -> bool {
    if load1.id == load2.id || load1.warehouse_id != load2.warehouse_id{
        return false;
    }
    let unload_time = app_state.get_setting_as_i64_or_default(load1.warehouse_id, "pallet_unload_time_min", 10 as i64);
    let max_unload_time = app_state.get_setting_as_i64_or_default(load1.warehouse_id, "max_load_unload_time_min", 240 as i64);

    if load1.expected_delivery < load2.expected_delivery {
        let time_window_minutes = if let Some(pallets) = load1.number_of_pallets {
            pallets * unload_time
        } else {
            max_unload_time
        };
        let time = load2.expected_delivery + chrono::Duration::minutes(time_window_minutes);
        if load1.expected_delivery < time {
            return true;
        }
        return false;
    } else {
        let time_window_minutes = if let Some(pallets) = load2.number_of_pallets {
            pallets * unload_time // 10 minutes per pallet
        } else {
            max_unload_time
        };
        let time = load1.expected_delivery + chrono::Duration::minutes(time_window_minutes);
        if load2.expected_delivery < time {
            return true;
        }
        return false;
    }
}

pub async fn compute_dock_for_load(
    load: &Load,
    app_state: &AppState
) -> Result<Option<i64>, DbError> {
    //TODO: Cache and pre-load docks
    let docks: Vec<Dock> = query_as("SELECT * FROM docks WHERE warehouse_id = ?")
        .bind(load.warehouse_id)
        .fetch_all(&app_state.pool)
        .await?;

    let loads = find_all_loads_for_warehouse_during_timeframe(
        load.warehouse_id, load.expected_delivery, 4, &app_state.pool).await?;

    for dock in docks {
        let dock_loads = loads.iter().filter(|it| it.dock_id == Some(dock.id) && compute_overlapping_delivery_windows(it, &load, app_state)).collect::<Vec<&Load>>();
        if dock_loads.len() == 0 {
            return Ok(Some(dock.id));
        }
    }

    Ok(None)
}

pub fn build_shift_start_from_shift_id(shift_id: &String) -> chrono::DateTime<chrono::Utc> {
    let mut parts = shift_id.split("-");
    let year = parts.next().unwrap();
    let month = parts.next().unwrap();
    let day = parts.next().unwrap();
    let shift = parts.next().unwrap();
    let time = match shift {
        "1" => "08:00:00",
        "2" => "16:00:00",
        "3" => "00:00:00",
        _ => "00:00:00",
    };
    let date = format!("{}-{}-{} {}", year, month, day, time);
    chrono::DateTime::parse_from_str(&date, "%Y-%m-%d %H:%M:%S").unwrap().with_timezone(&chrono::Utc)
}

pub fn build_shift_end_from_shift_id(shift_id: &String) -> chrono::DateTime<chrono::Utc> {
    let mut parts = shift_id.split("-");
    let year = parts.next().unwrap();
    let month = parts.next().unwrap();
    let day = parts.next().unwrap();
    let day = day.parse::<i32>().unwrap();
    let shift = parts.next().unwrap();
    let time = match shift {
        "1" => "16:00:00",
        "2" => "00:00:00",
        "3" => "08:00:00",
        _ => "08:00:00",
    };
    let date = format!("{}-{}-{} {}", year, month, day, time);
    let mut date = chrono::NaiveDateTime::parse_from_str(&date, "%Y-%m-%d %T").unwrap();
    if shift == "3" {
        date += chrono::Duration::days(1);
    }
    chrono::DateTime::from_naive_utc_and_offset(date, chrono::Utc)
}

pub async fn find_loads_for_warehouse_during_shift(warehouse_id: i64, shift_id: &String, pool: &SqlitePool) -> Result<Vec<Load>, DbError> {
    let shift_start = build_shift_start_from_shift_id(&shift_id);
    let shift_end = build_shift_end_from_shift_id(&shift_id);
    
    let loads = query_as("SELECT loads.*, 
            IFNULL(cnt.pallets, 0) number_of_pallets 
        FROM loads 
        LEFT JOIN  (SELECT load_id, COUNT(1) pallets FROM load_pallets GROUP BY load_id) cnt ON cnt.load_id = loads.id
        WHERE loads.expected_delivery between ? AND ? AND loads.warehouse_id = ?
        ORDER BY loads.expected_delivery ASC
    ")
        .bind(&shift_start)
        .bind(&shift_end)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(loads)
}

pub async fn find_workers_for_warehouse_during_shift(warehouse_id: i64, shift_id: &String, pool: &SqlitePool) -> Result<Vec<ScheduleDto>, DbError> {
    let schedules: Vec<Schedule> = query_as("SELECT * FROM schedule WHERE shift_id = ? AND loads.warehouse_id = ?
    ")
        .bind(&shift_id)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(schedules.into_iter().map(|it| it.into()).collect::<Vec<ScheduleDto>>())
}

/// Given all loads due during a shift, compute the the schedule for the loads
/// loads may span multiple shifts
/// 1. get all loads due during the shift
/// 2. compute the number of workers needed for each load
/// 3. compute the number of workers available for each shift
/// 4. once a worker starts loading/unloading a load, they are not available for another load
pub async fn build_schedule_for_loads(warehouse_id: i64, shift_id : &String, app_state: &AppState) -> Result<(), DbError> {
    // TODO: start by deleting the previous schedule for the shift
    // make sure that if a load spans multiple shifts, that the schedule is deleted for subsequent shift

    // TODO: Compute the number of workers needed for each shift
    // workers needed = number of pallets / 10

    let loads = find_loads_for_warehouse_during_shift(warehouse_id, shift_id, &app_state.pool).await?;
    
    //TODO: Assumes all workers can load or unload any load
    let workers = find_workers_for_warehouse_during_shift(warehouse_id, &shift_id, &app_state.pool).await?;
    let unload_time = app_state.get_setting_as_i64_or_default(warehouse_id, "pallet_unload_time_min", 10 as i64);
    let max_unload_time = app_state.get_setting_as_i64_or_default(warehouse_id, "max_load_unload_time_min", 240 as i64);
    let mut start_time = build_shift_start_from_shift_id(shift_id);
    let num_workers = workers.len() as i64;
    for load in loads {
        let unload_time = if let Some(pallets) = load.number_of_pallets {
            pallets * unload_time / num_workers
        } else {
            max_unload_time / num_workers
        };
        //TODO: compute the unload time and round it to a 10 minute interval

        let unload_start_date = std::cmp::max(start_time, load.expected_delivery);
        let unload_end_date = unload_start_date + chrono::Duration::minutes(unload_time);
        for worker in workers.iter() {
            let _schedule = ScheduleLoad::new(worker.id.unwrap(), 
                load.id.unwrap(),
                unload_start_date,
                unload_end_date);
            // TODO: save schedule
        }
        start_time = unload_end_date;
    }
    //TODO: need to handle loads that span multiple shifts

    Ok(())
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

async fn find_next_available_storage_location_in_region(preferred_storage_region: &str, pool: &SqlitePool) -> Result<Storage, DbError> {
    todo!()
}

async fn find_preferred_storage_region_for_item_by_sku(sku: &str, pool: &SqlitePool) -> Result<Option<String>, DbError> {
    let row = query("SELECT preferred_storage_region FROM items WHERE sku = ?")
        .bind(sku)
        .fetch_optional(pool)
        .await?;
    match row {
        Some(row) => {
            let preferred_storage_region = row.get::<String, _>(0);
            Ok(Some(preferred_storage_region))
        },
        None => Ok(None)        
    }
}

async fn find_storage_region_from_previous_lot(sku: &str, pool: &SqlitePool) -> Result<Option<String>, DbError> {
    let row = query("SELECT ss.storage_region FROM lots
    JOIN storage_space ss ON lots.storage_id = ss.id
    WHERE sku = ?")
        .bind(sku)
        .fetch_optional(pool)
        .await?;

    match row {
        Some(row) => {
            let storage_region = row.get::<String, _>(0);
            Ok(Some(storage_region))
        },
        None => Ok(None)
    }
}

pub async fn receive_pallet_for_load(load_id: i64, pallet_id: i64, user_id: i64, pool: &SqlitePool) -> IdResult {
    // let result = query("UPDATE lots JOIN pallets ON lots.pallet_id = pallets.id set status = 'RECEIVED', lots.updated_by = ? WHERE pallets.id = ? AND pallets.load_id = ?")
    let result = query("UPDATE lots 
    SET status = 'RECEIVED', 
        lots.updated_by = ? 
    WHERE lots.pallet_id IN (
        SELECT pallets.id 
        FROM pallets 
        WHERE pallets.id = ? AND pallets.load_id = ?
    )")
        .bind(user_id)
        .bind(pallet_id)
        .bind(load_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() as i64)
}