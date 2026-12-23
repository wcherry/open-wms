//! Dock appointments for staff (agent_docs/design.md §19.1): the dock schedule, booking and
//! moving appointments, dock directions, hours and closures, and the on-time and dock-use
//! reports. The carrier portal is in `carrier.rs`; carrier user accounts in `accounts.rs`.

pub mod accounts;
pub mod carrier;
pub mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{query_as, FromRow};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, FlowError, ServiceError};
use crate::integrations::{self, event};
use crate::reports::{csv_response, csv_row, wants_csv};

pub use service::{
    Appointment, AppointmentDto, AppointmentLoad, Arrival, Availability, DockClosure, DockClosureDto, DockDayUse, DockHours, DockSettings,
    DockSettingsDto, DockSlots, OnTimeReport, OnTimeRow, RescheduleDto, WarehouseDockSettings,
};
use service::Booker;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn bad(msg: impl Into<String>) -> Error {
    ServiceError::BadRequest(msg.into()).into()
}

fn time(q: &HashMap<String, String>, key: &str) -> Result<Option<DateTime<Utc>>, Error> {
    match q.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => DateTime::parse_from_rfc3339(v).map(|t| Some(t.with_timezone(&Utc))).map_err(|_| bad(format!("{key} is a time such as 2026-12-18T08:00:00Z"))),
    }
}

fn date(q: &HashMap<String, String>, key: &str, default: NaiveDate) -> Result<NaiveDate, Error> {
    match q.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(default),
        Some(v) => NaiveDate::parse_from_str(v, "%Y-%m-%d").map_err(|_| bad(format!("{key} is a date, YYYY-MM-DD"))),
    }
}

/// Free slots per dock
///
/// For a day in the warehouse's time zone: the start times on the slot grid
/// (`appointment_slot_min`) at which each dock taking that direction is open, not closed and not
/// booked for the whole length. Past times are left out.
#[utoipa::path(get, tag = "Dock appointments", path = "/api/docks/availability",
    params(
        ("warehouseId" = i64, Query, description = "The warehouse"),
        ("date" = Option<String>, Query, description = "The local day, YYYY-MM-DD (default today)"),
        ("direction" = Option<String>, Query, description = "INBOUND (default) or OUTBOUND"),
        ("minutes" = Option<i64>, Query, description = "The length (default one slot)"),
        ("exceptAppointment" = Option<i64>, Query, description = "An appointment being moved: its own time counts as free"),
    ),
    responses((status = 200, body = Availability)))]
#[get("/docks/availability")]
pub async fn get_availability(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let day = service::local_day(&app, warehouse_id, q.get("date").map(String::as_str))?;
    let slot = app.get_setting_as_i64_or_default(warehouse_id, "appointment_slot_min", 30);
    let minutes = query_i64(&q, "minutes", slot)?;
    let direction = q.get("direction").map(|d| d.trim().to_uppercase()).filter(|d| !d.is_empty()).unwrap_or_else(|| service::INBOUND.to_string());
    let except = Some(query_i64(&q, "exceptAppointment", 0)?).filter(|e| *e > 0);
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let except_loads: Vec<i64> = match except {
        Some(a) => service::find(&mut conn, &app, a).await?.loads.iter().map(|l| l.id).collect(),
        None => vec![],
    };
    let a = service::availability(&mut conn, &app, warehouse_id, day, &direction, minutes, Utc::now(), except, &except_loads).await?;
    Ok(HttpResponse::Ok().json(a))
}

/// Appointments
///
/// Those overlapping `from`–`to` (default: today in the warehouse), soonest first.
#[utoipa::path(get, tag = "Dock appointments", path = "/api/dock-appointments",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or none: every warehouse"),
        ("date" = Option<String>, Query, description = "A local day, YYYY-MM-DD; instead of from and to"),
        ("from" = Option<String>, Query, description = "RFC 3339 time"),
        ("to" = Option<String>, Query, description = "RFC 3339 time"),
        ("status" = Option<String>, Query, description = "BOOKED, ARRIVED, AT_DOCK, DONE, NO_SHOW or CANCELLED"),
        ("dockId" = Option<i64>, Query, description = "One dock"),
        ("carrierId" = Option<i64>, Query, description = "One carrier"),
    ),
    responses((status = 200, body = Vec<Appointment>)))]
#[get("/dock-appointments")]
pub async fn get_appointments(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let (mut from, mut to) = (time(&q, "from")?, time(&q, "to")?);
    if from.is_none() && to.is_none() {
        let day = service::local_day(&app, warehouse_id, q.get("date").map(String::as_str))?;
        let (a, b) = service::day_bounds(&app, warehouse_id, day);
        (from, to) = (Some(a), Some(b));
    }
    let status = q.get("status").map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty());
    let query = service::ListQuery {
        warehouse_id,
        from,
        to,
        status,
        dock_id: Some(query_i64(&q, "dockId", 0)?).filter(|d| *d > 0),
        carrier_company_id: Some(query_i64(&q, "carrierId", 0)?).filter(|d| *d > 0),
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::list(&mut conn, &app, &query).await?))
}

#[utoipa::path(get, tag = "Dock appointments", path = "/api/dock-appointments/{id}",
    params(("id" = i64, Path, description = "The appointment")),
    responses((status = 200, body = Appointment), (status = 404, description = "No such appointment")))]
#[get("/dock-appointments/{id}")]
pub async fn get_appointment(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::find(&mut conn, &app, path.into_inner()).await?))
}

/// A load still to book.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnbookedLoad {
    pub id: i64,
    #[serde(rename = "type")]
    pub load_type: String,
    pub status: String,
    pub reference_number: String,
    pub expected_delivery: DateTime<Utc>,
    pub number_of_pallets: Option<i64>,
    pub dock_id: Option<i64>,
    pub dock_name: Option<String>,
    pub carrier_company_id: Option<i64>,
    pub carrier_name: Option<String>,
}

/// Open loads without an appointment
///
/// For the Book dialog: the warehouse's loads that aren't finished and have no live appointment,
/// soonest first.
#[utoipa::path(get, tag = "Dock appointments", path = "/api/dock-appointments/unbooked-loads",
    params(("warehouseId" = i64, Query, description = "The warehouse")),
    responses((status = 200, body = Vec<UnbookedLoad>)))]
#[get("/dock-appointments/unbooked-loads")]
pub async fn get_unbooked_loads(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let loads: Vec<UnbookedLoad> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.id, l.load_type, l.status, l.reference_number, l.expected_delivery, (SELECT COUNT(*) FROM pallets p WHERE p.load_id = l.id) AS number_of_pallets, l.dock_id, d.name AS dock_name,
            l.carrier_company_id, c.name AS carrier_name
         FROM loads l LEFT JOIN docks d ON d.id = l.dock_id LEFT JOIN companies c ON c.id = l.carrier_company_id
         WHERE l.active AND l.warehouse_id = ? AND l.status IN ('SCHEDULED', 'IN_TRANSIT', 'AT_DOCK')
           AND NOT EXISTS (SELECT 1 FROM appointment_loads al JOIN dock_appointments a ON a.id = al.appointment_id WHERE al.load_id = l.id AND a.status IN {})
         ORDER BY datetime(l.expected_delivery), l.id LIMIT 500",
        service::status::LIVE
    )))
    .bind(warehouse_id)
    .fetch_all(&app.pool)
    .await
    .map_err(internal)?;
    Ok(HttpResponse::Ok().json(loads))
}

/// Book an appointment
///
/// Reserves a dock for the loads from `startsAt` for their dock time (or `minutes`), and sets
/// their dock and expected time. Without `dockId`, the first free dock of the right direction.
/// 409 with the reason when it doesn't fit. MANAGE_OPERATIONS.
#[utoipa::path(post, tag = "Dock appointments", path = "/api/dock-appointments", request_body = AppointmentDto,
    responses((status = 201, body = Appointment), (status = 409, description = "The dock or the loads are taken then")))]
#[post("/dock-appointments")]
pub async fn post_appointment(web::Json(dto): web::Json<AppointmentDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let id = service::book(&mut trans, &app, Booker::Staff(user.user_id), &dto).await?;
    let a = service::find(&mut trans, &app, id).await?;
    trans.commit().await.map_err(internal)?;
    integrations::emit(&app, event::APPOINTMENT_BOOKED, service::event_data(&a));
    service::tell_carrier(&app, &a, "booked");
    Ok(HttpResponse::Created().json(a))
}

/// Move or change an appointment
///
/// Another time, dock or length (only while BOOKED), or the reference, contact or note.
/// MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Dock appointments", path = "/api/dock-appointments/{id}", request_body = RescheduleDto,
    params(("id" = i64, Path, description = "The appointment")),
    responses((status = 200, body = Appointment), (status = 409, description = "Not booked any more, or the new time doesn't fit")))]
#[put("/dock-appointments/{id}")]
pub async fn put_appointment(path: web::Path<i64>, web::Json(dto): web::Json<RescheduleDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let a = service::reschedule(&mut trans, &app, Booker::Staff(user.user_id), path.into_inner(), &dto).await?;
    trans.commit().await.map_err(internal)?;
    integrations::emit(&app, event::APPOINTMENT_CHANGED, service::event_data(&a));
    service::tell_carrier(&app, &a, "changed");
    Ok(HttpResponse::Ok().json(a))
}

/// Cancel an appointment
///
/// Its loads keep their dock and time but lose the booking. MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Dock appointments", path = "/api/dock-appointments/{id}/cancel",
    params(("id" = i64, Path, description = "The appointment")),
    responses((status = 200, body = Appointment), (status = 409, description = "Already at the dock or finished")))]
#[put("/dock-appointments/{id}/cancel")]
pub async fn put_cancel(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let a = service::cancel(&mut trans, &app, Booker::Staff(user.user_id), path.into_inner()).await?;
    trans.commit().await.map_err(internal)?;
    integrations::emit(&app, event::APPOINTMENT_CANCELLED, service::event_data(&a));
    service::tell_carrier(&app, &a, "cancelled");
    Ok(HttpResponse::Ok().json(a))
}

/// Dock directions, opening hours and closures
#[utoipa::path(get, tag = "Dock appointments", path = "/api/warehouses/{id}/dock-settings",
    params(("id" = i64, Path, description = "The warehouse")),
    responses((status = 200, body = WarehouseDockSettings)))]
#[get("/warehouses/{id}/dock-settings")]
pub async fn get_dock_settings(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::dock_settings(&mut conn, &app, path.into_inner()).await?))
}

/// Set a dock's direction and opening hours
///
/// Hours are per weekday (0 = Monday) in the warehouse's time zone; none means open around the
/// clock, and a weekday left out is closed. Existing appointments aren't moved. MANAGE_SETTINGS.
#[utoipa::path(put, tag = "Dock appointments", path = "/api/docks/{id}/settings", request_body = DockSettingsDto,
    params(("id" = i64, Path, description = "The dock")),
    responses((status = 200, body = WarehouseDockSettings)))]
#[put("/docks/{id}/settings")]
pub async fn put_dock_settings(path: web::Path<i64>, web::Json(dto): web::Json<DockSettingsDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let warehouse_id = service::set_dock_settings(&mut trans, path.into_inner(), &dto, user.user_id).await?;
    let settings = service::dock_settings(&mut trans, &app, warehouse_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(settings))
}

/// Close docks for a time
///
/// One dock, or every dock of the warehouse, for a holiday or a repair. MANAGE_SETTINGS.
#[utoipa::path(post, tag = "Dock appointments", path = "/api/warehouses/{id}/dock-closures", request_body = DockClosureDto,
    params(("id" = i64, Path, description = "The warehouse")),
    responses((status = 201, body = WarehouseDockSettings)))]
#[post("/warehouses/{id}/dock-closures")]
pub async fn post_closure(path: web::Path<i64>, web::Json(dto): web::Json<DockClosureDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let warehouse_id = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    service::add_closure(&mut conn, warehouse_id, &dto, user.user_id).await?;
    Ok(HttpResponse::Created().json(service::dock_settings(&mut conn, &app, warehouse_id).await?))
}

#[utoipa::path(delete, tag = "Dock appointments", path = "/api/dock-closures/{id}",
    params(("id" = i64, Path, description = "The closure")),
    responses((status = 200, body = WarehouseDockSettings), (status = 404, description = "No such closure")))]
#[delete("/dock-closures/{id}")]
pub async fn delete_closure(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let id = path.into_inner();
    let warehouse_id: Option<i64> = sqlx::query_scalar("UPDATE dock_closures SET active = false WHERE id = ? AND active RETURNING warehouse_id")
        .bind(id)
        .fetch_optional(&app.pool)
        .await
        .map_err(internal)?;
    let warehouse_id = warehouse_id.ok_or_else(|| Error::from(FlowError::NotFound(format!("Closure {id}"))))?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::dock_settings(&mut conn, &app, warehouse_id).await?))
}

/// On-time arrivals
///
/// Appointments that started in the period (UTC days; cancelled ones left out): early, on time
/// (within `appointment_grace_min`), late and no-show, by carrier, vendor or week. `format=csv`.
#[utoipa::path(get, tag = "Dock appointments", path = "/api/reports/appointments",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or none: every warehouse"),
        ("from" = Option<String>, Query, description = "First day (default 4 weeks ago)"),
        ("to" = Option<String>, Query, description = "Last day (default today)"),
        ("groupBy" = Option<String>, Query, description = "carrier (default), vendor or week"),
        ("format" = Option<String>, Query, description = "json (default) or csv"),
    ),
    responses((status = 200, body = OnTimeReport)))]
#[get("/reports/appointments")]
pub async fn get_on_time(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let today = Utc::now().date_naive();
    let to = date(&q, "to", today)?;
    let from = date(&q, "from", to - Duration::days(27))?;
    let group_by = q.get("groupBy").map(|g| g.trim().to_lowercase()).filter(|g| !g.is_empty()).unwrap_or_else(|| "carrier".to_string());
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let report = service::on_time(&mut conn, &app, query_i64(&q, "warehouseId", 0)?, from, to, &group_by).await?;
    if !wants_csv(&q) {
        return Ok(HttpResponse::Ok().json(report));
    }
    let mut body = csv_row(&["Group", "Appointments", "Early", "On time", "Late", "No-show", "On time %"].map(String::from));
    for r in report.rows.iter().chain(std::iter::once(&report.total)) {
        body.push_str(&csv_row(&[
            r.label.clone(),
            r.appointments.to_string(),
            r.early.to_string(),
            r.on_time.to_string(),
            r.late.to_string(),
            r.no_show.to_string(),
            r.on_time_pct.map(|p| format!("{p:.1}")).unwrap_or_default(),
        ]));
    }
    Ok(csv_response(&format!("on-time-{group_by}-{from}-to-{to}.csv"), body))
}

/// Dock utilization
///
/// Booked hours against open hours per dock and local day.
#[utoipa::path(get, tag = "Dock appointments", path = "/api/reports/dock-utilization",
    params(
        ("warehouseId" = i64, Query, description = "The warehouse"),
        ("from" = Option<String>, Query, description = "First local day (default 6 days ago)"),
        ("to" = Option<String>, Query, description = "Last local day (default today)"),
        ("format" = Option<String>, Query, description = "json (default) or csv"),
    ),
    responses((status = 200, body = Vec<DockDayUse>)))]
#[get("/reports/dock-utilization")]
pub async fn get_dock_utilization(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let today = service::local_day(&app, warehouse_id, None)?;
    let to = date(&q, "to", today)?;
    let from = date(&q, "from", to - Duration::days(6))?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let rows = service::dock_utilization(&mut conn, &app, warehouse_id, from, to).await?;
    if !wants_csv(&q) {
        return Ok(HttpResponse::Ok().json(rows));
    }
    let mut body = csv_row(&["Dock", "Date", "Open hours", "Booked hours", "Utilization %"].map(String::from));
    for r in &rows {
        body.push_str(&csv_row(&[
            r.dock_name.clone(),
            r.date.to_string(),
            format!("{:.2}", r.open_hours),
            format!("{:.2}", r.booked_hours),
            r.utilization.map(|p| format!("{p:.1}")).unwrap_or_default(),
        ]));
    }
    Ok(csv_response(&format!("dock-utilization-{from}-to-{to}.csv"), body))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_availability)
        .service(get_unbooked_loads)
        .service(get_appointments)
        .service(get_appointment)
        .service(post_appointment)
        .service(put_appointment)
        .service(put_cancel)
        .service(get_dock_settings)
        .service(put_dock_settings)
        .service(post_closure)
        .service(delete_closure)
        .service(get_on_time)
        .service(get_dock_utilization);
    carrier::configure(conf);
    accounts::configure(conf);
}
