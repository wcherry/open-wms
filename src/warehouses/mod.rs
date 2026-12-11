mod service;
mod domain;
mod dto;

use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError, start_of_this_week, end_of_this_week, get_date_from_map_or_default, has_admin_role};
use crate::dto::CreateResponseDto;
use actix_web::web::Query;
use actix_web::{get, patch, post, put, web, Error, HttpResponse};
use log::info;

use service::*;
pub use domain::*;
pub use dto::*;

///
/// Get warehouse details and optional embeded objects [address]
///
#[utoipa::path(
    get,
    tag = "Warehouse",
    path = "/api/warehouse/{warehouse_id}",    
    responses(
        (status = 200, description = "Successfully returned a warehouse")
    ),
)]
#[get("/warehouse/{warehouse_id}")]
pub async fn get_warehouse(
    path: web::Path<i64>,
    _jwt: AuthenticatedUser,
    Query(query): Query<HashMap<String, String>>,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = path.into_inner();
    let embed_str_op = query.get("embed");
    match embed_str_op {
        Some(embed_str) => {
            let embed = embed_str.split(",").collect::<Vec<&str>>();
            let warehouse = find_warehouse_with_embed(warehouse_id, &embed, &app_state.pool)
                .await
                .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
            info!("Returning warehouse {}", warehouse_id);
            Ok(HttpResponse::Ok().json(warehouse))
        },
        None => {
            let warehouse = find_warehouse(warehouse_id, &app_state.pool)
                .await
                .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
            info!("Returning warehouse {}", warehouse_id);
            Ok(HttpResponse::Ok().json(warehouse))
        }
    }
    // // let warehouse = find_warehouse(warehouse_id, &app_state.pool)
    // //     .await
    // //     .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    // info!("Returning warehouse {}", warehouse_id);
    // Ok(HttpResponse::Ok().json(warehouse))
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
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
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
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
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
    path: web::Path<i64>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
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
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query.get("warehouseId").unwrap_or(&"0".to_string()).parse::<i64>().unwrap_or_default(); 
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
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully created a worker") //, response = CreateResponse
    ),
    security(
        ("api_key" = [])
    ),
)]
#[patch("/workers/{id}/pin")]
pub async fn patch_worker(
    path: web::Path<i64>,
    web::Json(body): web::Json<WorkerPin>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let worker_id = path.into_inner();

    let id = update_pin(&auth, &worker_id, &body, &app_state.pool)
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
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully created a worker") //, response = CreateResponse
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/worker")]
pub async fn create_worker(
    web::Json(body): web::Json<Worker>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let id = save_worker(&auth, &body, &app_state.pool)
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
    request_body = CreateWarehouseDto,
    responses(
        (status = 200, body=CreateResponseDto, description = "Successfully created skelton warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/warehouse")]
pub async fn create_warehouse(
    web::Json(body): web::Json<CreateWarehouseDto>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let id = create_new_warehouse(&auth, &body, &app_state.pool)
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
    path: web::Path<i64>,
    _jwt: AuthenticatedUser,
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
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully created a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/warehouse/{id}/storage")]
pub async fn post_storage(
    path: web::Path<i64>,
    web::Json(body): web::Json<Storage>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let warehouse_id = path.into_inner();

    let id = save_storage(&auth, warehouse_id, &body, &app_state.pool)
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
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully updated a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[put("/warehouse/{warehouseId}/storage/{storageId}")]
pub async fn put_storage(
    path: web::Path<(i64,i64)>,
    web::Json(body): web::Json<Storage>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let (warehouse_id, id) = path.into_inner();
    let id = update_storage(&auth, warehouse_id, id, &body, &app_state.pool)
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
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully get a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[get("/warehouse/{warehouseId}/storage/{storageId}")]
pub async fn get_storage(
    path: web::Path<(i64,i64)>,
    app_state: web::Data<AppState>,
    _auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let (warehouse_id, id) = path.into_inner();
    let storage = find_storage(warehouse_id, id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(storage))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf
        .service(get_warehouse)
        .service(get_all_warehouses)
        .service(get_all_warehouses_summary)
        .service(get_all_workers_for_warehouse)
        .service(get_all_schedules)
        .service(patch_worker)
        .service(create_worker)
        .service(create_warehouse)
        .service(get_all_storages)
        .service(post_storage)
        .service(put_storage)
        .service(get_storage);
}