//! Yard management endpoints (agent_docs/design.md §19.3): the yard (spots, docks, trailers),
//! yard spots, trailers, yard moves and the jockey's handheld queue, carriers' free time, and the
//! dwell and detention report. The gate (`src/gate`) brings trailers in and takes them out.

pub mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use chrono::{Duration, NaiveDate, Utc};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{self, require, Permission};
use crate::common::{query_i64, AppState, ServiceError};
use crate::dto::CreateResponseDto;
use crate::reports::{csv_response, wants_csv};

pub use service::{DwellRow, Placement, TrailerDto, Yard, YardMoveDto, YardSpot, YardSpotDto, YardTrailer};

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn date(q: &HashMap<String, String>, key: &str, default: NaiveDate) -> Result<NaiveDate, Error> {
    match q.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(default),
        Some(v) => NaiveDate::parse_from_str(v, "%Y-%m-%d").map_err(|_| ServiceError::BadRequest(format!("{key} is a date, YYYY-MM-DD")).into()),
    }
}

/// The yard
///
/// A warehouse's yard spots, its docks with the trailer at each, and the trailers on site (the
/// longest waiting first) with their place, state, loads, dwell and detention.
#[utoipa::path(get, tag = "Yard", path = "/api/yard", params(("warehouseId" = i64, Query, description = "The warehouse")),
    responses((status = 200, body = Yard)))]
#[get("/yard")]
async fn get_yard(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::yard(&mut conn, warehouse_id).await?))
}

/// A warehouse's yard spots
#[utoipa::path(get, tag = "Yard", path = "/api/warehouses/{id}/yard-spots", params(("id" = i64, Path)), responses((status = 200, body = Vec<YardSpot>)))]
#[get("/warehouses/{id}/yard-spots")]
async fn get_spots(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::spots(&mut conn, path.into_inner()).await?))
}

/// Add a yard spot
#[utoipa::path(post, tag = "Yard", path = "/api/warehouses/{id}/yard-spots", params(("id" = i64, Path)), request_body = YardSpotDto,
    responses((status = 200, body = CreateResponseDto), (status = 400), (status = 404), (status = 409, description = "The name is taken")))]
#[post("/warehouses/{id}/yard-spots")]
async fn post_spot(path: web::Path<i64>, web::Json(body): web::Json<YardSpotDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let id = service::save_spot(&mut conn, path.into_inner(), None, &body, user.user_id).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: format!("Added yard spot {}", body.name.trim()) }))
}

/// Change a yard spot
#[utoipa::path(put, tag = "Yard", path = "/api/warehouses/{id}/yard-spots/{spotId}", params(("id" = i64, Path), ("spotId" = i64, Path)), request_body = YardSpotDto,
    responses((status = 200, body = CreateResponseDto), (status = 400), (status = 404), (status = 409)))]
#[put("/warehouses/{id}/yard-spots/{spot_id}")]
async fn put_spot(path: web::Path<(i64, i64)>, web::Json(body): web::Json<YardSpotDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let (warehouse_id, spot_id) = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let id = service::save_spot(&mut conn, warehouse_id, Some(spot_id), &body, user.user_id).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: format!("Saved yard spot {}", body.name.trim()) }))
}

/// Remove a yard spot
///
/// Refused (409) while a trailer is on it or a yard move goes there.
#[utoipa::path(delete, tag = "Yard", path = "/api/warehouses/{id}/yard-spots/{spotId}", params(("id" = i64, Path), ("spotId" = i64, Path)),
    responses((status = 200, body = CreateResponseDto), (status = 404), (status = 409)))]
#[delete("/warehouses/{id}/yard-spots/{spot_id}")]
async fn delete_spot(path: web::Path<(i64, i64)>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageSettings)?;
    let (_, spot_id) = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    service::remove_spot(&mut conn, spot_id, user.user_id).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: spot_id, message: format!("Removed yard spot {spot_id}") }))
}

/// One trailer
#[utoipa::path(get, tag = "Yard", path = "/api/yard/trailers/{id}", params(("id" = i64, Path)), responses((status = 200, body = YardTrailer), (status = 404)))]
#[get("/yard/trailers/{id}")]
async fn get_trailer(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::find_trailer(&mut conn, path.into_inner()).await?))
}

/// Change a trailer's state, seal or note
#[utoipa::path(put, tag = "Yard", path = "/api/yard/trailers/{id}", params(("id" = i64, Path)), request_body = TrailerDto,
    responses((status = 200, body = YardTrailer), (status = 400), (status = 404), (status = 409, description = "It has left")))]
#[put("/yard/trailers/{id}")]
async fn put_trailer(path: web::Path<i64>, web::Json(body): web::Json<TrailerDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::set_trailer(&mut conn, path.into_inner(), &body, user.user_id).await?))
}

/// Make a yard move
///
/// A YARD_MOVE task for the jockey: the trailer to a spot or a dock. 409 when the destination
/// has a trailer at it or one moving to it, when the trailer already has a move, or when it is at
/// a dock where one of its loads is being unloaded or loaded.
#[utoipa::path(post, tag = "Yard", path = "/api/yard/moves", request_body = YardMoveDto,
    responses((status = 200, body = CreateResponseDto), (status = 400), (status = 404), (status = 409)))]
#[post("/yard/moves")]
async fn post_move(web::Json(body): web::Json<YardMoveDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let id = service::create_move(&mut trans, &body, user.user_id).await?;
    let task = crate::tasks::floor::find_task(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: task.title }))
}

/// Scanning the destination of a yard move.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmMoveDto {
    /// The destination's scan code (or its name)
    pub scan_code: String,
}

/// Confirm a yard move
///
/// The jockey scans the destination. At a dock, the trailer's loads go to that dock, and those not
/// yet arrived move AT_DOCK (their appointments follow). Online only.
#[utoipa::path(put, tag = "Yard", path = "/api/yard/moves/{id}/confirm", params(("id" = i64, Path)), request_body = ConfirmMoveDto,
    responses((status = 200, body = CreateResponseDto), (status = 400, description = "Not the destination's code"), (status = 404),
        (status = 409, description = "The destination isn't free, the task is someone else's, or the trailer can't leave its dock")))]
#[put("/yard/moves/{id}/confirm")]
async fn put_confirm(path: web::Path<i64>, web::Json(body): web::Json<ConfirmMoveDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let moved = match service::confirm_move(&mut trans, id, &body.scan_code, &user).await {
        Ok(m) => m,
        Err(e) => {
            // A wrong scan is recorded on the task (labor quality, §21.2)
            trans.commit().await.map_err(internal)?;
            return Err(e.into());
        }
    };
    crate::tasks::floor::sync_floor_tasks(&mut trans, None, user.user_id).await.map_err(internal)?;
    trans.commit().await.map_err(internal)?;
    service::after_move(&app, &moved, &user).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: moved.message }))
}

/// The jockey's next yard move
///
/// Claims the next YARD_MOVE task for the caller (one already theirs first): the most urgent, then
/// the oldest. Anyone with floor work may take yard moves.
#[utoipa::path(get, tag = "Mobile", path = "/api/mobile/yard-moves/next", params(("warehouseId" = i64, Query, description = "The warehouse")),
    responses((status = 200, body = crate::mobile::work::WorkTask), (status = 204, description = "No yard moves")))]
#[get("/mobile/yard-moves/next")]
async fn get_next_move(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let kinds = [crate::tasks::floor::kind::YARD_MOVE.to_string()];
    let task = crate::mobile::work::next_task(&user, warehouse_id, Some(&kinds), &[], None, &app).await?;
    Ok(match task {
        Some(task) => HttpResponse::Ok().json(task),
        None => HttpResponse::NoContent().finish(),
    })
}

/// A carrier's free time in the yard.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FreeHoursDto {
    /// 0 to 72 hours
    pub detention_free_hours: i64,
}

/// Set a carrier's free time before detention
#[utoipa::path(put, tag = "Yard", path = "/api/companies/{id}/detention-free-hours", params(("id" = i64, Path)), request_body = FreeHoursDto,
    responses((status = 200, body = CreateResponseDto), (status = 400), (status = 404)))]
#[put("/companies/{id}/detention-free-hours")]
async fn put_free_hours(path: web::Path<i64>, web::Json(body): web::Json<FreeHoursDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    service::set_free_hours(&mut conn, id, body.detention_free_hours, user.user_id).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: format!("Free time is {} hours", body.detention_free_hours) }))
}

/// Yard dwell and detention
///
/// Per carrier and month of arrival (the warehouse's days): trailers, still on site, average and longest dwell,
/// trailers detained and detention hours (time past the carrier's free time).
#[utoipa::path(get, tag = "Yard", path = "/api/reports/yard-dwell",
    params(
        ("warehouseId" = i64, Query, description = "The warehouse"),
        ("from" = Option<String>, Query, description = "First arrival day (default 90 days ago)"),
        ("to" = Option<String>, Query, description = "Last arrival day (default today)"),
        ("format" = Option<String>, Query, description = "json (default) or csv"),
    ),
    responses((status = 200, body = Vec<DwellRow>)))]
#[get("/reports/yard-dwell")]
async fn get_dwell(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let tz = crate::common::warehouse_tz(&app, warehouse_id);
    let to = date(&q, "to", Utc::now().with_timezone(&tz).date_naive())?;
    let from = date(&q, "from", to - Duration::days(89))?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let rows = service::dwell_report(&mut conn, warehouse_id, from, to, tz).await?;
    if wants_csv(&q) {
        return Ok(csv_response(&format!("yard-dwell-{from}-to-{to}.csv"), service::dwell_csv(&rows)));
    }
    Ok(HttpResponse::Ok().json(rows))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_yard)
        .service(get_spots)
        .service(post_spot)
        .service(put_spot)
        .service(delete_spot)
        .service(get_trailer)
        .service(put_trailer)
        .service(post_move)
        .service(put_confirm)
        .service(get_next_move)
        .service(put_free_hours)
        .service(get_dwell);
}
