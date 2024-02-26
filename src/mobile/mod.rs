mod service;
mod domain;
mod dto;

use std::collections::HashMap;

use actix_web::HttpResponse;
use actix_web::{get, put, web, Error};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{end_of_this_week, start_of_this_week, AppState};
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
        (status = 200, description = "Successfully returned info for worker profile mobile"),
    ),
)]
#[get("/mobile/worker")]
pub async fn get_mobile_worker(
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let worker_info = find_worker_info(user.user_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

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
        (status = 200, description = "Successfully returned shifts for worker"),
    ),
)]
#[get("/mobile/worker/shifts")]
pub async fn get_mobile_worker_shifts(
    user: AuthenticatedUser,
    web::Query(query): web::Query<HashMap<String, String>>,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let max_days = query.get("daysMax").unwrap_or(&String::from("7")).parse().expect("Not a valid number");

    let shifts = find_worker_shifts(user.user_id, max_days, &app_state.pool)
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
    let id = update_worker_timecard(&user, &in_out, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;


    let worker_info = find_worker_info(user.user_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} mobile worker info", worker_info.worker_id);
    Ok(HttpResponse::Ok().json(worker_info))
}

/// Get timecard for worker
#[utoipa::path(
    get,
    tag = "Mobile",
    path = "/api/mobile/worker/timecard",    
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
    let start_date = query.get("start_date").unwrap_or(&start_of_this_week().to_string()).parse().expect("Not a valid date");
    let end_date = query.get("end_date").unwrap_or(&end_of_this_week().to_string()).parse().expect("Not a valid date");
    let timeclocks = find_worker_timecard(user.user_id, start_date, end_date, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    let timecard = convert_timeclocks_to_timecard(timeclocks);

    info!("Returning {} mobile worker timecard", user.user_id);
    Ok(HttpResponse::Ok().json(timecard))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_mobile_worker)
        .service(get_mobile_worker_shifts)
        .service(put_worker_timecard);
}