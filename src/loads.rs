use crate::auth::jwt_auth::{self, AuthenticatedUser};
use crate::common::{AppState, DbError, ServiceError, has_admin_role};
use crate::dto::{CreateLoadDto, CreateResponseDto, PalletDto};
use crate::exceptions::add_unique_exception;
use crate::inventory::add_to_inventory;
use crate::model::{Load, Pallet, Dock, Exception, Item, Schedule, ScheduleLoad, Lot};
use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;
use sqlx::{query, query_as, MySqlPool};

async fn find_all_loads(pool: &MySqlPool) -> Result<Vec<Load>, DbError> {
    let loads = query_as("SELECT loads.*, IFNULL(cnt.pallets, 0) number_of_pallets FROM loads LEFT JOIN 
        (SELECT load_id, COUNT(1) pallets FROM load_pallets GROUP BY load_id) cnt ON cnt.load_id = loads.id
    ")
                    .fetch_all(pool).await?;
    Ok(loads)
}

async fn find_pallet_by_load_id_and_scan_code(load_id: u64, scan_code: String, pool: &MySqlPool) -> Result<Pallet, DbError> {
    let pallet = query_as("SELECT * FROM pallets WHERE scan_code = ? AND load_id = ?")
        .bind(&scan_code)
        .bind(&load_id)
        .fetch_one(pool).await?;
    Ok(pallet)
}

async fn find_lots_for_pallet(pallet_id: u64, pool: &MySqlPool) -> Result<Vec<Lot>, DbError> {
    let lots = query_as("SELECT * FROM lots WHERE pallet_id = ?")
        .bind(&pallet_id)
        .fetch_all(pool).await?;
    Ok(lots)
}

/// Find all loads during the maximum time it takes to unload a truck.
/// This is used to determine if a dock is available for a load.
async fn find_all_loads_for_warehouse_during_timeframe(warehouse_id: u64, delivery_date: chrono::DateTime<chrono::Utc>, delivery_window: i32, pool: &MySqlPool) -> Result<Vec<Load>, DbError> {
    let window = format!("{}:00:00", delivery_window);
    
    let loads = query_as("SELECT loads.*, IFNULL(cnt.pallets, 0) number_of_pallets FROM loads LEFT JOIN 
        (SELECT load_id, COUNT(1) pallets FROM load_pallets GROUP BY load_id) cnt ON cnt.load_id = loads.id
        WHERE loads.expected_delivery between subtime(?, ?) AND addtime(?, ?) AND loads.warehouse_id = ?
    ")
        .bind(&delivery_date)
        .bind(&window)
        .bind(&delivery_date)
        .bind(&window)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(loads)
}

async fn insert_load(user: &AuthenticatedUser, load: &Load, conn: &mut sqlx::MySqlConnection) -> Result<u64, DbError> {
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

    Ok(result.last_insert_id())
}

async fn get_item_by_sku(sku: &str, conn: &MySqlPool) -> Result<Option<Item>, DbError> {
    let item: Option<Item> = query_as("SELECT * FROM items WHERE sku = ?")
        .bind(sku)
        .fetch_optional(conn)
        .await?;

    Ok(item)
}

async fn insert_pallet(user: &AuthenticatedUser, pallet: &Pallet, conn: &mut sqlx::MySqlConnection) -> Result<u64, DbError> {
    let result = query("INSERT INTO pallets (scan_code, warehouse_id, created_by, updated_by) VALUES (?,?,?,?)")
        .bind(&pallet.scan_code)
        .bind(&pallet.warehouse_id)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(conn)
        .await?;

    Ok(result.last_insert_id())
}

async fn save_load(user: &AuthenticatedUser, create: CreateLoadDto, app_state: &AppState) -> Result<u64, DbError> {
    let mut load = create.load;
    let mut trans: sqlx::Transaction<'_, sqlx::MySql> = app_state.pool.begin().await?;
    let conn: &mut sqlx::MySqlConnection = &mut trans;

    let load_id = insert_load(&user, &load, conn).await?;

    // create pallets
    for mut pallet in create.pallets {
        pallet.warehouse_id = Some(load.warehouse_id);
        let pallet_id = insert_pallet(&user, &pallet.clone().into(), conn).await?;
        // add items to inventory checking that they exist
        let lots = &pallet.lots;
        for lot in lots.into_iter() {
            let mut lot = lot.clone();
            lot.pallet_id = pallet_id;
            lot.warehouse_id = Some(load.warehouse_id);
            let item = get_item_by_sku(&lot.sku, &app_state.pool).await?;
            if let Some(item) = item {
                lot.sku = item.sku;
                add_to_inventory(&user,&lot, conn).await?;
            } else {
                // let ex = Exception::new(
                //     format!("Item {} not found",lot.sku,),
                //     load.warehouse_id,
                //     0,
                //     1,
                //     load_id,
                // );
                // add_unique_exception(ex, &app_state).await?;

                return Err(Box::new(sqlx::error::Error::RowNotFound{}));
                    
                //     DbError::from(<dyn core::error::Error>::Decode(
                //     "Item not found".to_string(),
                // )));
            }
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
        let ex = Exception::new(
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

    Ok(load_id)
}

fn compute_overlapping_delivery_windows(load1: &Load, load2: &Load, app_state: &AppState) -> bool {
    if load1.id == load2.id {
        return false;
    }
    let unload_time = app_state.get_setting_as_i64_or_default("pallet_unload_time_min", 10 as i64);
    let max_unload_time = app_state.get_setting_as_i64_or_default("max_load_unload_time_min", 240 as i64);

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
) -> Result<Option<u64>, DbError> {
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

pub async fn find_loads_for_warehouse_during_shift(warehouse_id: u64, shift_id: &String, pool: &MySqlPool) -> Result<Vec<Load>, DbError> {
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

pub async fn find_workers_for_warehouse_during_shift(warehouse_id: u64, shift_id: &String, pool: &MySqlPool) -> Result<Vec<Schedule>, DbError> {
    let workers = query_as("SELECT * FROM schedule WHERE shift_id = ? AND loads.warehouse_id = ?
    ")
        .bind(&shift_id)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(workers)
}


/// Given all loads due during a shift, compute the the schedule for the loads
/// loads may span multiple shifts
/// 1. get all loads due during the shift
/// 2. compute the number of workers needed for each load
/// 3. compute the number of workers available for each shift
/// 4. once a worker starts loading/unloading a load, they are not available for another load
pub async fn build_schedule_for_loads(warehouse_id: u64, shift_id : &String, app_state: &AppState) -> Result<(), DbError> {
    // TODO: start by deleting the previous schedule for the shift
    // make sure that if a load spans multiple shifts, that the schedule is deleted for subsequent shift

    // TODO: Compute the number of workers needed for each shift
    // workers needed = number of pallets / 10

    let loads = find_loads_for_warehouse_during_shift(warehouse_id, shift_id, &app_state.pool).await?;
    
    //TODO: Assumes all workers can load or unload any load
    let workers = find_workers_for_warehouse_during_shift(warehouse_id, &shift_id, &app_state.pool).await?;
    let unload_time = app_state.get_setting_as_i64_or_default("pallet_unload_time_min", 10 as i64);
    let max_unload_time = app_state.get_setting_as_i64_or_default("max_load_unload_time_min", 240 as i64);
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
            let schedule = ScheduleLoad::new(worker.id.unwrap(), 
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

///
/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Load",
    path = "/api/loads",    
    responses(
        (status = 200, description = "Successfully returned all loads")
    ),
)]
#[get("/loads")]
pub async fn get_all_loads(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let all_loads = find_all_loads(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} loads", all_loads.len());
    Ok(HttpResponse::Ok().json(all_loads))
}

#[utoipa::path(
    post,
    tag = "Load",
    path = "/api/load",
    request_body = CreateLoad,
    responses(
        (status = 200, description = "Successfully created a load")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/load")]
pub async fn create_load(
    app_state: web::Data<AppState>,
    auth: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<CreateLoadDto>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let id = save_load(&auth, body, &app_state)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new load"),
    }))
}

#[utoipa::path(
    put,
    tag = "Load",
    path = "/api/load/{id}/scan/{scan_code}",
    responses(
        (status = 200, description = "Successfully scanned a pallet")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[put("/load/{id}/scan/{scan_code}")]
pub async fn scan_pallet_for_load(
    path: web::Path<(u64, String)> ,
    app_state: web::Data<AppState>,
    auth: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let (load_id, scan_code): (u64, String) = path.into_inner();
    let pallet = find_pallet_by_load_id_and_scan_code(load_id, scan_code, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;    
    let lots = find_lots_for_pallet(pallet.id.unwrap(), &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    
    let pallet = PalletDto {
        id: pallet.id,
        scan_code: pallet.scan_code,
        lots,
        warehouse_id: pallet.warehouse_id,
        load_id: pallet.load_id,
    };
    return Ok(HttpResponse::Ok().json(pallet));
}
