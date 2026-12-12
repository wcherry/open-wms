mod domain;
mod dto;
pub mod ledger;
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

/// The inventory ledger: every change to a lot's quantity, location or status, newest first
/// (agent_docs/design.md §16.1).
#[utoipa::path(
    tag = "Inventory",
    path = "/api/inventory/transactions",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("sku" = Option<String>, Query),
        ("lotId" = Option<i64>, Query),
        ("type" = Option<String>, Query, description = "RECEIVE, PUTAWAY, MOVE, PICK, SHIP, COUNT or DISPOSE"),
        ("from" = Option<String>, Query, description = "First day, YYYY-MM-DD"),
        ("to" = Option<String>, Query, description = "Last day, YYYY-MM-DD"),
        ("page" = Option<i64>, Query, description = "From 0"),
        ("pageSize" = Option<i64>, Query, description = "1 to 500, default 50"),
    ),
    responses(
        (status = 200, body = Vec<ledger::InventoryTransaction>, description = "One page of ledger rows; the x-total_count header holds the number matching the filter"),
        (status = 400, description = "A filter is not valid"),
    ),
)]
#[get("/inventory/transactions")]
pub async fn get_inventory_transactions(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let text = |key: &str| query.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let txn_type = text("type").map(|t| t.to_uppercase());
    if let Some(t) = &txn_type {
        if !ledger::txn_type::ALL.contains(&t.as_str()) {
            return Err(ServiceError::BadRequest(format!("type must be one of {}: {t}", ledger::txn_type::ALL.join(", "))).into());
        }
    }
    let day = |key: &str| -> Result<Option<String>, ServiceError> {
        match text(key) {
            Some(v) => chrono::NaiveDate::parse_from_str(&v, "%Y-%m-%d")
                .map(|d| Some(d.format("%Y-%m-%d").to_string()))
                .map_err(|_| ServiceError::BadRequest(format!("{key} must be a date (YYYY-MM-DD): {v}"))),
            None => Ok(None),
        }
    };
    let lot_id = query_i64(&query, "lotId", 0)?;
    let filter = ledger::TransactionFilter {
        warehouse_id: query_i64(&query, "warehouseId", 0)?,
        sku: text("sku"),
        lot_id: (lot_id > 0).then_some(lot_id),
        txn_type,
        from: day("from")?,
        to: day("to")?,
    };
    let page = query_i64(&query, "page", 0)?.max(0);
    let page_size = query_i64(&query, "pageSize", 50)?;
    if !(1..=500).contains(&page_size) {
        return Err(ServiceError::BadRequest(format!("pageSize must be 1 to 500: {page_size}")).into());
    }
    let (rows, total) = ledger::find_transactions(&app_state.pool, &filter, page, page_size)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().append_header(("x-total_count", total)).json(rows))
}

/// A SKU's ledger: stock on hand per warehouse by the ledger and by the lots (they match unless
/// something is wrong), and its latest ledger rows with the running balance after each.
#[utoipa::path(
    tag = "Inventory",
    path = "/api/inventory/{sku}/ledger",
    params(
        ("sku" = String, Path),
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("limit" = Option<i64>, Query, description = "Rows to return, 1 to 500, default 100"),
    ),
    responses((status = 200, body = ledger::SkuLedger, description = "The SKU's ledger")),
)]
#[get("/inventory/{sku}/ledger")]
pub async fn get_sku_ledger(
    path: web::Path<String>,
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let limit = query_i64(&query, "limit", 100)?;
    if !(1..=500).contains(&limit) {
        return Err(ServiceError::BadRequest(format!("limit must be 1 to 500: {limit}")).into());
    }
    let ledger = ledger::sku_ledger(&app_state.pool, path.trim(), warehouse_id, limit)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().json(ledger))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_inventory_transactions)
        .service(get_sku_ledger)
        .service(get_all_inventory)
        .service(get_all_inventory_for_item)
        .service(post_item)
        .service(patch_items);
}
