//! Receiving label endpoints (agent_docs/design.md §19.4): label a pallet at the dock, a label
//! as JSON or ZPL, and the handheld's list of pallets still to receive at the docks.

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, web, Error, HttpResponse};
use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_i64, AppState, ServiceError};

pub use service::{LabelDto, PalletLabel};

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn zpl_response(label: &PalletLabel) -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/plain; charset=utf-8")
        .insert_header(("Content-Disposition", format!("attachment; filename=\"label-{}.zpl\"", label.pallet_id)))
        .body(service::zpl(label))
}

fn wants_zpl(q: &HashMap<String, String>) -> bool {
    q.get("format").is_some_and(|f| f.eq_ignore_ascii_case("zpl"))
}

/// Label a pallet at the dock
///
/// A pallet with no code, or with `replace` (its code won't scan), gets an SSCC-18 LPN; the old
/// code stays in the pallet's history and the new one scans at once. A pallet with a code gets
/// its label again. Returns the label; `?format=zpl` returns it as ZPL. Floor work.
#[utoipa::path(post, tag = "Receiving", path = "/api/loads/{id}/pallets/{palletId}/label",
    params(("id" = i64, Path, description = "The load"), ("palletId" = i64, Path), ("format" = Option<String>, Query, description = "zpl for ZPL")),
    request_body(content = Option<LabelDto>),
    responses((status = 200, body = PalletLabel), (status = 400, description = "No usable gs1_company_prefix"), (status = 404, description = "The pallet isn't on the load"),
        (status = 409, description = "Another pallet has the LPN")))]
#[post("/loads/{id}/pallets/{pallet_id}/label")]
async fn post_label(
    path: web::Path<(i64, i64)>,
    web::Query(q): web::Query<HashMap<String, String>>,
    body: Option<web::Json<LabelDto>>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app.pool).await?;
    let (load_id, pallet_id) = path.into_inner();
    let dto = body.map(|b| b.into_inner()).unwrap_or_default();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let label = service::label_pallet(&mut trans, load_id, pallet_id, &dto, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(if wants_zpl(&q) { zpl_response(&label) } else { HttpResponse::Ok().json(label) })
}

/// A pallet's label
///
/// The label of a pallet or container as it is (its LPN and contents), for printing again or for
/// new empty containers (Inventory → Containers). `?format=zpl` returns ZPL. 400 when it has no
/// LPN yet.
#[utoipa::path(get, tag = "Receiving", path = "/api/pallets/{id}/label",
    params(("id" = i64, Path), ("format" = Option<String>, Query, description = "zpl for ZPL")),
    responses((status = 200, body = PalletLabel), (status = 400), (status = 404)))]
#[get("/pallets/{id}/label")]
async fn get_label(path: web::Path<i64>, web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let label = service::pallet_label(&mut conn, path.into_inner()).await?;
    Ok(if wants_zpl(&q) { zpl_response(&label) } else { HttpResponse::Ok().json(label) })
}

/// A pallet still to receive, for labelling.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpenPallet {
    pub pallet_id: i64,
    pub load_id: i64,
    /// Its code now (may be blank or a vendor's code that won't scan)
    pub scan_code: Option<String>,
    /// E.g. "10 × 1000-1000-01, 5 × 2000-2000-02"
    pub contents: String,
    pub units: i64,
}

/// A receiving load at a dock, with its pallets still to receive.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpenLoad {
    pub load_id: i64,
    pub reference_number: Option<String>,
    pub status: String,
    pub dock_name: Option<String>,
    pub pallets: Vec<OpenPallet>,
}

/// Pallets to label at the docks
///
/// Receiving loads AT_DOCK or UNLOADING at the warehouse and their pallets not yet received, so
/// a receiver can choose the one that arrived without a usable barcode. Floor work.
#[utoipa::path(get, tag = "Receiving", path = "/api/mobile/receiving/open-pallets", params(("warehouseId" = i64, Query)),
    responses((status = 200, body = Vec<OpenLoad>)))]
#[get("/mobile/receiving/open-pallets")]
async fn get_open_pallets(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require_floor(&user, &app.pool).await?;
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let loads: Vec<(i64, Option<String>, String, Option<String>)> = sqlx::query_as(
        "SELECT l.id, l.reference_number, l.status, d.name FROM loads l LEFT JOIN docks d ON d.id = l.dock_id
         WHERE l.warehouse_id = ? AND l.active AND l.load_type = 'RECEIVING' AND l.status IN ('AT_DOCK', 'UNLOADING')
         ORDER BY l.status = 'UNLOADING' DESC, l.expected_delivery, l.id",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(internal)?;
    let mut out = Vec::new();
    for (load_id, reference_number, status, dock_name) in loads {
        let pallets: Vec<OpenPallet> = sqlx::query_as(
            "SELECT p.id AS pallet_id, p.load_id, NULLIF(TRIM(p.scan_code), '') AS scan_code,
                    GROUP_CONCAT(x.qty || ' × ' || x.sku, ', ') AS contents, SUM(x.qty) AS units
             FROM pallets p JOIN (SELECT pallet_id, sku, SUM(item_qty) AS qty FROM lots WHERE active AND status = 'INCOMING' GROUP BY pallet_id, sku) x ON x.pallet_id = p.id
             WHERE p.load_id = ? AND p.active GROUP BY p.id ORDER BY p.id",
        )
        .bind(load_id)
        .fetch_all(&mut *conn)
        .await
        .map_err(internal)?;
        if !pallets.is_empty() {
            out.push(OpenLoad { load_id, reference_number, status, dock_name, pallets });
        }
    }
    Ok(HttpResponse::Ok().json(out))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(post_label).service(get_label).service(get_open_pallets);
}
