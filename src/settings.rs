use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{shift_time_min, AppState, DbError, FlowError, ServiceError};
use crate::model::Setting;
use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar};
use utoipa::ToSchema;

/// Settings whose value is a whole number of minutes, days or attempts.
const NUMBER_SETTINGS: [&str; 26] = [
    "push_max_attempts",
    "archive_run_hour",
    "oidc_discovery_cache_minutes",
    "access_token_minutes",
    "refresh_web_hours",
    "kpi_cache_seconds",
    "report_attachment_max_mb",
    "reporting_requests_per_minute",
    "return_disposition_overdue_hours",
    "transfer_overdue_grace_hours",
    "pick_from_reserve_threshold",
    "adjustment_approval_units",
    "qc_overdue_hours",
    "adjustment_approval_value",
    "cross_dock_window_hours",
    "cross_dock_stale_hours",
    "carton_fill_pct",
    "pack_weight_tolerance_pct",
    "webhook_max_attempts",
    "empty_load_warning_hours",
    "best_by_date_warning_days",
    "max_failed_login_attempts",
    "max_failed_pin_attempts_per_device",
    "failed_login_window_min",
    "login_lockout_min",
    "max_early_clock_in_min",
];

/// Settings that are true or false without the `_enabled` suffix (Group C, design.md §18).
const BOOL_SETTINGS: [&str; 3] = ["returns_allow_over_receipt", "returns_auto_close", "recall_auto_rma"];

/// A setting to save: global (`warehouseId` 0) or a warehouse's override.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettingDto {
    #[serde(default)]
    pub warehouse_id: i64,
    pub name: String,
    pub value: String,
}

/// Checks a setting's name and value. Known settings must have a value of the right kind: a
/// whole number for counts and durations (`*_min`, `*_days`, ...), `HH:MM` for shift times.
/// A BCP 47 locale of the simple kind: a language, optionally a region (`en`, `en-US`, `pt-BR`).
fn is_locale(value: &str) -> bool {
    let mut parts = value.split('-');
    let lang = parts.next().unwrap_or_default();
    let region = parts.next();
    parts.next().is_none()
        && (2..=3).contains(&lang.len())
        && lang.chars().all(|c| c.is_ascii_lowercase())
        && region.is_none_or(|r| r.len() == 2 && r.chars().all(|c| c.is_ascii_uppercase()))
}

pub fn validate_setting(name: &str, value: &str) -> Result<(), String> {
    let valid_name = !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !valid_name {
        return Err(format!("Setting names are lower_snake_case, up to 64 characters: {name:?}"));
    }
    if value.chars().count() > 256 {
        return Err("Setting values are at most 256 characters".to_string());
    }
    let is_number = NUMBER_SETTINGS.contains(&name) || name.ends_with("_min") || name.ends_with("_days");
    if is_number && value.parse::<u32>().is_err() {
        return Err(format!("{name} must be a whole number of 0 or more"));
    }
    if (name.ends_with("_enabled") || BOOL_SETTINGS.contains(&name)) && value != "true" && value != "false" {
        return Err(format!("{name} must be true or false"));
    }
    if name == "parcel_weight_unit" && !["LB", "OZ", "KG", "G"].contains(&value) {
        return Err("parcel_weight_unit must be LB, OZ, KG or G: the unit carton weights are in".to_string());
    }
    if name == "parcel_length_unit" && !["IN", "CM"].contains(&value) {
        return Err("parcel_length_unit must be IN or CM: the unit carton sizes are in".to_string());
    }
    if name == "costing_method" && !crate::costing::METHODS.contains(&value) {
        return Err("costing_method must be STANDARD, FIFO or AVERAGE".to_string());
    }
    if name == "gs1_company_prefix" && !((7..=10).contains(&value.len()) && value.chars().all(|c| c.is_ascii_digit())) {
        return Err("gs1_company_prefix must be your GS1 company prefix: 7 to 10 digits".to_string());
    }
    if name.starts_with("shift_") && name.ends_with("_time") && shift_time_min(value).is_none() {
        return Err(format!("{name} must be a time of day, HH:MM (24:00 is the end of the day)"));
    }
    if name == "time_zone" && value.parse::<chrono_tz::Tz>().is_err() {
        return Err(format!("time_zone must be an IANA time zone such as America/Chicago or Europe/London, not {value:?}"));
    }
    if name == "country_code" && !is_locale(value) {
        return Err(format!("country_code must be a locale such as en-US or de-DE, not {value:?}"));
    }
    Ok(())
}

pub async fn find_settings(app_state: &AppState) -> Result<Vec<Setting>, DbError> {
    let settings = query_as("SELECT * FROM settings ORDER BY warehouse_id, name")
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
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageSettings)?;
    let count = app_state
        .reload_settings()
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    info!("User {} reloaded {} settings", auth.user_id, count);
    Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "success", "settings": count })))
}

/// What a rules run did.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RulesRunResult {
    /// Settings reloaded before the run
    pub settings: usize,
    /// Open exceptions after the run
    pub open_exceptions: i64,
    pub duration_ms: i64,
}

///
/// Run the rules engine now: reload the settings, run one pass of the rules and the daily jobs
/// that are due, instead of waiting for the next timed run. Needs ManageSettings.
///
#[utoipa::path(
    post,
    tag = "Settings",
    path = "/api/rules/run",
    responses(
        (status = 200, description = "The rules ran", body = RulesRunResult),
        (status = 403, description = "The caller may not manage settings"),
    ),
)]
#[post("/rules/run")]
pub async fn post_run_rules(
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageSettings)?;
    let started = std::time::Instant::now();
    let settings = app_state
        .reload_settings()
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    crate::rules::RulesEngine { app_state: app_state.get_ref().clone() }.run_perodic_rules().await;
    let open_exceptions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM exceptions WHERE status <> 'RESOLVED' AND active")
        .fetch_one(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    info!("User {} ran the rules", auth.user_id);
    Ok(HttpResponse::Ok().json(RulesRunResult { settings, open_exceptions, duration_ms: started.elapsed().as_millis() as i64 }))
}

///
/// Save a setting, global or for one warehouse, and reload the settings. Admin only.
///
#[utoipa::path(
    put,
    tag = "Settings",
    path = "/api/settings",
    request_body = SettingDto,
    responses(
        (status = 200, description = "The setting was saved and the settings reloaded"),
        (status = 400, description = "Bad name or value, or unknown warehouse"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[put("/settings")]
pub async fn put_setting(
    web::Json(body): web::Json<SettingDto>,
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageSettings)?;
    let name = body.name.trim();
    let value = body.value.trim();
    validate_setting(name, value).map_err(ServiceError::BadRequest)?;
    if body.warehouse_id != 0 {
        let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)")
            .bind(body.warehouse_id)
            .fetch_one(&app_state.pool)
            .await
            .map_err(FlowError::from)?;
        if !exists {
            return Err(ServiceError::BadRequest(format!("Unknown warehouse {}", body.warehouse_id)).into());
        }
    }
    query("INSERT INTO settings (warehouse_id, name, value, created_by, updated_by) VALUES (?, ?, ?, ?, ?)
        ON CONFLICT(warehouse_id, name) DO UPDATE SET value = excluded.value, active = true,
            updated_by = excluded.updated_by, updated_at = CURRENT_TIMESTAMP")
        .bind(body.warehouse_id)
        .bind(name)
        .bind(value)
        .bind(auth.user_id)
        .bind(auth.user_id)
        .execute(&app_state.pool)
        .await
        .map_err(FlowError::from)?;
    app_state.reload_settings().await.map_err(FlowError::from)?;
    info!("User {} set {} = {:?} for warehouse {}", auth.user_id, name, value, body.warehouse_id);
    Ok(HttpResponse::Ok().json(serde_json::json!({ "warehouseId": body.warehouse_id, "name": name, "value": value })))
}

///
/// Remove a warehouse's override of a setting, so the global value applies again. Admin only.
///
#[utoipa::path(
    delete,
    tag = "Settings",
    path = "/api/settings/{warehouse_id}/{name}",
    params(
        ("warehouse_id" = i64, Path, description = "Id of the warehouse (not 0: global settings can't be removed)"),
        ("name" = String, Path, description = "The setting's name"),
    ),
    responses(
        (status = 200, description = "The override was removed and the settings reloaded"),
        (status = 400, description = "Global settings can't be removed"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "The warehouse doesn't override that setting"),
    ),
)]
#[delete("/settings/{warehouse_id}/{name}")]
pub async fn delete_setting(
    path: web::Path<(i64, String)>,
    app_state: web::Data<AppState>,
    auth: AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageSettings)?;
    let (warehouse_id, name) = path.into_inner();
    if warehouse_id == 0 {
        return Err(ServiceError::BadRequest("Global settings can't be removed; change the value instead".to_string()).into());
    }
    let result = query("DELETE FROM settings WHERE warehouse_id = ? AND name = ?")
        .bind(warehouse_id)
        .bind(&name)
        .execute(&app_state.pool)
        .await
        .map_err(FlowError::from)?;
    if result.rows_affected() == 0 {
        return Err(ServiceError::NotFound(format!("Setting {name} for warehouse {warehouse_id}")).into());
    }
    app_state.reload_settings().await.map_err(FlowError::from)?;
    info!("User {} removed warehouse {}'s override of {}", auth.user_id, warehouse_id, name);
    Ok(HttpResponse::Ok().json(serde_json::json!({ "warehouseId": warehouse_id, "name": name })))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_settings)
        .service(get_all_settings_group_by_warehouse)
        .service(post_reload_settings)
        .service(post_run_rules)
        .service(put_setting)
        .service(delete_setting);
}

#[cfg(test)]
mod tests {
    use super::validate_setting;

    #[test]
    fn settings_are_checked_by_kind() {
        assert!(validate_setting("pallet_unload_time_min", "12").is_ok());
        assert!(validate_setting("pallet_unload_time_min", "soon").is_err());
        assert!(validate_setting("shift_1_start_time", "07:30").is_ok());
        assert!(validate_setting("shift_1_start_time", "7.30").is_err());
        assert!(validate_setting("default_storage_region", "Produce").is_ok());
        assert!(validate_setting("Bad Name", "x").is_err());
    }
}
