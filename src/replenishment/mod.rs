//! Pick faces and replenishment (agent_docs/design.md §16.6). REPLENISH tasks are listed,
//! claimed and confirmed with the move tasks (`/tasks?kind=REPLENISH`, `/tasks/moves`).

pub mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, DbError, ServiceError};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};

pub use service::{PickFace, PickFaceDto, ReplenishmentRun};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// Faces below min with nothing in reserve raise LOW_STOCK (code 5) for the item, naming the
/// face. Returns how many were new.
pub async fn raise_no_reserve(app: &AppState, faces: &[PickFace]) -> Result<usize, DbError> {
    let mut added = 0;
    for face in faces {
        let item: Option<i64> = sqlx::query_scalar("SELECT id FROM items WHERE sku = ?").bind(&face.sku).fetch_optional(&app.pool).await?;
        let ex = ExceptionDto::new(
            format!(
                "Pick face {} for {} is at {} (min {}) and there is no reserve stock to refill it",
                face.storage_name, face.sku, face.available, face.min_qty
            ),
            face.warehouse_id,
            if face.available <= 0 { ExceptionLevel::Error } else { ExceptionLevel::Warning },
            ExceptionCode::LowStock,
            item.unwrap_or_default(),
        );
        if add_unique_exception(ex, app).await? {
            added += 1;
        }
    }
    Ok(added)
}

/// Pick faces
///
/// With their fill levels and live replenishment.
#[utoipa::path(tag = "Replenishment", path = "/api/pick-faces",
    params(("warehouseId" = Option<i64>, Query), ("sku" = Option<String>, Query), ("storageId" = Option<i64>, Query), ("all" = Option<bool>, Query, description = "Retired ones too")),
    responses((status = 200, body = Vec<PickFace>)))]
#[get("/pick-faces")]
pub async fn get_pick_faces(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let storage_id = query_i64(&q, "storageId", 0)?;
    let sku = q.get("sku").map(|s| s.trim()).filter(|s| !s.is_empty());
    let all = q.get("all").is_some_and(|v| v == "true");
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let faces = find_faces(&mut conn, (warehouse_id > 0).then_some(warehouse_id), sku, (storage_id > 0).then_some(storage_id), all).await?;
    Ok(HttpResponse::Ok().json(faces))
}

/// Create a pick face
///
/// A location that holds one SKU for picking, refilled between min and max. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Replenishment", path = "/api/pick-faces", request_body = PickFaceDto,
    responses((status = 200, body = PickFace), (status = 400), (status = 403), (status = 409)))]
#[post("/pick-faces")]
pub async fn post_pick_face(web::Json(body): web::Json<PickFaceDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let id = create_face(&mut trans, &body, user.user_id).await?;
    let face = find_face(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    info!("User {} made {} a pick face for {}", user.user_id, face.storage_name, face.sku);
    Ok(HttpResponse::Ok().json(face))
}

#[utoipa::path(put, tag = "Replenishment", path = "/api/pick-faces/{id}", params(("id" = i64, Path)), request_body = PickFaceDto,
    responses((status = 200, body = PickFace), (status = 400), (status = 403), (status = 404), (status = 409)))]
#[put("/pick-faces/{id}")]
pub async fn put_pick_face(path: web::Path<i64>, web::Json(body): web::Json<PickFaceDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    update_face(&mut trans, id, &body, user.user_id).await?;
    let face = find_face(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(face))
}

/// Retire a pick face
///
/// Its open REPLENISH task is cancelled. Needs MANAGE_OPERATIONS.
#[utoipa::path(delete, tag = "Replenishment", path = "/api/pick-faces/{id}", params(("id" = i64, Path)), responses((status = 204), (status = 403), (status = 404)))]
#[delete("/pick-faces/{id}")]
pub async fn delete_pick_face(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    delete_face(&mut trans, path.into_inner(), user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::NoContent().finish())
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunDto {
    pub warehouse_id: i64,
}

/// Replenish now
///
/// Checks every face of the warehouse (the rules engine also does this) and creates the
/// REPLENISH tasks needed. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Replenishment", path = "/api/replenishment/run", request_body = RunDto,
    responses((status = 200, body = ReplenishmentRun), (status = 403)))]
#[post("/replenishment/run")]
pub async fn post_replenishment_run(web::Json(body): web::Json<RunDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let result = run(&mut trans, Some(body.warehouse_id), user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    raise_no_reserve(&app, &result.no_reserve).await.map_err(internal)?;
    info!("User {} ran replenishment in warehouse {}: {} tasks", user.user_id, body.warehouse_id, result.created.len());
    Ok(HttpResponse::Ok().json(result))
}

/// For the rules engine: every warehouse's faces. Returns the tasks created and new exceptions.
pub async fn replenish_all(app: &AppState) -> Result<(usize, usize), DbError> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let result = run(&mut trans, None, 0).await.map_err(|e| format!("{e:?}"))?;
    trans.commit().await?;
    Ok((result.created.len(), raise_no_reserve(app, &result.no_reserve).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_pick_faces).service(post_pick_face).service(put_pick_face).service(delete_pick_face).service(post_replenishment_run);
}
