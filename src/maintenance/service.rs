use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::DbError;
use sqlx::{query, query_as, query_scalar, SqlitePool};

use super::domain::*;
use super::dto::*;

pub async fn find_all_maintenance_issues(warehouse_id: i64, status: &String, _user: AuthenticatedUser, conn: &SqlitePool) -> Result<Vec<Mantainance>, DbError> {
    let issues = query_as("SELECT * FROM maintenance_issues WHERE 
    (? = 0 OR warehouse_id = ?) AND
    (? = 'ALL' OR ? = status)")
        .bind(&warehouse_id)
        .bind(&warehouse_id)
        .bind(&status)
        .bind(&status)
        .fetch_all(conn).await?;
    Ok(issues)
}

// pub async fn find_all_maintenance_issues(warehouse_id: i64, status: &String, _user: AuthenticatedUser, conn: &SqlitePool) -> Result<Vec<Mantainance>, DbError> {
//     let issues: Vec<Mantainance> = query_as!(Mantainance, "SELECT * FROM maintenance_issues WHERE 
//     (? = 0 OR warehouse_id = ?) AND
//     (? = 'ALL' OR ? = status)", 
//         warehouse_id,
//         warehouse_id,
//         status,
//         status)
//         .fetch_all(conn).await?;
//     Ok(issues)
// }

/// Why a maintenance issue couldn't be changed.
#[derive(Debug)]
pub enum IssueError {
    /// No active issue with that id.
    NotFound,
    /// The request doesn't fit the issue's state, or names someone who isn't an active worker.
    Invalid(String),
    Db(DbError),
}

impl From<sqlx::Error> for IssueError {
    fn from(err: sqlx::Error) -> Self {
        IssueError::Db(err.into())
    }
}

/// Reports a new issue. It always starts `OPEN`, whatever status the request names.
pub async fn create_mantainance_issue(issue: &MantainanceDto, user: &AuthenticatedUser, conn: &SqlitePool) -> Result<i64, IssueError> {
    let issue_type = issue.issue_type.trim();
    if issue_type.is_empty() {
        return Err(IssueError::Invalid("issueType is required".to_string()));
    }
    let warehouse_exists = query_scalar!("SELECT COUNT(*) FROM warehouses WHERE id = ?", issue.warehouse_id)
        .fetch_one(conn)
        .await?;
    if warehouse_exists == 0 {
        return Err(IssueError::Invalid(format!("No warehouse {}", issue.warehouse_id)));
    }
    let result = query!(
        "INSERT INTO maintenance_issues (warehouse_id, issue_type, description, status, priority, created_by, updated_by)
         VALUES (?, ?, ?, 'OPEN', ?, ?, ?)",
        issue.warehouse_id,
        issue_type,
        issue.description,
        issue.priority,
        user.user_id,
        user.user_id,
    )
    .execute(conn)
    .await?;
    Ok(result.last_insert_rowid())
}

/// Assigns an `OPEN` or `ASSIGNED` issue to a worker. `assigned_by` is the caller's worker
/// record, if they have one. Returns the number of rows changed (1).
pub async fn assign_mantainance_issue(issue_id: i64, assignee_worker_id: i64, user: &AuthenticatedUser, conn: &SqlitePool) -> Result<u64, IssueError> {
    require_active_worker(assignee_worker_id, "assignee", conn).await?;
    let result = query!(
        "UPDATE maintenance_issues SET
            status = 'ASSIGNED',
            assigned_to = ?,
            assigned_by = (SELECT id FROM workers WHERE user_id = ? AND active),
            assigned_at = CURRENT_TIMESTAMP,
            updated_by = ?,
            updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND active AND status IN ('OPEN', 'ASSIGNED')",
        assignee_worker_id,
        user.user_id,
        user.user_id,
        issue_id,
    )
    .execute(conn)
    .await?;
    unchanged_issue_error(result.rows_affected(), issue_id, "assigned", conn).await
}

/// Resolves an `OPEN` or `ASSIGNED` issue. Returns the number of rows changed (1).
pub async fn resolve_mantainance_issue(issue_id: i64, resolved_worker_id: i64, resolved_note: &String, user: &AuthenticatedUser, conn: &SqlitePool) -> Result<u64, IssueError> {
    require_active_worker(resolved_worker_id, "resolver", conn).await?;
    let result = query!(
        "UPDATE maintenance_issues SET
            status = 'RESOLVED',
            resolved_by = ?,
            resolved_at = CURRENT_TIMESTAMP,
            resolved_notes = ?,
            updated_by = ?,
            updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND active AND status IN ('OPEN', 'ASSIGNED')",
        resolved_worker_id,
        resolved_note,
        user.user_id,
        issue_id,
    )
    .execute(conn)
    .await?;
    unchanged_issue_error(result.rows_affected(), issue_id, "resolved", conn).await
}

async fn require_active_worker(worker_id: i64, role: &str, conn: &SqlitePool) -> Result<(), IssueError> {
    let found = query_scalar!("SELECT COUNT(*) FROM workers WHERE id = ? AND active", worker_id)
        .fetch_one(conn)
        .await?;
    if found == 0 {
        return Err(IssueError::Invalid(format!("The {role} {worker_id} is not an active worker")));
    }
    Ok(())
}

/// Turns "no rows changed" into the reason: the issue doesn't exist, or it's already resolved.
async fn unchanged_issue_error(rows: u64, issue_id: i64, action: &str, conn: &SqlitePool) -> Result<u64, IssueError> {
    if rows > 0 {
        return Ok(rows);
    }
    let status = query_scalar!("SELECT status FROM maintenance_issues WHERE id = ? AND active", issue_id)
        .fetch_optional(conn)
        .await?;
    match status {
        None => Err(IssueError::NotFound),
        Some(status) => Err(IssueError::Invalid(format!(
            "Issue {issue_id} is {} and can't be {action}",
            status.unwrap_or_else(|| "without a status".to_string())
        ))),
    }
}
