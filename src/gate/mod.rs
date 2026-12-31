//! Gate check-in (agent_docs/design.md §15.7): trucks, trailers and drivers arriving at a
//! warehouse. A visit is a `container_details` row linked to its loads by `container_loads`.
//! Floor work (FLOOR_WORK or an active worker record).

use actix_web::{get, post, put, web, Error, HttpResponse};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow};
use std::collections::HashMap;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac;
use crate::common::{query_i64, AppState, FlowError, FlowResult, ServiceError};
use crate::integrations::{self, event};
use crate::sql;

pub const CHECKED_IN: &str = "CHECKED_IN";
pub const CHECKED_OUT: &str = "CHECKED_OUT";

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GateVisit {
    pub id: i64,
    pub warehouse_id: Option<i64>,
    pub status: String,
    pub container_type: String,
    pub trailer_number: Option<String>,
    pub plate_number: Option<String>,
    pub seal_number: Option<String>,
    pub carrier_company_id: Option<i64>,
    pub carrier_name: Option<String>,
    pub driver_name: Option<String>,
    pub driver_phone: Option<String>,
    pub driver_license: Option<String>,
    pub driver_license_state: Option<String>,
    pub notes: Option<String>,
    pub checked_in_at: Option<DateTime<Utc>>,
    pub checked_out_at: Option<DateTime<Utc>>,
    /// The loads the truck brings or collects, comma-separated ids
    #[sqlx(default)]
    #[serde(skip)]
    pub load_list: Option<String>,
    #[sqlx(skip)]
    pub load_ids: Vec<i64>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CheckInDto {
    pub warehouse_id: i64,
    /// TRAILER or CONTAINER (default TRAILER)
    #[serde(default)]
    pub container_type: Option<String>,
    #[serde(default)]
    pub trailer_number: Option<String>,
    pub plate_number: String,
    #[serde(default)]
    pub seal_number: Option<String>,
    #[serde(default)]
    pub carrier_company_id: Option<i64>,
    /// A carrier not in the companies list
    #[serde(default)]
    pub carrier_name: Option<String>,
    pub driver_name: String,
    #[serde(default)]
    pub driver_phone: Option<String>,
    #[serde(default)]
    pub driver_license: Option<String>,
    #[serde(default)]
    pub driver_license_state: Option<String>,
    /// Loads by id
    #[serde(default)]
    pub load_ids: Vec<i64>,
    /// Loads by reference (PO/BOL/ASN) number, as the driver's paperwork shows it
    #[serde(default)]
    pub reference_numbers: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
    /// A trailer already in the yard that this truck takes away (a hook; design.md §19.3). It
    /// leaves at check-out.
    #[serde(default)]
    pub hook_trailer_number: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CheckInResponse {
    pub id: i64,
    pub load_ids: Vec<i64>,
    /// Each load's dock, where it has one, to send the driver to
    pub docks: Vec<String>,
    pub message: String,
    /// The dock appointment matched, and whether the truck is early, on time or late
    /// (design.md §19.1); UNSCHEDULED when it has none
    pub appointment: crate::appointments::Arrival,
    /// Where the truck's trailer was put in the yard, when a trailer number was given (design.md §19.3)
    pub trailer: Option<crate::yard::Placement>,
    /// The yard trailer this truck takes away, if it hooks one
    pub hooked_trailer_id: Option<i64>,
}

/// Checking a truck out.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CheckOutDto {
    /// The driver leaves without the trailer they brought: it stays in the yard (a drop)
    #[serde(default)]
    pub drop_trailer: bool,
}

fn visit_select() -> String {
    format!("SELECT c.id, c.warehouse_id, c.status, c.container_type, c.trailer_number, c.plate_number, c.seal_number,
    c.carrier_company_id, COALESCE(co.name, c.carrier_name) AS carrier_name, c.driver_name, c.driver_phone, c.driver_license,
    c.driver_license_state, c.notes, c.checked_in_at, c.checked_out_at,
    (SELECT {} FROM container_loads cl WHERE cl.container_id = c.id) AS load_list
    FROM container_details c LEFT JOIN companies co ON co.id = c.carrier_company_id", sql::list_agg("cl.load_id"))
}

fn with_loads(mut v: GateVisit) -> GateVisit {
    v.load_ids = v.load_list.take().unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
    v
}

fn required(value: &str, what: &str) -> FlowResult<String> {
    let v = value.trim();
    if v.is_empty() || v.len() > 64 {
        return Err(FlowError::Invalid(format!("{what} is needed (up to 64 characters)")));
    }
    Ok(v.to_string())
}

fn optional(value: &Option<String>) -> Option<String> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(|v| v.chars().take(256).collect())
}

pub async fn check_in(dto: &CheckInDto, user: &AuthenticatedUser, app: &AppState) -> FlowResult<CheckInResponse> {
    let pool = &app.pool;
    let plate = required(&dto.plate_number, "The plate number")?;
    let driver = required(&dto.driver_name, "The driver's name")?;
    let container_type = dto.container_type.as_deref().unwrap_or("TRAILER").trim().to_uppercase();
    if container_type != "TRAILER" && container_type != "CONTAINER" {
        return Err(FlowError::Invalid("The type is TRAILER or CONTAINER".to_string()));
    }
    let state = optional(&dto.driver_license_state).map(|s| s.to_uppercase());
    if state.as_ref().is_some_and(|s| s.len() > 2) {
        return Err(FlowError::Invalid("The license state is a 2-letter code".to_string()));
    }
    let mut trans = crate::db::begin_write(&pool).await?;
    let warehouse: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)").bind(dto.warehouse_id).fetch_one(&mut *trans).await?;
    if !warehouse {
        return Err(FlowError::Invalid(format!("Unknown warehouse {}", dto.warehouse_id)));
    }
    if let Some(carrier) = dto.carrier_company_id {
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND is_carrier AND active)").bind(carrier).fetch_one(&mut *trans).await?;
        if !ok {
            return Err(FlowError::Invalid(format!("Company {carrier} isn't a carrier")));
        }
    }
    let on_site: Option<i64> = query_scalar("SELECT id FROM container_details WHERE warehouse_id = ? AND status = ? AND upper(plate_number) = upper(?)")
        .bind(dto.warehouse_id)
        .bind(CHECKED_IN)
        .bind(&plate)
        .fetch_optional(&mut *trans)
        .await?;
    if let Some(id) = on_site {
        return Err(FlowError::Conflict(format!("Plate {plate} is already checked in (visit {id})")));
    }

    // The loads: by id, or by reference number among the warehouse's open loads.
    let mut load_ids: Vec<i64> = Vec::new();
    for id in &dto.load_ids {
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM loads WHERE id = ? AND warehouse_id = ? AND active AND status NOT IN ('COMPLETED', 'CANCELLED'))")
            .bind(id)
            .bind(dto.warehouse_id)
            .fetch_one(&mut *trans)
            .await?;
        if !ok {
            return Err(FlowError::Invalid(format!("Load {id} isn't an open load at this warehouse")));
        }
        load_ids.push(*id);
    }
    for reference in dto.reference_numbers.iter().map(|r| r.trim()).filter(|r| !r.is_empty()) {
        let found: Option<i64> = query_scalar(
            "SELECT id FROM loads WHERE warehouse_id = ? AND reference_number = ? AND active AND status NOT IN ('COMPLETED', 'CANCELLED') ORDER BY id DESC LIMIT 1",
        )
        .bind(dto.warehouse_id)
        .bind(reference)
        .fetch_optional(&mut *trans)
        .await?;
        let id = found.ok_or_else(|| FlowError::Invalid(format!("No open load has reference {reference}")))?;
        load_ids.push(id);
    }
    // The truck's appointment, by its loads, paperwork or carrier; its loads come with it
    let references: Vec<String> = dto.reference_numbers.iter().map(|r| r.trim().to_string()).collect();
    let arrival = crate::appointments::service::arrive(&mut trans, app, dto.warehouse_id, &load_ids, &references, dto.carrier_company_id, user.user_id).await?;
    load_ids.extend(arrival.load_ids.iter().copied());
    load_ids.sort_unstable();
    load_ids.dedup();

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO container_details (container_type, plate_number, trailer_number, seal_number, number_of_containers, carrier_company_id, carrier_name,
            driver_name, driver_phone, driver_license, driver_license_state, warehouse_id, status, checked_in_at, notes, created_at, updated_at, created_by, updated_by)
         VALUES (?, ?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?, CURRENT_TIMESTAMP, ?, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP, ?, ?) RETURNING id",
    )
    .bind(&container_type)
    .bind(&plate)
    .bind(optional(&dto.trailer_number))
    .bind(optional(&dto.seal_number))
    .bind(dto.carrier_company_id)
    .bind(optional(&dto.carrier_name))
    .bind(&driver)
    .bind(optional(&dto.driver_phone))
    .bind(optional(&dto.driver_license))
    .bind(state)
    .bind(dto.warehouse_id)
    .bind(CHECKED_IN)
    .bind(optional(&dto.notes))
    .bind(user.user_id)
    .bind(user.user_id)
    .fetch_one(&mut *trans)
    .await?
    ;
    // The trailer comes into the yard: at its appointment's dock when free, else a spot (§19.3).
    // A truck that also hooks a trailer (a swap) brings the receiving loads and takes the rest.
    let hooking = dto.hook_trailer_number.as_deref().map(str::trim).filter(|h| !h.is_empty());
    let bringing = optional(&dto.trailer_number).is_some();
    let mut inbound_ids = Vec::new();
    let mut outbound_ids = Vec::new();
    for load_id in &load_ids {
        let t: String = query_scalar("SELECT load_type FROM loads WHERE id = ?").bind(load_id).fetch_one(&mut *trans).await?;
        if t == "RECEIVING" { inbound_ids.push(*load_id) } else { outbound_ids.push(*load_id) }
    }
    let trailer = match optional(&dto.trailer_number) {
        Some(number) => {
            let appointment_dock: Option<i64> = match arrival.appointment_id {
                Some(a) => query_scalar("SELECT dock_id FROM dock_appointments WHERE id = ?").bind(a).fetch_one(&mut *trans).await?,
                None => None,
            };
            let arriving = crate::yard::service::Arriving {
                warehouse_id: dto.warehouse_id,
                visit_id: id,
                trailer_number: &number,
                carrier_company_id: dto.carrier_company_id,
                carrier_name: optional(&dto.carrier_name),
                seal_number: optional(&dto.seal_number),
                load_ids: if hooking.is_some() { &inbound_ids } else { &load_ids },
                appointment_dock_id: appointment_dock,
            };
            Some(crate::yard::service::arrive(&mut trans, &arriving, user.user_id).await?)
        }
        None => None,
    };
    let hooked_trailer_id = match hooking {
        Some(number) => Some(crate::yard::service::hook(&mut trans, dto.warehouse_id, id, number, if bringing { &outbound_ids } else { &load_ids }, user.user_id).await?),
        None => None,
    };
    let mut docks = Vec::new();
    for load_id in &load_ids {
        query("INSERT INTO container_loads (container_id, load_id) VALUES (?, ?)").bind(id).bind(load_id).execute(&mut *trans).await?;
        // A carrier given at the gate fills in a load that has none.
        if let Some(carrier) = dto.carrier_company_id {
            query("UPDATE loads SET carrier_company_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND carrier_company_id IS NULL").bind(carrier).bind(user.user_id).bind(load_id).execute(&mut *trans).await?;
        }
        let dock: Option<String> = query_scalar("SELECT d.name FROM loads l JOIN docks d ON d.id = l.dock_id WHERE l.id = ?").bind(load_id).fetch_optional(&mut *trans).await?;
        if let Some(dock) = dock {
            docks.push(format!("Load {load_id}: {dock}"));
        }
    }
    trans.commit().await?;
    // A trailer put straight at its dock is there: its loads go AT_DOCK, as after a yard move (KI-61, KI-107).
    if let Some(t) = trailer.as_ref().filter(|t| t.dock_id.is_some()) {
        let moved = crate::yard::service::Moved { trailer_id: t.trailer_id, message: String::new(), dock_id: t.dock_id };
        crate::yard::service::after_move(app, &moved, user).await?;
    }
    let mut message = if docks.is_empty() { format!("Checked in {plate}") } else { format!("Checked in {plate}; go to {}", docks.join(", ")) };
    match (arrival.appointment_id, arrival.minutes) {
        (Some(a), Some(m)) => {
            let how = match arrival.arrival.as_str() {
                "EARLY" => format!("{} min early", -m),
                "LATE" => format!("{m} min late"),
                _ => "on time".to_string(),
            };
            message.push_str(&format!(" (appointment {a}, {how})"));
        }
        _ => message.push_str(" (no appointment)"),
    }
    if let Some(t) = &trailer {
        message.push_str(&format!("; trailer {}: {}", t.trailer_number, t.location));
    }
    if hooked_trailer_id.is_some() {
        message.push_str(&format!("; collect trailer {}", dto.hook_trailer_number.as_deref().unwrap_or_default().trim()));
    }
    Ok(CheckInResponse { id, load_ids, docks, message, appointment: arrival, trailer, hooked_trailer_id })
}

/// Visits at a warehouse: those on site (default), or all of the last 7 days
#[utoipa::path(
    get, tag = "Gate", path = "/api/gate/visits",
    params(
        ("warehouseId" = i64, Query, description = "The warehouse"),
        ("all" = Option<bool>, Query, description = "Include checked-out visits of the last 7 days"),
    ),
    responses((status = 200, body = Vec<GateVisit>)),
)]
#[get("/gate/visits")]
async fn get_visits(
    web::Query(q): web::Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let all = q.get("all").is_some_and(|v| v == "true");
    let filter = if all { format!("c.status = 'CHECKED_IN' OR c.checked_in_at >= {}", sql::ago(7, "days")) } else { "c.status = 'CHECKED_IN'".to_string() };
    let visits: Vec<GateVisit> = query_as(sqlx::AssertSqlSafe(format!("{} WHERE c.warehouse_id = ? AND ({filter}) ORDER BY c.checked_in_at DESC, c.id DESC", visit_select())))
        .bind(warehouse_id)
        .fetch_all(&app.pool)
        .await
        .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    Ok(HttpResponse::Ok().json(visits.into_iter().map(with_loads).collect::<Vec<_>>()))
}

/// Check a truck in at the gate
#[utoipa::path(
    post, tag = "Gate", path = "/api/gate/check-in", request_body = CheckInDto,
    responses(
        (status = 200, body = CheckInResponse),
        (status = 400, description = "Missing plate or driver, unknown warehouse, carrier or load"),
        (status = 409, description = "That plate is already checked in"),
    ),
)]
#[post("/gate/check-in")]
async fn post_check_in(web::Json(body): web::Json<CheckInDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let result = check_in(&body, &user, &app).await?;
    if let Some(a) = result.appointment.appointment_id {
        let mut conn = app.pool.acquire().await.map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
        let appt = crate::appointments::service::find(&mut conn, &app, a).await?;
        integrations::emit(&app, event::APPOINTMENT_ARRIVED, crate::appointments::service::event_data(&appt));
    }
    integrations::emit(&app, event::GATE_CHECKED_IN, serde_json::json!({
        "visitId": result.id, "warehouseId": body.warehouse_id, "plateNumber": body.plate_number.trim(),
        "trailerNumber": body.trailer_number, "carrierCompanyId": body.carrier_company_id, "loadIds": result.load_ids,
    }));
    if let Some(t) = &result.trailer {
        let mut conn = app.pool.acquire().await.map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
        let trailer = crate::yard::service::find_trailer(&mut conn, t.trailer_id).await?;
        integrations::emit(&app, event::YARD_TRAILER_ARRIVED, crate::yard::service::event_data(&trailer));
    }
    Ok(HttpResponse::Ok().json(result))
}

/// Check a truck out
///
/// Its trailer leaves with it, unless `dropTrailer` leaves it in the yard; a trailer it hooked
/// leaves (design.md §19.3). 409 when a leaving trailer is at a dock where one of its loads is
/// being unloaded or loaded.
#[utoipa::path(
    put, tag = "Gate", path = "/api/gate/visits/{id}/check-out", params(("id" = i64, Path)), request_body(content = Option<CheckOutDto>),
    responses((status = 200, body = GateVisit), (status = 400, description = "Nothing to drop"), (status = 404),
        (status = 409, description = "Already checked out, or a trailer can't leave its dock yet")),
)]
#[put("/gate/visits/{id}/check-out")]
async fn put_check_out(path: web::Path<i64>, body: Option<web::Json<CheckOutDto>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let drop_trailer = body.map(|b| b.drop_trailer).unwrap_or(false);
    let status: Option<String> = query_scalar("SELECT status FROM container_details WHERE id = ?")
        .bind(id)
        .fetch_optional(&app.pool)
        .await
        .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    match status.as_deref() {
        None => return Err(ServiceError::NotFound(format!("Visit {id}")).into()),
        Some(CHECKED_OUT) => return Err(ServiceError::Conflict(format!("Visit {id} is already checked out")).into()),
        _ => {}
    }
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    let departed = crate::yard::service::depart_for_visit(&mut trans, id, drop_trailer, user.user_id).await?;
    query("UPDATE container_details SET status = ?, checked_out_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP, updated_by = ? WHERE id = ?")
        .bind(CHECKED_OUT)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *trans)
        .await
        .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    trans.commit().await.map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    {
        let mut conn = app.pool.acquire().await.map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
        for trailer_id in departed {
            let t = crate::yard::service::find_trailer(&mut conn, trailer_id).await?;
            integrations::emit(&app, event::YARD_TRAILER_DEPARTED, crate::yard::service::event_data(&t));
        }
    }
    let visit: GateVisit = query_as(sqlx::AssertSqlSafe(format!("{} WHERE c.id = ?", visit_select())))
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    let visit = with_loads(visit);
    integrations::emit(&app, event::GATE_CHECKED_OUT, serde_json::json!({
        "visitId": id, "warehouseId": visit.warehouse_id, "plateNumber": visit.plate_number, "loadIds": visit.load_ids,
    }));
    Ok(HttpResponse::Ok().json(visit))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_visits).service(post_check_in).service(put_check_out);
}
