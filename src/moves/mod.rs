//! Moves and move tasks (agent_docs/design.md §16.5).

pub mod service;

use std::collections::HashMap;

use actix_web::{post, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::require_floor;
use crate::common::{query_i64, AppState, ServiceError};
use crate::inventory::ledger;

pub use service::{ConfirmMoveTaskDto, MoveDto, MoveResult, MoveTask, MoveTaskDto, MovedLot};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

pub(crate) fn opt_id(q: &HashMap<String, String>, key: &str) -> Result<Option<i64>, Error> {
    Ok(query_i64(q, key, 0).map(|v| (v > 0).then_some(v))?)
}

pub(crate) fn text(q: &HashMap<String, String>, key: &str) -> Option<String> {
    q.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Emits `inventory.moved` for a move.
pub(crate) fn emitted(app: &AppState, result: &MoveResult, task_id: Option<i64>) {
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
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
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

/// What a finished task sets off: a kit work order whose components are all in (design.md §16.9).
pub(crate) async fn after_task_done(app: &AppState, task: &MoveTask, user_id: i64) -> Result<(), Error> {
    if let (Some(ledger::ref_type::KIT_WORK_ORDER), Some(wo)) = (task.ref_type.as_deref(), task.ref_id) {
        let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
        crate::kitting::service::after_task(&mut trans, wo, user_id).await?;
        trans.commit().await.map_err(internal)?;
    }
    Ok(())
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(post_move);
}
