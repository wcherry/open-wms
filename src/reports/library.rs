//! The report library endpoints: registered reports, saved views, schedules and downloads
//! (agent_docs/design.md §22.2).

use std::collections::HashMap;

use actix_web::http::header;
use actix_web::{delete, get, post, put, web, Error, HttpResponse};

use super::registry::{self, ReportInfo, ReportResult};
use super::schedules::{self, ReportRecipient, ReportRun, ReportSchedule, ReportScheduleDto, ReportView, ReportViewDto};
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, Permission};
use crate::common::{AppState, FlowError};
use crate::dto::CreateResponseDto;

fn list(v: Option<&String>) -> Vec<String> {
    v.map(|s| s.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()).unwrap_or_default()
}

/// Sends a result as JSON, CSV or XLSX.
fn respond(result: ReportResult, format: Option<&str>) -> Result<HttpResponse, Error> {
    match format.map(|f| f.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("json") => Ok(HttpResponse::Ok().json(result)),
        Some("csv") => Ok(super::csv_response(&registry::file_name(&result, "csv"), registry::to_csv(&result))),
        Some("xlsx") => Ok(HttpResponse::Ok()
            .content_type("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
            .insert_header((header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}\"", registry::file_name(&result, "xlsx"))))
            .body(registry::to_xlsx(&result)?)),
        Some(other) => Err(FlowError::Invalid(format!("format must be json, csv or xlsx: {other}")).into()),
    }
}

/// The report library
///
/// The registered reports the caller may run, with their parameters and columns.
#[utoipa::path(get, tag = "Reports", path = "/api/reports", responses((status = 200, body = Vec<ReportInfo>)))]
#[get("/reports")]
pub async fn get_reports(user: AuthenticatedUser) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(registry::REPORTS.iter().filter(|r| registry::may_run(&user, r)).map(ReportInfo::from).collect::<Vec<_>>()))
}

/// Run a report
///
/// Runs a registered report with its parameters in the query (others take their defaults; dates
/// may be relative, such as `today-6` or `month_start`), `columns` (keys, comma-separated, in
/// order), `sort` (a column key) and `desc=true`, as JSON, `format=csv` or `format=xlsx`.
#[utoipa::path(get, tag = "Reports", path = "/api/reports/{id}/run",
    params(("id" = String, Path), ("format" = Option<String>, Query, description = "json (default), csv or xlsx"),
        ("columns" = Option<String>, Query), ("sort" = Option<String>, Query), ("desc" = Option<bool>, Query)),
    responses((status = 200, body = ReportResult), (status = 400), (status = 403), (status = 404)))]
#[get("/reports/{id}/run")]
pub async fn get_report_run(path: web::Path<String>, web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let report = registry::find(&path.into_inner())?;
    if let Some(perm) = report.permission {
        crate::auth::rbac::require(&user, perm)?;
    }
    let params: HashMap<String, String> = q.iter().filter(|(k, _)| !["format", "columns", "sort", "desc"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    let result = registry::run(&app, &user, report, &params, &list(q.get("columns")), q.get("sort").map(String::as_str), q.get("desc").is_some_and(|d| d == "true")).await?;
    respond(result, q.get("format").map(String::as_str))
}

/// Saved report views
///
/// The caller's own views and the shared ones, of reports they may run.
#[utoipa::path(get, tag = "Reports", path = "/api/report-views", responses((status = 200, body = Vec<ReportView>)))]
#[get("/report-views")]
pub async fn get_views(user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(schedules::list_views(&mut conn, &user).await?))
}

/// A saved report view
#[utoipa::path(get, tag = "Reports", path = "/api/report-views/{id}", params(("id" = i64, Path)), responses((status = 200, body = ReportView), (status = 404)))]
#[get("/report-views/{id}")]
pub async fn get_view(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(schedules::get_view(&mut conn, &user, path.into_inner()).await?))
}

/// Run a saved view
#[utoipa::path(get, tag = "Reports", path = "/api/report-views/{id}/run",
    params(("id" = i64, Path), ("format" = Option<String>, Query, description = "json (default), csv or xlsx")),
    responses((status = 200, body = ReportResult), (status = 404)))]
#[get("/report-views/{id}/run")]
pub async fn get_view_run(path: web::Path<i64>, web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let view = {
        let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
        schedules::get_view(&mut conn, &user, path.into_inner()).await?
    };
    respond(schedules::run_view(&app, &user, &view).await?, q.get("format").map(String::as_str))
}

/// Save a report view
#[utoipa::path(post, tag = "Reports", path = "/api/report-views", request_body = ReportViewDto, responses((status = 201, body = CreateResponseDto), (status = 400), (status = 404)))]
#[post("/report-views")]
pub async fn post_view(web::Json(body): web::Json<ReportViewDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let id = schedules::create_view(&app, &mut tx, &user, &body).await?;
    tx.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Created().json(CreateResponseDto { id, message: "View saved".to_string() }))
}

/// Change a report view (its owner)
#[utoipa::path(put, tag = "Reports", path = "/api/report-views/{id}", params(("id" = i64, Path)), request_body = ReportViewDto,
    responses((status = 200, body = ReportView), (status = 400), (status = 404)))]
#[put("/report-views/{id}")]
pub async fn put_view(path: web::Path<i64>, web::Json(body): web::Json<ReportViewDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    schedules::update_view(&app, &mut tx, &user, id, &body).await?;
    tx.commit().await.map_err(FlowError::from)?;
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(schedules::get_view(&mut conn, &user, id).await?))
}

/// Delete a report view (its owner); its schedules stop
#[utoipa::path(delete, tag = "Reports", path = "/api/report-views/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 400), (status = 404)))]
#[delete("/report-views/{id}")]
pub async fn delete_view(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    schedules::delete_view(&mut tx, &user, path.into_inner()).await?;
    tx.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::NoContent().finish())
}

/// Report schedules
///
/// The caller's schedules; `all=true` lists everyone's (MANAGE_SETTINGS).
#[utoipa::path(get, tag = "Reports", path = "/api/report-schedules", params(("all" = Option<bool>, Query)), responses((status = 200, body = Vec<ReportSchedule>), (status = 403)))]
#[get("/report-schedules")]
pub async fn get_schedules(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let all = q.get("all").is_some_and(|a| a == "true");
    if all {
        crate::auth::rbac::require(&user, Permission::ManageSettings)?;
    }
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(schedules::list_schedules(&app, &mut conn, (!all).then_some(user.user_id)).await?))
}

/// Who a schedule can go to
///
/// The tenant's active users by name (no email addresses), whether each has an email address,
/// and, with `reportId`, whether each may see that report (else a run skips them).
#[utoipa::path(get, tag = "Reports", path = "/api/report-schedules/recipients", params(("reportId" = Option<String>, Query)),
    responses((status = 200, body = Vec<ReportRecipient>), (status = 404)))]
#[get("/report-schedules/recipients")]
pub async fn get_recipients(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(schedules::recipients(&mut conn, q.get("reportId").map(String::as_str).filter(|r| !r.is_empty())).await?))
}

async fn visible_schedule(app: &AppState, user: &AuthenticatedUser, id: i64) -> Result<ReportSchedule, Error> {
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    let s = schedules::get_schedule(app, &mut conn, id).await?;
    if s.owner_id != user.user_id && !has(user, Permission::ManageSettings) {
        return Err(FlowError::NotFound(format!("Report schedule {id}")).into());
    }
    Ok(s)
}

/// Schedule a report view by email
///
/// Sends a saved view to users of the tenant DAILY, WEEKLY (on `weekday`, 1 = Monday) or MONTHLY
/// (on `monthDay`, 1–28) at `runTime` in the warehouse's time zone, as CSV or XLSX. Each run is
/// made as the owner; recipients who may not run the report are skipped.
#[utoipa::path(post, tag = "Reports", path = "/api/report-schedules", request_body = ReportScheduleDto,
    responses((status = 201, body = CreateResponseDto), (status = 400), (status = 404)))]
#[post("/report-schedules")]
pub async fn post_schedule(web::Json(body): web::Json<ReportScheduleDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let id = schedules::create_schedule(&app, &mut tx, &user, &body).await?;
    tx.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Created().json(CreateResponseDto { id, message: "Report scheduled".to_string() }))
}

/// Change a report schedule
#[utoipa::path(put, tag = "Reports", path = "/api/report-schedules/{id}", params(("id" = i64, Path)), request_body = ReportScheduleDto,
    responses((status = 200, body = ReportSchedule), (status = 400), (status = 404)))]
#[put("/report-schedules/{id}")]
pub async fn put_schedule(path: web::Path<i64>, web::Json(body): web::Json<ReportScheduleDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    schedules::update_schedule(&app, &mut tx, &user, id, &body).await?;
    tx.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(visible_schedule(&app, &user, id).await?))
}

/// Stop a report schedule
#[utoipa::path(delete, tag = "Reports", path = "/api/report-schedules/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 400), (status = 404)))]
#[delete("/report-schedules/{id}")]
pub async fn delete_schedule(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    schedules::delete_schedule(&mut tx, &user, path.into_inner()).await?;
    tx.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::NoContent().finish())
}

/// A schedule's runs
#[utoipa::path(get, tag = "Reports", path = "/api/report-schedules/{id}/runs", params(("id" = i64, Path)), responses((status = 200, body = Vec<ReportRun>), (status = 404)))]
#[get("/report-schedules/{id}/runs")]
pub async fn get_runs(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    visible_schedule(&app, &user, id).await?;
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(schedules::runs(&mut conn, id).await?))
}

/// Send a schedule now
///
/// Runs and sends it at once (its next run stays as it was), and returns the run.
#[utoipa::path(post, tag = "Reports", path = "/api/report-schedules/{id}/send", params(("id" = i64, Path)), responses((status = 200, body = ReportRun), (status = 404)))]
#[post("/report-schedules/{id}/send")]
pub async fn post_send(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    visible_schedule(&app, &user, id).await?;
    Ok(HttpResponse::Ok().json(schedules::run_schedule(&app, id, 1).await?))
}

/// Download a report too big to email
///
/// Once, by one of the run's recipients, within 7 days of the run.
#[utoipa::path(get, tag = "Reports", path = "/api/report-downloads/{token}", params(("token" = String, Path)),
    responses((status = 200, description = "The file"), (status = 404), (status = 409)))]
#[get("/report-downloads/{token}")]
pub async fn get_download(path: web::Path<String>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut tx = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let (name, content_type, data) = schedules::take_download(&mut tx, &user, &path.into_inner()).await?;
    tx.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().content_type(content_type).insert_header((header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))).body(data))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_reports)
        .service(get_report_run)
        .service(get_views)
        .service(post_view)
        .service(get_view)
        .service(get_view_run)
        .service(put_view)
        .service(delete_view)
        .service(get_schedules)
        .service(get_recipients)
        .service(post_schedule)
        .service(put_schedule)
        .service(delete_schedule)
        .service(get_runs)
        .service(post_send)
        .service(get_download);
}
