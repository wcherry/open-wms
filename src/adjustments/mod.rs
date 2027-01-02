//! Stock adjustments with reason codes and approval (agent_docs/design.md §16.3).

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpRequest, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, require, require_floor, Permission};
use crate::common::{query_date, query_i64, AppState, FlowError, ServiceError};

pub use service::{Adjustment, AdjustmentDto, AdjustmentReason, AdjustmentReportRow, DecisionDto};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// Adjustment reasons
#[utoipa::path(tag = "Adjustments", path = "/api/adjustment-reasons", params(("all" = Option<bool>, Query, description = "Include retired reasons")),
    responses((status = 200, body = Vec<AdjustmentReason>)))]
#[get("/adjustment-reasons")]
pub async fn get_adjustment_reasons(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let all = q.get("all").is_some_and(|v| v == "true");
    Ok(HttpResponse::Ok().json(find_reasons(&mut conn, all).await?))
}

/// Add or change an adjustment reason (by its code). Needs MANAGE_SETTINGS.
#[utoipa::path(tag = "Adjustments", path = "/api/adjustment-reasons/{code}", params(("code" = String, Path)), request_body = AdjustmentReason,
    responses((status = 200, body = AdjustmentReason), (status = 400)))]
#[put("/adjustment-reasons/{code}")]
pub async fn put_adjustment_reason(path: web::Path<String>, web::Json(mut body): web::Json<AdjustmentReason>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    body.code = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_reason(&mut conn, &body, user.user_id).await?))
}

/// Stock adjustments, newest first
#[utoipa::path(tag = "Adjustments", path = "/api/inventory/adjustments",
    params(("warehouseId" = Option<i64>, Query), ("status" = Option<String>, Query, description = "PENDING_APPROVAL, POSTED or REJECTED"),
        ("lotId" = Option<i64>, Query), ("sku" = Option<String>, Query)),
    responses((status = 200, body = Vec<Adjustment>)))]
#[get("/inventory/adjustments")]
pub async fn get_adjustments(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = |key: &str| query_i64(&q, key, 0).map(|v| (v > 0).then_some(v));
    let text = |key: &str| q.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let filter = AdjustmentFilter { warehouse_id: id("warehouseId")?, status: text("status").map(|s| s.to_uppercase()), lot_id: id("lotId")?, sku: text("sku") };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_adjustments(&mut conn, &filter).await?))
}

#[utoipa::path(tag = "Adjustments", path = "/api/inventory/adjustments/{id}", params(("id" = i64, Path)), responses((status = 200, body = Adjustment), (status = 404)))]
#[get("/inventory/adjustments/{id:[0-9]+}")]
pub async fn get_adjustment(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_adjustment(&mut conn, path.into_inner()).await?))
}

/// Adjust a lot's quantity with a reason
///
/// Posted at once (an ADJUST ledger row and the `inventory.adjusted` event), unless it is over
/// `adjustment_approval_units` or `adjustment_approval_value`, or its reason needs approval:
/// then it waits (PENDING_APPROVAL) and exception 18 ADJUSTMENT_APPROVAL asks a second person.
/// A lot can't go below 0 or below what is allocated to pending picks. Floor work.
#[utoipa::path(tag = "Adjustments", path = "/api/inventory/adjustments", request_body = AdjustmentDto,
    responses((status = 200, body = Adjustment), (status = 400, description = "No change, unknown reason, the wrong direction, or serials missing or not in the lot"),
        (status = 404, description = "No such lot"), (status = 409, description = "Below the allocated quantity, or not received or stored stock")))]
#[post("/inventory/adjustments")]
pub async fn post_adjustment(web::Json(body): web::Json<AdjustmentDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let a = request(&app, &body, user.user_id).await?;
    info!("User {} adjusted lot {} by {} ({}): {}", user.user_id, a.lot_id, a.qty_delta, a.reason_code, a.status);
    Ok(HttpResponse::Ok().json(a))
}

/// Approve a pending adjustment, posting it. Needs APPROVE_ADJUSTMENTS, and not the requester.
#[utoipa::path(tag = "Adjustments", path = "/api/inventory/adjustments/{id}/approve", params(("id" = i64, Path)), request_body = DecisionDto,
    responses((status = 200, body = Adjustment), (status = 403), (status = 409, description = "Not pending, the requester, or the stock no longer allows it")))]
#[put("/inventory/adjustments/{id}/approve")]
pub async fn put_approve_adjustment(path: web::Path<i64>, body: Option<web::Json<DecisionDto>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ApproveAdjustments)?;
    let dto = body.map(|b| b.into_inner()).unwrap_or_default();
    Ok(HttpResponse::Ok().json(decide(&app, path.into_inner(), true, &dto, user.user_id).await?))
}

/// Reject a pending adjustment: the stock stays as it is. Needs APPROVE_ADJUSTMENTS, and not the requester.
#[utoipa::path(tag = "Adjustments", path = "/api/inventory/adjustments/{id}/reject", params(("id" = i64, Path)), request_body = DecisionDto,
    responses((status = 200, body = Adjustment), (status = 403), (status = 409)))]
#[put("/inventory/adjustments/{id}/reject")]
pub async fn put_reject_adjustment(path: web::Path<i64>, body: Option<web::Json<DecisionDto>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ApproveAdjustments)?;
    let dto = body.map(|b| b.into_inner()).unwrap_or_default();
    Ok(HttpResponse::Ok().json(decide(&app, path.into_inner(), false, &dto, user.user_id).await?))
}

/// Attach a photo (of the damage, say) to an adjustment
///
/// JPEG, PNG or WebP, at most 5 MB; replaces any earlier one. The requester or an approver.
#[utoipa::path(put, tag = "Adjustments", path = "/api/inventory/adjustments/{id}/photo", params(("id" = i64, Path)),
    request_body(content = Vec<u8>, content_type = "image/jpeg", description = "The photo"),
    responses((status = 200, body = Adjustment), (status = 400), (status = 403), (status = 404)))]
pub async fn put_adjustment_photo(path: web::Path<i64>, req: HttpRequest, body: web::Bytes, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let a = find_adjustment(&mut conn, id).await?;
    if a.requested_by != user.user_id && !has(&user, Permission::ApproveAdjustments) {
        return Err(ServiceError::Forbidden("Only the requester or an approver can attach a photo".to_string()).into());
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
    Ok(HttpResponse::Ok().json(find_adjustment(&mut conn, id).await?))
}

#[utoipa::path(tag = "Adjustments", path = "/api/inventory/adjustments/{id}/photo", params(("id" = i64, Path)),
    responses((status = 200, content_type = "image/jpeg", description = "The photo"), (status = 404)))]
#[get("/inventory/adjustments/{id}/photo")]
pub async fn get_adjustment_photo(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let (content_type, data) = find_photo(&mut conn, path.into_inner()).await?;
    Ok(HttpResponse::Ok().content_type(content_type).insert_header(("Cache-Control", "private, no-store")).body(data))
}

/// Adjustments report
///
/// Posted adjustments from startDate to endDate (inclusive) by reason, SKU and person: units
/// in, out and net, and the net value. `format=csv` downloads it. Needs VIEW_FINANCIALS.
#[utoipa::path(tag = "Adjustments", path = "/api/reports/adjustments",
    params(("warehouseId" = Option<i64>, Query, description = "0 or absent: all"), ("startDate" = String, Query), ("endDate" = String, Query),
        ("format" = Option<String>, Query, description = "csv")),
    responses((status = 200, body = Vec<AdjustmentReportRow>), (status = 400)))]
#[get("/reports/adjustments")]
pub async fn get_adjustments_report(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ViewFinancials)?;
    let today = chrono::Utc::now().date_naive();
    let start = query_date(&q, "startDate", today - chrono::Duration::days(30))?;
    let end = query_date(&q, "endDate", today)?;
    if end < start {
        return Err(FlowError::Invalid("endDate must be on or after startDate".to_string()).into());
    }
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let rows = report(&mut conn, query_i64(&q, "warehouseId", 0)?, &start.to_string(), &end.to_string()).await?;
    if q.get("format").is_some_and(|f| f.eq_ignore_ascii_case("csv")) {
        return Ok(HttpResponse::Ok()
            .content_type("text/csv; charset=utf-8")
            .insert_header(("Content-Disposition", format!("attachment; filename=\"adjustments-{start}-to-{end}.csv\"")))
            .body(report_csv(&rows)));
    }
    Ok(HttpResponse::Ok().json(rows))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_adjustment_reasons)
        .service(put_adjustment_reason)
        .service(get_adjustments)
        .service(get_adjustment)
        .service(post_adjustment)
        .service(put_approve_adjustment)
        .service(put_reject_adjustment)
        // The GET first: a resource with only PUT would answer 405 to it.
        .service(get_adjustment_photo)
        .service(
            web::resource("/inventory/adjustments/{id}/photo")
                .app_data(web::PayloadConfig::new(crate::maintenance::MAX_PHOTO_BYTES))
                .route(web::put().to(put_adjustment_photo)),
        )
        .service(get_adjustments_report);
}
