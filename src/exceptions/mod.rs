mod service;
mod domain;
mod dto;

use std::collections::HashMap;
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError, has_admin_role};
use actix_web::{get, put, web, Error, HttpResponse};
use log::info;

use service::*;
use domain::*;
pub use dto::*;

pub use service::add_unique_exception;

///
/// Get all exceptions
///
#[utoipa::path(
    get,
    tag = "Exceptions",
    path = "/api/exceptions",    
    responses(
        (status = 200, description = "Successfully returned all exceptions")
    ),
)]
#[get("/exceptions")]
pub async fn get_all_exceptions(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    const DEFAULT_WAREHOUSE: i64 = 0;
    const DEFAULT_TIMEFRAME: i64 = 0;
    // const _auth_id = jwt.user_id;
    let page_number = query.get("pageNumber").unwrap_or(&0.to_string()).parse::<i32>().unwrap_or(0);
    let page_size = query.get("pageSize").unwrap_or(&200.to_string()).parse::<i32>().unwrap_or(200);

    let warehouse_id = match query.get("warehouseId") {
        Some(n) => {
            n.parse().expect("Not a valid number")
        }
        _ => DEFAULT_WAREHOUSE,
    };
    let timeframe_id = match query.get("timeframeId") {
        Some(n) => {
            n.parse().expect("Not a valid number")
        }
        _ => DEFAULT_TIMEFRAME,
    };

    let all_exceptions = find_all_exceptions(warehouse_id, timeframe_id, query.get("status").unwrap_or(&"ALL".to_string()), page_number, page_size, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    let len = all_exceptions.len() as i64;
    info!("Returning {} exceptions", len);
    Ok(HttpResponse::Ok().append_header(("x-total_count".to_string(), len)).json(&all_exceptions))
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
