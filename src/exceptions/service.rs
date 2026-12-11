use std::vec;

use chrono::{DateTime, Utc};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, DbError, IdResult};
use sqlx::{query, query_as, query_scalar, SqlitePool};
use log::info;

use super::{domain::*, ExceptionDto};

/// Inserts the exception unless a NEW exception with the same warehouse, level, code and
/// `ref_id` already exists. Returns whether it was added.
pub async fn add_unique_exception(ex: ExceptionDto, app_state: &AppState) -> Result<bool, DbError> {
    let created_by = ex.created_by.unwrap_or(0);
    let result = query("INSERT INTO exceptions (status, warehouse_id, message, level, code, ref_id, created_by, updated_by)
        SELECT ?, ?, ?, ?, ?, ?, ?, ?
        WHERE NOT EXISTS (
            SELECT 1 FROM exceptions
            WHERE status = 'NEW' AND active AND warehouse_id = ? AND level = ? AND code = ? AND ref_id IS ?
        )")
        .bind(&ex.status)
        .bind(ex.warehouse_id)
        .bind(&ex.message)
        .bind(ex.level)
        .bind(ex.code)
        .bind(ex.ref_id)
        .bind(created_by)
        .bind(created_by)
        .bind(ex.warehouse_id)
        .bind(ex.level)
        .bind(ex.code)
        .bind(ex.ref_id)
        .execute(&app_state.pool)
        .await?;
    Ok(result.rows_affected() == 1)
}

/// Filters for the exception list.
pub struct ExceptionFilter {
    /// 0 = every warehouse.
    pub warehouse_id: i64,
    /// Only exceptions created in `[start, end)`, if set.
    pub created_between: Option<(DateTime<Utc>, DateTime<Utc>)>,
    /// `ALL` or a status such as `NEW`.
    pub status: String,
}

const EXCEPTION_FILTER: &str = "(? = 0 OR warehouse_id = ?)
    AND (? = 'ALL' OR status = ?)
    AND (? IS NULL OR datetime(created_at) >= datetime(?))
    AND (? IS NULL OR datetime(created_at) < datetime(?))";

/// One page of exceptions matching the filter, newest first, and how many match in total.
pub async fn find_all_exceptions(
    filter: &ExceptionFilter,
    page_number: i32,
    page_size: i32,
    pool: &SqlitePool,
) -> Result<(Vec<Exception>, i64), DbError> {
    let (start, end) = match filter.created_between {
        Some((start, end)) => (Some(db_time(start)), Some(db_time(end))),
        None => (None, None),
    };
    let page = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT * FROM exceptions WHERE {EXCEPTION_FILTER} ORDER BY datetime(created_at) DESC, id DESC LIMIT ? OFFSET ?"
    )))
    .bind(filter.warehouse_id)
    .bind(filter.warehouse_id)
    .bind(&filter.status)
    .bind(&filter.status)
    .bind(&start)
    .bind(&start)
    .bind(&end)
    .bind(&end)
    .bind(page_size)
    .bind(page_number.max(0) as i64 * page_size as i64)
    .fetch_all(pool)
    .await?;

    let total: i64 = query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM exceptions WHERE {EXCEPTION_FILTER}")))
        .bind(filter.warehouse_id)
        .bind(filter.warehouse_id)
        .bind(&filter.status)
        .bind(&filter.status)
        .bind(&start)
        .bind(&start)
        .bind(&end)
        .bind(&end)
        .fetch_one(pool)
        .await?;
    Ok((page, total))
}

fn db_time(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%d %H:%M:%S").to_string()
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
