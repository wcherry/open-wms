//! Waves and wave templates (agent_docs/design.md §17.6).

pub mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, require_floor, Permission};
use crate::common::{query_i64, AppState, ServiceError};
use crate::orders::service::emit_changes;

pub use service::{Cluster, ReleasedWave, StartClusterDto, Wave, WaveDetail, WaveDto, WavePreview, WaveTemplate, WaveTemplateDto};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// Wave templates
#[utoipa::path(tag = "Waves", path = "/api/wave-templates", params(("warehouseId" = Option<i64>, Query)), responses((status = 200, body = Vec<WaveTemplate>)))]
#[get("/wave-templates")]
pub async fn get_wave_templates(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_templates(&mut conn, query_i64(&q, "warehouseId", 0)?).await?))
}

/// Save a wave template. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Waves", path = "/api/wave-templates", request_body = WaveTemplateDto,
    responses((status = 200, body = WaveTemplate), (status = 400), (status = 409, description = "The name is taken")))]
#[post("/wave-templates")]
pub async fn post_wave_template(web::Json(body): web::Json<WaveTemplateDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_template(&mut conn, None, &body, user.user_id).await?))
}

/// Change a wave template. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Waves", path = "/api/wave-templates/{id}", params(("id" = i64, Path)), request_body = WaveTemplateDto,
    responses((status = 200, body = WaveTemplate), (status = 400), (status = 404), (status = 409)))]
#[put("/wave-templates/{id}")]
pub async fn put_wave_template(path: web::Path<i64>, web::Json(body): web::Json<WaveTemplateDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_template(&mut conn, Some(path.into_inner()), &body, user.user_id).await?))
}

/// Retire a wave template. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Waves", path = "/api/wave-templates/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 404)))]
#[delete("/wave-templates/{id}")]
pub async fn delete_wave_template(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    delete_template(&mut conn, path.into_inner(), user.user_id).await?;
    Ok(HttpResponse::NoContent().finish())
}

/// The orders a wave would take now, with lines, quantity and estimated tasks
#[utoipa::path(tag = "Waves", path = "/api/waves/preview", request_body = WaveDto, responses((status = 200, body = WavePreview), (status = 400), (status = 404)))]
#[post("/waves/preview")]
pub async fn post_wave_preview(web::Json(body): web::Json<WaveDto>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let (rules, ..) = resolve(&mut conn, &body).await?;
    Ok(HttpResponse::Ok().json(preview(&mut conn, &rules).await?))
}

/// Plan a wave of the orders its rules (or template) select now. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Waves", path = "/api/waves", request_body = WaveDto,
    responses((status = 200, body = WaveDetail), (status = 400, description = "No orders match, or bad rules"), (status = 404)))]
// Waves read the orders and then write tasks: take the write lock up front (see begin_write).
#[post("/waves")]
pub async fn post_wave(web::Json(body): web::Json<WaveDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::tasks::floor::begin_write(&app.pool).await.map_err(internal)?;
    let wave = create_wave(&mut trans, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(wave))
}

/// Waves with their progress: open ones first, by cutoff
#[utoipa::path(tag = "Waves", path = "/api/waves",
    params(("warehouseId" = Option<i64>, Query), ("status" = Option<String>, Query, description = "One status, or several separated by commas")),
    responses((status = 200, body = Vec<Wave>), (status = 400)))]
#[get("/waves")]
pub async fn get_waves(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let statuses: Vec<String> = q.get("status").map(|s| s.split(',').map(|x| x.trim().to_uppercase()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    if let Some(bad) = statuses.iter().find(|s| !wave_status::ALL.contains(&s.as_str())) {
        return Err(ServiceError::BadRequest(format!("status must be one of {}: {bad}", wave_status::ALL.join(", "))).into());
    }
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_waves(&mut conn, query_i64(&q, "warehouseId", 0)?, &statuses).await?))
}

/// A wave: its orders, and progress by zone and by picker
#[utoipa::path(tag = "Waves", path = "/api/waves/{id}", params(("id" = i64, Path)), responses((status = 200, body = WaveDetail), (status = 404)))]
#[get("/waves/{id}")]
pub async fn get_wave(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_detail(&mut conn, path.into_inner()).await?))
}

/// Release a planned wave: allocate its orders and hand out its tasks. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Waves", path = "/api/waves/{id}/release", params(("id" = i64, Path)),
    responses((status = 200, body = ReleasedWave), (status = 404), (status = 409, description = "Not planned (released already, or cancelled)")))]
#[put("/waves/{id}/release")]
pub async fn put_release_wave(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut trans = crate::tasks::floor::begin_write(&app.pool).await.map_err(internal)?;
    let (released, changes) = release_wave(&mut trans, id, &user).await?;
    trans.commit().await.map_err(internal)?;
    emit_changes(&app, &changes);
    info!("User {} released wave {id}: {} tasks", user.user_id, released.wave.wave.tasks_total);
    Ok(HttpResponse::Ok().json(released))
}

/// Cancel a wave; once released, its pending picks are cancelled. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Waves", path = "/api/waves/{id}/cancel", params(("id" = i64, Path)),
    responses((status = 200, body = WaveDetail), (status = 404), (status = 409, description = "Done or cancelled already")))]
#[put("/waves/{id}/cancel")]
pub async fn put_cancel_wave(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::tasks::floor::begin_write(&app.pool).await.map_err(internal)?;
    let (wave, changes) = cancel_wave(&mut trans, path.into_inner(), &user).await?;
    trans.commit().await.map_err(internal)?;
    emit_changes(&app, &changes);
    Ok(HttpResponse::Ok().json(wave))
}

/// Start a cluster pick
///
/// Takes up to the wave's cluster size of orders from the most urgent released CLUSTER wave, one
/// per scanned tote. Their tasks come next from "Get next task", each saying which tote. Floor work.
#[utoipa::path(tag = "Tasks", path = "/api/tasks/cluster", request_body = StartClusterDto,
    responses((status = 200, body = Cluster, description = "`totes` is empty when no cluster wave has work"), (status = 400), (status = 409, description = "A tote is in use")))]
#[post("/tasks/cluster")]
pub async fn post_cluster(web::Json(body): web::Json<StartClusterDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::tasks::floor::begin_write(&app.pool).await.map_err(internal)?;
    let cluster = start_cluster(&mut trans, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(cluster))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_wave_templates)
        .service(post_wave_template)
        .service(put_wave_template)
        .service(delete_wave_template)
        .service(post_wave_preview)
        .service(post_wave)
        .service(get_waves)
        .service(get_wave)
        .service(put_release_wave)
        .service(put_cancel_wave)
        .service(post_cluster);
}
