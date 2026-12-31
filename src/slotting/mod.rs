//! Slotting endpoints (agent_docs/design.md §20.3): travel costs and data coverage, runs that
//! propose moves, applying the accepted ones as MOVE tasks, and setting location attributes in
//! bulk.

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, ServiceError};

pub use service::{ApplyDto, Coverage, AttributesImportResult, LocationAttributesDto, SlottingRunDto, SlottingRun};

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// What slotting knows
///
/// Each location's travel cost (base and golden-zone penalty), how many locations and items have
/// the sizes, heights and weights slotting needs, and the settings.
#[utoipa::path(get, tag = "Slotting", path = "/api/slotting/coverage", params(("warehouseId" = i64, Query)), responses((status = 200, body = Coverage)))]
#[get("/slotting/coverage")]
async fn get_coverage(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::coverage(&mut conn, &app, warehouse_id).await?))
}

/// Propose slotting moves
///
/// Ranks the pick faces (scope PICK_FACES) or every single-SKU location (ALL) by velocity and
/// proposes moving the fastest SKUs to cheaper places they fit, as a DRAFT run. Needs
/// MANAGE_OPERATIONS; 409 without an ABC run or with too few travel costs.
#[utoipa::path(post, tag = "Slotting", path = "/api/slotting/runs", request_body = SlottingRunDto,
    responses((status = 201, body = SlottingRun), (status = 400), (status = 403), (status = 409)))]
#[post("/slotting/runs")]
async fn post_run(web::Json(body): web::Json<SlottingRunDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let id = service::create_run(&mut trans, &app, &body, user.user_id).await?;
    let run = service::find_run(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Created().json(run))
}

/// Slotting runs
#[utoipa::path(get, tag = "Slotting", path = "/api/slotting/runs", params(("warehouseId" = i64, Query)), responses((status = 200, body = Vec<SlottingRun>)))]
#[get("/slotting/runs")]
async fn get_runs(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::find_runs(&mut conn, warehouse_id).await?))
}

/// A slotting run and its moves
#[utoipa::path(get, tag = "Slotting", path = "/api/slotting/runs/{id}", params(("id" = i64, Path)), responses((status = 200, body = SlottingRun), (status = 404)))]
#[get("/slotting/runs/{id}")]
async fn get_run(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::find_run(&mut conn, path.into_inner()).await?))
}

/// Apply a slotting run
///
/// Accepts the listed moves (a swap's pair with it) and rejects the rest; each accepted move
/// whose stock hasn't changed since the run gets MOVE tasks (a swap through a temporary
/// location, a leg at a time), the others are skipped with the reason. Pick faces follow their
/// stock as the tasks are confirmed. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Slotting", path = "/api/slotting/runs/{id}/apply", params(("id" = i64, Path)), request_body = ApplyDto,
    responses((status = 200, body = SlottingRun), (status = 400), (status = 403), (status = 404), (status = 409)))]
#[put("/slotting/runs/{id}/apply")]
async fn put_apply(path: web::Path<i64>, web::Json(body): web::Json<ApplyDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    service::apply(&mut trans, &app, id, &body, &user).await?;
    let run = service::find_run(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(run))
}

/// Discard a draft slotting run
#[utoipa::path(put, tag = "Slotting", path = "/api/slotting/runs/{id}/discard", params(("id" = i64, Path)),
    responses((status = 200, body = SlottingRun), (status = 403), (status = 404), (status = 409)))]
#[put("/slotting/runs/{id}/discard")]
async fn put_discard(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    service::discard(&mut trans, id).await?;
    let run = service::find_run(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(run))
}

/// Set location heights, weights and slottable in bulk
///
/// From CSV (`location` plus any of `level_height`, `max_weight`, `slottable`,
/// `pick_sequence`); all or nothing: with any error nothing changes. Needs MANAGE_OPERATIONS.
#[utoipa::path(post, tag = "Slotting", path = "/api/slotting/location-attributes", request_body = LocationAttributesDto,
    responses((status = 200, body = AttributesImportResult), (status = 400), (status = 403)))]
#[post("/slotting/location-attributes")]
async fn post_location_attributes(web::Json(body): web::Json<LocationAttributesDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let result = service::import_attributes(&mut trans, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(result))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_coverage)
        .service(post_run)
        .service(get_runs)
        .service(get_run)
        .service(put_apply)
        .service(put_discard)
        .service(post_location_attributes);
}
