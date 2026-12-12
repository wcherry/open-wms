mod dto;
mod domain;
mod service;

use std::collections::HashMap;
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_i64, AppState, ServiceError};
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
        (status = 400, description = "The issue is resolved, or the assignee isn't an active worker"),
        (status = 404, description = "No such issue"),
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
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageMaintenance)?;
    let issue_id = path.into_inner();

    assign_mantainance_issue(issue_id, body.assignee, &user, &app_state.pool)
        .await
        .map_err(|err| issue_error(err, issue_id))?;
    info!("User {} assigned maintenance issue {} to worker {}", user.user_id, issue_id, body.assignee);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: issue_id, message: "Assigned".to_string() }))
}

/// Resolves a maintenance issue. Admin only.
#[utoipa::path(
    tag = "Maintenance",
    path = "/api/maintenance/{id}/resolve",
    params(("id" = i64, Path, description = "Id of the maintenance issue")),
    request_body = ResolveMantainanceIssueDto,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "The issue was resolved"),
        (status = 400, description = "The issue is already resolved, or the resolver isn't an active worker"),
        (status = 404, description = "No such issue"),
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
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageMaintenance)?;
    let issue_id = path.into_inner();

    resolve_mantainance_issue(issue_id, body.resolver, &body.note, &user, &app_state.pool)
        .await
        .map_err(|err| issue_error(err, issue_id))?;
    info!("User {} resolved maintenance issue {}", user.user_id, issue_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: issue_id, message: "Resolved".to_string() }))
}

/// Reports a new maintenance issue. Admins and workers.
#[utoipa::path(
    tag = "Maintenance",
    path = "/api/maintenance",
    request_body = MantainanceDto,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "The issue was created, with status OPEN"),
        (status = 400, description = "Missing issue type or unknown warehouse"),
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
    crate::auth::rbac::require_floor_or(&user, crate::auth::rbac::Permission::ManageMaintenance, &app_state.pool).await?;
    let result = create_mantainance_issue(&body, &user, &app_state.pool)
        .await
        .map_err(|err| issue_error(err, 0))?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: result, message: "Created".to_string() }))
}

/// The largest photo accepted, in bytes.
pub const MAX_PHOTO_BYTES: usize = 5 * 1024 * 1024;

/// Attach a photo to a maintenance issue
///
/// The body is the image itself, with Content-Type image/jpeg, image/png or image/webp, up to
/// 5 MB. Replaces any earlier photo. Admins and workers.
#[utoipa::path(
    put,
    tag = "Maintenance",
    path = "/api/maintenance/{id}/photo",
    params(("id" = i64, Path, description = "Id of the maintenance issue")),
    request_body(content = Vec<u8>, content_type = "image/jpeg", description = "The photo (JPEG, PNG or WebP)"),
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "The photo was saved; returns its id"),
        (status = 400, description = "Not a JPEG, PNG or WebP image, or empty"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No such issue"),
        (status = 413, description = "Larger than 5 MB"),
    ),
)]
async fn put_maintenance_photo(
    path: web::Path<i64>,
    request: actix_web::HttpRequest,
    body: web::Bytes,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor_or(&user, crate::auth::rbac::Permission::ManageMaintenance, &app_state.pool).await?;
    let issue_id = path.into_inner();
    let content_type = request
        .headers()
        .get(actix_web::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(';').next().unwrap_or_default().trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !PHOTO_TYPES.contains(&content_type.as_str()) {
        return Err(ServiceError::BadRequest(format!("Photos must be {}", PHOTO_TYPES.join(", "))).into());
    }
    if body.is_empty() {
        return Err(ServiceError::BadRequest("The photo is empty".to_string()).into());
    }
    let id = save_issue_photo(issue_id, &content_type, &body, &user, &app_state.pool)
        .await
        .map_err(|err| issue_error(err, issue_id))?;
    info!("User {} attached a {} byte photo to maintenance issue {}", user.user_id, body.len(), issue_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Saved photo".to_string() }))
}

/// A maintenance issue's photo
#[utoipa::path(
    get,
    tag = "Maintenance",
    path = "/api/maintenance/{id}/photo",
    params(("id" = i64, Path, description = "Id of the maintenance issue")),
    responses(
        (status = 200, content_type = "image/jpeg", description = "The photo, with its own content type"),
        (status = 404, description = "The issue has no photo"),
    ),
)]
#[get("/maintenance/{id}/photo")]
async fn get_maintenance_photo(
    path: web::Path<i64>,
    _user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let issue_id = path.into_inner();
    let (content_type, data) = find_issue_photo(issue_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("Photo for maintenance issue {issue_id}")))?;
    Ok(HttpResponse::Ok()
        .content_type(content_type)
        .insert_header((actix_web::http::header::CACHE_CONTROL, "private, max-age=300"))
        .body(data))
}

fn issue_error(err: IssueError, issue_id: i64) -> ServiceError {
    match err {
        IssueError::NotFound => ServiceError::NotFound(format!("Maintenance issue {issue_id}")),
        IssueError::Invalid(message) => ServiceError::BadRequest(message),
        IssueError::Db(err) => ServiceError::InternalServerError(err.to_string()),
    }
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_maintenance_issues)
        .service(put_assign_maintenance_issue)
        .service(put_resolve_maintenance_issue)
        .service(post_create_maintenance_issue)
        .service(get_maintenance_photo)
        .service(
            web::resource("/maintenance/{id}/photo")
                .app_data(web::PayloadConfig::new(MAX_PHOTO_BYTES))
                .route(web::put().to(put_maintenance_photo)),
        );
}