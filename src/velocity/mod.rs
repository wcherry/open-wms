//! ABC velocity endpoints (agent_docs/design.md §20.1): run the analysis, the classes, locking a
//! class by hand, the ABC report and pick face min/max suggestions.

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpResponse};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, require, Permission};
use crate::common::{query_i64, AppState, ServiceError};
use crate::reports::{csv_field, csv_response, wants_csv};

pub use service::{AbcReport, ClassDto, FaceSuggestion, VelocityPage, VelocityRun};

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VelocityRunDto {
    pub warehouse_id: i64,
}

/// Run the ABC analysis now
///
/// Computes the warehouse's velocity and classes, as the nightly job does. Needs MANAGE_OPERATIONS.
#[utoipa::path(post, tag = "Velocity", path = "/api/velocity/run", request_body = VelocityRunDto, responses((status = 200, body = VelocityRun), (status = 403)))]
#[post("/velocity/run")]
async fn post_run(web::Json(body): web::Json<VelocityRunDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let result = service::run(&mut trans, &app, body.warehouse_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(result))
}

/// SKUs by velocity
///
/// The warehouse's SKUs by rank with their class, pick lines, units, orders and value (value
/// only with VIEW_FINANCIALS), 100 a page; `?format=csv` gives them all.
#[utoipa::path(get, tag = "Velocity", path = "/api/velocity",
    params(("warehouseId" = i64, Query), ("class" = Option<String>, Query, description = "A, B, C or N"), ("sku" = Option<String>, Query, description = "Part of a SKU"),
        ("page" = Option<i64>, Query, description = "From 1"), ("format" = Option<String>, Query, description = "csv")),
    responses((status = 200, body = VelocityPage), (status = 400)))]
#[get("/velocity")]
async fn get_velocity(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let class = q.get("class").map(|c| c.trim().to_ascii_uppercase()).filter(|c| !c.is_empty());
    let sku = q.get("sku").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let csv = wants_csv(&q);
    let page = if csv { 0 } else { query_i64(&q, "page", 1)?.max(1) };
    let show_value = has(&user, Permission::ViewFinancials);
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let result = service::list(&mut conn, warehouse_id, class.as_deref(), sku.as_deref(), page, show_value).await?;
    if csv {
        let mut out = String::from("sku,item,class,computed_class,locked,rank,pick_lines,units,orders,avg_daily_units,share_before_pct");
        out.push_str(if show_value { ",value\n" } else { "\n" });
        for r in &result.rows {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{}",
                csv_field(&r.sku),
                csv_field(r.item_name.as_deref().unwrap_or("")),
                r.abc_class,
                r.computed_class,
                r.class_locked,
                r.rank,
                r.pick_lines,
                r.units,
                r.orders,
                r.avg_daily_units,
                r.share_before
            ));
            if show_value {
                out.push_str(&format!(",{}", r.value.unwrap_or(0.0)));
            }
            out.push('\n');
        }
        return Ok(csv_response(&format!("abc-{warehouse_id}.csv"), out));
    }
    Ok(HttpResponse::Ok().json(result))
}

/// Lock or unlock a SKU's class
///
/// `{abcClass: "A"}` keeps that class through later runs; `{abcClass: null}` goes back to the
/// computed one. Needs MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Velocity", path = "/api/velocity/{warehouseId}/{sku}/class",
    params(("warehouseId" = i64, Path), ("sku" = String, Path)), request_body = ClassDto,
    responses((status = 200, body = crate::velocity::service::VelocityRow), (status = 400), (status = 403), (status = 404)))]
#[put("/velocity/{warehouse_id}/{sku}/class")]
async fn put_class(path: web::Path<(i64, String)>, web::Json(body): web::Json<ClassDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let (warehouse_id, sku) = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    service::set_class(&mut trans, warehouse_id, &sku, &body, user.user_id).await?;
    let row = service::find(&mut trans, warehouse_id, &sku).await?;
    trans.commit().await.map_err(internal)?;
    match row {
        Some(mut r) => {
            if !has(&user, Permission::ViewFinancials) {
                r.value = None;
            }
            Ok(HttpResponse::Ok().json(r))
        }
        None => Ok(HttpResponse::NotFound().json(serde_json::json!({"status": "fail", "code": "NOT_FOUND", "message": format!("{sku} has no class yet")}))),
    }
}

/// The ABC report
///
/// Per class the SKUs, pick lines, units (and value, with VIEW_FINANCIALS) and their shares; the
/// Pareto curve; and the class changes of the last run.
#[utoipa::path(get, tag = "Velocity", path = "/api/velocity/report", params(("warehouseId" = i64, Query)), responses((status = 200, body = AbcReport)))]
#[get("/velocity/report")]
async fn get_report(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::report(&mut conn, &app, warehouse_id, has(&user, Permission::ViewFinancials)).await?))
}

/// Pick face min and max from demand
///
/// For each active pick face whose SKU was picked in the window: a min of `face_min_days` and a
/// max of `face_max_days` of average daily demand, the max no more than fits in the location when
/// its size is known. Nothing changes until a planner applies them (`PUT /pick-faces/{id}`).
#[utoipa::path(get, tag = "Velocity", path = "/api/velocity/face-suggestions", params(("warehouseId" = i64, Query)),
    responses((status = 200, body = Vec<FaceSuggestion>)))]
#[get("/velocity/face-suggestions")]
async fn get_face_suggestions(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(service::face_suggestions(&mut conn, &app, warehouse_id).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    // /velocity/run and /velocity/report before /velocity/{warehouse_id}/{sku}/class
    conf.service(post_run).service(get_report).service(get_face_suggestions).service(get_velocity).service(put_class);
}
