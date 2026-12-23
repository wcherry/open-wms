//! Kitting and light assembly (agent_docs/design.md §16.9). Component moves are MOVE tasks
//! (ref KIT_WORK_ORDER) on the move task queue.

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, require_floor, Permission};
use crate::common::{query_i64, AppState, ServiceError};

pub use service::{Bom, BomDto, BomLine, KitStatusDto, KitWorkOrder, KitWorkOrderDto, WorkOrderLine};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// A kit's bill of materials
///
/// The version in effect now.
#[utoipa::path(tag = "Kitting", path = "/api/kits/{sku}/bom", params(("sku" = String, Path)), responses((status = 200, body = Bom), (status = 404)))]
#[get("/kits/{sku}/bom")]
pub async fn get_bom(path: web::Path<String>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(current_bom(&mut conn, &path.into_inner()).await?))
}

/// Save a kit's bill of materials
///
/// A new version, in effect from now; work orders keep the version they were made with. Needs
/// MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Kitting", path = "/api/kits/{sku}/bom", params(("sku" = String, Path)), request_body = BomDto,
    responses((status = 200, body = Bom), (status = 400), (status = 403)))]
#[put("/kits/{sku}/bom")]
pub async fn put_bom(path: web::Path<String>, web::Json(body): web::Json<BomDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let sku = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let bom = save_bom(&mut trans, &sku, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} saved bill of materials {} for {sku}", user.user_id, bom.id);
    Ok(HttpResponse::Ok().json(bom))
}

/// Kit work orders
#[utoipa::path(tag = "Kitting", path = "/api/kit-work-orders",
    params(("warehouseId" = Option<i64>, Query), ("status" = Option<String>, Query, description = "Comma-separated")),
    responses((status = 200, body = Vec<KitWorkOrder>)))]
#[get("/kit-work-orders")]
pub async fn get_work_orders(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let statuses: Vec<String> = q.get("status").map(|s| s.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_all(&mut conn, (warehouse_id > 0).then_some(warehouse_id), &statuses).await?))
}

#[utoipa::path(tag = "Kitting", path = "/api/kit-work-orders/{id}", params(("id" = i64, Path)), responses((status = 200, body = KitWorkOrder), (status = 404)))]
#[get("/kit-work-orders/{id}")]
pub async fn get_work_order(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find(&mut conn, path.into_inner()).await?))
}

/// Plan a kit build or break
///
/// PLANNED, with the kit's current bill of materials. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Kitting", path = "/api/kit-work-orders", request_body = KitWorkOrderDto,
    responses((status = 200, body = KitWorkOrder), (status = 400), (status = 403), (status = 404)))]
#[post("/kit-work-orders")]
pub async fn post_work_order(web::Json(body): web::Json<KitWorkOrderDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let id = create(&mut trans, &body, user.user_id).await?;
    let wo = find(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} planned kit work order {id}: {} {} {}", user.user_id, wo.direction, wo.qty, wo.kit_sku);
    Ok(HttpResponse::Ok().json(wo))
}

/// Move a kit work order on
///
/// PICKING releases it (MOVE tasks to the assembly location; 409 when short; needs
/// MANAGE_OPERATIONS), DONE completes it at the assembly location (floor work), CANCELLED
/// cancels it and its open moves (MANAGE_OPERATIONS).
#[utoipa::path(put, tag = "Kitting", path = "/api/kit-work-orders/{id}/status", params(("id" = i64, Path)), request_body = KitStatusDto,
    responses((status = 200, body = KitWorkOrder), (status = 400), (status = 403), (status = 404), (status = 409)))]
#[put("/kit-work-orders/{id}/status")]
pub async fn put_work_order_status(path: web::Path<i64>, web::Json(body): web::Json<KitStatusDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    if body.status.trim().eq_ignore_ascii_case(status::DONE) {
        require_floor(&user, &app.pool).await?;
    } else {
        require(&user, Permission::ManageOperations)?;
    }
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let wo = change_status(&mut trans, id, &body, &user).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} moved kit work order {id} to {}", user.user_id, wo.status);
    Ok(HttpResponse::Ok().json(wo))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_bom).service(put_bom).service(get_work_orders).service(get_work_order).service(post_work_order).service(put_work_order_status);
}
