mod dto;
mod domain;
mod service;

use std::collections::HashMap;
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{has_admin_or_worker_role, has_admin_role, query_i64, AppState, ServiceError};
use crate::dto::CreateResponseDto;
use actix_web::web::Query;
use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;

pub use dto::*;
pub use domain::*;
use service::*;


///
/// Get all schedules for a warehouse by warehouse id (all warehouses if id is 0)
///
#[utoipa::path(
    tag = "Maintenance",
    path = "/api/maintenance",
    params (
        ("warehouseId"=u64,Query, description="Warehouse-id to limit the search by (0 denotes all)"),
        ("status"=String, Query, description="The status of the issue (ALL, OPEN, ASSIGNED, RESOLVED)"),
    ),
    responses(
        (status = 200, body=Vec<Mantainance>, description = "Successfully returned all maintaince issues")
    ),
)]
#[get("/maintenance")]
async fn get_all_maintenance_issues(
    Query(query): Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    info!("find_all_maintenance_issues");
    let default_status: String= String::from("ALL");
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let status = query.get("status").unwrap_or(&default_status);

    let issues = find_all_maintenance_issues(warehouse_id, status, user, &app_state.pool)
    .await.map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(issues))
}

/// Assigns a worker to a maintenance issue. Admin only.
#[utoipa::path(
    tag = "Maintenance",
    path = "/api/maintenance/{id}/assign",
    params(("id" = i64, Path, description = "Id of the maintenance issue")),
    request_body = AssignMantainanceIssueDto,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "The issue was assigned"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[put("/maintenance/{id}/assign")]
async fn put_assign_maintenance_issue(
    path: web::Path<i64>,
    body: web::Json<AssignMantainanceIssueDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    info!("assign_mantainance_issue");
    has_admin_role(&user)?;
    let issue_id = path.into_inner();

    let result = assign_mantainance_issue(issue_id, body.assignee, &user, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: result, message: "Assigned".to_string() }))
}

/// Resolves a maintenance issue. Admin only.
#[utoipa::path(
    tag = "Maintenance",
    path = "/api/maintenance/{id}/resolve",
    params(("id" = i64, Path, description = "Id of the maintenance issue")),
    request_body = ResolveMantainanceIssueDto,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "The issue was resolved"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[put("/maintenance/{id}/resolve")]
async fn put_resolve_maintenance_issue(
    path: web::Path<i64>,
    body: web::Json<ResolveMantainanceIssueDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    info!("resolve_mantainance_issue");
    has_admin_role(&user)?;
    let issue_id = path.into_inner();

    let result = resolve_mantainance_issue(issue_id, body.resolver, &body.note, &user, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: result, message: "Assigned".to_string() }))
}

/// Reports a new maintenance issue. Admins and workers.
#[utoipa::path(
    tag = "Maintenance",
    path = "/api/maintenance",
    request_body = MantainanceDto,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "The issue was created"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
    ),
)]
#[post("/maintenance")]
async fn post_create_maintenance_issue(
    body: web::Json<MantainanceDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    info!("create_mantainance_issue");
    has_admin_or_worker_role(&user, &app_state.pool).await?;
    let result = create_mantainance_issue(&body, &user, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: result, message: "Created".to_string() }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_maintenance_issues)
        .service(put_assign_maintenance_issue)
        .service(put_resolve_maintenance_issue)
        .service(post_create_maintenance_issue);
}