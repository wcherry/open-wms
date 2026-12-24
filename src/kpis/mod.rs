//! KPI endpoints (agent_docs/design.md §22.1).

pub mod service;

use std::collections::HashMap;

use actix_web::{get, put, web, Error, HttpResponse};
use chrono::{Duration, NaiveDate};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, FlowError};

pub use service::{KpiDefinition, KpiDrill, KpiPoint, KpiRecord, KpiReport, KpiSeries, KpiTarget, KpiTargetDto};

fn day(q: &HashMap<String, String>, key: &str, default: NaiveDate) -> Result<NaiveDate, FlowError> {
    match q.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        Some(v) => NaiveDate::parse_from_str(v, "%Y-%m-%d").map_err(|_| FlowError::Invalid(format!("{key} must be a date (YYYY-MM-DD): {v}"))),
        None => Ok(default),
    }
}

/// The KPIs
///
/// Every standard KPI for the warehouse (0 = all) from `from` to `to` (local days, at most 13
/// months; the last 30 days by default), by `grain` (day, week or month), with each one's total for
/// the range, its target and how the total compares. Computed from the records each time, kept
/// for `kpi_cache_seconds`.
#[utoipa::path(get, tag = "KPIs", path = "/api/kpis",
    params(("warehouseId" = Option<i64>, Query), ("from" = Option<String>, Query), ("to" = Option<String>, Query),
        ("grain" = Option<String>, Query, description = "day (default), week or month"), ("kpi" = Option<String>, Query, description = "Only this KPI")),
    responses((status = 200, body = KpiReport), (status = 400)))]
#[get("/kpis")]
pub async fn get_kpis(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let to = day(&q, "to", service::today(&app, warehouse_id))?;
    let from = day(&q, "from", to - Duration::days(29))?;
    let grain = service::Grain::parse(q.get("grain").map(String::as_str).unwrap_or(""))?;
    let only = q.get("kpi").map(|k| k.trim()).filter(|k| !k.is_empty());
    if let Some(k) = only {
        service::def(k)?;
    }
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(service::report(&app, &mut conn, warehouse_id, from, to, grain, only).await?))
}

/// The KPI definitions
#[utoipa::path(get, tag = "KPIs", path = "/api/kpis/definitions", responses((status = 200, body = Vec<KpiDefinition>)))]
#[get("/kpis/definitions")]
pub async fn get_definitions(_user: AuthenticatedUser) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(service::DEFS.iter().map(KpiDefinition::from).collect::<Vec<_>>()))
}

/// A KPI's definition
#[utoipa::path(get, tag = "KPIs", path = "/api/kpis/{kpi}/definition", params(("kpi" = String, Path)),
    responses((status = 200, body = KpiDefinition), (status = 404)))]
#[get("/kpis/{kpi}/definition")]
pub async fn get_definition(path: web::Path<String>, _user: AuthenticatedUser) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(KpiDefinition::from(service::def(&path.into_inner())?)))
}

/// The records behind a KPI
///
/// The records that make one KPI's value on one local day (default today), each with its
/// numerator and denominator (or value, for a median) and what it refers to.
#[utoipa::path(get, tag = "KPIs", path = "/api/kpis/{kpi}/records",
    params(("kpi" = String, Path), ("warehouseId" = Option<i64>, Query), ("day" = Option<String>, Query)),
    responses((status = 200, body = KpiDrill), (status = 400), (status = 404)))]
#[get("/kpis/{kpi}/records")]
pub async fn get_records(path: web::Path<String>, web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let d = day(&q, "day", service::today(&app, warehouse_id))?;
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(service::drill(&app, &mut conn, &path.into_inner(), warehouse_id, d).await?))
}

/// The KPI targets
///
/// Each KPI's target and warning level in force for the warehouse (its own, else the default
/// set for warehouse 0), and which warehouse it was set for.
#[utoipa::path(get, tag = "KPIs", path = "/api/kpis/targets", params(("warehouseId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<KpiTarget>)))]
#[get("/kpis/targets")]
pub async fn get_targets(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(service::targets(&mut conn, query_i64(&q, "warehouseId", 0)?).await?))
}

/// Set a KPI target
///
/// Sets a KPI's target and warning level for a warehouse (0 = the default for all); both empty
/// removes it. A day worse than the warning level (else the target) raises exception 34.
#[utoipa::path(put, tag = "KPIs", path = "/api/kpis/targets", request_body = KpiTargetDto,
    responses((status = 200, body = Vec<KpiTarget>), (status = 400), (status = 403), (status = 404)))]
#[put("/kpis/targets")]
pub async fn put_target(web::Json(body): web::Json<KpiTargetDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    service::save_target(&mut tx, &body, user.user_id).await?;
    tx.commit().await.map_err(FlowError::from)?;
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(service::targets(&mut conn, body.warehouse_id).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    // The fixed paths before the `{kpi}` ones.
    conf.service(get_kpis).service(get_definitions).service(get_targets).service(put_target).service(get_definition).service(get_records);
}
