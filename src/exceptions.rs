use std::collections::HashMap;
use std::vec;

use crate::auth::jwt_auth;
use crate::common::{AppState, DbError, ServiceError};
use crate::model::{Exception, ResolveAction};
use actix_web::{get, post, web, Error, HttpResponse};
use log::info;

use sqlx::{query, query_as, MySqlPool};

pub async fn add_unique_exception(ex: Exception, app_state: &AppState) -> Result<bool, DbError> {
    let possible_matches = find_all_exceptions(&app_state.pool, ex.warehouse_id, 0).await?;
    let matched = possible_matches.into_iter().find(|other| ex.eq(other));
    let mut added_record = false;
    if matched.is_none() {
        insert_exception(&app_state.pool, ex).await?;
        added_record = true;
    }
    Ok(added_record)
}

async fn find_all_exceptions(
    pool: &MySqlPool,
    warehouse_id: u64,
    _timeframe_id: u64,
) -> Result<Vec<Exception>, DbError> {
    let exceptions = query_as("SELECT * FROM exceptions WHERE (? = 0 or warehouse_id = ?)")
        .bind(warehouse_id)
        .bind(warehouse_id)
        .fetch_all(pool)
        .await?;
    Ok(exceptions)
}

async fn insert_exception(pool: &MySqlPool, exception: Exception) -> Result<u64, DbError> {
    let result = query("INSERT INTO exceptions (status, warehouse_id, message, level, code, ref_id) VALUES (?,?,?,?,?,?)")
        .bind(exception.status)
        .bind(exception.warehouse_id)
        .bind(exception.message)
        .bind(exception.level)
        .bind(exception.code)
        .bind(exception.ref_id)
        .execute(pool).await?;
    info!("result {:?}", &result);
    Ok(result.last_insert_id())
}

/// Only the status is allowed to be updated
async fn update_exception(conn: &MySqlPool, exception: Exception) -> Result<u64, DbError> {
    let result = query("UPDATE exceptions SET status = ?")
        .bind(exception.status)
        .execute(conn)
        .await?;

    info!("result {:?}", &result);
    Ok(result.rows_affected())
}

async fn compute_resolve_actions(
    _conn: &MySqlPool,
    _id: u64,
) -> Result<Vec<ResolveAction>, DbError> {
    let actions = vec![ResolveAction {
        text: String::from("Manually resolved, not further action required"),
        action_id: 0,
        ref_id: 0,
    }];
    Ok(actions)
}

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
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    const DEFAULT_WAREHOUSE: u64 = 0;
    const DEFAULT_TIMEFRAME: u64 = 0;
    // const _auth_id = jwt.user_id;
    let warehouse_id = match query.get("warehouseId") {
        Some(n) => {
            let i: u64 = n.parse().expect("Not a valid number");
            i
        }
        _ => DEFAULT_WAREHOUSE,
    };
    let timeframe_id = match query.get("timeframeId") {
        Some(n) => {
            let i: u64 = n.parse().expect("Not a valid number");
            i
        }
        _ => DEFAULT_TIMEFRAME,
    };

    let all_exceptions = find_all_exceptions(&app_state.pool, warehouse_id, timeframe_id)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} exceptions", all_exceptions.len());
    Ok(HttpResponse::Ok().json(all_exceptions))
}

///
/// Get all exceptions
///
#[utoipa::path(
    get,
    tag = "Exceptions",
    path = "/api/exceptions{id}/actions",    
    responses(
        (status = 200, description = "Successfully returned exception resolve actions")
    ),
)]
#[get("/exception/{id}/actions")]
pub async fn get_resolve_actions(
    path: web::Path<u64>,
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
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
    post,
    tag = "Exceptions",
    path = "/api/exception",
    request_body = Exception,
    responses(
        (status = 200, description = "Successfully created or updated exception")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/exception")]
pub async fn create_sample(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<Exception>,
) -> Result<HttpResponse, Error> {
    let resp = if body.id.is_none() {
        insert_exception(&app_state.pool, body).await
    } else {
        update_exception(&app_state.pool, body).await
    };
    resp.map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json("Saved Sample"))
}
