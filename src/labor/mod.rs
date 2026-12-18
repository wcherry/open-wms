//! Labor productivity (agent_docs/design.md §21.2): the live view of who is doing what,
//! performance and utilization, labor standards, and indirect work. A worker sees their own
//! numbers; MANAGE_WORKFORCE sees everyone's and edits the standards.

pub mod plan;
pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use chrono::{Duration, NaiveDate, Utc};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, require, require_floor, Permission};
use crate::common::{query_i64, AppState, FlowError, ServiceError};
use crate::reports::{csv_response, csv_row, wants_csv};

pub use plan::{KindPlan, LaborPlan, ShiftPlan};
pub use service::{
    FinishedTask, IndirectActivity, IndirectDto, LaborStandard, LaborStandardDto, LaborStandards, LiveWorker, MyDay, PerformanceReport, PerformanceRow,
};
use service::{GroupBy, PerformanceQuery};

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn date(q: &HashMap<String, String>, key: &str, default: NaiveDate) -> Result<NaiveDate, Error> {
    match q.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(default),
        Some(v) => NaiveDate::parse_from_str(v, "%Y-%m-%d").map_err(|_| ServiceError::BadRequest(format!("{key} must be a date, YYYY-MM-DD")).into()),
    }
}

/// Who is doing what now
///
/// Everyone clocked in (or working) in the warehouse: their task in progress and how long it
/// should take, their indirect activity, minutes idle, and today's numbers. MANAGE_WORKFORCE.
#[utoipa::path(get, tag = "Labor", path = "/api/labor/live",
    params(("warehouseId" = Option<i64>, Query, description = "0 or none: every warehouse")),
    responses((status = 200, body = Vec<LiveWorker>)))]
#[get("/labor/live")]
pub async fn get_live(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageWorkforce)?;
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::live(&mut conn, warehouse_id).await?))
}

/// Performance and utilization
///
/// For each worker, team (shift), kind of work or day of the period: tasks, units, lines,
/// short picks and refused scans; earned standard time against time on tasks (performance) and
/// time on tasks against time clocked in (utilization). `format=csv` for a spreadsheet. A
/// worker without MANAGE_WORKFORCE sees only their own numbers.
#[utoipa::path(get, tag = "Labor", path = "/api/labor/performance",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or none: every warehouse"),
        ("from" = Option<String>, Query, description = "First day, YYYY-MM-DD (UTC; default 6 days ago)"),
        ("to" = Option<String>, Query, description = "Last day, YYYY-MM-DD (default today)"),
        ("groupBy" = Option<String>, Query, description = "worker (default), team, kind or day"),
        ("userId" = Option<i64>, Query, description = "One worker"),
        ("format" = Option<String>, Query, description = "json (default) or csv"),
    ),
    responses((status = 200, body = PerformanceReport), (status = 403, description = "Another worker's numbers without MANAGE_WORKFORCE")))]
#[get("/labor/performance")]
pub async fn get_performance(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let today = Utc::now().date_naive();
    let to = date(&q, "to", today)?;
    let from = date(&q, "from", to - Duration::days(6))?;
    let group_by = GroupBy::parse(q.get("groupBy").map(String::as_str).unwrap_or(""))?;
    let asked = query_i64(&q, "userId", 0)?;
    let user_id = if has(&user, Permission::ManageWorkforce) {
        (asked > 0).then_some(asked)
    } else {
        if asked > 0 && asked != user.user_id {
            require(&user, Permission::ManageWorkforce)?;
        }
        Some(user.user_id)
    };
    let query = PerformanceQuery { warehouse_id: query_i64(&q, "warehouseId", 0)?, from, to, group_by, user_id };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let report = service::performance(&mut conn, &query).await?;
    if !wants_csv(&q) {
        return Ok(HttpResponse::Ok().json(report));
    }
    let opt = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or_default();
    let hours = |v: Option<i64>| v.map(|s| format!("{:.2}", s as f64 / 3600.0)).unwrap_or_default();
    let mut body = csv_row(
        &[
            "Group", "Tasks", "Units", "Lines", "Shorts", "Refused scans", "Timed tasks", "Earned hours", "Direct hours", "Clocked hours", "Indirect hours",
            "Unaccounted hours", "Performance %", "Utilization %", "Units per hour", "Lines per hour", "Tasks per hour",
        ]
        .map(String::from),
    );
    for r in report.rows.iter().chain(std::iter::once(&report.total)) {
        body.push_str(&csv_row(&[
            r.label.clone(),
            r.tasks.to_string(),
            r.units.to_string(),
            r.lines.to_string(),
            r.shorts.to_string(),
            r.refused_scans.to_string(),
            r.timed_tasks.to_string(),
            format!("{:.2}", r.earned_seconds / 3600.0),
            format!("{:.2}", r.direct_seconds as f64 / 3600.0),
            hours(r.clocked_seconds),
            hours(r.indirect_seconds),
            hours(r.unaccounted_seconds),
            opt(r.performance),
            opt(r.utilization),
            opt(r.units_per_hour),
            opt(r.lines_per_hour),
            opt(r.tasks_per_hour),
        ]));
    }
    Ok(csv_response(&format!("labor-{}-{from}-to-{to}.csv", report.group_by), body))
}

/// The labor standards
///
/// The standard in use for each kind of task in the warehouse (engineered over historical, the
/// warehouse's own over the all-warehouse one), and the standards there have been.
#[utoipa::path(get, tag = "Labor", path = "/api/labor/standards",
    params(("warehouseId" = Option<i64>, Query, description = "0 or none: the all-warehouse standards")),
    responses((status = 200, body = LaborStandards)))]
#[get("/labor/standards")]
pub async fn get_standards(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::find_standards(&mut conn, warehouse_id).await.map_err(FlowError::from)?))
}

/// Set an engineered standard
///
/// Sets (or, with `clear`, removes) the manager's standard for a kind of task, in a warehouse
/// or all of them. Tasks already finished keep the standard they were done under.
/// MANAGE_WORKFORCE.
#[utoipa::path(put, tag = "Labor", path = "/api/labor/standards", request_body = LaborStandardDto,
    responses((status = 200, body = LaborStandards), (status = 400, description = "Unknown kind or a negative time")))]
#[put("/labor/standards")]
pub async fn put_standard(web::Json(dto): web::Json<LaborStandardDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageWorkforce)?;
    let mut trans = crate::tasks::floor::begin_write(&app.pool).await.map_err(internal)?;
    let standards = service::set_standard(&mut trans, &dto, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} {} the {} standard for warehouse {}", user.user_id, if dto.clear { "cleared" } else { "set" }, dto.kind, dto.warehouse_id);
    Ok(HttpResponse::Ok().json(standards))
}

/// Start indirect work
///
/// Starts an activity that isn't a task (MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK
/// or OTHER) for the caller. Their task in progress is paused; the activity ends when they
/// start a task or another activity. Floor work.
#[utoipa::path(post, tag = "Labor", path = "/api/labor/indirect", request_body = IndirectDto,
    responses((status = 201, body = IndirectActivity), (status = 400, description = "Unknown activity")))]
#[post("/labor/indirect")]
pub async fn post_indirect(web::Json(dto): web::Json<IndirectDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::tasks::floor::begin_write(&app.pool).await.map_err(internal)?;
    let activity = service::start_activity(&mut trans, &user, &dto).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} started indirect work {} ({})", user.user_id, activity.id, activity.activity);
    Ok(HttpResponse::Created().json(activity))
}

/// End indirect work
///
/// Ends the caller's activity (anyone's with MANAGE_WORKFORCE). Floor work.
#[utoipa::path(put, tag = "Labor", path = "/api/labor/indirect/{id}/end", params(("id" = i64, Path)),
    responses((status = 200, body = IndirectActivity), (status = 404), (status = 409, description = "Already ended")))]
#[put("/labor/indirect/{id}/end")]
pub async fn put_end_indirect(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let manage = has(&user, Permission::ManageWorkforce);
    if !manage {
        require_floor(&user, &app.pool).await?;
    }
    let mut trans = crate::tasks::floor::begin_write(&app.pool).await.map_err(internal)?;
    let activity = service::end_activity(&mut trans, path.into_inner(), user.user_id, manage).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(activity))
}

/// My day
///
/// The caller's day so far: clocked in since, the indirect activity going on, today's numbers
/// and the tasks they finished.
#[utoipa::path(get, tag = "Labor", path = "/api/labor/me", responses((status = 200, body = MyDay)))]
#[get("/labor/me")]
pub async fn get_my_day(user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::my_day(&mut conn, user.user_id).await?))
}

/// Labor plan: hours needed against hours scheduled
///
/// For each shift of the period: the known work (inbound pallets, order lines to pick, counts,
/// live moves and putaways) at the labor standards ÷ the expected utilization; what the same
/// shift usually needs (the last four same weekdays); the hours and people scheduled; the gap.
/// `utilization` is the what-if (percent). Worked out on each call. MANAGE_WORKFORCE.
#[utoipa::path(get, tag = "Labor", path = "/api/labor/plan",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or none: every warehouse"),
        ("from" = Option<String>, Query, description = "First day, YYYY-MM-DD (default today)"),
        ("to" = Option<String>, Query, description = "Last day (default: `labor_forecast_days` from today, 7 days)"),
        ("utilization" = Option<f64>, Query, description = "What-if: the utilization to plan with, percent (default `labor_plan_utilization`, 85)"),
    ),
    responses((status = 200, body = LaborPlan)))]
#[get("/labor/plan")]
pub async fn get_plan(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageWorkforce)?;
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let today = Utc::now().date_naive();
    let from = date(&q, "from", today)?;
    let days = app.get_setting_as_i64_or_default(warehouse_id, "labor_forecast_days", 7).clamp(1, 31);
    let to = date(&q, "to", from + Duration::days(days - 1))?;
    let utilization = match q.get("utilization").map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => None,
        Some(v) => Some(v.parse::<f64>().map_err(|_| ServiceError::BadRequest("utilization must be a number".to_string()))?),
    };
    let query = plan::PlanQuery { warehouse_id, from, to, utilization };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let result = plan::plan(&mut conn, &query, |w, key, default| app.get_setting_as_i64_or_default(w, key, default)).await?;
    Ok(HttpResponse::Ok().json(result))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_live)
        .service(get_performance)
        .service(get_standards)
        .service(put_standard)
        .service(post_indirect)
        .service(put_end_indirect)
        .service(get_my_day)
        .service(get_plan);
}
