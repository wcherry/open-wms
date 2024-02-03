mod service;
mod domain;
mod dto;

use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError, start_of_this_week, end_of_this_week, get_date_from_map_or_default, has_admin_role};
use actix_web::web::Query;
use actix_web::{get, patch, post, put, web, Error, HttpResponse};
use log::info;

use service::*;
pub use domain::*;
pub use dto::*;

#[utoipa::path(
    tag = "Warehouses",
    path = "/api/warehouse/{warehouse-id}/storage/{storage-id}",
    params (
        ("warehouse-id"=u64, description="Id of warehouse to get storage for"),
        ("storage-id"=u64, description="Id of storage to get"),
    ),
    responses(
        (status = 200, body=CreateResponse, description = "Successfully get a storage shelf for warehouse")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[get("/warehouse/{warehouseId}/storage/{storageId}")]
pub async fn get_storage(
    path: web::Path<(u64,u64)>,
    app_state: web::Data<AppState>,
    _auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let (warehouse_id, id) = path.into_inner();
    let storage = find_storage(warehouse_id, id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(storage))
}
