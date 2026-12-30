mod service;
mod domain;
mod dto;
pub mod work;

use std::collections::HashMap;

use actix_web::HttpResponse;
use actix_web::{get, put, web, Error};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{end_of_this_week, query_date, query_i64, start_of_this_week, AppState};
use crate::common::ServiceError;
use crate::mobile::service::{convert_timeclocks_to_timecard, find_worker_timecard};

use service::{find_worker_info, update_worker_timecard, find_worker_shifts};

///
/// Get info for a worker using their user_id
///
#[utoipa::path(
    get,
    tag = "Mobile",
    path = "/api/mobile/worker",    
    responses(
        (status = 200, body = crate::mobile::domain::MobileWorker, description = "The signed-in worker's profile and current shift"),
    ),
)]
#[get("/mobile/worker")]
pub async fn get_mobile_worker(
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let worker_info = find_worker_info(user.user_id, chrono::Utc::now(), &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("User {} is not a worker", user.user_id)))?;

    info!("Returning {} mobile worker info", worker_info.worker_id);
    Ok(HttpResponse::Ok().json(worker_info))
}

///
/// Get the workers shifts for the next n days
///
#[utoipa::path(
    get,
    tag = "Mobile",
    path = "/api/mobile/worker/shifts",
    params (
        ("daysMax"=i64,Query, description="Max days to return (default 7)"),
    ),
    responses(
        (status = 200, body = Vec<crate::mobile::domain::MobileShift>, description = "The worker's shifts in the next `daysMax` days"),
    ),
)]
#[get("/mobile/worker/shifts")]
pub async fn get_mobile_worker_shifts(
    user: AuthenticatedUser,
    web::Query(query): web::Query<HashMap<String, String>>,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let max_days = query_i64(&query, "daysMax", 7)?;
    if !(0..=366).contains(&max_days) {
        return Err(ServiceError::BadRequest(format!("daysMax must be between 0 and 366: {max_days}")).into());
    }

    let shifts = find_worker_shifts(user.user_id, max_days, chrono::Utc::now(), &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} mobile worker shifts", shifts.len());
    Ok(HttpResponse::Ok().json(shifts))
}


///
/// Clock into current-ish shift
///
#[utoipa::path(
    put,
    tag = "Mobile",
    path = "/api/mobile/worker/timecard/{in_out}",    
    responses(
        (status = 200, description = "Successfully returned info for worker profile mobile"),
    ),
)]
#[put("/mobile/worker/timecard/{in_out}")]
pub async fn put_worker_timecard(
    in_out: web::Path<String>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let now = chrono::Utc::now();
    let punch_id = update_worker_timecard(user.user_id, &in_out, now, &app_state).await?;
    info!("User {} clocked {} (punch {})", user.user_id, in_out.as_str(), punch_id);

    let worker_info = find_worker_info(user.user_id, now, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("User {} is not a worker", user.user_id)))?;

    info!("Returning {} mobile worker info", worker_info.worker_id);
    Ok(HttpResponse::Ok().json(worker_info))
}

/// Get timecard for worker
#[utoipa::path(
    get,
    tag = "Mobile",
    path = "/api/mobile/worker/timecard",
    params (
        ("startDate"=String, Query, description="First day, YYYY-MM-DD (default: Monday of this week)"),
        ("endDate"=String, Query, description="Last day, YYYY-MM-DD (default: Sunday of this week)"),
    ),
    responses(
        (status = 200, description = "Successfully returned timecard for worker mobile"),
    ),
)]
#[get("/mobile/worker/timecard")]
pub async fn get_worker_timecard(
    web::Query(query): web::Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let start_date = query_date(&query, "startDate", start_of_this_week())?;
    let end_date = query_date(&query, "endDate", end_of_this_week())?;
    if end_date < start_date {
        return Err(ServiceError::BadRequest("endDate is before startDate".to_string()).into());
    }
    let timeclocks = find_worker_timecard(user.user_id, start_date, end_date, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    let timecard = convert_timeclocks_to_timecard(timeclocks);

    info!("Returning {} mobile worker timecard", user.user_id);
    Ok(HttpResponse::Ok().json(timecard))
}

/// The oldest handheld app build this server works with. Raise it when an endpoint the app
/// calls changes incompatibly (as F1 moved picks and moves to `/tasks`).
pub const MIN_MOBILE_BUILD: i64 = 2;

/// The server's version, and the oldest handheld app build it accepts.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerVersion {
    pub version: String,
    /// The handheld asks to be updated when its build number is below this
    pub min_mobile_build: i64,
}

/// The server's version, and the oldest handheld app build it accepts. No sign-in needed.
#[utoipa::path(get, tag = "Mobile", path = "/api/version", responses((status = 200, body = ServerVersion)))]
#[get("/version")]
pub async fn get_version() -> HttpResponse {
    HttpResponse::Ok().json(ServerVersion { version: env!("CARGO_PKG_VERSION").to_string(), min_mobile_build: MIN_MOBILE_BUILD })
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(work::get_next_task).service(get_version);
    conf.service(get_mobile_worker)
        .service(get_mobile_worker_shifts)
        .service(put_worker_timecard)
        .service(get_worker_timecard);
}