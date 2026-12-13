//! Parcel shipping (agent_docs/design.md §17.9): rate shopping, labels, voids, the end-of-day
//! manifest and tracking, through a provider (EasyPost).

pub mod provider;
pub mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, web, Error, HttpRequest, HttpResponse};
use log::{info, warn};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::require_floor;
use crate::common::{query_i64, AppState, ServiceError};
use crate::integrations::{self, event};

pub use provider::{AddressCheck, ParcelAddress, Rate};
pub use service::{BuyLabelDto, DeliveredParcel, ManifestDto, ParcelManifest, ParcelShipment, RateOption, RateQuote};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// Rate a closed carton
///
/// Validates the order's ship-to address (corrections are returned), then quotes the
/// provider's rates, cheapest first. The recommended rate is the cheapest that meets the
/// order's requested delivery date, using only the order's service level when it names one.
/// Floor work.
#[utoipa::path(tag = "Parcel", path = "/api/cartons/{id}/rates", params(("id" = i64, Path)),
    responses((status = 200, body = RateQuote), (status = 400, description = "Not set up, no weight or size, no address, or the provider refused it"),
        (status = 404), (status = 409, description = "Not closed, or already labeled"), (status = 502, description = "The provider failed or timed out")))]
#[post("/cartons/{id}/rates")]
pub async fn post_carton_rates(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    Ok(HttpResponse::Ok().json(quote(&app, path.into_inner(), user.user_id).await?))
}

/// Buy a carton's shipping label
///
/// At one of the rates of the carton's latest quote. Stores the label and sets the carton's
/// tracking number, which the ship confirmation (`shipment.confirmed`) carries. Floor work.
#[utoipa::path(tag = "Parcel", path = "/api/cartons/{id}/shipping-label", params(("id" = i64, Path)), request_body = BuyLabelDto,
    responses((status = 200, body = ParcelShipment), (status = 400, description = "No quote, or not one of its rates"),
        (status = 409, description = "Already labeled, or not closed"), (status = 502, description = "The provider failed or timed out")))]
#[post("/cartons/{id}/shipping-label")]
pub async fn post_shipping_label(path: web::Path<i64>, web::Json(body): web::Json<BuyLabelDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let shipment = buy(&app, path.into_inner(), &body, user.user_id).await?;
    info!("User {} bought a {:?} label for carton {}", user.user_id, shipment.carrier, shipment.carton_id);
    Ok(HttpResponse::Ok().json(shipment))
}

/// A carton's shipping label file (PDF), to print
#[utoipa::path(tag = "Parcel", path = "/api/cartons/{id}/shipping-label", params(("id" = i64, Path)),
    responses((status = 200, content_type = "application/pdf", description = "The label"), (status = 404)))]
#[get("/cartons/{id}/shipping-label")]
pub async fn get_shipping_label(path: web::Path<i64>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    let (content_type, data) = label_file(&mut conn, path.into_inner()).await?;
    Ok(HttpResponse::Ok().content_type(content_type).insert_header(("Cache-Control", "private, no-store")).body(data))
}

/// Void a carton's shipping label
///
/// Asks the provider to refund the postage and clears the carton's tracking number. Refused
/// (409) once the label is manifested or delivered. Floor work.
#[utoipa::path(tag = "Parcel", path = "/api/cartons/{id}/shipping-label", params(("id" = i64, Path)),
    responses((status = 200, body = ParcelShipment), (status = 400, description = "The provider refused"), (status = 404, description = "No label"),
        (status = 409, description = "Manifested or delivered"), (status = 502)))]
#[delete("/cartons/{id}/shipping-label")]
pub async fn delete_shipping_label(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let shipment = void(&app, path.into_inner(), user.user_id).await?;
    info!("User {} voided the label of carton {}", user.user_id, shipment.carton_id);
    Ok(HttpResponse::Ok().json(shipment))
}

/// Parcel labels, newest first
#[utoipa::path(tag = "Parcel", path = "/api/parcel/shipments",
    params(("warehouseId" = Option<i64>, Query), ("cartonId" = Option<i64>, Query), ("orderId" = Option<i64>, Query),
        ("status" = Option<String>, Query, description = "LABELED, VOIDED, MANIFESTED or DELIVERED"), ("carrier" = Option<String>, Query)),
    responses((status = 200, body = Vec<ParcelShipment>)))]
#[get("/parcel/shipments")]
pub async fn get_parcel_shipments(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = |key: &str| query_i64(&q, key, 0).map(|v| (v > 0).then_some(v));
    let text = |key: &str| q.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let filter = ShipmentFilter {
        warehouse_id: id("warehouseId")?,
        carton_id: id("cartonId")?,
        order_id: id("orderId")?,
        status: text("status").map(|s| s.to_uppercase()),
        carrier: text("carrier"),
    };
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_shipments(&mut conn, &filter).await?))
}

/// Close out a carrier's parcels for the day
///
/// Every LABELED parcel of the warehouse with that carrier goes on one manifest (EasyPost: a
/// scan form) for the driver, and becomes MANIFESTED. Floor work.
#[utoipa::path(tag = "Parcel", path = "/api/parcel/manifest", request_body = ManifestDto,
    responses((status = 200, body = ParcelManifest), (status = 400, description = "Nothing to manifest"), (status = 502)))]
#[post("/parcel/manifest")]
pub async fn post_parcel_manifest(web::Json(body): web::Json<ManifestDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require_floor(&user, &app.pool).await?;
    let m = manifest(&app, &body, user.user_id).await?;
    info!("User {} manifested {} {} parcels", user.user_id, m.count, m.carrier);
    Ok(HttpResponse::Ok().json(m))
}

/// Tracking updates from the provider
///
/// No login: the body must be signed with `PARCEL_WEBHOOK_SECRET` (`X-Hmac-Signature:
/// hmac-sha256-hex=…`). A `delivered` update marks the parcel DELIVERED and sends the
/// `parcel.delivered` event. Updates for unknown tracking numbers are accepted and ignored.
#[utoipa::path(tag = "Parcel", path = "/api/parcel/tracking-webhook", request_body = serde_json::Value,
    responses((status = 200, description = "Accepted"), (status = 400, description = "Not JSON"), (status = 401, description = "Bad or missing signature, or not set up")))]
#[post("/parcel/tracking-webhook")]
pub async fn post_tracking_webhook(req: HttpRequest, body: web::Bytes, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let secret = app.config.parcel.as_ref().and_then(|p| p.webhook_secret.clone());
    let signature = req.headers().get(SIGNATURE_HEADER).and_then(|v| v.to_str().ok()).unwrap_or("");
    match secret {
        Some(secret) if signature_ok(&secret, &body, signature) => {}
        _ => {
            warn!("Refused a parcel tracking webhook: bad or missing signature");
            return Err(ServiceError::Unauthorized("Bad or missing signature".to_string()).into());
        }
    }
    let value: serde_json::Value = serde_json::from_slice(&body).map_err(|e| ServiceError::BadRequest(format!("The body isn't JSON: {e}")))?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    if let Some(delivered) = track(&mut conn, &value).await? {
        info!("Parcel {:?} of order {} was delivered", delivered.tracking_number, delivered.order_number);
        integrations::emit(&app, event::PARCEL_DELIVERED, serde_json::to_value(&delivered).expect("serializes"));
    }
    Ok(HttpResponse::Ok().json(serde_json::json!({ "ok": true })))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(post_carton_rates)
        .service(post_shipping_label)
        .service(get_shipping_label)
        .service(delete_shipping_label)
        .service(get_parcel_shipments)
        .service(post_parcel_manifest)
        .service(post_tracking_webhook);
}
