//! Tasks: every piece of floor work, of every kind, in one queue and on one board
//! (agent_docs/design.md §21.1). Picks are described in §17.3, moves and replenishment in §16.5.

pub mod floor;
pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, require_floor, Permission};
use crate::common::{query_i64, AppState, FlowError, ServiceError};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::moves::{ConfirmMoveTaskDto, MoveResult, MoveTask, MoveTaskDto};
use crate::picking::Pick;

pub use floor::{BulkTasksDto, FloorWorker, Task, TaskEvent, WorkerTasksDto};
pub use service::{ConfirmTaskDto, PickTask, ShortPickResult, ShortTaskDto};
use service::task_status;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn list(q: &HashMap<String, String>, name: &str) -> Vec<String> {
    q.get(name).map(|v| v.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

fn statuses(q: &HashMap<String, String>) -> Result<Vec<String>, Error> {
    let statuses = list(q, "status");
    if let Some(bad) = statuses.iter().find(|s| !task_status::ALL.contains(&s.as_str())) {
        return Err(ServiceError::BadRequest(format!("status must be one of {}: {bad}", task_status::ALL.join(", "))).into());
    }
    Ok(statuses)
}

fn positive(q: &HashMap<String, String>, name: &str) -> Result<Option<i64>, Error> {
    let v = query_i64(q, name, 0)?;
    Ok((v > 0).then_some(v))
}

/// What the worker scanned to finish a task. PICK: `locationScan`, `itemScan` and `toScanCode`.
/// MOVE and REPLENISH: `toStorageScanCode` (and `toPalletScanCode` to move onto a pallet).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmTaskBody {
    /// PICK: the location's scan code (or the pallet's, for stock not yet put away)
    #[serde(default)]
    pub location_scan: Option<String>,
    /// PICK: the SKU, a GTIN of the item, or the lot's code
    #[serde(default)]
    pub item_scan: Option<String>,
    /// PICK: the outbound pallet or tote the pick goes onto
    #[serde(default)]
    pub to_scan_code: Option<String>,
    /// MOVE and REPLENISH: where the stock went
    #[serde(default)]
    pub to_storage_scan_code: Option<String>,
    /// MOVE and REPLENISH: the pallet the stock went onto
    #[serde(default)]
    pub to_pallet_scan_code: Option<String>,
    /// Base units. PICK: the full quantity (report a short pick otherwise); MOVE: less when that
    /// was all there was. Default: all.
    #[serde(default)]
    pub qty: Option<i64>,
    /// For a serialized item: one serial per unit
    #[serde(default)]
    pub serials: Vec<String>,
}

/// A finished task.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmedTask {
    pub task: Task,
    /// PICK: the task's pick
    pub pick: Option<Pick>,
    /// PICK: every pick made, the task's and for a BATCH task those of its group
    pub picks: Vec<Pick>,
    /// MOVE and REPLENISH: the done task and where the stock went
    #[serde(rename = "move")]
    pub move_task: Option<MoveTask>,
    pub moved: Option<MoveResult>,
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

// ------------------------------------------------------------------------------ reading

/// Tasks of every kind: live ones first, in the order the queue hands them out
#[utoipa::path(
    tag = "Tasks",
    path = "/api/tasks",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("kind" = Option<String>, Query, description = "PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY or COUNT; several separated by commas"),
        ("status" = Option<String>, Query, description = "One status, or several separated by commas; default the live ones"),
        ("assignedTo" = Option<i64>, Query, description = "A user id"),
        ("zone" = Option<String>, Query, description = "A storage region"),
        ("due" = Option<String>, Query, description = "LATE (past due) or TODAY (due by the end of today)"),
        ("loadId" = Option<i64>, Query),
        ("waveId" = Option<i64>, Query),
        ("refType" = Option<String>, Query, description = "PICK_FACE or KIT_WORK_ORDER"),
        ("refId" = Option<i64>, Query),
    ),
    responses((status = 200, body = Vec<Task>, description = "At most 500"), (status = 400)),
)]
#[get("/tasks")]
pub async fn get_tasks(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let kinds = list(&q, "kind");
    if let Some(bad) = kinds.iter().find(|k| !floor::kind::ALL.contains(&k.as_str())) {
        return Err(ServiceError::BadRequest(format!("kind must be one of {}: {bad}", floor::kind::ALL.join(", "))).into());
    }
    let filter = floor::TaskFilter {
        warehouse_id: positive(&q, "warehouseId")?,
        kinds,
        statuses: statuses(&q)?,
        assigned_to: positive(&q, "assignedTo")?,
        zone: q.get("zone").map(|z| z.trim().to_string()).filter(|z| !z.is_empty()),
        due: q.get("due").map(|d| d.trim().to_uppercase()).filter(|d| !d.is_empty()),
        load_id: positive(&q, "loadId")?,
        wave_id: positive(&q, "waveId")?,
        ref_type: q.get("refType").map(|r| r.trim().to_uppercase()).filter(|r| !r.is_empty()),
        ref_id: positive(&q, "refId")?,
    };
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    floor::sync_floor_tasks(&mut trans, filter.warehouse_id, user.user_id).await.map_err(internal)?;
    trans.commit().await.map_err(internal)?;
    floor::suggest_putaways(&app, filter.warehouse_id, 20).await?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let tasks = floor::find_tasks(&mut conn, &filter).await?;
    Ok(HttpResponse::Ok().json(tasks))
}

/// Pick tasks with everything the picker sees: live ones first, in walk order
#[utoipa::path(
    tag = "Tasks",
    path = "/api/tasks/picks",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("loadId" = Option<i64>, Query),
        ("status" = Option<String>, Query, description = "One status, or several separated by commas"),
        ("assignedTo" = Option<i64>, Query, description = "A user id"),
        ("waveId" = Option<i64>, Query),
    ),
    responses((status = 200, body = Vec<PickTask>, description = "At most 500"), (status = 400)),
)]
#[get("/tasks/picks")]
pub async fn get_pick_tasks(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let filter = service::TaskFilter {
        wave_id: positive(&q, "waveId")?,
        warehouse_id: query_i64(&q, "warehouseId", 0)?,
        load_id: positive(&q, "loadId")?,
        statuses: statuses(&q)?,
        assigned_to: positive(&q, "assignedTo")?,
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::find_tasks(&mut conn, &filter).await?))
}

/// Move and replenish tasks, with the move
#[utoipa::path(tag = "Tasks", path = "/api/tasks/moves",
    params(("warehouseId" = Option<i64>, Query), ("kind" = Option<String>, Query, description = "MOVE or REPLENISH"),
        ("status" = Option<String>, Query, description = "Comma-separated; all when left out"), ("assignedTo" = Option<i64>, Query),
        ("refType" = Option<String>, Query), ("refId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<MoveTask>)))]
#[get("/tasks/moves")]
pub async fn get_move_tasks(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let filter = crate::moves::service::TaskFilter {
        warehouse_id: crate::moves::opt_id(&q, "warehouseId")?,
        kind: crate::moves::text(&q, "kind").map(|k| k.to_uppercase()),
        statuses: list(&q, "status"),
        assigned_to: crate::moves::opt_id(&q, "assignedTo")?,
        ref_type: crate::moves::text(&q, "refType").map(|k| k.to_uppercase()),
        ref_id: crate::moves::opt_id(&q, "refId")?,
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(crate::moves::service::find_tasks(&mut conn, &filter).await?))
}

/// Ask for a move
///
/// Creates a MOVE task for a worker. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Tasks", path = "/api/tasks/moves", request_body = MoveTaskDto,
    responses((status = 200, body = MoveTask), (status = 400), (status = 403), (status = 404), (status = 409)))]
#[post("/tasks/moves")]
pub async fn post_move_task(web::Json(body): web::Json<MoveTaskDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let id = crate::moves::service::create_task(&mut conn, crate::moves::service::task_kind::MOVE, &body, (None, None), user.user_id).await?;
    Ok(HttpResponse::Ok().json(crate::moves::service::find_task(&mut conn, id).await?))
}

/// The people tasks can be given to: who is clocked in, what they are doing, and what they may be given
#[utoipa::path(tag = "Tasks", path = "/api/tasks/workers",
    params(("warehouseId" = Option<i64>, Query, description = "Count their tasks in this warehouse only")),
    responses((status = 200, body = Vec<FloorWorker>)))]
#[get("/tasks/workers")]
pub async fn get_workers(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = positive(&q, "warehouseId")?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(floor::find_workers(&mut conn, warehouse_id).await?))
}

/// Set the kinds of task a worker gets, in their order, and the regions they work. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/workers/{id}", params(("id" = i64, Path, description = "The user")),
    request_body = WorkerTasksDto, responses((status = 204), (status = 400), (status = 403), (status = 404)))]
#[put("/tasks/workers/{id}")]
pub async fn put_worker(path: web::Path<i64>, web::Json(body): web::Json<WorkerTasksDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    floor::set_worker(&mut trans, path.into_inner(), &body).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::NoContent().finish())
}

/// One task, with its pick or move and what happened to it
#[utoipa::path(tag = "Tasks", path = "/api/tasks/{id}", params(("id" = i64, Path)), responses((status = 200, body = Task), (status = 404)))]
#[get("/tasks/{id}")]
pub async fn get_task(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(floor::find_detail(&mut conn, path.into_inner()).await?))
}

// ------------------------------------------------------------------------------ supervising

/// One action on several tasks, all or nothing: ASSIGN, PRIORITY, HOLD or RELEASE. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/bulk", request_body = BulkTasksDto,
    responses((status = 200, body = Vec<Task>), (status = 400), (status = 403), (status = 404), (status = 409, description = "A task is finished, or in progress (hold)")))]
#[put("/tasks/bulk")]
pub async fn put_bulk(web::Json(body): web::Json<BulkTasksDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let tasks = floor::bulk(&mut trans, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(tasks))
}

/// Give a task to a user, or back to the queue. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/assign", params(("id" = i64, Path)), request_body = AssignTaskDto,
    responses((status = 200, body = Task), (status = 400, description = "Unknown user"), (status = 404), (status = 409, description = "Finished")))]
#[put("/tasks/{id}/assign")]
pub async fn put_assign(path: web::Path<i64>, web::Json(body): web::Json<AssignTaskDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::assign(&mut trans, path.into_inner(), body.user_id, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    // Tell the worker's phone (design.md §24.5), unless they took it themselves.
    if let Some(to) = body.user_id.filter(|to| *to != user.user_id) {
        crate::push::notify(&app, to, crate::push::kind::TASK, "OpenWMS: new task", "A supervisor assigned you a task", &format!("/tasks/{}", task.id));
    }
    Ok(HttpResponse::Ok().json(task))
}

/// Change a task's priority. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/priority", params(("id" = i64, Path)), request_body = TaskPriorityDto,
    responses((status = 200, body = Task), (status = 400), (status = 404), (status = 409)))]
#[put("/tasks/{id}/priority")]
pub async fn put_priority(path: web::Path<i64>, web::Json(body): web::Json<TaskPriorityDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::set_priority(&mut trans, path.into_inner(), body.priority, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

/// Hold a task: it isn't handed out until released. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/hold", params(("id" = i64, Path)),
    responses((status = 200, body = Task), (status = 404), (status = 409, description = "Finished, or in progress")))]
#[put("/tasks/{id}/hold")]
pub async fn put_hold(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    held(path.into_inner(), true, &user, &app).await
}

/// Release a held task. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/release", params(("id" = i64, Path)),
    responses((status = 200, body = Task), (status = 404), (status = 409, description = "Finished")))]
#[put("/tasks/{id}/release")]
pub async fn put_release(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    held(path.into_inner(), false, &user, &app).await
}

async fn held(id: i64, held: bool, user: &AuthenticatedUser, app: &AppState) -> Result<HttpResponse, Error> {
    require(user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::set_held(&mut trans, id, held, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

/// Cancel a task
///
/// Moves, replenishments and counts (the count is cancelled too). Picks follow their pick, and
/// receiving and putting away their pallet, so those can only be held. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/cancel", params(("id" = i64, Path)),
    responses((status = 200, body = Task), (status = 400, description = "A kind that can't be cancelled"), (status = 403), (status = 404), (status = 409)))]
#[put("/tasks/{id}/cancel")]
pub async fn put_cancel(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::cancel(&mut trans, path.into_inner(), user.user_id).await?;
    floor::sync_floor_tasks(&mut trans, Some(task.warehouse_id), user.user_id).await.map_err(internal)?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

// ------------------------------------------------------------------------------ working

/// Start (or resume) a task: it becomes the caller's, IN_PROGRESS. Floor work.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/start", params(("id" = i64, Path)),
    responses((status = 200, body = Task), (status = 404), (status = 409, description = "Finished, held, or someone else's")))]
#[put("/tasks/{id}/start")]
pub async fn put_start(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::start(&mut trans, path.into_inner(), &user).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

/// Pause the caller's task: it stays theirs, ASSIGNED, until started again. Floor work.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/pause", params(("id" = i64, Path)),
    responses((status = 200, body = Task), (status = 404), (status = 409, description = "Not in progress for the caller")))]
#[put("/tasks/{id}/pause")]
pub async fn put_pause(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::pause(&mut trans, path.into_inner(), &user).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

/// Skip a task
///
/// Hands it (and the rest of its BATCH group) back to the queue; the caller isn't given it
/// again for `task_skip_minutes`. A CLUSTER pick can't be skipped. Floor work.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/skip", params(("id" = i64, Path)),
    responses((status = 200, body = Task), (status = 404), (status = 409, description = "Finished, someone else's, or a cluster pick")))]
#[put("/tasks/{id}/skip")]
pub async fn put_skip(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::skip(&mut trans, path.into_inner(), &user).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(task))
}

/// Finish a task
///
/// PICK: checks the scans (the location, then the SKU, a GTIN of the item, or the lot's code),
/// then picks the full quantity onto the scanned pallet or tote. MOVE and REPLENISH: the stock
/// goes where the worker scanned. RECEIVE, PUTAWAY and COUNT tasks finish when the pallet is
/// received or put away, or the count is submitted. Floor work.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/confirm", params(("id" = i64, Path)), request_body = ConfirmTaskBody,
    responses(
        (status = 200, body = ConfirmedTask),
        (status = 400, description = "A wrong scan or quantity (the message says what to scan), or a kind finished elsewhere"),
        (status = 404),
        (status = 409, description = "Finished, someone else's, or the pallet belongs to another load"),
    ))]
#[put("/tasks/{id}/confirm")]
pub async fn put_confirm(path: web::Path<i64>, web::Json(body): web::Json<ConfirmTaskBody>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let task = floor::find_task(&mut trans, id).await?;
    if task.held {
        return Err(FlowError::Conflict(format!("Task {id} is held by a supervisor")).into());
    }
    let need = |v: &Option<String>, what: &str| v.clone().filter(|s| !s.trim().is_empty()).ok_or_else(|| FlowError::Invalid(format!("Scan {what}")));
    match task.kind.as_str() {
        floor::kind::PICK => {
            let dto = ConfirmTaskDto {
                location_scan: need(&body.location_scan, "the location")?,
                item_scan: need(&body.item_scan, "the item")?,
                to_scan_code: need(&body.to_scan_code, "the pallet or tote it goes onto")?,
                qty: body.qty,
                serials: body.serials.clone(),
            };
            let (pick_task, picks) = match service::confirm(&mut trans, id, &dto, &user).await {
                Ok(done) => done,
                Err(e) => {
                    drop(trans);
                    return Err(refused(&app, id, &user, e).await);
                }
            };
            let changes = crate::orders::service::refresh_load_orders(&mut trans, pick_task.load_id, user.user_id).await?;
            floor::sync_floor_tasks(&mut trans, Some(task.warehouse_id), user.user_id).await.map_err(internal)?;
            let done = floor::find_task(&mut trans, id).await?;
            trans.commit().await.map_err(internal)?;
            crate::orders::service::emit_changes(&app, &changes);
            let pick = picks.iter().find(|p| p.id == pick_task.pick_id).cloned().or_else(|| picks.first().cloned());
            info!("User {} confirmed pick task {id}: {} picks of {}", user.user_id, picks.len(), pick_task.sku);
            Ok(HttpResponse::Ok().json(ConfirmedTask { task: done, pick, picks, move_task: None, moved: None }))
        }
        floor::kind::MOVE | floor::kind::REPLENISH => {
            let dto = ConfirmMoveTaskDto {
                to_storage_scan_code: need(&body.to_storage_scan_code, "where the stock went")?,
                qty: body.qty,
                to_pallet_scan_code: body.to_pallet_scan_code.clone().filter(|s| !s.trim().is_empty()),
                serials: (!body.serials.is_empty()).then(|| body.serials.clone()),
            };
            let (move_task, result) = match crate::moves::service::confirm_task(&mut trans, id, &dto, &user).await {
                Ok(done) => done,
                Err(e) => {
                    drop(trans);
                    return Err(refused(&app, id, &user, e).await);
                }
            };
            floor::sync_floor_tasks(&mut trans, Some(task.warehouse_id), user.user_id).await.map_err(internal)?;
            let done = floor::find_task(&mut trans, id).await?;
            trans.commit().await.map_err(internal)?;
            crate::moves::after_task_done(&app, &move_task, user.user_id).await?;
            crate::moves::emitted(&app, &result, Some(id));
            Ok(HttpResponse::Ok().json(ConfirmedTask { task: done, pick: None, picks: vec![], move_task: Some(move_task), moved: Some(result) }))
        }
        other => Err(FlowError::Invalid(format!(
            "A {other} task finishes when {}",
            match other {
                floor::kind::RECEIVE => "its pallet is received (PUT /api/pallets/scan/{code})",
                floor::kind::PUTAWAY => "its pallet is put away (PUT /api/pallets/{id}/putaway)",
                _ => "its count is submitted (PUT /api/cycle-counts/{id})",
            }
        ))
        .into()),
    }
}

/// A confirm the server turned down for what was scanned (400) is recorded on the task as
/// REFUSED, for the quality side of labor productivity (design.md §21.2). Returns the error.
async fn refused(app: &AppState, id: i64, user: &AuthenticatedUser, e: FlowError) -> Error {
    if let FlowError::Invalid(message) = &e {
        let detail: String = message.chars().take(255).collect();
        let recorded = async {
            let mut conn = app.pool.acquire().await?;
            floor::record(&mut conn, id, floor::event::REFUSED, user.user_id, Some(detail)).await
        };
        if let Err(err) = recorded.await {
            log::warn!("Couldn't record the refused scan on task {id}: {err}");
        }
    }
    e.into()
}

/// Report a short pick
///
/// Picks what was found (if anything), marks the task SHORT, allocates the rest from other lots
/// (new tasks) and raises a SHORT_PICK exception. With `recount`, schedules a count of the
/// location today. PICK tasks only. Floor work.
#[utoipa::path(put, tag = "Tasks", path = "/api/tasks/{id}/short", params(("id" = i64, Path)), request_body = ShortTaskDto,
    responses(
        (status = 200, body = ShortPickResult),
        (status = 400, description = "A bad quantity, reason or location scan, or not a pick"),
        (status = 404),
        (status = 409, description = "Finished or someone else's"),
    ))]
#[put("/tasks/{id}/short")]
pub async fn put_short(path: web::Path<i64>, web::Json(body): web::Json<ShortTaskDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let kind = floor::find_task(&mut trans, id).await?.kind;
    if kind != floor::kind::PICK {
        return Err(FlowError::Invalid(format!("Only a pick can be short; task {id} is a {kind}")).into());
    }
    let result = service::short(&mut trans, id, &body, &user).await?;
    let changes = crate::orders::service::refresh_load_orders(&mut trans, result.task.load_id, user.user_id).await?;
    floor::sync_floor_tasks(&mut trans, Some(result.task.warehouse_id), user.user_id).await.map_err(internal)?;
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

pub fn configure(conf: &mut web::ServiceConfig) {
    // The fixed paths before `/tasks/{id}`, which would match them first.
    conf.service(get_tasks)
        .service(get_pick_tasks)
        .service(get_move_tasks)
        .service(post_move_task)
        .service(get_workers)
        .service(put_worker)
        .service(put_bulk)
        .service(get_task)
        .service(put_assign)
        .service(put_priority)
        .service(put_hold)
        .service(put_release)
        .service(put_cancel)
        .service(put_start)
        .service(put_pause)
        .service(put_skip)
        .service(put_confirm)
        .service(put_short);
}
