//! License plates and nested containers (agent_docs/design.md §16.7). A container is moved
//! with `POST /inventory/moves {palletId}` and held with a PALLET hold; both cover what is in it.

pub mod service;

use actix_web::{get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::require_floor;
use crate::common::{AppState, ServiceError};

pub use service::{ContainerView, ContainerLot, NestDto, NewContainersDto};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// A container by LPN
///
/// With its lots, and the containers in it with theirs.
#[utoipa::path(tag = "Containers", path = "/api/containers/{lpn}", params(("lpn" = String, Path)), responses((status = 200, body = ContainerView), (status = 404)))]
#[get("/containers/{lpn}")]
pub async fn get_container(path: web::Path<String>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let id = find_id(&mut conn, &path.into_inner()).await?;
    Ok(HttpResponse::Ok().json(find(&mut conn, id).await?))
}

/// New LPNs
///
/// Empty containers with SSCC-18 LPNs (the `gs1_company_prefix` setting), optionally on a pallet.
#[utoipa::path(tag = "Containers", path = "/api/containers", request_body = NewContainersDto,
    responses((status = 200, body = Vec<ContainerView>), (status = 400), (status = 403)))]
#[post("/containers")]
pub async fn post_containers(web::Json(body): web::Json<NewContainersDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let ids = create(&mut trans, &body, user.user_id).await?;
    if let Some(parent) = body.parent_lpn.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        for id in &ids {
            nest(&mut trans, *id, parent, &user).await?;
        }
    }
    let mut created = Vec::new();
    for id in &ids {
        created.push(find(&mut trans, *id).await?);
    }
    trans.commit().await.map_err(internal)?;
    info!("User {} made {} {} containers", user.user_id, ids.len(), body.container_type);
    Ok(HttpResponse::Ok().json(created))
}

/// Put a container on a pallet
///
/// Stored stock elsewhere moves to the pallet's location; otherwise both must be in the same
/// place. Returns the pallet.
#[utoipa::path(put, tag = "Containers", path = "/api/containers/{id}/nest", params(("id" = i64, Path)), request_body = NestDto,
    responses((status = 200, body = ContainerView), (status = 400), (status = 404), (status = 409)))]
#[put("/containers/{id}/nest")]
pub async fn put_nest(path: web::Path<i64>, web::Json(body): web::Json<NestDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    nest(&mut trans, id, &body.parent_lpn, &user).await?;
    let parent = find_id(&mut trans, &body.parent_lpn).await?;
    let result = find(&mut trans, parent).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(result))
}

/// Take a container off its pallet
///
/// It stays where it is and takes a slot of its own.
#[utoipa::path(put, tag = "Containers", path = "/api/containers/{id}/unnest", params(("id" = i64, Path)),
    responses((status = 200, body = ContainerView), (status = 400), (status = 404)))]
#[put("/containers/{id}/unnest")]
pub async fn put_unnest(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    unnest(&mut trans, id, user.user_id).await?;
    let result = find(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(result))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_container).service(post_containers).service(put_nest).service(put_unnest);
}
