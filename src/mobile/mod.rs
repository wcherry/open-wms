mod service;
mod domain;

use actix_web::HttpResponse;
use actix_web::{get, put, web, Error};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::AppState;
use crate::common::ServiceError;

use service::{get_worker_info, update_worker_timecard};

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
    let worker_info = get_worker_info(user.user_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} mobile worker info", worker_info.worker_id);
    Ok(HttpResponse::Ok().json(worker_info))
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

    info!("Returning {} mobile worker info", id);
    Ok(HttpResponse::Ok().json(id))
}
