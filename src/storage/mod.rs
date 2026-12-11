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
        .service(get_all_storages)
        .service(post_storage)
        .service(put_storage)
        .service(get_storage);
}