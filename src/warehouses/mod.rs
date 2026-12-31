mod service;
mod domain;
mod dto;

use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError, start_of_this_week, end_of_this_week, query_date, query_i64};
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
    path = "/api/warehouses/{warehouse_id}",    
    responses(
        (status = 200, body = crate::warehouses::WarehouseDto, description = "The warehouse; `embed=address` adds its address")
    ),
)]
#[get("/warehouses/{warehouse_id:[0-9]+}")]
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
    path = "/api/warehouses/{warehouse_id}/workers",    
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
    path = "/api/schedules",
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
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let start_date = query_date(&query, "startDate", start_of_this_week())?;
    let end_date = query_date(&query, "endDate", end_of_this_week())?;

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
    params(("id" = i64, Path, description = "Id of the worker")),
    request_body = WorkerPin,
    responses(
        (status = 200, body = BadgeRegistrationDto, description = "The worker's badge is registered on the device"),
        (status = 400, description = "Invalid PIN, missing device id, or a badge code that isn't the worker's"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No active worker with that id"),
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
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageWorkforce)?;
    let worker_id = path.into_inner();

    let (id, badge_code) = update_pin(&auth, &worker_id, &body, &app_state.pool)
        .await
        .map_err(|err| match err {
            BadgeError::NoWorker => ServiceError::NotFound(format!("Worker {worker_id}")),
            BadgeError::Invalid(message) => ServiceError::BadRequest(message),
            BadgeError::Db(err) => ServiceError::InternalServerError(err.to_string()),
        })?;
    info!("User {} registered worker {}'s badge on a device", auth.user_id, worker_id);

    Ok(HttpResponse::Ok().json(BadgeRegistrationDto {
        id,
        badge_code,
        device_id: body.device_id.trim().to_string(),
        message: String::from("Registered the worker's badge on the device"),
    }))
}

#[utoipa::path(
    post,
    tag = "Warehouses",
    path = "/api/workers",
    request_body = Worker,
    responses(
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully created a worker") //, response = CreateResponse
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/workers")]
pub async fn create_worker(
    web::Json(body): web::Json<Worker>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageWorkforce)?;
    let id = save_worker(&auth, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new worker"),
    }))
}

/// Change a worker
///
/// Their phone, warehouse, shift and skills. Their name and email are the user account's
/// (Admin → Users). Needs MANAGE_WORKFORCE.
#[utoipa::path(
    put,
    tag = "Warehouses",
    path = "/api/workers/{id}",
    params(("id" = i64, Path, description = "Id of the worker")),
    request_body = WorkerUpdateDto,
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 400, description = "An unknown warehouse, a shift other than 1 to 3, or a field too long"),
        (status = 403, description = "The caller may not manage the workforce"),
        (status = 404, description = "No active worker with that id"),
    ),
)]
#[put("/workers/{id}")]
pub async fn put_worker(
    path: web::Path<i64>,
    web::Json(body): web::Json<WorkerUpdateDto>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageWorkforce)?;
    let id = path.into_inner();
    update_worker(&auth, id, &body, &app_state.pool).await.map_err(|err| match err {
        WorkerUpdateError::NoWorker => ServiceError::NotFound(format!("Worker {id}")),
        WorkerUpdateError::Invalid(message) => ServiceError::BadRequest(message),
        WorkerUpdateError::Db(err) => ServiceError::InternalServerError(err.to_string()),
    })?;
    info!("User {} changed worker {id}", auth.user_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: String::from("Saved the worker") }))
}

#[utoipa::path(
    post,
    tag = "Warehouses",
    path = "/api/warehouses",
    request_body = CreateWarehouseDto,
    responses(
        (status = 200, body=CreateResponseDto, description = "Successfully created skelton warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/warehouses")]
pub async fn create_warehouse(
    web::Json(body): web::Json<CreateWarehouseDto>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageSettings)?;
    let id = create_new_warehouse(&auth, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new warehouse"),
    }))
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
        .service(put_worker)
        .service(create_warehouse);
}