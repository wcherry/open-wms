mod service;
mod domain;
mod dto;

use std::collections::HashMap;
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{current_and_prior_shift, AppState, ServiceError, has_admin_role};
use actix_web::{get, put, web, Error, HttpResponse};
use log::info;

use service::*;
use domain::*;
pub use dto::*;

pub use service::add_unique_exception;
pub use domain::{ExceptionCode, ExceptionLevel};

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
    let number = |name: &str, default: i64| -> Result<i64, ServiceError> {
        match query.get(name) {
            Some(value) => value.parse().map_err(|_| ServiceError::BadRequest(format!("{name} is not a number: {value}"))),
            None => Ok(default),
        }
    };
    let page_number = number("pageNumber", 0)? as i32;
    let page_size = number("pageSize", 200)?.clamp(1, 1000) as i32;
    let warehouse_id = number("warehouseId", 0)?;
    let timeframe_id = number("timeframeId", 0)?;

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

///
/// Get all actions for an exception
///
#[utoipa::path(
    get,
    tag = "Exceptions",
    path = "/api/exception/{id}/actions",    
    responses(
        (status = 200, description = "Successfully returned exception resolve actions")
    ),
)]
#[get("/exception/{id}/actions")]
pub async fn get_resolve_actions(
    path: web::Path<i64>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let id = path.into_inner();

    let all_actions = compute_resolve_actions(&app_state.pool, id)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!(
        "Returning {} resolve actions for exception {}",
        all_actions.len(),
        id
    );
    Ok(HttpResponse::Ok().json(all_actions))
}

#[utoipa::path(
    put,
    tag = "Exceptions",
    path = "/api/exception/{id}",
    request_body = Exception,
    responses(
        (status = 200, description = "Successfully updated exception")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[put("/exception/{id}")]
pub async fn put_exception_resolve(
    path: web::Path<i64>,
    web::Json(body): web::Json<ResolveActionResponse>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let id = path.into_inner();
    resolve_exception(&auth, id, body, &app_state.pool).await.map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json("Saved Exception Resolve Action"))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_exceptions)
        .service(get_resolve_actions)
        .service(put_exception_resolve);
}
