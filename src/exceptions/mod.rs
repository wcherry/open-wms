mod actions;
mod service;
mod domain;
mod dto;

use std::collections::HashMap;
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{current_and_prior_shift, query_i64, AppState, ServiceError};
use actix_web::{get, put, web, Error, HttpResponse};
use crate::dto::CreateResponseDto;
use log::info;

use service::*;
use domain::*;
pub use dto::*;

pub use service::{add_unique_exception, add_unique_in, notify_queued};
pub use domain::{Exception, ExceptionCode, ExceptionCodeInfo, ExceptionLevel, ResolveAction};

///
/// Get all exceptions
///
#[utoipa::path(
    get,
    tag = "Exceptions",
    path = "/api/exceptions",
    params (
        ("warehouseId"=i64, Query, description="Warehouse, or 0 for all (default)"),
        ("timeframeId"=i64, Query, description="0 all (default), 1 last day, 2 current shift, 3 prior shift"),
        ("status"=String, Query, description="ALL (default) or a status such as NEW"),
        ("pageNumber"=i32, Query, description="Page, from 0"),
        ("pageSize"=i32, Query, description="Page size (default 200, max 1000)"),
    ),
    responses(
        (status = 200, description = "One page of exceptions; the x-total_count header holds the number matching the filter")
    ),
)]
#[get("/exceptions")]
pub async fn get_all_exceptions(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let page_number = query_i64(&query, "pageNumber", 0)?.clamp(0, i32::MAX as i64) as i32;
    let page_size = query_i64(&query, "pageSize", 200)?.clamp(1, 1000) as i32;
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let timeframe_id = query_i64(&query, "timeframeId", 0)?;

    let now = chrono::Utc::now();
    let created_between = match timeframe_id {
        0 => None,
        1 => Some((now - chrono::Duration::hours(24), now + chrono::Duration::days(1))),
        2 | 3 => {
            let (current, prior) = current_and_prior_shift(&app_state, warehouse_id, now)
                .ok_or_else(|| ServiceError::InternalServerError("Shift settings don't cover the current time".to_string()))?;
            Some(if timeframe_id == 2 { current } else { prior })
        }
        other => return Err(ServiceError::BadRequest(format!("Unknown timeframeId {other}; use 0 (all), 1 (last day), 2 (current shift) or 3 (prior shift)")).into()),
    };
    let filter = ExceptionFilter {
        warehouse_id,
        created_between,
        status: query.get("status").cloned().unwrap_or_else(|| "ALL".to_string()),
    };

    let (exceptions, total) = find_all_exceptions(&filter, page_number, page_size, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    info!("Returning {} of {} exceptions", exceptions.len(), total);
    Ok(HttpResponse::Ok().append_header(("x-total_count", total)).json(&exceptions))
}

/// The exception codes
#[utoipa::path(
    get,
    tag = "Exceptions",
    path = "/api/exceptions/codes",
    responses((status = 200, body = Vec<ExceptionCodeInfo>, description = "Every exception code with its name, meaning and what refId points at")),
)]
#[get("/exceptions/codes")]
pub async fn get_exception_codes(_jwt: AuthenticatedUser) -> HttpResponse {
    let codes: Vec<ExceptionCodeInfo> = ExceptionCode::ALL.into_iter().map(ExceptionCodeInfo::from).collect();
    HttpResponse::Ok().json(codes)
}

/// The actions that can resolve an exception
///
/// They depend on the exception's code and on the warehouse now: for example the docks a load
/// could use, or locations a pallet fits. "Resolved manually" is always offered, last.
#[utoipa::path(
    get,
    tag = "Exceptions",
    path = "/api/exceptions/{id}/actions",
    params(("id" = i64, Path, description = "Id of the exception")),
    responses(
        (status = 200, body = Vec<ResolveAction>, description = "The actions offered"),
        (status = 404, description = "No such exception"),
    ),
)]
#[get("/exceptions/{id:[0-9]+}/actions")]
pub async fn get_resolve_actions(
    path: web::Path<i64>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let ex = actions::find_exception(path.into_inner(), &app_state.pool).await?;
    let all_actions = actions::compute_resolve_actions(&ex, &app_state).await?;
    Ok(HttpResponse::Ok().json(all_actions))
}

/// Resolve an exception with one of its actions. Admin only.
///
/// The body names the action (`actionId`, and `refId` for actions about a dock, location or
/// lot) and an optional note. The action is carried out, then the exception is resolved.
#[utoipa::path(
    put,
    tag = "Exceptions",
    path = "/api/exceptions/{id}",
    params(("id" = i64, Path, description = "Id of the exception")),
    request_body = ResolveActionResponse,
    responses(
        (status = 200, body = CreateResponseDto, description = "What was done"),
        (status = 400, description = "The action isn't offered for this exception, or it failed"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such exception"),
        (status = 409, description = "The exception is already resolved"),
    ),
)]
#[put("/exceptions/{id:[0-9]+}")]
pub async fn put_exception_resolve(
    path: web::Path<i64>,
    web::Json(body): web::Json<ResolveActionResponse>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ResolveExceptions)?;
    let id = path.into_inner();
    let done = actions::resolve_with_action(id, body.action_id, body.ref_id, body.note, &auth, &app_state).await?;
    info!("User {} resolved exception {}: {}", auth.user_id, id, done);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: done }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_exceptions)
        .service(get_exception_codes)
        .service(get_resolve_actions)
        .service(put_exception_resolve);
}
