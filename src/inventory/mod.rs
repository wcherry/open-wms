mod domain;
mod dto;
mod service;

use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_i64, AppState, ServiceError};
use actix_web::{get, patch, post, web, Error, HttpResponse};
use crate::dto::CreateResponseDto;
use log::info;

use service::*;
use domain::*;

pub use service::find_all_inventory;

///
/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Inventory",
    path = "/api/inventory",    
    responses(
        (status = 200, description = "Successfully returned all inventory")
    ),
)]
#[get("/inventory")]
pub async fn get_all_inventory(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let inventory = find_all_inventory_summary(warehouse_id, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} inventory", inventory.len());
    Ok(HttpResponse::Ok().json(inventory))
}

/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Inventory",
    path = "/api/inventory/{id}/lots",    
    responses(
        (status = 200, description = "Successfully returned all inventory")
    ),
)]
#[get("/inventory/{id}/lots")]
pub async fn get_all_inventory_for_item(
    path: web::Path<String>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let sku: String = path.into_inner();
    let lots = find_all_inventory_by_sku(sku, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} inventory lots", lots.len());
    Ok(HttpResponse::Ok().json(lots))
}

/// Define a new item
///
#[utoipa::path(
    post,
    tag = "Inventory",
    path = "/api/items",    
    responses(
        (status = 200, description = "Successfully added an item")
    ),
)]
#[post("/items")]
pub async fn post_item(
    web::Json(body): web::Json<Item>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageOperations)?;
    let item_id = save_item(auth, body, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Created item with  {}", item_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id: item_id,
        message: String::from("Created new item"),
    }))
}

/// Creates or updates items in bulk, matched by SKU. Admin only.
#[utoipa::path(
    tag = "Inventory",
    path = "/api/items",
    request_body = Vec<dto::ItemDto>,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "How many items were created and updated"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[patch("/items")]
pub async fn patch_items(
    web::Json(body): web::Json<Vec<dto::ItemDto>>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageOperations)?;
    let (number_created, number_updated) = sync_items(auth, body, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Created {} items and updated {} items", number_created, number_updated);
    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id: 0,
        message: format!("Created {} items and updated {} items", number_created, number_updated),
    }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_inventory)
        .service(get_all_inventory_for_item)
        .service(post_item)
        .service(patch_items);
}
