mod service;
mod domain;
mod dto;

use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError, start_of_this_week, query_date};
use actix_web::web::Query;
use actix_web::{get, web, Error, HttpResponse};

use service::*;
pub use domain::*;
pub use dto::*;
pub use service::{convert_user_punches, find_timeclocks};

// #[utoipa::path(
//     tag = "Warehouses",
//     path = "/api/warehouse/{warehouse-id}/storage/{storage-id}",
//     params (
//         ("warehouse-id"=u64, description="Id of warehouse to get storage for"),
//         ("storage-id"=u64, description="Id of storage to get"),
//     ),
//     responses(
//         (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully get a storage shelf for warehouse")
//     ),
//     security(
//         ("api_key" = [])
//     ),
// )]
// #[get("/warehouse/{warehouseId}/storage/{storageId}")]
// pub async fn get_storage(
//     path: web::Path<(u64,u64)>,
//     app_state: web::Data<AppState>,
//     _auth: AuthenticatedUser,
// ) -> Result<HttpResponse, Error> {
//     let (warehouse_id, id) = path.into_inner();
//     let storage = find_storage(warehouse_id, id, &app_state.pool)
//         .await
//         .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

//     Ok(HttpResponse::Ok().json(storage))
// }

#[utoipa::path(
    tag = "Workers",
    path = "/api/workers/timeclocks",
    params (
        ("startWeek"=String, Query,description="Start of the week to get time sheets for")
    ),
    responses(
        (status = 200, body=crate::dto::CreateResponseDto, description = "Successfully got time sheets for workers"),
        (status = 403, description = "Needs the manage-workforce permission"),
    ),
    security(
        ("api_key" = [])
    ),
)]
#[get("/workers/timeclocks")]
pub async fn get_all_timeclocks(
    Query(query): Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    // Everyone's hours: for the people who manage the workforce, like the Timesheets page.
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageWorkforce)?;
    let start_week_day = query_date(&query, "startWeek", start_of_this_week())?;
    let timeclocks = find_all_timeclocks(start_week_day, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(convert_to_timesheets(timeclocks)))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_timeclocks);
}