//! Transfers between warehouses (agent_docs/design.md §16.5).

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, ServiceError};

pub use service::{Transfer, TransferChange, TransferDto, TransferLine, TransferLineDto, TransferStatusDto};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// Transfers
///
/// To or from a warehouse, newest first.
#[utoipa::path(tag = "Transfers", path = "/api/transfers",
    params(("warehouseId" = Option<i64>, Query, description = "Sending or receiving"), ("status" = Option<String>, Query)),
    responses((status = 200, body = Vec<Transfer>)))]
#[get("/transfers")]
pub async fn get_transfers(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let status = q.get("status").map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty());
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_transfers(&mut conn, (warehouse_id > 0).then_some(warehouse_id), status.as_deref()).await?))
}

#[utoipa::path(tag = "Transfers", path = "/api/transfers/{id}", params(("id" = i64, Path)), responses((status = 200, body = Transfer), (status = 404)))]
#[get("/transfers/{id}")]
pub async fn get_transfer(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_transfer(&mut conn, path.into_inner()).await?))
}

/// Create a transfer
///
/// A DRAFT transfer of SKUs and quantities to another warehouse. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Transfers", path = "/api/transfers", request_body = TransferDto,
    responses((status = 200, body = Transfer), (status = 400), (status = 403)))]
#[post("/transfers")]
pub async fn post_transfer(web::Json(body): web::Json<TransferDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let id = create(&mut trans, &body, user.user_id).await?;
    let transfer = find_transfer(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} created transfer {} from warehouse {} to {}", user.user_id, id, body.from_warehouse_id, body.to_warehouse_id);
    Ok(HttpResponse::Ok().json(transfer))
}

/// Move a transfer on
///
/// PICKING (allocate a shipping load in the sending warehouse), IN_TRANSIT (ship what was picked:
/// a receiving load appears in the other warehouse) or CANCELLED (before it ships). It becomes
/// RECEIVED when its receiving load is received. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Transfers", path = "/api/transfers/{id}/status", params(("id" = i64, Path)), request_body = TransferStatusDto,
    responses((status = 200, body = TransferChange), (status = 400), (status = 403), (status = 404), (status = 409)))]
#[put("/transfers/{id}/status")]
pub async fn put_transfer_status(path: web::Path<i64>, web::Json(body): web::Json<TransferStatusDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let change = change_status(&mut trans, id, &body.status, &user).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} moved transfer {} to {}", user.user_id, id, change.transfer.status);
    if change.transfer.status == status::IN_TRANSIT {
        crate::integrations::emit(&app, crate::integrations::event::TRANSFER_SHIPPED, serde_json::json!({
            "transferId": id, "fromWarehouseId": change.transfer.from_warehouse_id, "toWarehouseId": change.transfer.to_warehouse_id,
            "receivingLoadId": change.transfer.receiving_load_id, "expectedDate": change.transfer.expected_date,
        }));
    }
    Ok(HttpResponse::Ok().json(change))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_transfers).service(get_transfer).service(post_transfer).service(put_transfer_status);
}
