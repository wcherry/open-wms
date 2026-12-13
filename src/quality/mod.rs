//! Holds, quarantine and QC (agent_docs/design.md §16.4).

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpRequest, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, require, require_floor, Permission};
use crate::common::{query_i64, AppState, FlowError, ServiceError};

pub use service::{CheckResult, Hold, HoldDto, InspectionDto, QcInspection, QcPending, QcRule, ReleaseDto};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn opt_id(q: &HashMap<String, String>, key: &str) -> Result<Option<i64>, Error> {
    Ok(query_i64(q, key, 0).map(|v| (v > 0).then_some(v))?)
}

fn text(q: &HashMap<String, String>, key: &str) -> Option<String> {
    q.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Inventory holds
///
/// Active holds by default (`status=RELEASED` or `ALL` for the others), with how many lots and
/// units each covers now.
#[utoipa::path(tag = "Quality", path = "/api/inventory/holds",
    params(("warehouseId" = Option<i64>, Query), ("status" = Option<String>, Query, description = "ACTIVE (default), RELEASED or ALL"),
        ("lotId" = Option<i64>, Query, description = "Holds covering this lot"), ("sku" = Option<String>, Query), ("reason" = Option<String>, Query)),
    responses((status = 200, body = Vec<Hold>)))]
#[get("/inventory/holds")]
pub async fn get_holds(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let filter = HoldFilter {
        warehouse_id: opt_id(&q, "warehouseId")?,
        status: text(&q, "status"),
        lot_id: opt_id(&q, "lotId")?,
        sku: text(&q, "sku"),
        reason: text(&q, "reason").map(|r| r.to_uppercase()),
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_holds(&mut conn, &filter).await?))
}

#[utoipa::path(tag = "Quality", path = "/api/inventory/holds/{id}", params(("id" = i64, Path)), responses((status = 200, body = Hold), (status = 404)))]
#[get("/inventory/holds/{id:[0-9]+}")]
pub async fn get_hold(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_hold(&mut conn, path.into_inner()).await?))
}

/// Place a hold
///
/// Held stock can't be allocated, picked, cross-docked, moved out of quarantine or shipped.
/// Pending picks on it raise PICK_ON_HELD_STOCK. Needs MANAGE_QUALITY.
#[utoipa::path(tag = "Quality", path = "/api/inventory/holds", request_body = HoldDto,
    responses((status = 200, body = Hold), (status = 400), (status = 403), (status = 404), (status = 409, description = "Already on a hold with that reason")))]
#[post("/inventory/holds")]
pub async fn post_hold(web::Json(body): web::Json<HoldDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let hold = place(&app, &body, user.user_id).await?;
    info!("User {} placed hold {} ({} {})", user.user_id, hold.id, hold.reason, hold.scope_label);
    Ok(HttpResponse::Ok().json(hold))
}

/// Release a hold
///
/// Needs MANAGE_QUALITY. 409 if it is already released.
#[utoipa::path(put, tag = "Quality", path = "/api/inventory/holds/{id}/release", params(("id" = i64, Path)), request_body = ReleaseDto,
    responses((status = 200, body = Hold), (status = 403), (status = 404), (status = 409)))]
#[put("/inventory/holds/{id}/release")]
pub async fn put_release_hold(path: web::Path<i64>, body: Option<web::Json<ReleaseDto>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let note = body.and_then(|b| b.into_inner().note);
    let hold = release(&app, path.into_inner(), note.as_deref(), user.user_id).await?;
    info!("User {} released hold {}", user.user_id, hold.id);
    Ok(HttpResponse::Ok().json(hold))
}

/// QC rules
#[utoipa::path(tag = "Quality", path = "/api/qc-rules", params(("all" = Option<bool>, Query, description = "Include inactive rules")),
    responses((status = 200, body = Vec<QcRule>)))]
#[get("/qc-rules")]
pub async fn get_qc_rules(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_rules(&mut conn, q.get("all").is_some_and(|v| v == "true")).await?))
}

/// Add a QC rule. Needs MANAGE_QUALITY.
#[utoipa::path(tag = "Quality", path = "/api/qc-rules", request_body = QcRule, responses((status = 200, body = QcRule), (status = 400), (status = 403)))]
#[post("/qc-rules")]
pub async fn post_qc_rule(web::Json(body): web::Json<QcRule>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_rule(&mut conn, None, &body, user.user_id).await?))
}

/// Change a QC rule (`active: false` retires it). Needs MANAGE_QUALITY.
#[utoipa::path(tag = "Quality", path = "/api/qc-rules/{id}", params(("id" = i64, Path)), request_body = QcRule,
    responses((status = 200, body = QcRule), (status = 400), (status = 403), (status = 404)))]
#[put("/qc-rules/{id}")]
pub async fn put_qc_rule(path: web::Path<i64>, web::Json(body): web::Json<QcRule>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_rule(&mut conn, Some(path.into_inner()), &body, user.user_id).await?))
}

/// Lots waiting for a QC inspection, oldest first, with what to check
#[utoipa::path(tag = "Quality", path = "/api/qc/pending",
    params(("warehouseId" = Option<i64>, Query), ("palletId" = Option<i64>, Query), ("lotId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<QcPending>)))]
#[get("/qc/pending")]
pub async fn get_qc_pending(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let filter = PendingFilter { warehouse_id: opt_id(&q, "warehouseId")?, pallet_id: opt_id(&q, "palletId")?, lot_id: opt_id(&q, "lotId")? };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(pending(&app, &mut conn, &filter).await?))
}

/// QC inspections, newest first
#[utoipa::path(tag = "Quality", path = "/api/qc/inspections", params(("warehouseId" = Option<i64>, Query), ("lotId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<QcInspection>)))]
#[get("/qc/inspections")]
pub async fn get_qc_inspections(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_inspections(&mut conn, opt_id(&q, "warehouseId")?, opt_id(&q, "lotId")?).await?))
}

/// Record a QC inspection
///
/// Answer every checklist item. All passed: the lot's QC hold is released. Any failed: the lot
/// stays held (QC_FAILED), and under a REJECT rule `rejectQty` (default the whole lot) is removed
/// with a QUALITY_REJECT adjustment. Floor work.
#[utoipa::path(tag = "Quality", path = "/api/qc/inspections", request_body = InspectionDto,
    responses((status = 200, body = QcInspection), (status = 400, description = "Not waiting for QC, or the checklist isn't answered"), (status = 409)))]
#[post("/qc/inspections")]
pub async fn post_qc_inspection(web::Json(body): web::Json<InspectionDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let inspection = inspect(&app, &body, user.user_id).await?;
    info!("User {} inspected lot {}: {}", user.user_id, inspection.lot_id, inspection.result);
    Ok(HttpResponse::Ok().json(inspection))
}

/// Attach a photo to an inspection
///
/// JPEG, PNG or WebP, at most 5 MB; replaces any earlier one. The inspector, or MANAGE_QUALITY.
#[utoipa::path(put, tag = "Quality", path = "/api/qc/inspections/{id}/photo", params(("id" = i64, Path)),
    request_body(content = Vec<u8>, content_type = "image/jpeg", description = "The photo"),
    responses((status = 200, body = QcInspection), (status = 400), (status = 403), (status = 404)))]
pub async fn put_qc_photo(path: web::Path<i64>, req: HttpRequest, body: web::Bytes, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let inspection = find_inspection(&mut conn, id).await?;
    if inspection.inspected_by != user.user_id && !has(&user, Permission::ManageQuality) {
        return Err(ServiceError::Forbidden("Only the inspector or a quality manager can attach a photo".to_string()).into());
    }
    if body.len() > crate::maintenance::MAX_PHOTO_BYTES {
        return Err(FlowError::Invalid("The photo is over 5 MB".to_string()).into());
    }
    let content_type = req
        .headers()
        .get(actix_web::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(';').next().unwrap_or_default().trim().to_ascii_lowercase())
        .unwrap_or_default();
    save_photo(&mut conn, id, &content_type, &body, user.user_id).await?;
    Ok(HttpResponse::Ok().json(find_inspection(&mut conn, id).await?))
}

#[utoipa::path(tag = "Quality", path = "/api/qc/inspections/{id}/photo", params(("id" = i64, Path)),
    responses((status = 200, content_type = "image/jpeg", description = "The photo"), (status = 404)))]
#[get("/qc/inspections/{id}/photo")]
pub async fn get_qc_photo(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let (content_type, data) = find_photo(&mut conn, path.into_inner()).await?;
    Ok(HttpResponse::Ok().content_type(content_type).insert_header(("Cache-Control", "private, no-store")).body(data))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_holds)
        .service(get_hold)
        .service(post_hold)
        .service(put_release_hold)
        .service(get_qc_rules)
        .service(post_qc_rule)
        .service(put_qc_rule)
        .service(get_qc_pending)
        .service(get_qc_inspections)
        .service(post_qc_inspection)
        // The GET first: a resource with only PUT would answer 405 to it.
        .service(get_qc_photo)
        .service(
            web::resource("/qc/inspections/{id}/photo")
                .app_data(web::PayloadConfig::new(crate::maintenance::MAX_PHOTO_BYTES))
                .route(web::put().to(put_qc_photo)),
        );
}
