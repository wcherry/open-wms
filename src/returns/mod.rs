//! Returns, return to vendor and recalls: Group C (agent_docs/design.md §18).
//!
//! - [`rma`]: RMAs and returns receiving (C1);
//! - [`disposition`]: inspection and disposition of returned stock (C2);
//! - [`vendor`]: return to vendor (C3);
//! - [`recalls`]: recalls (C4).

pub mod disposition;
pub mod recalls;
pub mod rma;
pub mod vendor;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpRequest, HttpResponse};
use log::info;
use sqlx::{query, query_as};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, require_floor_or, Permission};
use crate::common::{query_i64, AppState, FlowError, FlowResult, ServiceError};

/// The version of the webhook payloads of this module.
pub const SCHEMA_VERSION: i64 = 1;

/// Trims an optional text; None when empty. Longer than `max` characters is 400.
pub fn clean(v: Option<&str>, max: usize, label: &str) -> FlowResult<Option<String>> {
    let v = v.map(str::trim).filter(|v| !v.is_empty());
    if v.is_some_and(|v| v.chars().count() > max) {
        return Err(FlowError::Invalid(format!("{label} is at most {max} characters")));
    }
    Ok(v.map(str::to_string))
}

/// Ids as a JSON array, for `IN (SELECT value FROM json_each(?))`.
pub fn ids_json(ids: &[i64]) -> String {
    serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_string())
}

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn opt_id(q: &HashMap<String, String>, key: &str) -> Result<Option<i64>, Error> {
    Ok(query_i64(q, key, 0).map(|v| (v > 0).then_some(v))?)
}

fn text(q: &HashMap<String, String>, key: &str) -> Option<String> {
    q.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// `from` and `to` (YYYY-MM-DD, at most a year apart) for the reports.
fn period(q: &HashMap<String, String>) -> Result<(String, String), Error> {
    let day = |k: &str| -> Result<chrono::NaiveDate, Error> {
        let v = text(q, k).ok_or_else(|| FlowError::Invalid(format!("{k} is required")))?;
        Ok(chrono::NaiveDate::parse_from_str(&v, "%Y-%m-%d").map_err(|_| FlowError::Invalid(format!("{k} is YYYY-MM-DD")))?)
    };
    let (from, to) = (day("from")?, day("to")?);
    if to < from || (to - from).num_days() > 366 {
        return Err(FlowError::Invalid("to must be on or after from, and at most a year later".to_string()).into());
    }
    Ok((from.to_string(), to.to_string()))
}

// ------------------------------------------------------------------------------ return reasons

#[utoipa::path(tag = "Returns", path = "/api/return-reasons", params(("all" = Option<bool>, Query, description = "Include retired ones")),
    responses((status = 200, body = Vec<rma::ReturnReason>)))]
#[get("/return-reasons")]
pub async fn get_return_reasons(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(rma::find_reasons(&mut conn, text(&q, "all").as_deref() == Some("true")).await?))
}

/// Add or change a return reason. Needs MANAGE_RETURNS.
#[utoipa::path(put, tag = "Returns", path = "/api/return-reasons/{code}", params(("code" = String, Path)), request_body = rma::ReturnReason,
    responses((status = 200, body = rma::ReturnReason), (status = 400), (status = 403)))]
#[put("/return-reasons/{code}")]
pub async fn put_return_reason(path: web::Path<String>, web::Json(body): web::Json<rma::ReturnReason>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageReturns)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(rma::save_reason(&mut conn, &path.into_inner(), &body, user.user_id).await?))
}

// ------------------------------------------------------------------------------ RMAs

/// RMAs, newest first, 100 a page
#[utoipa::path(tag = "Returns", path = "/api/rmas",
    params(("warehouseId" = Option<i64>, Query), ("status" = Option<String>, Query), ("customerId" = Option<i64>, Query), ("orderId" = Option<i64>, Query),
        ("recallId" = Option<i64>, Query), ("page" = Option<i64>, Query, description = "From 0")),
    responses((status = 200, body = Vec<rma::Rma>)))]
#[get("/rmas")]
pub async fn get_rmas(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let f = rma::RmaFilter {
        warehouse_id: opt_id(&q, "warehouseId")?,
        status: text(&q, "status").map(|s| s.to_uppercase()),
        customer_id: opt_id(&q, "customerId")?,
        order_id: opt_id(&q, "orderId")?,
        recall_id: opt_id(&q, "recallId")?,
        page: query_i64(&q, "page", 0)?.max(0),
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(rma::find_rmas(&mut conn, &f).await?))
}

/// Find RMAs by what is on the parcel: the RMA number, order number, customer PO or reference
#[utoipa::path(tag = "Returns", path = "/api/rmas/lookup", params(("code" = String, Query), ("warehouseId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<rma::Rma>)))]
#[get("/rmas/lookup")]
pub async fn get_rma_lookup(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let code = text(&q, "code").ok_or_else(|| FlowError::Invalid("code is required".to_string()))?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(rma::lookup(&mut conn, opt_id(&q, "warehouseId")?, &code).await?))
}

#[utoipa::path(tag = "Returns", path = "/api/rmas/{id}", params(("id" = i64, Path)), responses((status = 200, body = rma::Rma), (status = 404)))]
#[get("/rmas/{id:[0-9]+}")]
pub async fn get_rma(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(rma::find_rma(&mut conn, path.into_inner()).await?))
}

/// Authorize a return
///
/// Order lines are capped at what shipped less what other RMAs authorize. Needs MANAGE_RETURNS.
#[utoipa::path(tag = "Returns", path = "/api/rmas", request_body = rma::RmaDto,
    responses((status = 200, body = rma::Rma), (status = 400), (status = 403), (status = 404)))]
#[post("/rmas")]
pub async fn post_rma(web::Json(body): web::Json<rma::RmaDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageReturns)?;
    let r = rma::create(&app, &body, user.user_id).await?;
    info!("User {} authorized {} ({} units)", user.user_id, r.rma_number, r.qty_authorized);
    Ok(HttpResponse::Ok().json(r))
}

/// Cancel or close an RMA. Needs MANAGE_RETURNS.
#[utoipa::path(put, tag = "Returns", path = "/api/rmas/{id}/status", params(("id" = i64, Path)), request_body = rma::RmaStatusDto,
    responses((status = 200, body = rma::Rma), (status = 400), (status = 403), (status = 409)))]
#[put("/rmas/{id}/status")]
pub async fn put_rma_status(path: web::Path<i64>, web::Json(body): web::Json<rma::RmaStatusDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageReturns)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let r = rma::change_status(&mut trans, path.into_inner(), &body.status, body.note.as_deref(), user.user_id).await?;
    trans.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(r))
}

/// Put an RMA on a receiving load (a bulk return on a truck). Needs MANAGE_RETURNS.
#[utoipa::path(put, tag = "Returns", path = "/api/rmas/{id}/load", params(("id" = i64, Path)), request_body = rma::RmaLoadDto,
    responses((status = 200, body = rma::Rma), (status = 400), (status = 403), (status = 409)))]
#[put("/rmas/{id}/load")]
pub async fn put_rma_load(path: web::Path<i64>, web::Json(body): web::Json<rma::RmaLoadDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageReturns)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let r = rma::attach_load(&mut trans, path.into_inner(), body.load_id, user.user_id).await?;
    trans.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(r))
}

/// Receive returned units against an RMA
///
/// Each line comes in as its own lot on a RETURN_PENDING hold, in a returns or quarantine
/// location. Floor work.
#[utoipa::path(tag = "Returns", path = "/api/rmas/{id}/receipts", params(("id" = i64, Path)), request_body = rma::ReceiptDto,
    responses((status = 200, body = rma::ReceiptResult), (status = 400), (status = 403), (status = 409)))]
#[post("/rmas/{id}/receipts")]
pub async fn post_rma_receipt(path: web::Path<i64>, web::Json(body): web::Json<rma::ReceiptDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor_or(&user, Permission::ManageReturns, &app.pool).await?;
    let result = rma::receive(&app, path.into_inner(), &body, &user).await?;
    Ok(HttpResponse::Ok().json(result))
}

/// What of an order can still be returned, by line, with the lots that shipped
#[utoipa::path(tag = "Returns", path = "/api/orders/{id}/returnable", params(("id" = i64, Path)), responses((status = 200, body = Vec<rma::ReturnableLine>)))]
#[get("/orders/{id}/returnable")]
pub async fn get_returnable(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(rma::returnable(&mut conn, path.into_inner()).await?))
}

// ------------------------------------------------------------------------------ arrivals

/// Returns that arrived without an RMA (exception 22)
#[utoipa::path(tag = "Returns", path = "/api/returns/arrivals", params(("warehouseId" = Option<i64>, Query)), responses((status = 200, body = Vec<rma::ReturnArrival>)))]
#[get("/returns/arrivals")]
pub async fn get_arrivals(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(rma::find_arrivals(&mut conn, opt_id(&q, "warehouseId")?).await?))
}

/// A return with no RMA: refuse it, or make an RMA now and receive it (decision D2). Floor work.
#[utoipa::path(tag = "Returns", path = "/api/returns/arrivals", request_body = rma::ArrivalDto,
    responses((status = 200, body = rma::ArrivalResult), (status = 400), (status = 403)))]
#[post("/returns/arrivals")]
pub async fn post_arrival(web::Json(body): web::Json<rma::ArrivalDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor_or(&user, Permission::ManageReturns, &app.pool).await?;
    Ok(HttpResponse::Ok().json(rma::unauthorized(&app, &body, &user).await?))
}

// ------------------------------------------------------------------------------ dispositions

/// Returned lots waiting for a disposition, oldest first
#[utoipa::path(tag = "Returns", path = "/api/returns/pending",
    params(("warehouseId" = Option<i64>, Query), ("lotId" = Option<i64>, Query), ("pallet" = Option<String>, Query, description = "A pallet scan code")),
    responses((status = 200, body = Vec<disposition::ReturnPending>)))]
#[get("/returns/pending")]
pub async fn get_pending(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let f = disposition::PendingFilter { warehouse_id: opt_id(&q, "warehouseId")?, lot_id: opt_id(&q, "lotId")?, pallet_scan_code: text(&q, "pallet") };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(disposition::pending(&app, &mut conn, &f).await?))
}

/// Decide what happens to a returned lot
///
/// RESTOCK, QUARANTINE, REFURBISH, RETURN_TO_VENDOR or DISPOSE, split across parts. Floor work.
#[utoipa::path(tag = "Returns", path = "/api/returns/dispositions", request_body = disposition::DispositionDto,
    responses((status = 200, body = disposition::DispositionResult), (status = 400), (status = 403), (status = 409)))]
#[post("/returns/dispositions")]
pub async fn post_disposition(web::Json(body): web::Json<disposition::DispositionDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor_or(&user, Permission::ManageReturns, &app.pool).await?;
    Ok(HttpResponse::Ok().json(disposition::decide(&app, &body, &user).await?))
}

#[utoipa::path(tag = "Returns", path = "/api/returns/dispositions",
    params(("warehouseId" = Option<i64>, Query), ("rmaId" = Option<i64>, Query), ("lotId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<disposition::ReturnDisposition>)))]
#[get("/returns/dispositions")]
pub async fn get_dispositions(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(disposition::find_dispositions(&mut conn, opt_id(&q, "warehouseId")?, opt_id(&q, "rmaId")?, opt_id(&q, "lotId")?).await?))
}

/// Finish refurbishing a returned lot: RESTOCK, DISPOSE or RETURN_TO_VENDOR. Floor work.
#[utoipa::path(put, tag = "Returns", path = "/api/returns/refurbish/{lotId}/complete", params(("lotId" = i64, Path)), request_body = disposition::RefurbishDoneDto,
    responses((status = 200, body = disposition::DispositionResult), (status = 400), (status = 403)))]
#[put("/returns/refurbish/{lot_id}/complete")]
pub async fn put_refurbish_done(path: web::Path<i64>, web::Json(body): web::Json<disposition::RefurbishDoneDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor_or(&user, Permission::ManageReturns, &app.pool).await?;
    Ok(HttpResponse::Ok().json(disposition::refurbish_done(&app, path.into_inner(), &body, &user).await?))
}

// ------------------------------------------------------------------------------ photos

/// The table a photo kind lives in.
fn photo_table(kind: &str) -> Result<&'static str, Error> {
    match kind {
        "receipt" => Ok("rma_receipts"),
        "arrival" => Ok("return_arrivals"),
        "disposition" => Ok("return_dispositions"),
        _ => Err(FlowError::NotFound(format!("Photos of {kind}")).into()),
    }
}

/// Attach a photo to a return receipt, an arrival or a disposition
///
/// JPEG, PNG or WebP, at most 5 MB; replaces any earlier one. Floor work.
#[utoipa::path(put, tag = "Returns", path = "/api/returns/photos/{kind}/{id}",
    params(("kind" = String, Path, description = "receipt, arrival or disposition"), ("id" = i64, Path)),
    request_body(content = Vec<u8>, content_type = "image/jpeg", description = "The photo"),
    responses((status = 204), (status = 400), (status = 403), (status = 404)))]
pub async fn put_photo(path: web::Path<(String, i64)>, req: HttpRequest, body: web::Bytes, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor_or(&user, Permission::ManageReturns, &app.pool).await?;
    let (kind, id) = path.into_inner();
    let table = photo_table(&kind)?;
    if body.len() > crate::maintenance::MAX_PHOTO_BYTES {
        return Err(FlowError::Invalid("The photo is over 5 MB".to_string()).into());
    }
    if body.is_empty() {
        return Err(FlowError::Invalid("The photo is empty".to_string()).into());
    }
    let content_type = req
        .headers()
        .get(actix_web::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(';').next().unwrap_or_default().trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !crate::quality::service::PHOTO_TYPES.contains(&content_type.as_str()) {
        return Err(FlowError::Invalid(format!("A photo is {}", crate::quality::service::PHOTO_TYPES.join(", "))).into());
    }
    let done = query(sqlx::AssertSqlSafe(format!("UPDATE {table} SET photo_content_type = ?, photo_data = ? WHERE id = ?")))
        .bind(&content_type)
        .bind(body.as_ref())
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(FlowError::NotFound(format!("{kind} {id}")).into());
    }
    Ok(HttpResponse::NoContent().finish())
}

#[utoipa::path(tag = "Returns", path = "/api/returns/photos/{kind}/{id}",
    params(("kind" = String, Path, description = "receipt, arrival or disposition"), ("id" = i64, Path)),
    responses((status = 200, content_type = "image/jpeg", description = "The photo"), (status = 404)))]
#[get("/returns/photos/{kind}/{id:[0-9]+}")]
pub async fn get_photo(path: web::Path<(String, i64)>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let (kind, id) = path.into_inner();
    let table = photo_table(&kind)?;
    let p: Option<(Option<String>, Option<Vec<u8>>)> = query_as(sqlx::AssertSqlSafe(format!("SELECT photo_content_type, photo_data FROM {table} WHERE id = ?")))
        .bind(id)
        .fetch_optional(&app.pool)
        .await
        .map_err(internal)?;
    match p {
        Some((Some(t), Some(d))) => Ok(HttpResponse::Ok().content_type(t).insert_header(("Cache-Control", "private, no-store")).body(d)),
        _ => Err(FlowError::NotFound(format!("A photo of {kind} {id}")).into()),
    }
}

// ------------------------------------------------------------------------------ vendor returns

#[utoipa::path(tag = "Returns", path = "/api/vendor-returns",
    params(("warehouseId" = Option<i64>, Query), ("status" = Option<String>, Query), ("vendorId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<vendor::VendorReturn>)))]
#[get("/vendor-returns")]
pub async fn get_vendor_returns(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let status = text(&q, "status").map(|s| s.to_uppercase());
    Ok(HttpResponse::Ok().json(vendor::find_vendor_returns(&mut conn, opt_id(&q, "warehouseId")?, status.as_deref(), opt_id(&q, "vendorId")?).await?))
}

/// Held stock that could go back to a vendor
#[utoipa::path(tag = "Returns", path = "/api/vendor-returns/candidates", params(("warehouseId" = i64, Query), ("vendorId" = Option<i64>, Query)),
    responses((status = 200, body = Vec<vendor::RtvCandidate>)))]
#[get("/vendor-returns/candidates")]
pub async fn get_rtv_candidates(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let wh = opt_id(&q, "warehouseId")?.ok_or_else(|| FlowError::Invalid("warehouseId is required".to_string()))?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(vendor::candidates(&mut conn, wh, opt_id(&q, "vendorId")?).await?))
}

#[utoipa::path(tag = "Returns", path = "/api/vendor-returns/{id}", params(("id" = i64, Path)), responses((status = 200, body = vendor::VendorReturn), (status = 404)))]
#[get("/vendor-returns/{id:[0-9]+}")]
pub async fn get_vendor_return(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(vendor::find_vendor_return(&mut conn, path.into_inner()).await?))
}

/// A vendor return's packing list
#[utoipa::path(tag = "Returns", path = "/api/vendor-returns/{id}/packing-list", params(("id" = i64, Path)), responses((status = 200, body = vendor::VendorPackingList), (status = 404)))]
#[get("/vendor-returns/{id}/packing-list")]
pub async fn get_rtv_packing_list(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(vendor::packing_list(&mut conn, path.into_inner()).await?))
}

/// Start a vendor return (DRAFT) naming the lots that go back. Needs MANAGE_RETURNS.
#[utoipa::path(tag = "Returns", path = "/api/vendor-returns", request_body = vendor::VendorReturnDto,
    responses((status = 200, body = vendor::VendorReturn), (status = 400), (status = 403), (status = 409)))]
#[post("/vendor-returns")]
pub async fn post_vendor_return(web::Json(body): web::Json<vendor::VendorReturnDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageReturns)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let id = vendor::create(&mut trans, &body, user.user_id).await?;
    let v = vendor::find_vendor_return(&mut trans, id).await?;
    trans.commit().await.map_err(FlowError::from)?;
    info!("User {} started vendor return {}", user.user_id, v.rtv_number);
    Ok(HttpResponse::Ok().json(v))
}

/// Move a vendor return on: PICKING, SHIPPED, CLOSED (with the credit) or CANCELLED
///
/// Picking and shipping are floor work; closing and cancelling need MANAGE_RETURNS.
#[utoipa::path(put, tag = "Returns", path = "/api/vendor-returns/{id}/status", params(("id" = i64, Path)), request_body = vendor::VendorReturnStatusDto,
    responses((status = 200, body = vendor::VendorReturn), (status = 400), (status = 403), (status = 409)))]
#[put("/vendor-returns/{id}/status")]
pub async fn put_vendor_return_status(path: web::Path<i64>, web::Json(body): web::Json<vendor::VendorReturnStatusDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let to = body.status.trim().to_uppercase();
    if to == vendor::status::PICKING || to == vendor::status::SHIPPED {
        require_floor_or(&user, Permission::ManageReturns, &app.pool).await?;
    } else {
        require(&user, Permission::ManageReturns)?;
    }
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let v = vendor::change_status(&mut trans, path.into_inner(), &body, &user).await?;
    trans.commit().await.map_err(FlowError::from)?;
    if to == vendor::status::SHIPPED {
        vendor::emit_shipped(&app, &v);
    }
    Ok(HttpResponse::Ok().json(v))
}

// ------------------------------------------------------------------------------ recalls

#[utoipa::path(tag = "Returns", path = "/api/recalls", params(("status" = Option<String>, Query), ("sku" = Option<String>, Query)),
    responses((status = 200, body = Vec<recalls::Recall>)))]
#[get("/recalls")]
pub async fn get_recalls(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let status = text(&q, "status").map(|s| s.to_uppercase());
    Ok(HttpResponse::Ok().json(recalls::find_recalls(&mut conn, status.as_deref(), text(&q, "sku").as_deref()).await?))
}

#[utoipa::path(tag = "Returns", path = "/api/recalls/{id}", params(("id" = i64, Path)), responses((status = 200, body = recalls::Recall), (status = 404)))]
#[get("/recalls/{id:[0-9]+}")]
pub async fn get_recall(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(recalls::find_recall(&mut conn, path.into_inner()).await?))
}

/// Recalls in force covering a lot, for banners and scan messages
#[utoipa::path(tag = "Returns", path = "/api/lots/{id}/recalls", params(("id" = i64, Path)), responses((status = 200, body = Vec<recalls::Recall>)))]
#[get("/lots/{id}/recalls")]
pub async fn get_lot_recalls(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let mut out = Vec::new();
    for (id, _) in recalls::for_lot(&mut conn, path.into_inner()).await? {
        out.push(recalls::find_recall(&mut conn, id).await?);
    }
    Ok(HttpResponse::Ok().json(out))
}

/// Draft a recall. Needs MANAGE_QUALITY.
#[utoipa::path(tag = "Returns", path = "/api/recalls", request_body = recalls::RecallDto,
    responses((status = 200, body = recalls::Recall), (status = 400), (status = 403), (status = 404)))]
#[post("/recalls")]
pub async fn post_recall(web::Json(body): web::Json<recalls::RecallDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let id = recalls::save(&mut trans, None, &body, user.user_id).await?;
    let r = recalls::find_recall(&mut trans, id).await?;
    trans.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(r))
}

/// Change a draft recall. Needs MANAGE_QUALITY.
#[utoipa::path(put, tag = "Returns", path = "/api/recalls/{id}", params(("id" = i64, Path)), request_body = recalls::RecallDto,
    responses((status = 200, body = recalls::Recall), (status = 400), (status = 403), (status = 409)))]
#[put("/recalls/{id:[0-9]+}")]
pub async fn put_recall(path: web::Path<i64>, web::Json(body): web::Json<recalls::RecallDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let id = recalls::save(&mut trans, Some(path.into_inner()), &body, user.user_id).await?;
    let r = recalls::find_recall(&mut trans, id).await?;
    trans.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(r))
}

/// What a draft would hold and trace, without saving it. Needs MANAGE_QUALITY.
#[utoipa::path(tag = "Returns", path = "/api/recalls/preview", request_body = recalls::RecallDto,
    responses((status = 200, body = recalls::Trace), (status = 400), (status = 403)))]
#[post("/recalls/preview")]
pub async fn post_recall_preview(web::Json(body): web::Json<recalls::RecallDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    Ok(HttpResponse::Ok().json(recalls::preview(&app, &body, user.user_id).await?))
}

/// Activate (ACTIVE) or close (CLOSED) a recall. Needs MANAGE_QUALITY.
#[utoipa::path(put, tag = "Returns", path = "/api/recalls/{id}/status", params(("id" = i64, Path)), request_body = recalls::RecallStatusDto,
    responses((status = 200, body = recalls::Recall), (status = 400), (status = 403), (status = 409)))]
#[put("/recalls/{id}/status")]
pub async fn put_recall_status(path: web::Path<i64>, web::Json(body): web::Json<recalls::RecallStatusDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let id = path.into_inner();
    let r = match body.status.trim().to_uppercase().as_str() {
        recalls::status::ACTIVE => {
            let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
            let a = recalls::activate_in(&app, &mut trans, id, user.user_id).await?;
            trans.commit().await.map_err(FlowError::from)?;
            let r = recalls::after_activated(&app, &a, user.user_id).await?;
            info!("User {} activated recall {} ({} holds)", user.user_id, r.recall_number, a.holds.len());
            r
        }
        recalls::status::CLOSED => recalls::close(&app, id, &body, user.user_id).await?,
        other => return Err(FlowError::Invalid(format!("A recall is activated (ACTIVE) or closed (CLOSED), not set to {other}")).into()),
    };
    Ok(HttpResponse::Ok().json(r))
}

/// Where everything a recall covers is: on hand, in transit, in kits, shipped, handled
#[utoipa::path(tag = "Returns", path = "/api/recalls/{id}/trace", params(("id" = i64, Path), ("format" = Option<String>, Query, description = "json (default) or csv")),
    responses((status = 200, body = recalls::Trace), (status = 404)))]
#[get("/recalls/{id}/trace")]
pub async fn get_recall_trace(path: web::Path<i64>, web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let r = recalls::find_recall(&mut conn, id).await?;
    let t = recalls::trace(&mut conn, id).await?;
    if crate::reports::wants_csv(&q) {
        return Ok(crate::reports::csv_response(&format!("{}-trace.csv", r.recall_number), recalls::trace_csv(&r, &t)));
    }
    Ok(HttpResponse::Ok().json(t))
}

/// Record a customer's follow-up: told, or written off (with a note). Needs MANAGE_QUALITY.
#[utoipa::path(put, tag = "Returns", path = "/api/recalls/{id}/customers/{lineId}", params(("id" = i64, Path), ("lineId" = i64, Path)),
    request_body = recalls::RecallCustomerDto, responses((status = 200, body = recalls::RecallCustomer), (status = 400), (status = 403), (status = 404)))]
#[put("/recalls/{id}/customers/{line_id}")]
pub async fn put_recall_customer(path: web::Path<(i64, i64)>, web::Json(body): web::Json<recalls::RecallCustomerDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageQuality)?;
    let (id, line) = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(FlowError::from)?;
    let c = recalls::update_customer(&mut trans, id, line, &body, user.user_id).await?;
    trans.commit().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(c))
}

// ------------------------------------------------------------------------------ reports

/// Returns by reason, disposition, customer or SKU. Needs VIEW_FINANCIALS.
#[utoipa::path(tag = "Reports", path = "/api/reports/returns",
    params(("warehouseId" = Option<i64>, Query, description = "0 for all"), ("from" = String, Query), ("to" = String, Query),
        ("groupBy" = Option<String>, Query, description = "reason (default), disposition, customer or sku"), ("format" = Option<String>, Query)),
    responses((status = 200, body = Vec<disposition::ReturnsReportRow>), (status = 400), (status = 403)))]
#[get("/reports/returns")]
pub async fn get_returns_report(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ViewFinancials)?;
    let (from, to) = period(&q)?;
    let group_by = text(&q, "groupBy").unwrap_or_else(|| "reason".to_string()).to_lowercase();
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let rows = disposition::report(&mut conn, query_i64(&q, "warehouseId", 0)?, &from, &to, &group_by).await?;
    if crate::reports::wants_csv(&q) {
        return Ok(crate::reports::csv_response("returns.csv", disposition::report_csv(&rows, &group_by)));
    }
    Ok(HttpResponse::Ok().json(rows))
}

/// Vendor returns by vendor and reason, and stock waiting to go back. Needs VIEW_FINANCIALS.
#[utoipa::path(tag = "Reports", path = "/api/reports/vendor-returns",
    params(("warehouseId" = Option<i64>, Query, description = "0 for all"), ("from" = String, Query), ("to" = String, Query)),
    responses((status = 200, body = vendor::VendorReturnsReport), (status = 400), (status = 403)))]
#[get("/reports/vendor-returns")]
pub async fn get_vendor_returns_report(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ViewFinancials)?;
    let (from, to) = period(&q)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(vendor::report(&mut conn, query_i64(&q, "warehouseId", 0)?, &from, &to).await?))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_return_reasons)
        .service(put_return_reason)
        .service(get_rma_lookup)
        .service(get_rmas)
        .service(get_rma)
        .service(post_rma)
        .service(put_rma_status)
        .service(put_rma_load)
        .service(post_rma_receipt)
        .service(get_returnable)
        .service(get_arrivals)
        .service(post_arrival)
        .service(get_pending)
        .service(post_disposition)
        .service(get_dispositions)
        .service(put_refurbish_done)
        .service(get_photo)
        .service(
            web::resource("/returns/photos/{kind}/{id}")
                .app_data(web::PayloadConfig::new(crate::maintenance::MAX_PHOTO_BYTES))
                .route(web::put().to(put_photo)),
        )
        .service(get_rtv_candidates)
        .service(get_vendor_returns)
        .service(get_vendor_return)
        .service(get_rtv_packing_list)
        .service(post_vendor_return)
        .service(put_vendor_return_status)
        .service(post_recall_preview)
        .service(get_recalls)
        .service(get_recall)
        .service(get_lot_recalls)
        .service(post_recall)
        .service(put_recall)
        .service(put_recall_status)
        .service(get_recall_trace)
        .service(put_recall_customer)
        .service(get_returns_report)
        .service(get_vendor_returns_report);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_trims_and_limits() {
        assert_eq!(clean(Some("  a  "), 5, "x").unwrap(), Some("a".to_string()));
        assert_eq!(clean(Some("   "), 5, "x").unwrap(), None);
        assert!(clean(Some("abcdef"), 5, "x").is_err());
        assert_eq!(ids_json(&[1, 2]), "[1,2]");
    }
}
