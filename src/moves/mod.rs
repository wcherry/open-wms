//! Moves and move tasks (agent_docs/design.md §16.5).

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, require_floor, Permission};
use crate::common::{query_i64, AppState, ServiceError};
use crate::inventory::ledger;

pub use service::{ConfirmMoveTaskDto, MoveDto, MoveResult, MoveTask, MoveTaskDto, MovedLot};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn opt_id(q: &HashMap<String, String>, key: &str) -> Result<Option<i64>, Error> {
    Ok(query_i64(q, key, 0).map(|v| (v > 0).then_some(v))?)
}

fn text(q: &HashMap<String, String>, key: &str) -> Option<String> {
    q.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Emits `inventory.moved` for a move.
fn emitted(app: &AppState, result: &MoveResult, task_id: Option<i64>) {
    crate::integrations::emit(app, crate::integrations::event::INVENTORY_MOVED, serde_json::json!({
        "warehouseId": result.to.warehouse_id, "toStorageId": result.to.id, "toStorageName": result.to.name, "taskId": task_id,
        "lots": result.lots.iter().map(|l| serde_json::json!({ "lotId": l.lot_id, "sku": l.sku, "qty": l.qty })).collect::<Vec<_>>(),
    }));
}

/// Move stock
///
/// Moves a stored lot (all or part: part is split off onto a new pallet, or onto
/// `toPalletScanCode`), a whole pallet, or everything in a location, at once. The destination is
/// checked like putaway (room, temperature, size) and against holds. Writes MOVE ledger rows.
/// Floor work.
#[utoipa::path(tag = "Moves", path = "/api/inventory/moves", request_body = MoveDto,
    responses((status = 200, body = MoveResult), (status = 400, description = "Not stored, too much, or the destination doesn't fit"),
        (status = 404), (status = 409, description = "Stock allocated, or on hold")))]
#[post("/inventory/moves")]
pub async fn post_move(web::Json(body): web::Json<MoveDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let source = body.source()?;
    let mut trans = app.pool.begin().await.map_err(internal)?;
    let warehouse_id: Option<i64> = sqlx::query_scalar(match source {
        Source::Lot { .. } => "SELECT warehouse_id FROM lots WHERE id = ?",
        Source::Pallet(_) => "SELECT COALESCE(p.warehouse_id, (SELECT warehouse_id FROM lots WHERE pallet_id = p.id LIMIT 1)) FROM pallets p WHERE p.id = ?",
        Source::Location(_) => "SELECT warehouse_id FROM storage_space WHERE id = ?",
    })
    .bind(match source {
        Source::Lot { id, .. } | Source::Pallet(id) | Source::Location(id) => id,
    })
    .fetch_optional(&mut *trans)
    .await
    .map_err(internal)?
    .flatten();
    let dest = location_by_scan(&mut trans, warehouse_id.unwrap_or_default(), &body.to_storage_scan_code).await?;
    let mut opts = MoveOpts::new(ledger::ref_type::MOVE, &user);
    opts.note = body.note.clone().filter(|n| !n.trim().is_empty());
    opts.to_pallet_scan_code = body.to_pallet_scan_code.clone();
    opts.serials = body.serials.clone();
    let result = move_in(&mut trans, source, dest.id, &opts).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} moved {} lots to {}", user.user_id, result.lots.len(), result.to.name);
    emitted(&app, &result, None);
    Ok(HttpResponse::Ok().json(result))
}

/// Move and replenish tasks
#[utoipa::path(tag = "Moves", path = "/api/inventory/move-tasks",
    params(("warehouseId" = Option<i64>, Query), ("kind" = Option<String>, Query, description = "MOVE or REPLENISH"),
        ("status" = Option<String>, Query, description = "Comma-separated; all when left out"), ("assignedTo" = Option<i64>, Query),
        ("refType" = Option<String>, Query), ("refId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<MoveTask>)))]
#[get("/inventory/move-tasks")]
pub async fn get_move_tasks(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let filter = TaskFilter {
        warehouse_id: opt_id(&q, "warehouseId")?,
        kind: text(&q, "kind").map(|k| k.to_uppercase()),
        statuses: text(&q, "status").map(|s| s.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).collect()).unwrap_or_default(),
        assigned_to: opt_id(&q, "assignedTo")?,
        ref_type: text(&q, "refType").map(|k| k.to_uppercase()),
        ref_id: opt_id(&q, "refId")?,
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_tasks(&mut conn, &filter).await?))
}

/// Ask for a move
///
/// Creates a MOVE task for a worker. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Moves", path = "/api/inventory/move-tasks", request_body = MoveTaskDto,
    responses((status = 200, body = MoveTask), (status = 400), (status = 403), (status = 404), (status = 409)))]
#[post("/inventory/move-tasks")]
pub async fn post_move_task(web::Json(body): web::Json<MoveTaskDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let id = create_task(&mut conn, task_kind::MOVE, &body, (None, None), user.user_id).await?;
    Ok(HttpResponse::Ok().json(find_task(&mut conn, id).await?))
}

/// Do a move task
///
/// Scan where the stock went. Floor work.
#[utoipa::path(put, tag = "Moves", path = "/api/inventory/move-tasks/{id}/confirm", params(("id" = i64, Path)), request_body = ConfirmMoveTaskDto,
    responses((status = 200, body = MoveTask), (status = 400), (status = 404), (status = 409)))]
#[put("/inventory/move-tasks/{id}/confirm")]
pub async fn put_confirm_move_task(path: web::Path<i64>, web::Json(body): web::Json<ConfirmMoveTaskDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = app.pool.begin().await.map_err(internal)?;
    let (task, result) = confirm_task(&mut trans, id, &body, &user).await?;
    trans.commit().await.map_err(internal)?;
    after_task_done(&app, &task, user.user_id).await?;
    emitted(&app, &result, Some(id));
    Ok(HttpResponse::Ok().json(task))
}

/// What a finished task sets off: a kit work order whose components are all in (design.md §16.9).
async fn after_task_done(app: &AppState, task: &MoveTask, user_id: i64) -> Result<(), Error> {
    if let (Some(ledger::ref_type::KIT_WORK_ORDER), Some(wo)) = (task.ref_type.as_deref(), task.ref_id) {
        let mut trans = app.pool.begin().await.map_err(internal)?;
        crate::kitting::service::after_task(&mut trans, wo, user_id).await?;
        trans.commit().await.map_err(internal)?;
    }
    Ok(())
}

/// Cancel a move task
///
/// Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Moves", path = "/api/inventory/move-tasks/{id}/cancel", params(("id" = i64, Path)),
    responses((status = 200, body = MoveTask), (status = 403), (status = 404), (status = 409)))]
#[put("/inventory/move-tasks/{id}/cancel")]
pub async fn put_cancel_move_task(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(cancel_task(&mut conn, path.into_inner(), user.user_id).await?))
}

/// Next move task
///
/// The worker's next MOVE or REPLENISH task in the warehouse (one already theirs, else the most
/// urgent open one, claimed for them); 204 when there is none. Floor work.
#[utoipa::path(get, tag = "Mobile", path = "/api/mobile/move-tasks/next", params(("warehouseId" = i64, Query)),
    responses((status = 200, body = MoveTask), (status = 204, description = "Nothing to do")))]
#[get("/mobile/move-tasks/next")]
pub async fn get_next_move_task(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(match next_task(&mut conn, user.user_id, warehouse_id).await? {
        Some(task) => HttpResponse::Ok().json(task),
        None => HttpResponse::NoContent().finish(),
    })
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(post_move)
        .service(get_move_tasks)
        .service(post_move_task)
        .service(put_confirm_move_task)
        .service(put_cancel_move_task)
        .service(get_next_move_task);
}
