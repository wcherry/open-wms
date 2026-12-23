//! Serial number tracking (agent_docs/design.md §16.8). Picks take serials in their confirm
//! (`serials`), moves of part of a lot in `POST /inventory/moves {serials}`.

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, require_floor, Permission};
use crate::common::{query_i64, AppState, ServiceError};

pub use service::{RegisterSerialsDto, Serial, SerialCount, SerialCountDto, SerialEvent, SerialHistory};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// A serial
///
/// Where it is, or the order and customer it went to, with its history.
#[utoipa::path(tag = "Serials", path = "/api/serials/{sku}/{serial}", params(("sku" = String, Path), ("serial" = String, Path)),
    responses((status = 200, body = SerialHistory), (status = 404)))]
#[get("/serials/{sku}/{serial}")]
pub async fn get_serial(path: web::Path<(String, String)>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let (sku, serial) = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(lookup(&mut conn, &sku, &serial).await?))
}

/// Serials
///
/// By SKU, status, lot or serial number (any SKU); at most 500.
#[utoipa::path(tag = "Serials", path = "/api/serials",
    params(("sku" = Option<String>, Query), ("status" = Option<String>, Query), ("lotId" = Option<i64>, Query), ("serial" = Option<String>, Query)),
    responses((status = 200, body = Vec<Serial>)))]
#[get("/serials")]
pub async fn get_serials(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let text = |k: &str| q.get(k).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let lot = query_i64(&q, "lotId", 0)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let status = text("status").map(|s| s.to_uppercase());
    Ok(HttpResponse::Ok().json(list(&mut conn, text("sku").as_deref(), status.as_deref(), (lot > 0).then_some(lot), text("serial").as_deref()).await?))
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Registered {
    pub registered: usize,
}

/// Register serials
///
/// On a lot of a FULL item: EXPECTED on an incoming lot (receiving needs one per unit), IN_STOCK
/// on stock already on hand.
#[utoipa::path(tag = "Serials", path = "/api/serials", request_body = RegisterSerialsDto,
    responses((status = 200, body = Registered), (status = 400), (status = 404), (status = 409)))]
#[post("/serials")]
pub async fn post_serials(web::Json(body): web::Json<RegisterSerialsDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let registered = register(&mut trans, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} registered {registered} serials on lot {}", user.user_id, body.lot_id);
    Ok(HttpResponse::Ok().json(Registered { registered }))
}

/// Serial count
///
/// Compares the serials scanned in a lot or location with those that should be there. Changes
/// nothing.
#[utoipa::path(tag = "Serials", path = "/api/serials/count", request_body = SerialCountDto,
    responses((status = 200, body = SerialCount), (status = 400)))]
#[post("/serials/count")]
pub async fn post_serial_count(web::Json(body): web::Json<SerialCountDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(count(&mut conn, &body).await?))
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SerialTrackingDto {
    /// NONE, OUTBOUND or FULL
    pub serial_tracking: String,
}

/// Set an item's serial tracking
///
/// NONE, OUTBOUND (serials captured when picked) or FULL (from receipt). Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Serials", path = "/api/items/{sku}/serial-tracking", params(("sku" = String, Path)), request_body = SerialTrackingDto,
    responses((status = 204), (status = 400), (status = 403), (status = 404)))]
#[put("/items/{sku}/serial-tracking")]
pub async fn put_serial_tracking(path: web::Path<String>, web::Json(body): web::Json<SerialTrackingDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let sku = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    set_tracking(&mut conn, &sku, &body.serial_tracking, user.user_id).await?;
    info!("User {} set serial tracking of {sku} to {}", user.user_id, body.serial_tracking);
    Ok(HttpResponse::NoContent().finish())
}

pub fn configure(conf: &mut web::ServiceConfig) {
    // /serials/count before /serials/{sku}/{serial}: it is a POST, so the paths don't clash.
    conf.service(get_serials).service(post_serials).service(post_serial_count).service(get_serial).service(put_serial_tracking);
}
