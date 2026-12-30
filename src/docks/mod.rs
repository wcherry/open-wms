//! Docks and the warehouse floor map (agent_docs/design.md §13).
//!
//! Docks are soft-deleted (`active = false`) so loads that used them keep their history; a
//! dock with an open load can't be removed. The layout is the warehouse's size in inches; storage
//! spaces and docks with a map position are drawn on it.

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::dto::CreateResponseDto;
use crate::storage::validate_map_position;

/// A dock, with how many open loads use it.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockView {
    pub id: i64,
    pub name: String,
    pub warehouse_id: i64,
    pub map_x: Option<i64>,
    pub map_y: Option<i64>,
    pub map_width: Option<i64>,
    pub map_height: Option<i64>,
    /// Loads assigned to the dock that aren't completed or cancelled
    pub open_loads: i64,
    /// INBOUND, OUTBOUND or BOTH (design.md §19.1)
    pub direction: String,
    /// Dock appointments booked or under way
    pub live_appointments: i64,
}

/// A new or changed dock.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockDto {
    /// Up to 12 characters, unique in the warehouse
    pub name: String,
    pub map_x: Option<i64>,
    pub map_y: Option<i64>,
    pub map_width: Option<i64>,
    pub map_height: Option<i64>,
}

/// The size of a warehouse's floor map.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSizeDto {
    /// In inches
    pub layout_width: i64,
    /// In inches
    pub layout_height: i64,
}

/// A storage space as drawn on the map.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapStorage {
    pub id: i64,
    pub name: String,
    pub storage_region: Option<String>,
    pub space_type: Option<String>,
    pub scan_code: String,
    pub temperature: Option<f64>,
    pub capacity: i64,
    /// Pallets stored in it now
    pub occupied: i64,
    pub map_x: Option<i64>,
    pub map_y: Option<i64>,
    pub map_width: Option<i64>,
    pub map_height: Option<i64>,
    /// The layout object it was generated from, if any (design.md §25)
    pub layout_object_key: Option<String>,
}

/// A warehouse's floor map: its size, and every storage space and dock (placed or not).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WarehouseLayout {
    pub warehouse_id: i64,
    /// `None` until the layout size is set
    pub layout_width: Option<i64>,
    pub layout_height: Option<i64>,
    /// The published layout version the size comes from
    pub layout_version_id: Option<i64>,
    pub storage: Vec<MapStorage>,
    pub docks: Vec<DockView>,
}

const DOCK_SELECT: &str = "SELECT d.id, d.name, d.warehouse_id, d.map_x, d.map_y, d.map_width, d.map_height,
        (SELECT COUNT(*) FROM loads l WHERE l.dock_id = d.id AND l.active AND l.status NOT IN ('COMPLETED', 'CANCELLED')) AS open_loads,
        d.direction,
        (SELECT COUNT(*) FROM dock_appointments a WHERE a.dock_id = d.id AND a.status IN ('BOOKED', 'ARRIVED', 'AT_DOCK')) AS live_appointments
    FROM docks d";

async fn find_docks(warehouse_id: i64, pool: &SqlitePool) -> Result<Vec<DockView>, sqlx::Error> {
    query_as(sqlx::AssertSqlSafe(format!("{DOCK_SELECT} WHERE d.warehouse_id = ? AND d.active ORDER BY d.id")))
        .bind(warehouse_id)
        .fetch_all(pool)
        .await
}

async fn require_warehouse(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<()> {
    let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)")
        .bind(warehouse_id)
        .fetch_one(pool)
        .await?;
    if exists { Ok(()) } else { Err(FlowError::NotFound(format!("Warehouse {warehouse_id}"))) }
}

/// Checks a dock's name and position, and that no other active dock in the warehouse has its name.
async fn validate_dock(warehouse_id: i64, dock_id: Option<i64>, dock: &DockDto, pool: &SqlitePool) -> FlowResult<String> {
    let name = dock.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 12 {
        return Err(FlowError::Invalid("A dock name is 1 to 12 characters".to_string()));
    }
    validate_map_position(dock.map_x, dock.map_y, dock.map_width, dock.map_height).map_err(FlowError::Invalid)?;
    let taken: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM docks WHERE warehouse_id = ? AND name = ? AND active AND id IS NOT ?)")
        .bind(warehouse_id)
        .bind(&name)
        .bind(dock_id)
        .fetch_one(pool)
        .await?;
    if taken {
        return Err(FlowError::Conflict(format!("Warehouse {warehouse_id} already has a dock named {name}")));
    }
    Ok(name)
}

/// Docks in a warehouse
#[utoipa::path(
    get,
    tag = "Docks",
    path = "/api/warehouses/{id}/docks",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    responses((status = 200, body = Vec<DockView>, description = "The warehouse's active docks")),
)]
#[get("/warehouses/{id}/docks")]
pub async fn get_docks(path: web::Path<i64>, _user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let docks = find_docks(path.into_inner(), &app_state.pool).await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(docks))
}

/// Add a dock. Admin only.
#[utoipa::path(
    post,
    tag = "Docks",
    path = "/api/warehouses/{id}/docks",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    request_body = DockDto,
    responses(
        (status = 200, body = CreateResponseDto, description = "The dock was added"),
        (status = 400, description = "Bad name or map position"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such warehouse"),
        (status = 409, description = "The warehouse already has a dock with that name"),
    ),
)]
#[post("/warehouses/{id}/docks")]
pub async fn post_dock(
    path: web::Path<i64>,
    web::Json(body): web::Json<DockDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageSettings)?;
    let warehouse_id = path.into_inner();
    require_warehouse(warehouse_id, &app_state.pool).await?;
    let name = validate_dock(warehouse_id, None, &body, &app_state.pool).await?;
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO docks (name, warehouse_id, map_x, map_y, map_width, map_height, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(&name)
        .bind(warehouse_id)
        .bind(body.map_x)
        .bind(body.map_y)
        .bind(body.map_width)
        .bind(body.map_height)
        .bind(user.user_id)
        .bind(user.user_id)
        .fetch_one(&app_state.pool)
        .await
        .map_err(FlowError::from)?
        ;
    info!("User {} added dock {} ({}) to warehouse {}", user.user_id, id, name, warehouse_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Created new dock".to_string() }))
}

/// Rename or move a dock. Admin only.
#[utoipa::path(
    put,
    tag = "Docks",
    path = "/api/warehouses/{warehouse_id}/docks/{dock_id}",
    params(
        ("warehouse_id" = i64, Path, description = "Id of the warehouse"),
        ("dock_id" = i64, Path, description = "Id of the dock"),
    ),
    request_body = DockDto,
    responses(
        (status = 200, body = CreateResponseDto, description = "The dock was updated"),
        (status = 400, description = "Bad name or map position"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such dock in the warehouse"),
        (status = 409, description = "The warehouse already has a dock with that name"),
    ),
)]
#[put("/warehouses/{warehouse_id}/docks/{dock_id}")]
pub async fn put_dock(
    path: web::Path<(i64, i64)>,
    web::Json(body): web::Json<DockDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageSettings)?;
    let (warehouse_id, dock_id) = path.into_inner();
    let name = validate_dock(warehouse_id, Some(dock_id), &body, &app_state.pool).await?;
    let result = query("UPDATE docks SET name = ?, map_x = ?, map_y = ?, map_width = ?, map_height = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE id = ? AND warehouse_id = ? AND active")
        .bind(&name)
        .bind(body.map_x)
        .bind(body.map_y)
        .bind(body.map_width)
        .bind(body.map_height)
        .bind(user.user_id)
        .bind(dock_id)
        .bind(warehouse_id)
        .execute(&app_state.pool)
        .await
        .map_err(FlowError::from)?;
    if result.rows_affected() == 0 {
        return Err(FlowError::NotFound(format!("Dock {dock_id} in warehouse {warehouse_id}")).into());
    }
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: dock_id, message: "Updated dock".to_string() }))
}

/// Remove a dock. Admin only.
///
/// The dock is deactivated, not deleted, so past loads keep it. A dock with open loads can't be
/// removed: move or finish them first.
#[utoipa::path(
    delete,
    tag = "Docks",
    path = "/api/warehouses/{warehouse_id}/docks/{dock_id}",
    params(
        ("warehouse_id" = i64, Path, description = "Id of the warehouse"),
        ("dock_id" = i64, Path, description = "Id of the dock"),
    ),
    responses(
        (status = 200, body = CreateResponseDto, description = "The dock was removed"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such dock in the warehouse"),
        (status = 409, description = "Open loads use the dock"),
    ),
)]
#[delete("/warehouses/{warehouse_id}/docks/{dock_id}")]
pub async fn delete_dock(path: web::Path<(i64, i64)>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageSettings)?;
    let (warehouse_id, dock_id) = path.into_inner();
    let dock: Option<DockView> = query_as(sqlx::AssertSqlSafe(format!("{DOCK_SELECT} WHERE d.id = ? AND d.warehouse_id = ? AND d.active")))
        .bind(dock_id)
        .bind(warehouse_id)
        .fetch_optional(&app_state.pool)
        .await
        .map_err(FlowError::from)?;
    let dock = dock.ok_or_else(|| FlowError::NotFound(format!("Dock {dock_id} in warehouse {warehouse_id}")))?;
    if dock.open_loads > 0 {
        return Err(FlowError::Conflict(format!("Dock {} has {} open loads", dock.name, dock.open_loads)).into());
    }
    if dock.live_appointments > 0 {
        return Err(FlowError::Conflict(format!("Dock {} has {} appointments booked; move or cancel them first", dock.name, dock.live_appointments)).into());
    }
    query("UPDATE docks SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(dock_id)
        .execute(&app_state.pool)
        .await
        .map_err(FlowError::from)?;
    info!("User {} removed dock {} from warehouse {}", user.user_id, dock_id, warehouse_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: dock_id, message: "Removed dock".to_string() }))
}

/// A warehouse's floor map
#[utoipa::path(
    get,
    tag = "Docks",
    path = "/api/warehouses/{id}/layout",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    responses(
        (status = 200, body = WarehouseLayout, description = "The layout size, and the storage spaces (with occupancy) and docks"),
        (status = 404, description = "No such warehouse"),
    ),
)]
#[get("/warehouses/{id}/layout")]
pub async fn get_layout(path: web::Path<i64>, _user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = path.into_inner();
    let pool = &app_state.pool;
    require_warehouse(warehouse_id, pool).await?;
    let size = crate::layout::service::floor_size_inches(warehouse_id, pool).await?;
    let storage: Vec<MapStorage> = query_as("SELECT ss.id, ss.name, ss.storage_region, ss.space_type, ss.scan_code,
            CAST(ss.temperture AS FLOAT) AS temperature, ss.capacity,
            (SELECT COUNT(DISTINCT COALESCE(p.parent_id, l.pallet_id)) FROM lots l LEFT JOIN pallets p ON p.id = l.pallet_id
                WHERE l.storage_id = ss.id AND l.status = 'STORED' AND l.active) AS occupied,
            ss.map_x, ss.map_y, ss.map_width, ss.map_height, ss.layout_object_key
        FROM storage_space ss WHERE ss.warehouse_id = ? AND ss.active ORDER BY ss.storage_region, ss.id")
        .bind(warehouse_id)
        .fetch_all(pool)
        .await
        .map_err(FlowError::from)?;
    let docks = find_docks(warehouse_id, pool).await.map_err(FlowError::from)?;
    let (layout_width, layout_height, layout_version_id) = match size {
        Some((w, h, id)) => (Some(w), Some(h), Some(id)),
        None => (None, None, None),
    };
    Ok(HttpResponse::Ok().json(WarehouseLayout { warehouse_id, layout_width, layout_height, layout_version_id, storage, docks }))
}

/// Set the size of a warehouse's floor, in inches. A warehouse without a layout gets one with this
/// floor; otherwise the published layout's floor changes size (409 if an object would be off it). Admin only.
#[utoipa::path(
    put,
    tag = "Docks",
    path = "/api/warehouses/{id}/layout",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    request_body = LayoutSizeDto,
    responses(
        (status = 200, body = LayoutSizeDto, description = "The layout size was saved"),
        (status = 400, description = "Width and height must be above 0"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such warehouse"),
        (status = 409, description = "An object on the published layout would be off the floor"),
    ),
)]
#[put("/warehouses/{id}/layout")]
pub async fn put_layout(
    path: web::Path<i64>,
    web::Json(body): web::Json<LayoutSizeDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageSettings)?;
    let warehouse_id = path.into_inner();
    require_warehouse(warehouse_id, &app_state.pool).await?;
    if body.layout_width <= 0 || body.layout_height <= 0 {
        return Err(FlowError::Invalid("Layout width and height must be above 0".to_string()).into());
    }
    crate::layout::service::set_floor_size(warehouse_id, body.layout_width, body.layout_height, &app_state, user.user_id).await?;
    Ok(HttpResponse::Ok().json(body))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_docks)
        .service(post_dock)
        .service(put_dock)
        .service(delete_dock)
        .service(get_layout)
        .service(put_layout);
}
