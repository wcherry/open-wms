//! The load schedule (`/api/schedules/loads`) and worker shift editing
//! (`/api/schedules/assignments`, `/api/schedules/copy`). Reading worker schedules is
//! `GET /api/schedules` in `warehouses`.

mod service;

use std::collections::HashMap;

use actix_web::web::Query;
use actix_web::{get, post, put, web, Error, HttpResponse};
use chrono::NaiveDate;
use log::info;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_date, query_i64, AppState, FlowError};

pub use service::{build_schedule_for_loads, ScheduledWork, ShiftLoadSchedule};
use service::*;

/// The shift to build a load schedule for.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BuildScheduleDto {
    pub warehouse_id: i64,
    /// The shift's code, `YYYY-MM-DD-N`
    pub shift_id: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BuildScheduleResponse {
    pub message: String,
    pub work: Vec<ScheduledWork>,
}

/// Puts a worker on a shift, or gives them the day off.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentDto {
    pub warehouse_id: i64,
    pub worker_id: i64,
    #[schema(value_type = String, format = Date)]
    pub date: NaiveDate,
    /// 1, 2 or 3; null or absent for a day off
    pub shift_number: Option<i64>,
}

/// Copies one week's shift assignments onto another.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CopyWeekDto {
    /// 0 for every warehouse
    #[serde(default)]
    pub warehouse_id: i64,
    /// The first day of the week to copy
    #[schema(value_type = String, format = Date)]
    pub from_date: NaiveDate,
    /// The first day of the week to copy onto
    #[schema(value_type = String, format = Date)]
    pub to_date: NaiveDate,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CopyWeekResponse {
    /// How many assignments were copied
    pub copied: usize,
}

/// The load schedule for a day
///
/// Every shift starting on the date, with the loads expected during it and the workers
/// scheduled to each load.
#[utoipa::path(
    get,
    tag = "Schedules",
    path = "/api/schedules/loads",
    params(
        ("warehouseId" = i64, Query, description = "Warehouse id (0 or absent for all)"),
        ("date" = String, Query, description = "YYYY-MM-DD (defaults to today)"),
    ),
    responses(
        (status = 200, body = Vec<ShiftLoadSchedule>, description = "The day's shifts and their loads"),
        (status = 400, description = "Bad warehouse id or date"),
    ),
)]
#[get("/schedules/loads")]
pub async fn get_load_schedule(
    Query(query): Query<HashMap<String, String>>,
    _user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let date = query_date(&query, "date", chrono::Utc::now().date_naive())?;
    let mut conn = app_state.pool.acquire().await.map_err(FlowError::from)?;
    let schedule = find_load_schedule(warehouse_id, date, &mut conn).await?;
    Ok(HttpResponse::Ok().json(schedule))
}

/// Build the load schedule for a shift
///
/// Splits each open load expected during the shift into units (pallets, or lines for a
/// shipping load with no pallets yet) and gives each to the worker free first. Replaces the
/// shift's previous schedule. Admin only.
#[utoipa::path(
    post,
    tag = "Schedules",
    path = "/api/schedules/loads",
    request_body = BuildScheduleDto,
    responses(
        (status = 200, body = BuildScheduleResponse, description = "The schedule was built and saved"),
        (status = 400, description = "No workers are assigned to the shift"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such shift in the warehouse"),
    ),
)]
#[post("/schedules/loads")]
pub async fn post_build_load_schedule(
    web::Json(body): web::Json<BuildScheduleDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageOperations)?;
    let work = build_schedule_for_loads(body.warehouse_id, &body.shift_id, user.user_id, &app_state).await?;
    let loads = work.iter().map(|w| w.load_id).collect::<std::collections::HashSet<_>>().len();
    let message = format!("Scheduled {} units of work on {} loads", work.len(), loads);
    info!("User {} built the load schedule for shift {} in warehouse {}: {}", user.user_id, body.shift_id, body.warehouse_id, message);
    Ok(HttpResponse::Ok().json(BuildScheduleResponse { message, work }))
}

/// Put a worker on a shift
///
/// Assigns the worker to shift 1, 2 or 3 on the date (creating the shift from the shift-time
/// settings if needed) and takes them off any other shift that day in the warehouse. A null
/// shift number gives them the day off. Admin only.
#[utoipa::path(
    put,
    tag = "Schedules",
    path = "/api/schedules/assignments",
    request_body = AssignmentDto,
    responses(
        (status = 200, description = "The worker's schedule for the day: `{shiftId}` (null for a day off)"),
        (status = 400, description = "Bad shift number or unknown warehouse"),
        (status = 403, description = "The caller is not an admin"),
        (status = 404, description = "No such worker"),
    ),
)]
#[put("/schedules/assignments")]
pub async fn put_assignment(
    web::Json(body): web::Json<AssignmentDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageWorkforce)?;
    let shift_id = assign_worker(&app_state, body.warehouse_id, body.worker_id, body.date, body.shift_number, user.user_id).await?;
    info!("User {} set worker {} on {} to shift {:?}", user.user_id, body.worker_id, body.date, body.shift_number);
    Ok(HttpResponse::Ok().json(serde_json::json!({ "shiftId": shift_id })))
}

/// Copy a week of shifts
///
/// Copies every assignment in the 7 days from `fromDate` onto the same weekday and shift
/// number in the week from `toDate`. Workers who already have a shift on a target day keep
/// it. Admin only.
#[utoipa::path(
    post,
    tag = "Schedules",
    path = "/api/schedules/copy",
    request_body = CopyWeekDto,
    responses(
        (status = 200, body = CopyWeekResponse, description = "How many assignments were copied"),
        (status = 400, description = "The weeks are the same"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[post("/schedules/copy")]
pub async fn post_copy_week(
    web::Json(body): web::Json<CopyWeekDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageWorkforce)?;
    let copied = copy_week(&app_state, body.warehouse_id, body.from_date, body.to_date, user.user_id).await?;
    info!("User {} copied {} shift assignments from {} to {}", user.user_id, copied, body.from_date, body.to_date);
    Ok(HttpResponse::Ok().json(CopyWeekResponse { copied }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_load_schedule)
        .service(post_build_load_schedule)
        .service(put_assignment)
        .service(post_copy_week);
}
