//! Space utilization endpoints (agent_docs/design.md §20.2).

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, web, Error, HttpResponse};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, ServiceError};
use crate::reports::{csv_field, csv_response, wants_csv};

pub use service::{SpaceDay, Utilization};

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn opt(v: Option<f64>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

/// Space used now
///
/// Positions, cube and weight used, for the warehouse and by `groupBy` (warehouse, region, type
/// or location; location also lists each location for the floor map). `?format=csv` gives the
/// groups.
#[utoipa::path(get, tag = "Space", path = "/api/space/utilization",
    params(("warehouseId" = i64, Query), ("groupBy" = Option<String>, Query, description = "warehouse, region (default), type or location"),
        ("format" = Option<String>, Query, description = "csv")),
    responses((status = 200, body = Utilization), (status = 400)))]
#[get("/space/utilization")]
async fn get_utilization(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let by = q.get("groupBy").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()).unwrap_or_else(|| "region".into());
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let u = service::utilization(&mut conn, &app, warehouse_id, &by).await?;
    if wants_csv(&q) {
        let mut out = String::from("group,locations,locations_empty,locations_unknown_size,positions_capacity,positions_used,positions_pct,cube_capacity,cube_used,cube_pct,cube_unknown_units,weight_used,weight_unknown_units\n");
        for g in u.groups.iter().chain(std::iter::once(&u.total)) {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                csv_field(g.key.as_deref().unwrap_or("All")),
                g.locations,
                g.locations_empty,
                g.locations_unknown_size,
                g.positions_capacity,
                g.positions_used,
                opt(g.positions_pct),
                g.cube_capacity,
                g.cube_used,
                opt(g.cube_pct),
                g.cube_unknown_units,
                g.weight_used,
                g.weight_unknown_units
            ));
        }
        return Ok(csv_response(&format!("space-{warehouse_id}-{by}.csv"), out));
    }
    Ok(HttpResponse::Ok().json(u))
}

/// Space used over time
///
/// The daily snapshots of the warehouse, or of one region or space type, over the last `days`
/// (default 90).
#[utoipa::path(get, tag = "Space", path = "/api/space/history",
    params(("warehouseId" = i64, Query), ("region" = Option<String>, Query), ("type" = Option<String>, Query), ("days" = Option<i64>, Query)),
    responses((status = 200, body = Vec<SpaceDay>)))]
#[get("/space/history")]
async fn get_history(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let days = query_i64(&q, "days", 90)?;
    let region = q.get("region").filter(|s| !s.is_empty());
    let space_type = q.get("type").filter(|s| !s.is_empty());
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::history(&mut conn, warehouse_id, region.map(String::as_str), space_type.map(String::as_str), days).await?))
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDto {
    pub warehouse_id: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotResult {
    /// Region and type rows stored for today
    pub rows: i64,
    /// REGION_NEARLY_FULL exceptions raised
    pub alerts: usize,
}

/// Take today's space snapshot now
///
/// As the daily job does: stores today's snapshot (replacing one taken earlier today) and checks
/// the regions against `space_alert_pct`. Needs MANAGE_SETTINGS.
#[utoipa::path(post, tag = "Space", path = "/api/space/snapshot", request_body = SnapshotDto, responses((status = 200, body = SnapshotResult), (status = 403)))]
#[post("/space/snapshot")]
async fn post_snapshot(web::Json(body): web::Json<SnapshotDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let rows = service::snapshot(&mut trans, &app, body.warehouse_id).await?;
    trans.commit().await.map_err(internal)?;
    let alerts = service::region_alerts(&app, body.warehouse_id).await?;
    Ok(HttpResponse::Ok().json(SnapshotResult { rows, alerts }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_utilization).service(get_history).service(post_snapshot);
}
