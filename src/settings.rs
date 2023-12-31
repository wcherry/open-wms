use crate::auth::jwt_auth;
use crate::common::{AppState, DbError, ServiceError};
use crate::model::Setting;
use actix_web::{get, web, Error, HttpResponse};
use log::info;
use sqlx::query_as;

// pub async fn add_to_inventory(lot: &Lot, conn: &mut MySqlConnection) -> Result<u64, DbError> {
//     let result = query(
//         "INSERT INTO lots 
//         (warehouse_id,sku,item_best_by_date,item_qty,scan_code,pallet_id,shelf_id) 
//         VALUES (?,?,?,?,?,?,?)",
//     )
//     .bind(lot.warehouse_id)
//     .bind(lot.sku.clone())
//     .bind(lot.item_best_by_date)
//     .bind(lot.item_qty)
//     .bind(lot.scan_code.clone())
//     .bind(lot.pallet_id)
//     .bind(lot.shelf_id)
//     .execute(conn)
//     .await?;

//     Ok(result.last_insert_id())
// }

pub async fn find_settings(app_state: &AppState) -> Result<Vec<Setting>, DbError> {
    let settings = query_as("SELECT * FROM settings")
            .fetch_all(&app_state.pool).await?;
    Ok(settings)
}

///
/// Get all settings
///
#[utoipa::path(
    get,
    tag = "Settings",
    path = "/api/settings",    
    responses(
        (status = 200, description = "Successfully returned all settings")
    ),
)]
#[get("/settings")]
pub async fn get_all_settings(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let settings = find_settings(&app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} settings", settings.len());
    Ok(HttpResponse::Ok().json(settings))
}
