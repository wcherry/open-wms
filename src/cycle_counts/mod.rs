//! Cycle count endpoints (agent_docs/design.md §14.6).

mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_i64, AppState, FlowError};
use crate::dto::CreateResponseDto;

pub use service::*;

/// List cycle counts
#[utoipa::path(
    get,
    tag = "Cycle counts",
    path = "/api/cycle-counts",
    params(
        ("warehouseId" = Option<i64>, Query, description = "Warehouse, or 0 for all (default)"),
        ("status" = Option<String>, Query, description = "PENDING, COUNTED, CANCELLED or ALL (default)"),
    ),
    responses((status = 200, body = Vec<CycleCount>, description = "Pending counts first, by date")),
)]
#[get("/cycle-counts")]
pub async fn get_cycle_counts(
    web::Query(query): web::Query<HashMap<String, String>>,
    _user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let status = query.get("status").map(|s| s.to_uppercase()).unwrap_or_else(|| "ALL".to_string());
    let counts = find_counts(warehouse_id, &status, &app_state.pool).await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(counts))
}

/// One cycle count with its lots
///
/// While the count is pending, the lines are the lots stored in the location now, with no
/// counted quantity.
#[utoipa::path(
    get,
    tag = "Cycle counts",
    path = "/api/cycle-counts/{id}",
    params(("id" = i64, Path, description = "Id of the count")),
    responses((status = 200, body = CycleCountDetail), (status = 404, description = "No such count")),
)]
#[get("/cycle-counts/{id}")]
pub async fn get_cycle_count(path: web::Path<i64>, _user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(find_count_detail(path.into_inner(), &app_state.pool).await?))
}

/// Schedule cycle counts. Admin only.
#[utoipa::path(
    post,
    tag = "Cycle counts",
    path = "/api/cycle-counts",
    request_body = ScheduleCountsDto,
    responses(
        (status = 200, body = ScheduledCounts, description = "The counts created, and locations skipped because a count is pending"),
        (status = 400, description = "No locations given"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "A location isn't in the warehouse"),
    ),
)]
#[post("/cycle-counts")]
pub async fn post_cycle_counts(
    web::Json(body): web::Json<ScheduleCountsDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageCounts)?;
    let result = schedule_counts(&body, &user, &app_state.pool).await?;
    info!("User {} scheduled cycle counts {:?}", user.user_id, result.created);
    Ok(HttpResponse::Ok().json(result))
}

/// Submit a cycle count. Admins and workers.
///
/// Every lot stored in the location must be counted. Differences raise a cycle count variance
/// exception (code 12), whose resolve actions accept the counts or schedule a recount.
#[utoipa::path(
    put,
    tag = "Cycle counts",
    path = "/api/cycle-counts/{id}",
    params(("id" = i64, Path, description = "Id of the count")),
    request_body = SubmitCountDto,
    responses(
        (status = 200, body = CycleCountDetail, description = "The count as recorded"),
        (status = 400, description = "Not pending, a lot missing or extra, a negative count, or a serial-tracked lot that is off without the serials found"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No such count"),
    ),
)]
#[put("/cycle-counts/{id}")]
pub async fn put_cycle_count(
    path: web::Path<i64>,
    web::Json(body): web::Json<SubmitCountDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    Ok(HttpResponse::Ok().json(submit_count(path.into_inner(), &body, &user, &app_state).await?))
}

/// Cancel a pending cycle count. Admin only.
#[utoipa::path(
    delete,
    tag = "Cycle counts",
    path = "/api/cycle-counts/{id}",
    params(("id" = i64, Path, description = "Id of the count")),
    responses(
        (status = 200, body = CreateResponseDto, description = "The count was cancelled"),
        (status = 400, description = "The count isn't pending"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such count"),
    ),
)]
#[delete("/cycle-counts/{id}")]
pub async fn delete_cycle_count(path: web::Path<i64>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageCounts)?;
    let id = path.into_inner();
    cancel_count(id, &user, &app_state.pool).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Cancelled the cycle count".to_string() }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_cycle_counts)
        .service(get_cycle_count)
        .service(post_cycle_counts)
        .service(put_cycle_count)
        .service(delete_cycle_count);
}
