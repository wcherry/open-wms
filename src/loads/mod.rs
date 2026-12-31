mod dto;
mod domain;
mod helper;
mod service;
pub mod status;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError};
use crate::dto::CreateResponseDto;
use actix_web::{get, post, put, web, HttpResponse, Error};
use log::info;

pub use dto::*;
pub use domain::*;
pub use service::{announce_new_load, change_load_status, save_load, save_load_in, SavedLoad, find_all_pallets_for_load, find_load, find_lots_for_pallet, find_lots_for_pallets, insert_pallet, pallet_minutes, dock_minutes, pallet_scan_code_in_use, LOAD_COLUMNS};
use service::*;
use helper::*;

///
/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Load",
    path = "/api/loads",
    responses(
        (status = 200, description = "Every active load, earliest expected first, with its next possible statuses")
    ),
)]
#[get("/loads")]
pub async fn get_all_loads(
    app_state: web::Data<AppState>,
    _jwt: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let all_loads = find_all_loads(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} loads", all_loads.len());
    Ok(HttpResponse::Ok().json(all_loads))
}

/// Get one load
#[utoipa::path(
    get,
    tag = "Load",
    path = "/api/loads/{id}",
    params(("id" = i64, Path, description = "Id of the load")),
    responses(
        (status = 200, description = "The load, with its next possible statuses"),
        (status = 404, description = "No such load"),
    ),
)]
#[get("/loads/{id:[0-9]+}")]
pub async fn get_load(
    path: web::Path<i64>,
    app_state: web::Data<AppState>,
    _jwt: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let mut conn = app_state.pool.acquire().await.map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    let load = find_load(path.into_inner(), &mut conn).await?;
    Ok(HttpResponse::Ok().json(load))
}

///
/// Create a new load
/// User must have admin role. A receiving load lists its pallets and their lots; a shipping
/// load lists lines (SKU and quantity) and gets its pallets by picking. New loads are SCHEDULED.
#[utoipa::path(
    post,
    tag = "Load",
    path = "/api/loads",
    request_body = CreateLoadDto,
    responses(
        (status = 200, body = CreateLoadResponseDto, description = "Successfully created a load"),
        (status = 400, description = "Unknown warehouse or SKUs, a bad load type, or bad pallets or lines"),
        (status = 409, description = "A pallet scan code is already in use"),
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/loads")]
pub async fn create_load(
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
    web::Json(body): web::Json<CreateLoadDto>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageOperations)?;
    let (id, dock_id) = save_load(&auth, body, &app_state).await?;

    Ok(HttpResponse::Ok().json(CreateLoadResponseDto {
        id,
        dock_id,
        message: String::from("Created new load"),
    }))
}

/// Move a load to another status
///
/// RECEIVING loads go SCHEDULED → IN_TRANSIT → AT_DOCK → UNLOADING → COMPLETED and SHIPPING
/// loads SCHEDULED → PICKING → AT_DOCK → LOADING → COMPLETED. Loads move forward only (steps
/// may be skipped), and any open load can be CANCELLED. Admins and workers.
#[utoipa::path(
    put,
    tag = "Load",
    path = "/api/loads/{id}/status",
    params(("id" = i64, Path, description = "Id of the load")),
    request_body = LoadStatusDto,
    responses(
        (status = 200, description = "The updated load"),
        (status = 400, description = "Unknown status, a move the lifecycle doesn't allow, or a load that isn't ready to complete"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "No such load"),
    ),
)]
#[put("/loads/{id}/status")]
pub async fn put_load_status(
    path: web::Path<i64>,
    web::Json(body): web::Json<LoadStatusDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let load_id = path.into_inner();
    let load = change_load_status(load_id, &body.status, &user, &app_state).await?;
    info!("User {} moved load {} to {}", user.user_id, load_id, load.status);
    crate::integrations::load_status_changed(&app_state, &load);
    Ok(HttpResponse::Ok().json(load))
}

#[utoipa::path(
    put,
    tag = "Load",
    path = "/api/loads/{id}/scan/{scan_code}",
    params(
        ("id" = i64, Path, description = "Id of the load"),
        ("scan_code" = String, Path, description = "The pallet's scan code"),
    ),
    responses(
        (status = 200, body = PalletDto, description = "The pallet and its lots"),
        (status = 404, description = "No pallet with that scan code on the load"),
    ),
    security(
        ("api_key" = [])
    ),
)]
#[put("/loads/{id}/scan/{scan_code}")]
pub async fn scan_pallet_for_load(
    path: web::Path<(i64, String)> ,
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&auth, &app_state.pool).await?;
    let (load_id, scan_code): (i64, String) = path.into_inner();
    let pallet = find_pallet_by_load_id_and_scan_code(load_id, scan_code, &app_state.pool).await?;
    let lots = find_lots_for_pallet(pallet.id.unwrap_or_default(), &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    let pallet = PalletDto::from(&pallet).add_lots(lots.iter().map(LotDto::from).collect());
    Ok(HttpResponse::Ok().json(pallet))
}

#[utoipa::path(
    put,
    tag = "Load",
    path = "/api/loads/{load_id}/receive/{pallet_id}",
    params(
        ("load_id" = i64, Path, description = "Id of the load"),
        ("pallet_id" = i64, Path, description = "Id of a pallet on the load"),
    ),
    request_body(content = Option<crate::receipts::service::ReceiveDto>, description = "Optional counts (design.md §19.2): lots left out are received as expected"),
    responses(
        (status = 200, body = CreateResponseDto, description = "The pallet's incoming lots are marked RECEIVED, at the counted quantities; damaged units are split onto lots on a DAMAGE hold. Returns the pallet id. The load becomes UNLOADING."),
        (status = 400, description = "The load isn't an open receiving load, or a count is wrong: over the allowance, damage without a reason, or the wrong serials"),
        (status = 403, description = "The caller is neither an admin nor a worker"),
        (status = 404, description = "The pallet isn't on that load"),
    ),
    security(
        ("api_key" = [])
    ),
)]

#[put("/loads/{load_id}/receive/{pallet_id}")]
pub async fn put_load_receive_pallet(
    path: web::Path<(i64, i64)> ,
    body: Option<web::Json<crate::receipts::service::ReceiveDto>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app_state.pool).await?;
    let (load_id, pallet_id) = path.into_inner();
    let counts = body.and_then(|b| b.into_inner().lots).unwrap_or_default();
    let receipt = receive_pallet_for_load(&app_state, load_id, pallet_id, &counts, user.user_id).await?;
    let (received, holds, transfer) = (receipt.lots, receipt.holds, receipt.transfer);
    crate::receipts::service::raise_damaged(&app_state, &receipt.damaged, user.user_id).await?;
    if let Some(transfer) = transfer {
        crate::integrations::emit(&app_state, crate::integrations::event::TRANSFER_RECEIVED, serde_json::json!({ "transferId": transfer, "receivingLoadId": load_id }));
    }
    for hold in holds {
        crate::quality::service::after_placed(&app_state, hold).await?;
    }
    info!("User {} received pallet {} on load {} ({} lots)", user.user_id, pallet_id, load_id, received);
    if received > 0 {
        crate::integrations::emit(&app_state, crate::integrations::event::PALLET_RECEIVED,
            serde_json::json!({ "loadId": load_id, "palletId": pallet_id, "lotsReceived": received }));
    }

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id: pallet_id,
        message: format!("Received {received} lots"),
    }))
}

#[utoipa::path(
    get,
    tag = "Load",
    path = "/api/loads/{load_id}/pallets",
    params(("load_id" = i64, Path, description = "Id of the load")),
    responses(
        (status = 200, body = Vec<PalletDto>, description = "The load's pallets with their lots")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[get("/loads/{load_id}/pallets")]
pub async fn get_all_pallets_for_load(
    path: web::Path<i64> ,
    _user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let load_id= path.into_inner();
    let pallets = find_all_pallets_for_load(load_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    let lots = find_lots_for_pallets(pallets.iter().filter_map(|pallet| pallet.id).collect(), &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    let pallets:Vec<PalletDto> = pallets.into_iter().map(|pallet| PalletDto::from(&pallet).add_lots(filter_lots_by_pallet_id(pallet.id.unwrap_or_default(), &lots))).collect();

    Ok(HttpResponse::Ok().json(pallets))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_loads)
        .service(get_load)
        .service(create_load)
        .service(put_load_status)
        .service(put_load_receive_pallet)
        .service(get_all_pallets_for_load)
        .service(scan_pallet_for_load);
}
