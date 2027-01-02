//! Shipping loads: lines, FEFO pick lists and pallet build (agent_docs/design.md §13).

mod service;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError};
use crate::dto::CreateResponseDto;

pub use service::{allocate_in, confirm_in, find_lines, held_in, Allocation, LoadLine, Pick, Shortage};
use service::*;

/// Where a picked pick's stock goes back (KI-67).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnpickDto {
    /// The storage location it goes back to
    pub to_storage_scan_code: String,
}

/// The outbound pallet a pick goes onto.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmPickDto {
    /// Scan code of the outbound pallet; a new code builds a new pallet on the load
    pub pallet_scan_code: String,
    /// For a serialized item (design.md §16.8): one serial per unit
    #[serde(default)]
    pub serials: Vec<String>,
}

fn db_error(err: sqlx::Error) -> ServiceError {
    ServiceError::InternalServerError(err.to_string())
}

/// A shipping load's lines, with how much is allocated and picked
#[utoipa::path(
    get,
    tag = "Shipping",
    path = "/api/loads/{id}/lines",
    params(("id" = i64, Path, description = "Id of the load")),
    responses((status = 200, body = Vec<LoadLine>, description = "The load's lines")),
)]
#[get("/loads/{id}/lines")]
pub async fn get_load_lines(path: web::Path<i64>, _user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app_state.pool.acquire().await.map_err(db_error)?;
    let lines = find_lines(path.into_inner(), &mut conn).await.map_err(db_error)?;
    Ok(HttpResponse::Ok().json(lines))
}

/// A shipping load's pick list, first expiring first
#[utoipa::path(
    get,
    tag = "Shipping",
    path = "/api/loads/{id}/picks",
    params(("id" = i64, Path, description = "Id of the load")),
    responses((status = 200, body = Vec<Pick>, description = "The load's picks: where to pick from, how much, and where it went")),
)]
#[get("/loads/{id}/picks")]
pub async fn get_load_picks(path: web::Path<i64>, _user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app_state.pool.acquire().await.map_err(db_error)?;
    let picks = find_picks(path.into_inner(), &mut conn).await.map_err(db_error)?;
    Ok(HttpResponse::Ok().json(picks))
}

/// Allocate stock to a shipping load (FEFO)
///
/// Allocates each line's unallocated quantity from stored or received lots in the load's
/// warehouse, earliest best-by date first (expired lots are never picked). The load becomes
/// PICKING. Admins and workers.
#[utoipa::path(
    post,
    tag = "Shipping",
    path = "/api/loads/{id}/picks",
    params(
        ("id" = i64, Path, description = "Id of the load"),
        ("backorder" = Option<bool>, Query, description = "Cut short order lines to what was allocated, so the rest can go on another load"),
    ),
    responses(
        (status = 200, body = Allocation, description = "The new picks, and any quantity that couldn't be allocated"),
        (status = 400, description = "The load isn't an open shipping load"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No such load"),
    ),
)]
#[post("/loads/{id}/picks")]
pub async fn post_allocate_picks(
    path: web::Path<i64>,
    web::Query(query): web::Query<std::collections::HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let load_id = path.into_inner();
    let backorder = query.get("backorder").is_some_and(|v| v == "true" || v == "1");
    let allocation = allocate_picks(load_id, backorder, &user, &app_state).await?;
    info!("User {} allocated {} picks to load {}", user.user_id, allocation.picks.len(), load_id);
    Ok(HttpResponse::Ok().json(allocation))
}

/// Confirm a pick onto an outbound pallet
///
/// Moves the picked quantity onto the pallet with the scanned code, building the pallet on the
/// load if it is new. Part of a lot is split off into a new lot. Admins and workers.
#[utoipa::path(
    put,
    tag = "Shipping",
    path = "/api/loads/{id}/picks/{pick_id}",
    params(
        ("id" = i64, Path, description = "Id of the load"),
        ("pick_id" = i64, Path, description = "Id of the pick"),
    ),
    request_body = ConfirmPickDto,
    responses(
        (status = 200, body = Pick, description = "The pick, now PICKED"),
        (status = 400, description = "The pick isn't pending, the lot changed, or the load isn't open"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No such pick on the load"),
        (status = 409, description = "The pallet belongs to another load"),
    ),
)]
#[put("/loads/{id}/picks/{pick_id}")]
pub async fn put_confirm_pick(
    path: web::Path<(i64, i64)>,
    web::Json(body): web::Json<ConfirmPickDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let (load_id, pick_id) = path.into_inner();
    let pick = confirm_pick(load_id, pick_id, &body.pallet_scan_code, &body.serials, &user, &app_state).await?;
    info!("User {} picked {} of {} onto pallet {:?} for load {}", user.user_id, pick.qty, pick.sku, pick.pallet_scan_code, load_id);
    Ok(HttpResponse::Ok().json(pick))
}

/// Put a picked pick back
///
/// Its stock comes off the outbound pallet onto a new pallet in the location scanned, stored
/// again, and the pick is cancelled: the order no longer counts it as picked, so it can be
/// cancelled or picked again (KI-67). Not once the load has shipped, nor while the pick is
/// packed in a carton. Works on a cancelled load too. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    put,
    tag = "Shipping",
    path = "/api/loads/{id}/picks/{pick_id}/unpick",
    params(
        ("id" = i64, Path, description = "Id of the load"),
        ("pick_id" = i64, Path, description = "Id of the pick"),
    ),
    request_body = UnpickDto,
    responses(
        (status = 200, body = Pick, description = "The pick, now CANCELLED, its stock stored"),
        (status = 400, description = "The pick isn't picked, the load has shipped, or the stock can't go there"),
        (status = 403, description = "The caller may not manage operations"),
        (status = 404, description = "No such pick on the load, or no such location"),
        (status = 409, description = "The pick is packed in a carton, or held stock must go to quarantine"),
    ),
)]
#[put("/loads/{id}/picks/{pick_id}/unpick")]
pub async fn put_unpick(
    path: web::Path<(i64, i64)>,
    web::Json(body): web::Json<UnpickDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageOperations)?;
    let (load_id, pick_id) = path.into_inner();
    let pick = unpick(load_id, pick_id, &body.to_storage_scan_code, &user, &app_state).await?;
    info!("User {} put back pick {pick_id} ({} of {}) from load {load_id} in {}", user.user_id, pick.qty, pick.sku, body.to_storage_scan_code.trim());
    Ok(HttpResponse::Ok().json(pick))
}

/// Cancel a pending pick
///
/// Releases the stock; allocating again picks it up from the best lot available then. Admin only.
#[utoipa::path(
    delete,
    tag = "Shipping",
    path = "/api/loads/{id}/picks/{pick_id}",
    params(
        ("id" = i64, Path, description = "Id of the load"),
        ("pick_id" = i64, Path, description = "Id of the pick"),
    ),
    responses(
        (status = 200, body = CreateResponseDto, description = "The pick is cancelled"),
        (status = 400, description = "The pick isn't pending"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such pick on the load"),
    ),
)]
#[delete("/loads/{id}/picks/{pick_id}")]
pub async fn delete_pick(path: web::Path<(i64, i64)>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageOperations)?;
    let (load_id, pick_id) = path.into_inner();
    cancel_pick(load_id, pick_id, &user, &app_state).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: pick_id, message: "Cancelled".to_string() }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_load_lines)
        .service(get_load_picks)
        .service(post_allocate_picks)
        .service(put_confirm_pick)
        .service(put_unpick)
        .service(delete_pick);
}
