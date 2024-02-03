use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::DbError;
use sqlx::{query_as, query, MySqlPool};

use super::domain::*;
use super::dto::*;

pub async fn find_all_maintenance_issues(warehouse_id: u64, status: &String, _user: AuthenticatedUser, conn: &MySqlPool) -> Result<Vec<Mantainance>, DbError> {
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

pub async fn create_mantainance_issue(issue: &MantainanceDto, user: &AuthenticatedUser, conn: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO maintenance_issues (warehouse_id, issue_type, description, status, priority, created_by, updated_by) 
    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&issue.warehouse_id)
        .bind(&issue.issue_type)
        .bind(&issue.description)
        .bind("OPEN")
        .bind(&issue.priority)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(conn).await?;
    Ok(result.last_insert_id())
}

pub async fn assign_mantainance_issue(issue_id: u64, assignee_worker_id: u64, user: &AuthenticatedUser, conn: &MySqlPool) -> Result<u64, DbError> {
    let result = query("UPDATE maintenance_issues SET 
        status = 'ASSIGNED`, 
        assigned_to = ?, 
        assigned_by = (select worker_id from workers where user_id = ?)), 
        assigned_at = now(), 
        updated_by = ? 
        WHERE id = ?")
        .bind(assignee_worker_id)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .bind(&issue_id)
        .execute(conn).await?;
    Ok(result.last_insert_id())
}

pub async fn resolve_mantainance_issue(issue_id: u64, resolved_worker_id: u64, resolved_note: &String, user: &AuthenticatedUser, conn: &MySqlPool) -> Result<u64, DbError> {
    let result = query("UPDATE maintenance_issues SET 
        status = 'RESOLVED`, 
        resolved_by = ?, 
        resolved_at = now(), 
        resolved_notes = ?
        updated_by = ? 
        WHERE id = ?")
        .bind(resolved_worker_id)
        .bind(resolved_note)
        .bind(&user.user_id)
        .bind(&issue_id)
        .execute(conn).await?;
    Ok(result.last_insert_id())
}

pub async fn update_mantainance_issue(issue: &MantainanceDto, user: &AuthenticatedUser, conn: &MySqlPool) -> Result<u64, DbError> {
    let result = query("UPDATE maintenance_issues SET 
        warehouse_id = ?, 
        issue_type = ?, 
        description = ?, 
        status = ?, 
        priority = ?, 
        assigned_to = ?, 
        assigned_by = ?, 
        assigned_at = ?, 
        resolved_by = ?, 
        resolved_at = ?, 
        resolved_notes = ?, 
        updated_by = ? 
        WHERE id = ?")
        .bind(&issue.warehouse_id)
        .bind(&issue.issue_type)
        .bind(&issue.description)
        .bind(&issue.status)
        .bind(&issue.priority)
        .bind(&issue.assigned_to)
        .bind(&issue.assigned_by)
        .bind(&issue.assigned_at)
        .bind(&issue.resolved_by)
        .bind(&issue.resolved_at)
        .bind(&issue.resolved_notes)
        .bind(&user.user_id)
        .bind(&issue.id)
        .execute(conn).await?;
    Ok(result.last_insert_id())
}