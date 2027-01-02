//! Packing stations and carton types (agent_docs/design.md §17.4).

pub mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use serde::Serialize;
use sqlx::{query_as, FromRow};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, require, require_floor, Permission};
use crate::common::{query_i64, AppState, ServiceError};
use crate::orders::service::{emit_changes, refresh_orders};

pub use service::{Carton, CartonLabel, CartonType, CartonTypeDto, CloseCartonDto, OpenCartonDto, PackItemDto, PackingView};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// Carton types usable in a warehouse, smallest first
#[utoipa::path(tag = "Packing", path = "/api/carton-types", params(("warehouseId" = Option<i64>, Query, description = "0 or absent: all")),
    responses((status = 200, body = Vec<CartonType>)))]
#[get("/carton-types")]
pub async fn get_carton_types(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_carton_types(&mut conn, query_i64(&q, "warehouseId", 0)?).await?))
}

/// Add a carton type. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Packing", path = "/api/carton-types", request_body = CartonTypeDto,
    responses((status = 200, body = CartonType), (status = 400), (status = 409, description = "The name is taken")))]
#[post("/carton-types")]
pub async fn post_carton_type(web::Json(body): web::Json<CartonTypeDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_carton_type(&mut conn, None, &body, user.user_id).await?))
}

/// Change a carton type. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Packing", path = "/api/carton-types/{id}", params(("id" = i64, Path)), request_body = CartonTypeDto,
    responses((status = 200, body = CartonType), (status = 400), (status = 404), (status = 409)))]
#[put("/carton-types/{id}")]
pub async fn put_carton_type(path: web::Path<i64>, web::Json(body): web::Json<CartonTypeDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_carton_type(&mut conn, Some(path.into_inner()), &body, user.user_id).await?))
}

/// Retire a carton type. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Packing", path = "/api/carton-types/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 404)))]
#[delete("/carton-types/{id}")]
pub async fn delete_carton_type_handler(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    delete_carton_type(&mut conn, path.into_inner(), user.user_id).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// An order found at the packing station.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackableOrder {
    pub order_id: i64,
    pub order_number: String,
    pub status: String,
    pub warehouse_id: i64,
}

/// Find orders to pack by an order number, or by the pallet or tote their stock was picked onto
#[utoipa::path(tag = "Packing", path = "/api/packing/find", params(("scan" = String, Query)), responses((status = 200, body = Vec<PackableOrder>)))]
#[get("/packing/find")]
pub async fn get_find_packable(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let scan = q.get("scan").map(|s| s.trim().to_string()).unwrap_or_default();
    if scan.is_empty() {
        return Err(ServiceError::BadRequest("Scan an order number, pallet or tote".to_string()).into());
    }
    let found: Vec<PackableOrder> = query_as(
        "SELECT DISTINCT o.id AS order_id, o.order_number, o.status, o.warehouse_id FROM orders o
         WHERE o.active AND o.status NOT IN ('SHIPPED', 'CANCELLED') AND (o.order_number = ?1 OR o.id IN (
            SELECT ol.order_id FROM picks p JOIN order_lines ol ON ol.id = p.order_line_id JOIN pallets pa ON pa.id = p.pallet_id
            -- A tote goes round again: only its latest use (KI-75)
            WHERE p.status = 'PICKED' AND p.active AND pa.id = (SELECT MAX(id) FROM pallets WHERE scan_code = ?1 AND active)))
         ORDER BY o.priority, o.requested_ship_date, o.id LIMIT 50",
    )
    .bind(&scan)
    .fetch_all(&app.pool)
    .await
    .map_err(internal)?;
    Ok(HttpResponse::Ok().json(found))
}

/// What an order has to pack: picked and packed quantities, its cartons, and suggested cartons
#[utoipa::path(tag = "Packing", path = "/api/packing/{order_id}", params(("order_id" = i64, Path)),
    responses((status = 200, body = PackingView), (status = 404)))]
#[get("/packing/{order_id}")]
pub async fn get_packing(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let order_id = path.into_inner();
    let warehouse: i64 = sqlx::query_scalar("SELECT COALESCE((SELECT warehouse_id FROM orders WHERE id = ?), 0)").bind(order_id).fetch_one(&mut *conn).await.map_err(internal)?;
    let fill = app.get_setting_as_i64_or_default(warehouse, "carton_fill_pct", 80);
    Ok(HttpResponse::Ok().json(packing_view(&mut conn, order_id, fill).await?))
}

/// A carton, with its contents
#[utoipa::path(tag = "Packing", path = "/api/cartons/{id}", params(("id" = i64, Path)), responses((status = 200, body = Carton), (status = 404)))]
#[get("/cartons/{id}")]
pub async fn get_carton(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_carton(&mut conn, path.into_inner()).await?))
}

/// An order's or a load's cartons
#[utoipa::path(tag = "Packing", path = "/api/cartons", params(("orderId" = Option<i64>, Query), ("loadId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<Carton>), (status = 400, description = "Neither given")))]
#[get("/cartons")]
pub async fn get_cartons(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let order = Some(query_i64(&q, "orderId", 0)?).filter(|v| *v > 0);
    let load = Some(query_i64(&q, "loadId", 0)?).filter(|v| *v > 0);
    if order.is_none() && load.is_none() {
        return Err(ServiceError::BadRequest("Give an orderId or a loadId".to_string()).into());
    }
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_cartons(&mut conn, order, load).await?))
}

/// Open a carton for an order; it gets its SSCC label. Floor work.
#[utoipa::path(tag = "Packing", path = "/api/cartons", request_body = OpenCartonDto,
    responses((status = 200, body = Carton), (status = 400, description = "Nothing left to pack"), (status = 404), (status = 409, description = "On hold or cancelled")))]
#[post("/cartons")]
pub async fn post_carton(web::Json(body): web::Json<OpenCartonDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let prefix = app.get_setting_as_string_or_default(0, "gs1_company_prefix", "0000000");
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let carton = open_carton(&mut trans, &body, prefix.trim(), &user).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(carton))
}

/// Scan items into a carton
///
/// The scan (SKU, GTIN or lot code) must be picked, unpacked stock of the carton's order on the
/// carton's load; otherwise a 400 says why (pack verification). Floor work.
#[utoipa::path(tag = "Packing", path = "/api/cartons/{id}/items", params(("id" = i64, Path)), request_body = PackItemDto,
    responses((status = 200, body = Carton), (status = 400, description = "Not on the order, or more than is left"), (status = 409, description = "The carton is closed")))]
#[put("/cartons/{id}/items")]
pub async fn put_carton_item(path: web::Path<i64>, web::Json(body): web::Json<PackItemDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let carton = pack_item(&mut trans, path.into_inner(), &body, &user).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(carton))
}

/// Take one content row out of an open carton. Floor work.
#[utoipa::path(tag = "Packing", path = "/api/cartons/{id}/items/{content_id}", params(("id" = i64, Path), ("content_id" = i64, Path)),
    responses((status = 200, body = Carton), (status = 404), (status = 409)))]
#[delete("/cartons/{id}/items/{content_id}")]
pub async fn delete_carton_item(path: web::Path<(i64, i64)>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let (id, content) = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let carton = remove_content(&mut trans, id, Some(content), user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(carton))
}

/// Empty and cancel an open carton. Floor work.
#[utoipa::path(tag = "Packing", path = "/api/cartons/{id}", params(("id" = i64, Path)), responses((status = 200, body = Carton), (status = 404), (status = 409)))]
#[delete("/cartons/{id}")]
pub async fn delete_carton(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let carton = remove_content(&mut trans, path.into_inner(), None, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(carton))
}

/// Close a carton
///
/// Checks the weight against the items and box (± `pack_weight_tolerance_pct`). Outside it is a
/// 409, unless a MANAGE_OPERATIONS user gives `overrideNote`. When the order's picked quantity
/// is all in closed cartons, the order becomes PACKED. Floor work.
#[utoipa::path(tag = "Packing", path = "/api/cartons/{id}/close", params(("id" = i64, Path)), request_body = CloseCartonDto,
    responses((status = 200, body = Carton), (status = 400, description = "Empty, or no weight or size"), (status = 409, description = "Weight out of tolerance, or closed already")))]
#[put("/cartons/{id}/close")]
pub async fn put_close_carton(path: web::Path<i64>, web::Json(body): web::Json<CloseCartonDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let warehouse: i64 = sqlx::query_scalar("SELECT COALESCE((SELECT warehouse_id FROM cartons WHERE id = ?), 0)").bind(id).fetch_one(&mut *trans).await.map_err(internal)?;
    let tolerance = app.get_setting_as_i64_or_default(warehouse, "pack_weight_tolerance_pct", 10);
    let carton = close_carton(&mut trans, id, &body, tolerance, has(&user, Permission::ManageOperations), user.user_id).await?;
    let changes = refresh_orders(&mut trans, &[carton.order_id], user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    emit_changes(&app, &changes);
    Ok(HttpResponse::Ok().json(carton))
}

/// A carton's label: SSCC, ship-to, order, carton n of m, contents
#[utoipa::path(tag = "Packing", path = "/api/cartons/{id}/label", params(("id" = i64, Path)), responses((status = 200, body = CartonLabel), (status = 404)))]
#[get("/cartons/{id}/label")]
pub async fn get_carton_label(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(carton_label(&mut conn, path.into_inner()).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_carton_types)
        .service(post_carton_type)
        .service(put_carton_type)
        .service(delete_carton_type_handler)
        .service(get_find_packable)
        .service(get_packing)
        .service(get_cartons)
        .service(post_carton)
        .service(get_carton_label)
        .service(put_carton_item)
        .service(delete_carton_item)
        .service(put_close_carton)
        .service(get_carton)
        .service(delete_carton);
}
