//! Freight documents (agent_docs/design.md §17.7): item freight descriptions, the bill of lading
//! and packing lists.

pub mod service;

use std::collections::HashMap;

use actix_web::{get, put, web, Error, HttpResponse};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, ServiceError};

pub use service::{BillOfLading, BolCommodity, BolOrder, BolStop, ItemFreight, PackingList, PackingListCarton, PackingListItem, PackingListLine};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// An item's freight class, NMFC number and hazmat description
#[utoipa::path(tag = "Freight", path = "/api/items/{sku}/freight", params(("sku" = String, Path)), responses((status = 200, body = ItemFreight), (status = 404)))]
#[get("/items/{sku}/freight")]
pub async fn get_item_freight(path: web::Path<String>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_item_freight(&mut conn, &path.into_inner()).await?))
}

/// Set an item's freight description. Needs MANAGE_OPERATIONS.
#[utoipa::path(tag = "Freight", path = "/api/items/{sku}/freight", params(("sku" = String, Path)), request_body = ItemFreight,
    responses((status = 200, body = ItemFreight), (status = 400, description = "Not an NMFC class, or hazmat without a description"), (status = 404)))]
#[put("/items/{sku}/freight")]
pub async fn put_item_freight(path: web::Path<String>, web::Json(body): web::Json<ItemFreight>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(save_item_freight(&mut conn, &path.into_inner(), &body, user.user_id).await?))
}

/// A shipping load's bill of lading
///
/// VICS-style: the master bill for the load, and an underlying bill per consignee (orders
/// going to the same ship-to). The simple format is the manifest (`GET /loads/{id}/manifest`).
#[utoipa::path(tag = "Freight", path = "/api/loads/{id}/bol", params(("id" = i64, Path)),
    responses((status = 200, body = BillOfLading), (status = 404), (status = 409, description = "A receiving load")))]
#[get("/loads/{id:[0-9]+}/bol")]
pub async fn get_bill_of_lading(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(bill_of_lading(&mut conn, path.into_inner()).await?))
}

/// An order's packing list: its cartons and their contents with lots and best-by dates
#[utoipa::path(tag = "Freight", path = "/api/orders/{id}/packing-list",
    params(("id" = i64, Path), ("loadId" = Option<i64>, Query, description = "Only what is on this load")),
    responses((status = 200, body = PackingList), (status = 404)))]
#[get("/orders/{id:[0-9]+}/packing-list")]
pub async fn get_packing_list(path: web::Path<i64>, web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let load = query_i64(&q, "loadId", 0)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(packing_list(&mut conn, path.into_inner(), (load > 0).then_some(load)).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_item_freight).service(put_item_freight).service(get_bill_of_lading).service(get_packing_list);
}
