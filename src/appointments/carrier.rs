//! The carrier portal (agent_docs/design.md §19.1): a carrier user's own company's loads and
//! appointments, and booking them. Every handler here works out the company from the caller and
//! filters by it; a load or appointment of another company is a 404, as if it didn't exist.
//! Staff with BOOK_APPOINTMENTS may look through a carrier's eyes with `companyId`.

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query_as, query_scalar, FromRow};
use utoipa::ToSchema;

use super::service::{self, Booker};
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission, CARRIER};
use crate::common::{query_i64, AppState, FlowError, ServiceError};
use crate::integrations::{self, event};

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// The company the caller acts for: a carrier user's own (checked again here, besides the
/// extractor), or for staff the `companyId` asked for, which must be an active carrier.
async fn scope(user: &AuthenticatedUser, q: &HashMap<String, String>, app: &AppState) -> Result<Booker, Error> {
    require(user, Permission::BookAppointments)?;
    let company: Option<i64> = if user.role == CARRIER {
        query_scalar("SELECT u.company_id FROM users u JOIN companies c ON c.id = u.company_id WHERE u.id = ? AND u.active AND c.active AND c.is_carrier")
            .bind(user.user_id)
            .fetch_optional(&app.pool)
            .await
            .map_err(internal)?
            .flatten()
    } else {
        let asked = query_i64(q, "companyId", 0)?;
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND active AND is_carrier)").bind(asked).fetch_one(&app.pool).await.map_err(internal)?;
        if !ok {
            return Err(ServiceError::BadRequest("Give companyId, an active carrier, to see the carrier portal as them".to_string()).into());
        }
        Some(asked)
    };
    let company_id = company.ok_or_else(|| Error::from(ServiceError::Forbidden("Your account isn't linked to an active carrier".to_string())))?;
    Ok(Booker::Carrier { user_id: user.user_id, company_id })
}

fn company(b: Booker) -> i64 {
    match b {
        Booker::Carrier { company_id, .. } => company_id,
        Booker::Staff(_) => 0,
    }
}

/// One of the carrier's loads.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CarrierLoad {
    pub id: i64,
    #[serde(rename = "type")]
    pub load_type: String,
    pub status: String,
    pub reference_number: String,
    pub warehouse_id: i64,
    pub warehouse_name: Option<String>,
    pub expected_delivery: DateTime<Utc>,
    pub number_of_pallets: Option<i64>,
    /// The live appointment, if booked
    pub appointment_id: Option<i64>,
    pub appointment_starts_at: Option<DateTime<Utc>>,
    pub appointment_status: Option<String>,
    #[sqlx(skip)]
    pub time_zone: String,
}

/// My loads
///
/// The company's loads that aren't finished (or, with `all=true`, also those of the last 30
/// days), with their appointment.
#[utoipa::path(get, tag = "Carrier portal", path = "/api/carrier/loads",
    params(("all" = Option<bool>, Query, description = "Include finished loads of the last 30 days"), ("companyId" = Option<i64>, Query, description = "Staff only")),
    responses((status = 200, body = Vec<CarrierLoad>)))]
#[get("/carrier/loads")]
pub async fn get_loads(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let b = scope(&user, &q, &app).await?;
    let all = q.get("all").is_some_and(|v| v == "true");
    let mut loads: Vec<CarrierLoad> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.id, l.load_type, l.status, l.reference_number, l.warehouse_id, w.name AS warehouse_name, l.expected_delivery, (SELECT COUNT(*) FROM pallets p WHERE p.load_id = l.id) AS number_of_pallets,
            a.id AS appointment_id, a.starts_at AS appointment_starts_at, a.status AS appointment_status
         FROM loads l LEFT JOIN warehouses w ON w.id = l.warehouse_id
         LEFT JOIN dock_appointments a ON a.id = (SELECT a2.id FROM appointment_loads al JOIN dock_appointments a2 ON a2.id = al.appointment_id
                                                 WHERE al.load_id = l.id AND a2.status IN {} ORDER BY a2.id DESC LIMIT 1)
         WHERE l.active AND l.carrier_company_id = ?
           AND (l.status NOT IN ('COMPLETED', 'CANCELLED') OR (? AND datetime(l.updated_at) > datetime('now', '-30 days')))
         ORDER BY datetime(l.expected_delivery), l.id LIMIT 500",
        service::status::LIVE
    )))
    .bind(company(b))
    .bind(all)
    .fetch_all(&app.pool)
    .await
    .map_err(internal)?;
    for l in &mut loads {
        l.time_zone = crate::common::warehouse_tz(&app, l.warehouse_id).name().to_string();
    }
    Ok(HttpResponse::Ok().json(loads))
}

/// Free times for my loads
///
/// For the loads (all theirs, at one warehouse) on a local day: the free start times per dock,
/// inside the booking window and the notice period.
#[utoipa::path(get, tag = "Carrier portal", path = "/api/carrier/availability",
    params(
        ("loadIds" = String, Query, description = "Comma-separated load ids"),
        ("date" = Option<String>, Query, description = "The local day at the warehouse, YYYY-MM-DD (default today)"),
        ("exceptAppointment" = Option<i64>, Query, description = "Moving this appointment of theirs"),
        ("companyId" = Option<i64>, Query, description = "Staff only"),
    ),
    responses((status = 200, body = super::Availability), (status = 404, description = "A load isn't theirs")))]
#[get("/carrier/availability")]
pub async fn get_availability(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let b = scope(&user, &q, &app).await?;
    let ids: Vec<i64> = q.get("loadIds").map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect()).unwrap_or_default();
    let except = Some(query_i64(&q, "exceptAppointment", 0)?).filter(|e| *e > 0);
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    if let Some(a) = except {
        let appt = service::find(&mut conn, &app, a).await?;
        if appt.carrier_company_id != Some(company(b)) {
            return Err(FlowError::NotFound(format!("Appointment {a}")).into());
        }
    }
    let loads = service::booking_loads(&mut conn, b, &ids, except).await?;
    let warehouse_id = loads[0].warehouse_id;
    let day = service::local_day(&app, warehouse_id, q.get("date").map(String::as_str))?;
    let notice = app.get_setting_as_i64_or_default(warehouse_id, "appointment_min_notice_hours", 2);
    let days = app.get_setting_as_i64_or_default(warehouse_id, "appointment_booking_days", 14);
    let now = Utc::now();
    let minutes = service::length_for(&app, &loads);
    let load_ids: Vec<i64> = loads.iter().filter_map(|l| l.id).collect();
    let mut a = service::availability(&mut conn, &app, warehouse_id, day, service::direction_of(&loads[0].load_type), minutes, now + Duration::hours(notice), except, &load_ids).await?;
    for d in &mut a.docks {
        d.slots.retain(|s| *s <= now + Duration::days(days));
    }
    Ok(HttpResponse::Ok().json(a))
}

/// My appointments
#[utoipa::path(get, tag = "Carrier portal", path = "/api/carrier/appointments",
    params(
        ("from" = Option<String>, Query, description = "RFC 3339 (default 30 days ago)"),
        ("to" = Option<String>, Query, description = "RFC 3339 (default 60 days ahead)"),
        ("companyId" = Option<i64>, Query, description = "Staff only"),
    ),
    responses((status = 200, body = Vec<super::Appointment>)))]
#[get("/carrier/appointments")]
pub async fn get_appointments(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let b = scope(&user, &q, &app).await?;
    let now = Utc::now();
    let parse = |k: &str| q.get(k).and_then(|v| DateTime::parse_from_rfc3339(v.trim()).ok()).map(|t| t.with_timezone(&Utc));
    let query = service::ListQuery {
        warehouse_id: 0,
        from: Some(parse("from").unwrap_or(now - Duration::days(30))),
        to: Some(parse("to").unwrap_or(now + Duration::days(60))),
        status: None,
        dock_id: None,
        carrier_company_id: Some(company(b)),
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::list(&mut conn, &app, &query).await?))
}

/// A carrier's booking.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CarrierBookingDto {
    pub load_ids: Vec<i64>,
    pub starts_at: DateTime<Utc>,
    /// One of the docks the availability offered; none: the first free
    #[serde(default)]
    pub dock_id: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub contact_email: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// A carrier's change.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CarrierRescheduleDto {
    pub starts_at: DateTime<Utc>,
    #[serde(default)]
    pub dock_id: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Book my loads
///
/// At least `appointment_min_notice_hours` ahead and at most `appointment_booking_days`; the
/// warehouse is told.
#[utoipa::path(post, tag = "Carrier portal", path = "/api/carrier/appointments", request_body = CarrierBookingDto,
    params(("companyId" = Option<i64>, Query, description = "Staff only")),
    responses((status = 201, body = super::Appointment), (status = 404, description = "A load isn't theirs"), (status = 409, description = "Taken, or too soon")))]
#[post("/carrier/appointments")]
pub async fn post_appointment(
    web::Query(q): web::Query<HashMap<String, String>>,
    web::Json(dto): web::Json<CarrierBookingDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let b = scope(&user, &q, &app).await?;
    let booking = service::AppointmentDto {
        warehouse_id: None,
        load_ids: dto.load_ids,
        starts_at: dto.starts_at,
        dock_id: dto.dock_id,
        minutes: None,
        reference: dto.reference,
        contact_email: dto.contact_email,
        note: dto.note,
    };
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let id = service::book(&mut trans, &app, b, &booking).await?;
    let a = service::find(&mut trans, &app, id).await?;
    trans.commit().await.map_err(internal)?;
    integrations::emit(&app, event::APPOINTMENT_BOOKED, service::event_data(&a));
    service::tell_carrier(&app, &a, "booked");
    Ok(HttpResponse::Created().json(a))
}

/// Move my appointment
#[utoipa::path(put, tag = "Carrier portal", path = "/api/carrier/appointments/{id}", request_body = CarrierRescheduleDto,
    params(("id" = i64, Path, description = "The appointment"), ("companyId" = Option<i64>, Query, description = "Staff only")),
    responses((status = 200, body = super::Appointment), (status = 404, description = "Not theirs"), (status = 409, description = "Taken, too soon, or not booked any more")))]
#[put("/carrier/appointments/{id}")]
pub async fn put_appointment(
    path: web::Path<i64>,
    web::Query(q): web::Query<HashMap<String, String>>,
    web::Json(dto): web::Json<CarrierRescheduleDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let b = scope(&user, &q, &app).await?;
    let change = service::RescheduleDto { starts_at: Some(dto.starts_at), dock_id: dto.dock_id, note: dto.note, ..Default::default() };
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let a = service::reschedule(&mut trans, &app, b, path.into_inner(), &change).await?;
    trans.commit().await.map_err(internal)?;
    integrations::emit(&app, event::APPOINTMENT_CHANGED, service::event_data(&a));
    service::tell_carrier(&app, &a, "changed");
    Ok(HttpResponse::Ok().json(a))
}

/// Cancel my appointment
#[utoipa::path(put, tag = "Carrier portal", path = "/api/carrier/appointments/{id}/cancel",
    params(("id" = i64, Path, description = "The appointment"), ("companyId" = Option<i64>, Query, description = "Staff only")),
    responses((status = 200, body = super::Appointment), (status = 404, description = "Not theirs"), (status = 409, description = "Too soon, or not booked")))]
#[put("/carrier/appointments/{id}/cancel")]
pub async fn put_cancel(path: web::Path<i64>, web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let b = scope(&user, &q, &app).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let a = service::cancel(&mut trans, &app, b, path.into_inner()).await?;
    trans.commit().await.map_err(internal)?;
    integrations::emit(&app, event::APPOINTMENT_CANCELLED, service::event_data(&a));
    service::tell_carrier(&app, &a, "cancelled");
    Ok(HttpResponse::Ok().json(a))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_loads).service(get_availability).service(get_appointments).service(post_appointment).service(put_appointment).service(put_cancel);
}
