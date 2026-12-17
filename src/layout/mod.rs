//! The visual warehouse layout (agent_docs/design.md §25): versioned plans drawn in real units,
//! checked and published, which generate the warehouse's storage locations from their racks,
//! shelf units, floor blocks and lanes. Anyone may view; editing needs MANAGE_SETTINGS.

pub mod check;
pub mod generate;
pub mod migrate;
pub mod model;
pub mod overlay;
pub mod paths;
pub mod route;
pub mod service;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::AppState;
use crate::dto::CreateResponseDto;
use model::*;

fn may_edit(user: &AuthenticatedUser) -> Result<(), Error> {
    require(user, Permission::ManageSettings)
}

/// A warehouse's layout versions, newest first
#[utoipa::path(
    get,
    tag = "Layout",
    path = "/api/warehouses/{id}/layouts",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    responses((status = 200, body = Vec<LayoutVersion>), (status = 404, description = "No such warehouse")),
)]
#[get("/warehouses/{id}/layouts")]
pub async fn get_layouts(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(service::find_versions(path.into_inner(), &app.pool).await?))
}

/// A layout version with its objects
#[utoipa::path(
    get,
    tag = "Layout",
    path = "/api/layouts/{id}",
    params(("id" = i64, Path, description = "Id of the layout version")),
    responses((status = 200, body = LayoutDetail), (status = 404, description = "No such layout")),
)]
#[get("/layouts/{id}")]
pub async fn get_layout_version(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(service::find_detail(path.into_inner(), &app.pool).await?))
}

/// Open the warehouse's draft: a copy of the published version (or of `fromVersionId`, to roll
/// back), or an empty floor if it has no layout yet. Needs MANAGE_SETTINGS.
#[utoipa::path(
    post,
    tag = "Layout",
    path = "/api/warehouses/{id}/layouts/draft",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    request_body = NewDraftDto,
    responses(
        (status = 200, body = LayoutDetail),
        (status = 403, description = "The caller may not change settings"),
        (status = 404, description = "No such warehouse or version"),
        (status = 409, description = "The warehouse already has a draft"),
    ),
)]
#[post("/warehouses/{id}/layouts/draft")]
pub async fn post_draft(
    path: web::Path<i64>,
    body: Option<web::Json<NewDraftDto>>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    let from = body.and_then(|b| b.into_inner().from_version_id);
    let detail = service::create_draft(path.into_inner(), from, &app, user.user_id).await?;
    Ok(HttpResponse::Ok().json(detail))
}

/// Save a draft's floor and objects in one call. Send the revision you loaded; a save from an
/// older one is refused (409). Needs MANAGE_SETTINGS.
#[utoipa::path(
    put,
    tag = "Layout",
    path = "/api/layouts/{id}/objects",
    params(("id" = i64, Path, description = "Id of the draft")),
    request_body = DraftDto,
    responses(
        (status = 200, body = LayoutDetail),
        (status = 400, description = "Bad objects or floor size"),
        (status = 403, description = "The caller may not change settings"),
        (status = 404, description = "No such layout"),
        (status = 409, description = "Not a draft, or saved by someone else since it was loaded"),
    ),
)]
#[put("/layouts/{id}/objects")]
pub async fn put_objects(path: web::Path<i64>, web::Json(body): web::Json<DraftDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    Ok(HttpResponse::Ok().json(service::save_draft(path.into_inner(), &body, &app.pool, user.user_id).await?))
}

/// Check a layout: its problems and what publishing would do to the locations. Changes nothing.
/// Needs MANAGE_SETTINGS.
#[utoipa::path(
    post,
    tag = "Layout",
    path = "/api/layouts/{id}/check",
    params(("id" = i64, Path, description = "Id of the layout version")),
    responses(
        (status = 200, body = LayoutCheck),
        (status = 403, description = "The caller may not change settings"),
        (status = 404, description = "No such layout"),
    ),
)]
#[post("/layouts/{id}/check")]
pub async fn post_check(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    Ok(HttpResponse::Ok().json(service::check_version(path.into_inner(), &app).await?))
}

/// Publish a draft: its locations are created, updated and retired in one go, and the old
/// version is archived. Needs MANAGE_SETTINGS.
#[utoipa::path(
    post,
    tag = "Layout",
    path = "/api/layouts/{id}/publish",
    params(("id" = i64, Path, description = "Id of the draft")),
    responses(
        (status = 200, body = PublishResult),
        (status = 400, description = "The layout has problems (see the check)"),
        (status = 403, description = "The caller may not change settings"),
        (status = 404, description = "No such layout"),
        (status = 409, description = "Not a draft, or locations to be removed still hold stock, tasks, holds or counts"),
    ),
)]
#[post("/layouts/{id}/publish")]
pub async fn post_publish(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    let result = service::publish(path.into_inner(), &app, user.user_id).await?;
    info!(
        "User {} published layout version {} of warehouse {}: {} added, {} changed, {} removed",
        user.user_id, result.version.version, result.version.warehouse_id, result.added, result.changed, result.removed
    );
    Ok(HttpResponse::Ok().json(result))
}

/// Discard a draft. Needs MANAGE_SETTINGS.
#[utoipa::path(
    delete,
    tag = "Layout",
    path = "/api/layouts/{id}",
    params(("id" = i64, Path, description = "Id of the draft")),
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 403, description = "The caller may not change settings"),
        (status = 404, description = "No such layout"),
        (status = 409, description = "Not a draft"),
    ),
)]
#[delete("/layouts/{id}")]
pub async fn delete_draft(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    let id = path.into_inner();
    service::discard_draft(id, &app.pool).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Discarded the draft".to_string() }))
}

/// A layout as JSON, to reuse in another building. Needs MANAGE_SETTINGS.
#[utoipa::path(
    get,
    tag = "Layout",
    path = "/api/layouts/{id}/export",
    params(("id" = i64, Path, description = "Id of the layout version")),
    responses((status = 200, body = LayoutExport), (status = 403, description = "The caller may not change settings"), (status = 404, description = "No such layout")),
)]
#[get("/layouts/{id}/export")]
pub async fn get_export(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    Ok(HttpResponse::Ok().json(service::export(path.into_inner(), &app.pool).await?))
}

/// Make the warehouse's draft from an exported layout. Links to docks and hand-made locations are
/// dropped. Needs MANAGE_SETTINGS.
#[utoipa::path(
    post,
    tag = "Layout",
    path = "/api/warehouses/{id}/layouts/import",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    request_body = LayoutExport,
    responses(
        (status = 200, body = LayoutDetail),
        (status = 400, description = "Not a layout export, or bad objects"),
        (status = 403, description = "The caller may not change settings"),
        (status = 409, description = "The warehouse already has a draft"),
    ),
)]
#[post("/warehouses/{id}/layouts/import")]
pub async fn post_import(path: web::Path<i64>, web::Json(body): web::Json<LayoutExport>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    Ok(HttpResponse::Ok().json(service::import(path.into_inner(), body, &app.pool, user.user_id).await?))
}

/// The shape templates saved for a warehouse
#[utoipa::path(
    get,
    tag = "Layout",
    path = "/api/warehouses/{id}/layout-templates",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    responses((status = 200, body = Vec<LayoutTemplate>), (status = 404, description = "No such warehouse")),
)]
#[get("/warehouses/{id}/layout-templates")]
pub async fn get_templates(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(service::find_templates(path.into_inner(), &app.pool).await?))
}

/// Save an object as a shape template for the warehouse. Needs MANAGE_SETTINGS.
#[utoipa::path(
    post,
    tag = "Layout",
    path = "/api/warehouses/{id}/layout-templates",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    request_body = LayoutTemplateDto,
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 400, description = "Bad name, kind or size"),
        (status = 403, description = "The caller may not change settings"),
        (status = 409, description = "A template with that name exists"),
    ),
)]
#[post("/warehouses/{id}/layout-templates")]
pub async fn post_template(path: web::Path<i64>, web::Json(body): web::Json<LayoutTemplateDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    let id = service::create_template(path.into_inner(), &body, &app.pool, user.user_id).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: format!("Saved the template {}", body.name.trim()) }))
}

/// Remove a saved shape template. Needs MANAGE_SETTINGS.
#[utoipa::path(
    delete,
    tag = "Layout",
    path = "/api/layout-templates/{id}",
    params(("id" = i64, Path, description = "Id of the template")),
    responses((status = 200, body = CreateResponseDto), (status = 403, description = "The caller may not change settings"), (status = 404, description = "No such template")),
)]
#[delete("/layout-templates/{id}")]
pub async fn delete_template(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    may_edit(&user)?;
    let id = path.into_inner();
    service::delete_template(id, &app.pool).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Removed the template".to_string() }))
}

/// One live overlay of the published layout: a value per location and per layout object.
/// Anyone may view; VALUE needs VIEW_FINANCIALS. Pages refresh it every 30 seconds.
#[utoipa::path(
    get,
    tag = "Layout",
    path = "/api/warehouses/{id}/layout/overlay",
    params(("id" = i64, Path, description = "Id of the warehouse"), overlay::OverlayQuery),
    responses(
        (status = 200, body = overlay::Overlay),
        (status = 400, description = "Unknown overlay or period"),
        (status = 403, description = "VALUE without VIEW_FINANCIALS"),
        (status = 404, description = "No such warehouse"),
    ),
)]
#[get("/warehouses/{id}/layout/overlay")]
pub async fn get_overlay(
    path: web::Path<i64>,
    q: web::Query<overlay::OverlayQuery>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    if q.kind.trim().eq_ignore_ascii_case("VALUE") {
        require(&user, Permission::ViewFinancials)?;
    }
    Ok(HttpResponse::Ok().json(overlay::overlay(path.into_inner(), &q, &app).await?))
}

/// The order to visit a wave's open pick tasks, some tasks, or some locations, walking the
/// published layout's aisles (nearest neighbour, then 2-opt; never longer than the walk order).
/// Needs floor work.
#[utoipa::path(
    post,
    tag = "Layout",
    path = "/api/warehouses/{id}/layout/route",
    params(("id" = i64, Path, description = "Id of the warehouse")),
    request_body = route::RouteDto,
    responses(
        (status = 200, body = route::Route),
        (status = 400, description = "Not exactly one of waveId, taskIds and storageIds, or too many stops"),
        (status = 403, description = "The caller doesn't do floor work"),
        (status = 404, description = "A task or location isn't in this warehouse"),
    ),
)]
#[post("/warehouses/{id}/layout/route")]
pub async fn post_route(
    path: web::Path<i64>,
    body: web::Json<route::RouteDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app.pool).await?;
    let mut conn = app.pool.acquire().await.map_err(|e| crate::common::FlowError::from(e))?;
    Ok(HttpResponse::Ok().json(route::route(path.into_inner(), &body, &mut conn).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_layouts)
        .service(get_layout_version)
        .service(post_draft)
        .service(put_objects)
        .service(post_check)
        .service(post_publish)
        .service(delete_draft)
        .service(get_export)
        .service(post_import)
        .service(get_templates)
        .service(post_template)
        .service(delete_template)
        .service(get_overlay)
        .service(post_route);
}
