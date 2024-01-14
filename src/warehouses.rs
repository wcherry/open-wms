use std::collections::HashMap;

use crate::auth::jwt_auth::{self, AuthenticatedUser};
use crate::common::{AppState, DbError, ServiceError, start_of_this_week, end_of_this_week, get_date_from_map_or_default, ADMIN_ROLE};
use crate::dto::{CreateResponseDto, CreateWarehouseDto};
use crate::model::{Warehouse, Schedule, Worker, WorkerPin, WorkerSummary, Storage, WarehouseSummary};
use actix_web::web::Query;
use actix_web::{get, patch, post, put, web, Error, HttpResponse};
use chrono::NaiveDate;
use log::info;
use sqlx::{query_as, query, MySqlPool};

async fn find_all_warehouses(conn: &MySqlPool) -> Result<Vec<Warehouse>, DbError> {
    let warehouses = query_as("SELECT * FROM warehouses").fetch_all(conn).await?;
    Ok(warehouses)
}

async fn find_all_warehouses_summary(conn: &MySqlPool) -> Result<Vec<WarehouseSummary>, DbError> {
    let warehouses = query_as("SELECT w.*, ifnull(concat(a.street1,' ',a.city,',',a.state,' ',a.postal_code), '') address FROM warehouses w LEFT JOIN addresses a ON w.address_id = a.id").fetch_all(conn).await?;
    Ok(warehouses)
}

async fn create_new_warehouse(user: &AuthenticatedUser,  warehouse: &CreateWarehouseDto, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO warehouses (name, created_by, updated_by) VALUES (?, ?, ?)")
        .bind(&warehouse.name)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}
async fn find_workers_for_warehouse(
    warehouse_id: u64,
    pool: &MySqlPool,
) -> Result<Vec<WorkerSummary>, DbError> {
    let workers: Vec<WorkerSummary> = query_as("SELECT 
        w.id
        ,user_id
        ,username
        ,email_address
        ,role
        ,first_name
        ,last_name
        ,phone_number
        ,default_shift_number
        ,badge_code
        ,badge_pin
        ,case when default_shift_number = 1 then 'Morning' when default_shift_number = 2 then 'Swing' when default_shift_number = 3 then 'Overnight' else 'Unspecified' end AS shift
        ,default_warehouse_id
        ,wh.name AS warehouse
        ,skills
        ,w.address_id
        ,street1
        ,street2
        ,city
        ,state
        ,region
        ,country
        ,postal_code
        ,w.created_at
        ,w.updated_at
        ,w.created_by
        ,w.updated_by
        ,w.active
    FROM workers w 
    JOIN users u ON w.user_id = u.id
    JOIN warehouses wh ON w.default_warehouse_id = wh.id
    LEFT JOIN addresses a ON w.address_id = a.id
    WHERE ? = 0 OR default_warehouse_id = ?")
        .bind(&warehouse_id)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(workers)

}

async fn save_worker(user: &AuthenticatedUser, worker: &Worker, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO workers (user_id, phone_number, default_warehouse_id, default_shift_number, skills, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(&worker.user_id)
        .bind(&worker.phone_number)
        .bind(&worker.default_warehouse_id)
        .bind(&worker.default_shift_number)
        .bind(&worker.skills)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

async fn find_schedules_for_shift_id(
    shift_id: &String,
    pool: &MySqlPool,
) -> Result<Vec<Schedule>, DbError> {
    let schedules: Vec<Schedule> = query_as("SELECT * FROM schedules WHERE shift_id = ?")
        .bind(&shift_id)
        .fetch_all(pool).await?;
    Ok(schedules)
}

async fn find_schedules_for_timeframe(
    warehouse_id: u64,
    start_time: &NaiveDate,
    end_time: &NaiveDate,
    pool: &MySqlPool,
) -> Result<Vec<Schedule>, DbError> {
    let schedules: Vec<Schedule> = query_as("SELECT * FROM schedules WHERE start_date >= ? AND end_date <= ? AND (warehouse_id = ? OR ? = 0)")
        .bind(&start_time)
        .bind(&end_time)
        .bind(warehouse_id)
        .bind(warehouse_id)
        .fetch_all(pool).await?;
    Ok(schedules)
}

async fn find_all_storages_for_warehouse(warehouse_id: u64, conn: &MySqlPool) -> Result<Vec<Storage>, DbError> {
    let warehouses = query_as("SELECT * FROM storage_space WHERE warehouse_id=?")
    .bind(warehouse_id)
    .fetch_all(conn).await?;
    Ok(warehouses)
}

async fn find_storage(warehouse_id: u64, id: u64, conn: &MySqlPool) -> Result<Storage, DbError> {
    let warehouses = query_as("SELECT * FROM storage_space WHERE warehouse_id=? AND id=?")
    .bind(warehouse_id)
    .bind(id)
    .fetch_one(conn).await?;
    Ok(warehouses)
}


async fn save_storage(user: &AuthenticatedUser, warehouse_id: u64, storage: &Storage, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO storage_space 
        (name, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, temperture, created_by, updated_by) VALUES 
        (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&storage.name)
        .bind(&storage.space_type)
        .bind(&storage.scan_code)
        .bind(&warehouse_id)
        .bind(&storage.shelf_width)
        .bind(&storage.shelf_height)
        .bind(&storage.shelf_depth)
        .bind(&storage.temperture)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

async fn update_storage(user: &AuthenticatedUser, warehouse_id: u64, id: u64, storage: &Storage, pool: &MySqlPool) -> Result<u64, DbError> {
    let _old: Storage = find_storage(warehouse_id, id, pool).await?;
    let result = query("UPDATE storage_space SET
        name=?, space_type=?, scan_code=?, shelf_width=?, shelf_height=?, shelf_depth=?, temperture=?, updated_by=?
        WHERE id = ? AND warehouse_id = ?") 
        .bind(&storage.name)
        .bind(&storage.space_type)
        .bind(&storage.scan_code)
        .bind(&storage.shelf_width)
        .bind(&storage.shelf_height)
        .bind(&storage.shelf_depth)
        .bind(&storage.temperture)
        .bind(&user.user_id)
        .bind(&id)
        .bind(&warehouse_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

async fn update_pin(user: &AuthenticatedUser, worker_id: &u64, pin: &WorkerPin, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("UPDATE workers SET badge_pin = ?, updated_by = ? WHERE id = ? AND badge_code = ?") 
        .bind(&pin.badge_pin)
        .bind(&user.user_id)
        .bind(&worker_id)
        .bind(&pin.badge_code)
        .execute(pool).await?;
    Ok(result.rows_affected())
}

///
/// Get all warehouses
///
#[utoipa::path(
    get,
    tag = "Warehouses",
    path = "/api/warehouses",    
    responses(
        (status = 200, description = "Successfully returned all warehouses")
    ),
)]
#[get("/warehouses")]
pub async fn get_all_warehouses(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let all_warehouses = find_all_warehouses(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} warehouses", all_warehouses.len());
    Ok(HttpResponse::Ok().json(all_warehouses)) // .into_iter().map(|it| ExceptionDto::from(it)).collect::<Vec<_>>()
}

#[utoipa::path(
    get,
    tag = "Warehouses",
    path = "/api/warehouses/summary",    
    responses(
        (status = 200, description = "Successfully returned all warehouses")
    ),
)]
#[get("/warehouses/summary")]
pub async fn get_all_warehouses_summary(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let all_warehouses = find_all_warehouses_summary(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} warehouses", all_warehouses.len());
    Ok(HttpResponse::Ok().json(all_warehouses)) // .into_iter().map(|it| ExceptionDto::from(it)).collect::<Vec<_>>()
}



///
/// Get all workers for a warehouse by warehouse id (all warehouses if id is 0)
///
#[utoipa::path(
    get,
    tag = "Warehouses",
    path = "/api/workers/{warehouse_id}/workers",    
    responses(
        (status = 200, description = "Successfully returned all workers for a warehouse")
    ),
)]
#[get("/warehouses/{warehouse_id}/workers")]
pub async fn get_all_workers_for_warehouse(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
    path: web::Path<u64>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = path.into_inner();
    let all_workers = find_workers_for_warehouse(warehouse_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} workers for {} warehouse", all_workers.len(), warehouse_id);
    Ok(HttpResponse::Ok().json(all_workers)) // .into_iter().map(|it| ExceptionDto::from(it)).collect::<Vec<_>>()
}

///
/// Get all schedules for a warehouse by warehouse id (all warehouses if id is 0)
///
#[utoipa::path(
    // get,
    tag = "Schedules",
    path = "/api/schedules/",
    params (
        ("warehouseId"=u64,Query, description="Warehouse-id to limit the search by (0 denotes all)"),
        ("startDate"=Date, Query, description="The begining date to limit the search by (defaults to start of this week)"),
        ("endDate"=Date, Query, description="The end date to limit the search by (defaults to end of this week)"),
    ),
    responses(
        (status = 200, body=Vec<Schedule>, description = "Successfully returned all schedules for all or a single warehouse")
    ),
)]
#[get("/schedules")]
pub async fn get_all_schedules(
    Query(query): Query<HashMap<String, String>>,
    _jwt: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query.get("warehouseId").unwrap_or(&"0".to_string()).parse::<u64>().unwrap_or_default(); 
    let start_date = get_date_from_map_or_default(&query, "startDate", start_of_this_week());
    let end_date = get_date_from_map_or_default(&query, "endDate", end_of_this_week());

    let all_schedules: Vec<Schedule> = find_schedules_for_timeframe(warehouse_id, &start_date, &end_date, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} workers for {} warehouse", all_schedules.len(), warehouse_id);
    Ok(HttpResponse::Ok().json(all_schedules))
}

#[utoipa::path(
    patch,
    tag = "Warehouses",
    path = "/api/workers/{id}/pin",
    request_body = WorkerPin,
    responses(
        (status = 200, body=CreateResponse, description = "Successfully created a worker") //, response = CreateResponse
    ),
    security(
        ("api_key" = [])
    ),
)]
#[patch("/workers/{id}/pin")]
pub async fn patch_worker(
    path: web::Path<u64>,
    app_state: web::Data<AppState>,
    user: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<WorkerPin>,
) -> Result<HttpResponse, Error> {
    let worker_id = path.into_inner();

    let id = update_pin(&user, &worker_id, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Updated PIN for worker"),
    }))
}

#[utoipa::path(
    post,
    tag = "Warehouses",
    path = "/api/worker",
    request_body = Worker,
    responses(
        (status = 200, body=CreateResponse, description = "Successfully created a worker") //, response = CreateResponse
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/worker")]
pub async fn create_worker(
    app_state: web::Data<AppState>,
    user: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<Worker>,
) -> Result<HttpResponse, Error> {
    let id = save_worker(&user, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new worker"),
    }))
}

#[utoipa::path(
    post,
    tag = "Warehouses",
    path = "/api/warehouse",
    request_body = CreareWarehouseDto,
    responses(
        (status = 200, body=CreateResponseDto, description = "Successfully created skelton warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/warehouse")]
pub async fn create_warehouse(
    app_state: web::Data<AppState>,
    user: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<CreateWarehouseDto>,
) -> Result<HttpResponse, Error> {
    let id = create_new_warehouse(&user, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new warehouse"),
    }))
}


///
/// Get all storage for a warehouse by warehouse id
///
#[utoipa::path(
    tag = "Warehouses",
    path = "/api/warehouse/{id}/storage",
    params (
        ("id"=u64, description="Id of warehouse to get storage for"),
    ),
    responses(
        (status = 200, body=Vec<Storage>, description = "Successfully returned all storages for all or a single warehouse")
    ),
)]
#[get("/warehouse/{id}/storage")]
pub async fn get_all_storages(
    path: web::Path<u64>,
    _jwt: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = path.into_inner();

    let all_storage: Vec<Storage> = find_all_storages_for_warehouse(warehouse_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} workers for {} warehouse", all_storage.len(), warehouse_id);
    Ok(HttpResponse::Ok().json(all_storage))
}

#[utoipa::path(
    post,
    tag = "Warehouses",
    path = "/api/warehouse/{id}/storage",
    request_body = Storage,
    params (
        ("id"=u64, description="Id of warehouse to create storage for"),
    ),
    responses(
        (status = 200, body=CreateResponse, description = "Successfully created a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/warehouse/{id}/storage")]
pub async fn post_storage(
    path: web::Path<u64>,
    app_state: web::Data<AppState>,
    user: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<Storage>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = path.into_inner();

    let id = save_storage(&user, warehouse_id, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new storage space"),
    }))
}

#[utoipa::path(
    put,
    tag = "Warehouses",
    path = "/api/warehouse/{warehouse-id}/storage/{storage-id}",
    request_body = Storage,
    params (
        ("warehouse-id"=u64, description="Id of warehouse to get storage for"),
        ("storage-id"=u64, description="Id of storage to update"),
    ),
    responses(
        (status = 200, body=CreateResponse, description = "Successfully updated a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[put("/warehouse/{warehouseId}/storage/{storageId}")]
pub async fn put_storage(
    path: web::Path<(u64,u64)>,
    app_state: web::Data<AppState>,
    user: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<Storage>,
) -> Result<HttpResponse, Error> {
    if user.role.eq(&ADMIN_ROLE) {
        return Err(ServiceError::BadRequest("Only admins can update storage".to_string()).into());
    }
    let (warehouse_id, id) = path.into_inner();
    let id = update_storage(&user, warehouse_id, id, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new storage space"),
    }))
}

#[utoipa::path(
    tag = "Warehouses",
    path = "/api/warehouse/{warehouse-id}/storage/{storage-id}",
    params (
        ("warehouse-id"=u64, description="Id of warehouse to get storage for"),
        ("storage-id"=u64, description="Id of storage to get"),
    ),
    responses(
        (status = 200, body=CreateResponse, description = "Successfully get a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[get("/warehouse/{warehouseId}/storage/{storageId}")]
pub async fn get_storage(
    path: web::Path<(u64,u64)>,
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    // if jwt.role.eq(&ADMIN_ROLE) {
    //     return Err(ServiceError::BadRequest("Only admins can update storage".to_string()).into());
    // }
    let (warehouse_id, id) = path.into_inner();
    let storage = find_storage(warehouse_id, id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(storage))
}
