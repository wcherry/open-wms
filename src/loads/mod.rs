mod dto;
mod domain;
mod helper;
mod service;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError, has_admin_role, has_admin_or_worker_role};
use crate::dto::CreateResponseDto;
use actix_web::{get, post, put, web, HttpResponse, Error};
use log::info;

pub use dto::*;
pub use domain::*;
use service::*;
#[cfg(test)]
pub(crate) use service::{build_schedule_for_loads, compute_storage_location_for_scaned_item};
use helper::*;

///
/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Load",
    path = "/api/loads",    
    responses(
        (status = 200, description = "Successfully returned all loads")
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

///
/// Create a new load
/// User must have admin role
#[utoipa::path(
    post,
    tag = "Load",
    path = "/api/loads",
    request_body = CreateLoadDto,
    responses(
        (status = 200, description = "Successfully created a load")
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
    has_admin_role(&auth)?;
    let (id, dock_id) = save_load(&auth, body, &app_state)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateLoadResponseDto {
        id,
        dock_id,
        message: String::from("Created new load"),
    }))
}

#[utoipa::path(
    put,
    tag = "Load",
    path = "/api/loads/{id}/scan/{scan_code}",
    responses(
        (status = 200, description = "Successfully scanned a pallet")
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
    has_admin_or_worker_role(&auth, &app_state.pool).await?;
    let (load_id, scan_code): (i64, String) = path.into_inner();
    let pallet = find_pallet_by_load_id_and_scan_code(load_id, scan_code, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;    
    let lots = find_lots_for_pallet(pallet.id.unwrap(), &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    
    let pallet = PalletDto {
        id: pallet.id,
        scan_code: pallet.scan_code,
        lots: lots.into_iter().map(|lot| LotDto::from(&lot)).collect(),
        warehouse_id: pallet.warehouse_id,
        load_id: pallet.load_id,
    };
    return Ok(HttpResponse::Ok().json(pallet));
}

#[utoipa::path(
    put,
    tag = "Load",
    path = "/api/loads/{load_id}/receive/{pallet_id}",
    params(
        ("load_id" = i64, Path, description = "Id of the load"),
        ("pallet_id" = i64, Path, description = "Id of a pallet on the load"),
    ),
    responses(
        (status = 200, body = CreateResponseDto, description = "The pallet's lots are marked RECEIVED; returns the pallet id"),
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
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_or_worker_role(&user, &app_state.pool).await?;
    let (load_id, pallet_id) = path.into_inner();
    let received = receive_pallet_for_load(load_id, pallet_id, user.user_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("Pallet {pallet_id} on load {load_id}")))?;
    info!("User {} received pallet {} on load {} ({} lots)", user.user_id, pallet_id, load_id, received);

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id: pallet_id,
        message: format!("Received {received} lots"),
    }))
}

#[utoipa::path(
    get,
    tag = "Load",
    path = "/api/loads/{load_id}/pallets",
    responses(
        (status = 200, description = "Successfully got all pallets")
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
    let lots = find_lots_for_pallets(pallets.iter().map(|pallet| pallet.id.unwrap()).collect(), &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    let pallets:Vec<PalletDto> = pallets.into_iter().map(|pallet| PalletDto::from(&pallet).add_lots(filter_lots_by_pallet_id(pallet.id.unwrap_or_default(), &lots))).collect();
    
    Ok(HttpResponse::Ok().json(pallets))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_loads)
        .service(create_load)
        .service(put_load_receive_pallet)
        .service(get_all_pallets_for_load)
        .service(scan_pallet_for_load);
}
