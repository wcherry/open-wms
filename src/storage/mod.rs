mod service;
mod domain;
mod dto;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError};
use crate::dto::CreateResponseDto;
use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;

use service::*;
pub use domain::*;

///
/// Get all storage for a warehouse by warehouse id
///
#[utoipa::path(
    tag = "Warehouses",
    path = "/api/warehouses/{id}/storage",
    params (
        ("id"=u64, description="Id of warehouse to get storage for"),
    ),
    responses(
        (status = 200, body=Vec<Storage>, description = "Successfully returned all storages for all or a single warehouse")
    ),
)]
#[get("/warehouses/{id}/storage")]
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
    path = "/api/warehouses/{id}/storage",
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
#[post("/warehouses/{id}/storage")]
pub async fn post_storage(
    path: web::Path<i64>,
    web::Json(body): web::Json<Storage>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageSettings)?;
    validate_storage(&body).map_err(ServiceError::BadRequest)?;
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
    path = "/api/warehouses/{warehouse_id}/storage/{storage_id}",
    request_body = Storage,
    params (
        ("warehouse_id"=u64, description="Id of warehouse to get storage for"),
        ("storage_id"=u64, description="Id of storage to update"),
    ),
    responses(
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully updated a storage shelf for warehouse"),
        (status = 400, description = "Bad values, or a location made by the warehouse layout (change it there)"),
    ),
    security(
        ("api_key" = [])
    ),
)]
#[put("/warehouses/{warehouse_id}/storage/{storage_id}")]
pub async fn put_storage(
    path: web::Path<(i64,i64)>,
    web::Json(body): web::Json<Storage>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageSettings)?;
    validate_storage(&body).map_err(ServiceError::BadRequest)?;
    let (warehouse_id, id) = path.into_inner();
    // A location made from the layout belongs to it: the next publish would undo a hand edit.
    let generated: Option<Option<String>> = sqlx::query_scalar("SELECT layout_object_key FROM storage_space WHERE id = ? AND warehouse_id = ?")
        .bind(id)
        .bind(warehouse_id)
        .fetch_optional(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    if generated.flatten().is_some() {
        return Err(ServiceError::BadRequest(format!("{} is made by the warehouse layout: change it in the layout editor", body.name)).into());
    }
    let id = update_storage(&auth, warehouse_id, id, &body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::NotFound(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Updated storage space"),
    }))
}

#[utoipa::path(
    tag = "Warehouses",
    path = "/api/warehouses/{warehouse_id}/storage/{storage_id}",
    params (
        ("warehouse_id"=u64, description="Id of warehouse to get storage for"),
        ("storage_id"=u64, description="Id of storage to get"),
    ),
    responses(
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully get a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[get("/warehouses/{warehouse_id}/storage/{storage_id}")]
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