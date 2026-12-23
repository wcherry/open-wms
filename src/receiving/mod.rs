//! The receiving workflow after a pallet is unloaded: find a pallet by its scan code, get a
//! putaway suggestion, and confirm the storage location (agent_docs/design.md §13).
//! Receiving itself is `PUT /api/loads/{load_id}/receive/{pallet_id}` in `loads`.

pub mod service;
pub mod cross_dock;

use actix_web::{get, put, web, Error, HttpResponse};
use log::info;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState};

pub use service::{locations_for_lot, move_lot, put_away_pallet, putaway_candidates, PutawayResult, ScannedPallet, StorageLocation};
use service::*;

/// The storage location a pallet was put in.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PutawayDto {
    /// The scan code of the storage location
    pub storage_scan_code: String,
}

/// Find a pallet by its scan code
///
/// Returns the pallet with its lots, its load's type and status, what to do with it next
/// (RECEIVE, PUTAWAY, CROSS_DOCK or NONE) and where it is stored. CROSS_DOCK comes with the plan:
/// the lane, and the orders the stock goes to (design.md §17.8). Admins and workers.
#[utoipa::path(
    get,
    tag = "Receiving",
    path = "/api/pallets/scan/{scan_code}",
    params(("scan_code" = String, Path, description = "The pallet's scan code")),
    responses(
        (status = 200, body = ScannedPallet, description = "The pallet"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No active pallet has that scan code"),
    ),
)]
#[get("/pallets/scan/{scan_code}")]
pub async fn get_pallet_by_scan_code(
    path: web::Path<String>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let pallet = scan_pallet(&path.into_inner(), &app_state).await?;
    Ok(HttpResponse::Ok().json(pallet))
}

/// Suggest a storage location for a received pallet
///
/// A location fits when it has room, a temperature inside every item's range, and shelves big
/// enough for the items. If none fits, a "no storage available" exception (code 4) is raised.
#[utoipa::path(
    get,
    tag = "Receiving",
    path = "/api/pallets/{id}/putaway",
    params(("id" = i64, Path, description = "Id of the pallet")),
    responses(
        (status = 200, body = StorageLocation, description = "The suggested location"),
        (status = 400, description = "The pallet isn't received yet, has no lots, or was picked or shipped"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No such pallet, or no location fits it"),
    ),
)]
#[get("/pallets/{id}/putaway")]
pub async fn get_putaway_suggestion(
    path: web::Path<i64>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let location = suggest_putaway(path.into_inner(), &app_state).await?;
    Ok(HttpResponse::Ok().json(location))
}

/// Put a received pallet away
///
/// Stores the pallet's lots in the location with the scanned code, which may be the suggested
/// one or any other that fits; the lots become STORED. Also moves a stored pallet.
#[utoipa::path(
    put,
    tag = "Receiving",
    path = "/api/pallets/{id}/putaway",
    params(("id" = i64, Path, description = "Id of the pallet")),
    request_body = PutawayDto,
    responses(
        (status = 200, body = PutawayResult, description = "The pallet is stored"),
        (status = 400, description = "The pallet isn't ready, or the location is full, the wrong temperature or too small"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No such pallet, or no such location in its warehouse"),
    ),
)]
#[put("/pallets/{id}/putaway")]
pub async fn put_pallet_away(
    path: web::Path<i64>,
    web::Json(body): web::Json<PutawayDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let pallet_id = path.into_inner();
    let result = put_away_pallet(pallet_id, &body.storage_scan_code, &user, &app_state.pool).await?;
    info!("User {} put pallet {} away in {}", user.user_id, pallet_id, result.storage.name);
    Ok(HttpResponse::Ok().json(result))
}

/// Cross-dock a received pallet
///
/// Moves the stock that open orders need soon into a cross-dock lane and makes their picks from
/// it. Part of a lot is split onto a new pallet (`XD-` + the pallet's code); the rest stays for
/// putaway. Floor work.
#[utoipa::path(
    put,
    tag = "Receiving",
    path = "/api/pallets/{id}/cross-dock",
    params(("id" = i64, Path, description = "Id of the pallet")),
    request_body = cross_dock::CrossDockDto,
    responses(
        (status = 200, body = cross_dock::CrossDockResult),
        (status = 400, description = "Nothing on the pallet is needed now, cross-docking is off, or the lane has no room"),
        (status = 403),
    ),
)]
#[put("/pallets/{id}/cross-dock")]
pub async fn put_cross_dock(
    path: web::Path<i64>,
    body: Option<web::Json<cross_dock::CrossDockDto>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let pallet_id = path.into_inner();
    let dto = body.map(|b| b.into_inner()).unwrap_or_default();
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(|e| crate::common::ServiceError::InternalServerError(e.to_string()))?;
    let (result, changes) = cross_dock::cross_dock(&mut trans, &app_state, pallet_id, &dto, &user).await?;
    trans.commit().await.map_err(|e| crate::common::ServiceError::InternalServerError(e.to_string()))?;
    crate::orders::service::emit_changes(&app_state, &changes);
    info!("User {} cross-docked {} of pallet {} to {}", user.user_id, result.plan.qty, pallet_id, result.plan.lane.name);
    Ok(HttpResponse::Ok().json(result))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_pallet_by_scan_code)
        .service(put_cross_dock)
        .service(get_putaway_suggestion)
        .service(put_pallet_away);
}
