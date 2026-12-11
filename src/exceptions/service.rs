use std::vec;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, DbError, IdResult};
use sqlx::{query, query_as, SqlitePool};
use log::info;

use super::{domain::*, ExceptionDto};

pub async fn add_unique_exception(ex: ExceptionDto, app_state: &AppState) -> Result<bool, DbError> {
    let possible_matches = find_all_exceptions( ex.warehouse_id, 0, &"NEW".to_string(), 0, i32::MAX, &app_state.pool).await?;
    let matched = possible_matches.into_iter().find(|other| ex.eq(other));
    let mut added_record = false;
    if matched.is_none() {
        insert_exception(ex.into(),&app_state.pool, ).await?;
        added_record = true;
    }
    Ok(added_record)
}

pub async fn find_all_exceptions(
    warehouse_id: i64,
    _timeframe_id: i64,
    status: &String,
    page_number: i32,
    page_size: i32,
    pool: &SqlitePool,
) -> Result<Vec<Exception>, DbError> {
    let exceptions = query_as("SELECT * FROM exceptions WHERE (? = 0 or warehouse_id = ?) AND (? = 'ALL' OR status = ?) LIMIT ?,?")
        .bind(warehouse_id)
        .bind(warehouse_id)
        .bind(status)
        .bind(status)
        .bind(page_number * page_size)
        .bind(page_size)
        .fetch_all(pool)
        .await?;
    Ok(exceptions)
}

pub async fn insert_exception(exception: Exception, pool: &SqlitePool) -> IdResult {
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
    Ok(result.last_insert_rowid())
}

/// Only the status is allowed to be updated
pub async fn resolve_exception(user: &AuthenticatedUser, id: i64, resolve_action: ResolveActionResponse, conn: &SqlitePool) -> IdResult {
    let mut trans = conn.begin().await.map_err(|e| DbError::from(e))?;

    let result = query("UPDATE exceptions SET status = 'RESOLVED', updated_by = ? WHERE id = ?")
        .bind(&user.user_id)
        .bind(id)
        .execute(&mut *trans).await?;
    info!("result {:?}", &result);

    let result = query("INSERT INTO exception_resolve_actions (exception_id, action_id, text, ref_id, created_by, updated_by) VALUES (?,?,?,?,?,?)")
        .bind(&id)
        .bind(&resolve_action.action_id)
        .bind(&resolve_action.note)
        .bind(&resolve_action.ref_id)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(&mut *trans).await?;

    info!("result {:?}", &result);

    trans.commit().await?;
    Ok(result.rows_affected() as i64)
}

pub async fn compute_resolve_actions(
    _conn: &SqlitePool,
    _id: i64,
) -> Result<Vec<ResolveAction>, DbError> {
    let actions = vec![ResolveAction {
        text: String::from("Manually resolved, no further action required"),
        action_id: 0,
        ref_id: 0,
    }];
    Ok(actions)
}
