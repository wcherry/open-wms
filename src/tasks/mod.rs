//! Pick tasks for the handheld and the supervisor's view of them (agent_docs/design.md §17.3).

pub mod service;

use std::collections::HashMap;

use actix_web::{get, put, web, Error, HttpResponse};
use log::info;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, require_floor, Permission};
use crate::common::{query_i64, AppState, ServiceError};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::picking::Pick;

pub use service::{ConfirmTaskDto, PickTask, ShortPickResult, ShortTaskDto};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// A confirmed pick task.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmedTask {
    pub task: PickTask,
    /// The task's pick
    pub pick: Pick,
    /// Every pick made: the task's, and for a BATCH task those of its group
    pub picks: Vec<Pick>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignTaskDto {
    /// The user to give the task to; null puts it back in the queue
    #[serde(default)]
    pub user_id: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TaskPriorityDto {
    /// 1 (most urgent) to 5
    pub priority: i64,
}

/// Pick tasks: live ones first, in walk order
#[utoipa::path(
    tag = "Pick tasks",
    path = "/api/pick-tasks",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("loadId" = Option<i64>, Query),
        ("status" = Option<String>, Query, description = "One status, or several separated by commas"),
        ("assignedTo" = Option<i64>, Query, description = "A user id"),
        ("waveId" = Option<i64>, Query),
    ),
    responses((status = 200, body = Vec<PickTask>, description = "At most 500"), (status = 400)),
)]
#[get("/pick-tasks")]
pub async fn get_pick_tasks(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let statuses: Vec<String> = q
        .get("status")
        .map(|s| s.split(',').map(|x| x.trim().to_uppercase()).filter(|x| !x.is_empty()).collect())
        .unwrap_or_default();
    if let Some(bad) = statuses.iter().find(|s| !task_status::ALL.contains(&s.as_str())) {
        return Err(ServiceError::BadRequest(format!("status must be one of {}: {bad}", task_status::ALL.join(", "))).into());
    }
    let load = query_i64(&q, "loadId", 0)?;
    let assigned = query_i64(&q, "assignedTo", 0)?;
    let wave = query_i64(&q, "waveId", 0)?;
    let filter = TaskFilter {
        wave_id: (wave > 0).then_some(wave),
        warehouse_id: query_i64(&q, "warehouseId", 0)?,
        load_id: (load > 0).then_some(load),
        statuses,
        assigned_to: (assigned > 0).then_some(assigned),
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_tasks(&mut conn, &filter).await?))
}

/// The people pick tasks can be given to, with how many they have now
#[utoipa::path(tag = "Pick tasks", path = "/api/pick-tasks/pickers", responses((status = 200, body = Vec<service::Picker>)))]
#[get("/pick-tasks/pickers")]
pub async fn get_pickers(_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_pickers(&mut conn).await?))
}

/// One pick task
#[utoipa::path(tag = "Pick tasks", path = "/api/pick-tasks/{id}", params(("id" = i64, Path)), responses((status = 200, body = PickTask), (status = 404)))]
#[get("/pick-tasks/{id}")]
pub async fn get_pick_task(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_task(&mut conn, path.into_inner()).await?))
}

/// Start a pick task: it becomes the caller's, IN_PROGRESS. Floor work.
#[utoipa::path(
    tag = "Pick tasks",
    path = "/api/pick-tasks/{id}/start",
    params(("id" = i64, Path)),
    responses((status = 200, body = PickTask), (status = 404), (status = 409, description = "Finished, or someone else's")),
)]
#[put("/pick-tasks/{id}/start")]
pub async fn put_start_task(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = app.pool.begin().await.map_err(internal)?;
    let task = start(&mut trans, path.into_inner(), &user).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

/// Confirm a pick task
///
/// Checks the scans (the location, then the SKU, a GTIN of the item, or the lot's code), then
/// picks the full quantity onto the scanned pallet or tote, splitting the lot if needed. Floor work.
#[utoipa::path(
    tag = "Pick tasks",
    path = "/api/pick-tasks/{id}/confirm",
    params(("id" = i64, Path)),
    request_body = ConfirmTaskDto,
    responses(
        (status = 200, body = ConfirmedTask),
        (status = 400, description = "A wrong scan or quantity; the message says what to scan"),
        (status = 404),
        (status = 409, description = "Finished, someone else's, or the pallet belongs to another load"),
    ),
)]
#[put("/pick-tasks/{id}/confirm")]
pub async fn put_confirm_task(
    path: web::Path<i64>,
    web::Json(body): web::Json<ConfirmTaskDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = app.pool.begin().await.map_err(internal)?;
    let (task, picks) = confirm(&mut trans, id, &body, &user).await?;
    let changes = crate::orders::service::refresh_load_orders(&mut trans, task.load_id, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    crate::orders::service::emit_changes(&app, &changes);
    let pick = picks.iter().find(|p| p.id == task.pick_id).cloned().unwrap_or_else(|| picks[0].clone());
    info!("User {} confirmed pick task {id}: {} picks of {}", user.user_id, picks.len(), pick.sku);
    Ok(HttpResponse::Ok().json(ConfirmedTask { task, pick, picks }))
}

/// Report a short pick
///
/// Picks what was found (if anything), marks the task SHORT, allocates the rest from other lots
/// (new tasks) and raises a SHORT_PICK exception. With `recount`, schedules a count of the
/// location today. Floor work.
#[utoipa::path(
    tag = "Pick tasks",
    path = "/api/pick-tasks/{id}/short",
    params(("id" = i64, Path)),
    request_body = ShortTaskDto,
    responses(
        (status = 200, body = ShortPickResult),
        (status = 400, description = "A bad quantity, reason or location scan"),
        (status = 404),
        (status = 409, description = "Finished or someone else's"),
    ),
)]
#[put("/pick-tasks/{id}/short")]
pub async fn put_short_task(
    path: web::Path<i64>,
    web::Json(body): web::Json<ShortTaskDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = app.pool.begin().await.map_err(internal)?;
    let result = short(&mut trans, id, &body, &user).await?;
    let changes = crate::orders::service::refresh_load_orders(&mut trans, result.task.load_id, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    crate::orders::service::emit_changes(&app, &changes);

    let t = &result.task;
    let place = t.storage_name.clone().or(t.pallet_scan_code.clone()).unwrap_or_default();
    let ex = ExceptionDto::new(
        format!("Short pick at {place}: {} of {} {} missing ({})", result.short_qty, result.found_qty + result.short_qty, t.sku, t.short_reason.clone().unwrap_or_default()),
        t.warehouse_id,
        ExceptionLevel::Warning,
        ExceptionCode::ShortPick,
        id,
    )
    .created_by(user.user_id);
    add_unique_exception(ex, &app).await.map_err(internal)?;
    if body.recount {
        if let Some(storage_id) = t.storage_id {
            let dto = crate::cycle_counts::ScheduleCountsDto { warehouse_id: t.warehouse_id, storage_ids: vec![storage_id], scheduled_for: None };
            crate::cycle_counts::schedule_counts(&dto, &user, &app.pool).await?;
        }
    }
    info!("User {} short-picked task {id}: {} missing", user.user_id, result.short_qty);
    Ok(HttpResponse::Ok().json(result))
}

/// Give a pick task to a user, or back to the queue. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Pick tasks",
    path = "/api/pick-tasks/{id}/assign",
    params(("id" = i64, Path)),
    request_body = AssignTaskDto,
    responses((status = 200, body = PickTask), (status = 400, description = "Unknown user"), (status = 404), (status = 409, description = "Finished")),
)]
#[put("/pick-tasks/{id}/assign")]
pub async fn put_assign_task(
    path: web::Path<i64>,
    web::Json(body): web::Json<AssignTaskDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = app.pool.begin().await.map_err(internal)?;
    let task = assign(&mut trans, path.into_inner(), body.user_id, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

/// Change a pick task's priority. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Pick tasks",
    path = "/api/pick-tasks/{id}/priority",
    params(("id" = i64, Path)),
    request_body = TaskPriorityDto,
    responses((status = 200, body = PickTask), (status = 400), (status = 404)),
)]
#[put("/pick-tasks/{id}/priority")]
pub async fn put_task_priority(
    path: web::Path<i64>,
    web::Json(body): web::Json<TaskPriorityDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = app.pool.begin().await.map_err(internal)?;
    let task = set_priority(&mut trans, path.into_inner(), body.priority, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_pick_tasks)
        .service(get_pickers)
        .service(get_pick_task)
        .service(put_start_task)
        .service(put_confirm_task)
        .service(put_short_task)
        .service(put_assign_task)
        .service(put_task_priority);
}
