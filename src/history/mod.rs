//! Audit history (agent_docs/design.md §14.7): every version of a pallet, lot or load, written
//! by the triggers in migration 0007, with who made each change.

use actix_web::{get, web, Error, HttpResponse};
use serde::Serialize;
use sqlx::{query_as, FromRow};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError};

/// One version of a record.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub version_id: i64,
    /// INSERT, UPDATE or DELETE
    pub operation: String,
    pub version_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Who made the change (`updated_by`); 0 = the system
    pub changed_by: Option<i64>,
    pub changed_by_name: Option<String>,
    /// The record's columns after the change (before it, for a delete)
    pub status: Option<String>,
    pub warehouse_id: Option<i64>,
    pub detail: Option<String>,
}

const OPERATION: &str = "CASE h.version_op WHEN 1 THEN 'INSERT' WHEN 2 THEN 'UPDATE' ELSE 'DELETE' END";
const CHANGED_BY: &str = "LEFT JOIN users u ON u.id = h.updated_by";

/// The history of a pallet, lot or load
#[utoipa::path(
    get,
    tag = "History",
    path = "/api/history/{entity}/{id}",
    params(
        ("entity" = String, Path, description = "pallets, lots, loads or orders"),
        ("id" = i64, Path, description = "Id of the record"),
        ("includeArchive" = Option<bool>, Query, description = "Also versions moved to the archive (design.md §24.3); needs MANAGE_SETTINGS, and is slower"),
    ),
    responses(
        (status = 200, body = Vec<HistoryEntry>, description = "Oldest first; `detail` summarises the other columns"),
        (status = 400, description = "Unknown entity"),
        (status = 403, description = "includeArchive without MANAGE_SETTINGS"),
    ),
)]
#[get("/history/{entity}/{id}")]
pub async fn get_history(
    path: web::Path<(String, i64)>,
    web::Query(query): web::Query<std::collections::HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let (entity, id) = path.into_inner();
    let include_archive = query.get("includeArchive").is_some_and(|v| v == "true");
    if include_archive {
        crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageSettings)?;
    }
    let select = match entity.as_str() {
        "pallets" => format!(
            "SELECT h.version_id, {OPERATION} AS operation, h.version_at, h.updated_by AS changed_by,
                CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS changed_by_name,
                CASE WHEN h.active THEN 'ACTIVE' ELSE 'INACTIVE' END AS status, h.warehouse_id,
                'scan code ' || COALESCE(h.scan_code, '-') || ', load ' || COALESCE(h.load_id, '-') AS detail
             FROM {{table}} h {CHANGED_BY} WHERE h.id = ? ORDER BY h.version_id"
        ),
        "lots" => format!(
            "SELECT h.version_id, {OPERATION} AS operation, h.version_at, h.updated_by AS changed_by,
                CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS changed_by_name,
                h.status, h.warehouse_id,
                h.item_qty || ' × ' || h.sku || ', pallet ' || COALESCE(h.pallet_id, '-') || ', location ' || COALESCE(h.storage_id, '-') AS detail
             FROM {{table}} h {CHANGED_BY} WHERE h.id = ? ORDER BY h.version_id"
        ),
        "loads" => format!(
            "SELECT h.version_id, {OPERATION} AS operation, h.version_at, h.updated_by AS changed_by,
                CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS changed_by_name,
                h.status, h.warehouse_id,
                'dock ' || COALESCE(h.dock_id, '-') || ', expected ' || COALESCE(h.expected_delivery, '-')
                    || COALESCE(', arrived ' || h.actual_delivery, '') || COALESCE(', completed ' || h.completed_at, '') AS detail
             FROM {{table}} h {CHANGED_BY} WHERE h.id = ? ORDER BY h.version_id"
        ),
        "orders" => format!(
            "SELECT h.version_id, {OPERATION} AS operation, h.version_at, h.updated_by AS changed_by,
                CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS changed_by_name,
                h.status, h.warehouse_id,
                'order ' || h.order_number || ', priority ' || h.priority || COALESCE(', ship by ' || h.requested_ship_date, '')
                    || COALESCE(', hold: ' || h.hold_reason, '') AS detail
             FROM {{table}} h {CHANGED_BY} WHERE h.id = ? ORDER BY h.version_id"
        ),
        other => return Err(FlowError::Invalid(format!("Unknown entity {other}; use pallets, lots, loads or orders")).into()),
    };
    let table = format!("{entity}_history");
    let mut entries: Vec<HistoryEntry> = query_as(sqlx::AssertSqlSafe(select.replace("{table}", &table))).bind(id).fetch_all(&app_state.pool).await.map_err(FlowError::from)?;
    if include_archive {
        let archived: Vec<HistoryEntry> = crate::retention::read_archive(&app_state, &table, &select, &[crate::retention::Bind::Int(id)])
            .await
            .map_err(|e| crate::common::ServiceError::InternalServerError(e))?;
        entries.extend(archived);
        entries.sort_by_key(|e| e.version_id);
    }
    Ok(HttpResponse::Ok().json(entries))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_history);
}
