mod dto;
mod domain;
mod service;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError, has_admin_role};
use crate::dto::CreateResponseDto;
use actix_web::{get, post, put, web, HttpResponse, Error};
use log::info;

pub use dto::*;
pub use domain::*;
use service::*;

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

#[utoipa::path(
    post,
    tag = "Load",
    path = "/api/load",
    request_body = CreateLoadDto,
    responses(
        (status = 200, description = "Successfully created a load")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/load")]
pub async fn create_load(
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
    web::Json(body): web::Json<CreateLoadDto>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let id = save_load(&auth, body, &app_state)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id,
        message: String::from("Created new load"),
    }))
}

#[utoipa::path(
    put,
    tag = "Load",
    path = "/api/load/{id}/scan/{scan_code}",
    responses(
        (status = 200, description = "Successfully scanned a pallet")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[put("/load/{id}/scan/{scan_code}")]
pub async fn scan_pallet_for_load(
    path: web::Path<(u64, String)> ,
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let (load_id, scan_code): (u64, String) = path.into_inner();
    let pallet = find_pallet_by_load_id_and_scan_code(load_id, scan_code, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;    
    let lots = find_lots_for_pallet(pallet.id.unwrap(), &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    
    let pallet = PalletDto {
        id: pallet.id,
        scan_code: pallet.scan_code,
        lots: lots.into_iter().map(|lot| LotDto::from(lot)).collect(),
        warehouse_id: pallet.warehouse_id,
        load_id: pallet.load_id,
    };
    return Ok(HttpResponse::Ok().json(pallet));
}
