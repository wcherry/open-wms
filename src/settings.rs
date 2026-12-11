use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{has_admin_role, AppState, DbError, ServiceError};
use crate::model::Setting;
use actix_web::{get, post, web, Error, HttpResponse};
use log::info;
use sqlx::query_as;

// pub async fn add_to_inventory(lot: &Lot, conn: &mut MySqlConnection) -> Result<u64, DbError> {
//     let result = query(
//         "INSERT INTO lots 
//         (warehouse_id,sku,item_best_by_date,item_qty,scan_code,pallet_id,storage_id) 
//         VALUES (?,?,?,?,?,?,?)",
//     )
//     .bind(lot.warehouse_id)
//     .bind(lot.sku.clone())
//     .bind(lot.item_best_by_date)
//     .bind(lot.item_qty)
//     .bind(lot.scan_code.clone())
//     .bind(lot.pallet_id)
//     .bind(lot.storage_id)
//     .execute(conn)
//     .await?;

//     Ok(result.last_insert_id())
// }

pub async fn find_settings(app_state: &AppState) -> Result<Vec<Setting>, DbError> {
    let settings = query_as("SELECT * FROM settings ORDER BY warehouse_id")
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
    _jwt: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let settings = find_settings(&app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} settings", settings.len());
    Ok(HttpResponse::Ok().json(settings))
}

///
/// Get all settings for a warehouse
///
#[utoipa::path(
    get,
    tag = "Settings",
    path = "/api/settings/warehouse",    
    responses(
        (status = 200, description = "Successfully returned all settings")
    ),
)]

#[get("/settings/warehouse")]
pub async fn get_all_settings_group_by_warehouse(
    app_state: web::Data<AppState>,
    _jwt: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let settings = find_settings(&app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    let mut map: HashMap<i64, HashMap<String, String>> = HashMap::new();
    for setting in settings {
        let warehouse_id = setting.warehouse_id;
        let warehouse_settings = map.get_mut(&warehouse_id);
        if warehouse_settings.is_none() {
            let mut sub_map: HashMap<String, String> = HashMap::new();
            sub_map.insert(setting.name, setting.value);
            map.insert(warehouse_id, sub_map);
        } else {
            let sub_map: &mut HashMap<String, String> = warehouse_settings.unwrap();
            sub_map.insert(setting.name, setting.value);
        }
    }

    // info!("Returning {} settings", settings.len());
    Ok(HttpResponse::Ok().json(map))
}

///
/// Reload the settings cache from the database. Admin only.
///
#[utoipa::path(
    post,
    tag = "Settings",
    path = "/api/settings/reload",
    responses(
        (status = 200, description = "Settings reloaded; returns how many were loaded"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[post("/settings/reload")]
pub async fn post_reload_settings(
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let count = app_state
        .reload_settings()
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    info!("User {} reloaded {} settings", auth.user_id, count);
    Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "success", "settings": count })))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_settings)
        .service(get_all_settings_group_by_warehouse)
        .service(post_reload_settings);
}
