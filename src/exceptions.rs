use std::collections::HashMap;
use std::vec;

use crate::auth::jwt_auth::{self, AuthenticatedUser};
use crate::common::{AppState, DbError, ServiceError, has_admin_role};
use crate::model::{Exception, ResolveAction, ResolveActionResponse};
use actix_web::{get, put, web, Error, HttpResponse};
use log::info;

use sqlx::{query, query_as, MySqlPool};

pub async fn add_unique_exception(ex: Exception, app_state: &AppState) -> Result<bool, DbError> {
    let possible_matches = find_all_exceptions(&app_state.pool, ex.warehouse_id, 0, &"NEW".to_string()).await?;
    let matched = possible_matches.into_iter().find(|other| ex.eq(other));
    let mut added_record = false;
    if matched.is_none() {
        insert_exception(ex,&app_state.pool, ).await?;
        added_record = true;
    }
    Ok(added_record)
}

async fn find_all_exceptions(
    pool: &MySqlPool,
    warehouse_id: u64,
    _timeframe_id: u64,
    status: &String,
) -> Result<Vec<Exception>, DbError> {
    let exceptions = query_as("SELECT * FROM exceptions WHERE (? = 0 or warehouse_id = ?) AND (? = 'ALL' OR status = ?)")
        .bind(warehouse_id)
        .bind(warehouse_id)
        .bind(status)
        .bind(status)
        .fetch_all(pool)
        .await?;
    Ok(exceptions)
}

async fn insert_exception(exception: Exception, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO exceptions (status, warehouse_id, message, level, code, ref_id, created_by, updated_by) VALUES (?,?,?,?,?,?,?,?)")
        .bind(exception.status)
        .bind(exception.warehouse_id)
        .bind(exception.message)
        .bind(exception.level)
        .bind(exception.code)
        .bind(exception.ref_id)
        .bind(0)
        .bind(0)
        .execute(pool).await?;
    info!("result {:?}", &result);
    Ok(result.last_insert_id())
}

/// Only the status is allowed to be updated
async fn resolve_exception(user: &AuthenticatedUser, id: u64, resolve_action: ResolveActionResponse, conn: &MySqlPool) -> Result<u64, DbError> {
    let mut trans = conn.begin().await.map_err(|e| DbError::from(e))?;

    let result = query("UPDATE exceptions SET status = 'RESOLVED', updated_by = ? WHERE id = ?")
        .bind(&user.user_id)
        .bind(id)
        .execute(&mut trans).await?;
    info!("result {:?}", &result);

    let result = query("INSERT INTO exception_resolve_actions (exception_id, action_id, text, ref_id, created_by, updated_by) VALUES (?,?,?,?,?,?)")
        .bind(&id)
        .bind(&resolve_action.action_id)
        .bind(&resolve_action.note)
        .bind(&resolve_action.ref_id)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(&mut trans).await?;

    info!("result {:?}", &result);

    trans.commit().await?;
    Ok(result.rows_affected())
}

async fn compute_resolve_actions(
    _conn: &MySqlPool,
    _id: u64,
) -> Result<Vec<ResolveAction>, DbError> {
    let actions = vec![ResolveAction {
        text: String::from("Manually resolved, no further action required"),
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
    _jwt: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    const DEFAULT_WAREHOUSE: u64 = 0;
    const DEFAULT_TIMEFRAME: u64 = 0;
    // const _auth_id = jwt.user_id;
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

    let all_exceptions = find_all_exceptions(&app_state.pool, warehouse_id, timeframe_id, query.get("status").unwrap_or(&"ALL".to_string()))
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
    _jwt: jwt_auth::AuthenticatedUser,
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
    path: web::Path<u64>,
    web::Json(body): web::Json<ResolveActionResponse>,
    auth: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let id = path.into_inner();
    resolve_exception(&auth, id, body, &app_state.pool).await.map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json("Saved Exception Resolve Action"))
}
