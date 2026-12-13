//! ERP and carrier integration (agent_docs/design.md §15.6): signed event webhooks, ASN import
//! and carriers.
//!
//! Events are POSTed as `{"event", "tenant", "occurredAt", "data"}` with headers
//! `X-OpenWMS-Event` and `X-OpenWMS-Signature: sha256=<hex HMAC-SHA256 of the body, keyed by the
//! webhook's secret>`. Delivery runs in the background (5 s timeout, no redirects, no retries) and
//! is recorded in `integration_deliveries`.

use std::time::Duration;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use sqlx::{query, query_as, query_scalar, FromRow, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{self, Permission};
use crate::common::{AppState, FlowError, FlowResult, ServiceError};
use crate::dto::CreateResponseDto;
use crate::loads::{CreateLoadDto, LoadDto, LotDto, PalletDto};

/// The events a webhook can subscribe to.
pub mod event {
    pub const LOAD_CREATED: &str = "load.created";
    pub const LOAD_STATUS_CHANGED: &str = "load.status_changed";
    pub const LOAD_COMPLETED: &str = "load.completed";
    pub const PALLET_RECEIVED: &str = "pallet.received";
    pub const GATE_CHECKED_IN: &str = "gate.checked_in";
    pub const GATE_CHECKED_OUT: &str = "gate.checked_out";
    pub const ORDER_CREATED: &str = "order.created";
    pub const ORDER_STATUS_CHANGED: &str = "order.status_changed";
    pub const ORDER_CANCELLED: &str = "order.cancelled";
    pub const TEST: &str = "test";
    pub const ALL: [&str; 9] = [
        LOAD_CREATED,
        LOAD_STATUS_CHANGED,
        LOAD_COMPLETED,
        PALLET_RECEIVED,
        GATE_CHECKED_IN,
        GATE_CHECKED_OUT,
        ORDER_CREATED,
        ORDER_STATUS_CHANGED,
        ORDER_CANCELLED,
    ];
}

pub const SIGNATURE_HEADER: &str = "X-OpenWMS-Signature";
pub const EVENT_HEADER: &str = "X-OpenWMS-Event";

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Webhook {
    pub id: i64,
    pub name: String,
    pub url: String,
    /// Comma-separated event names, or `*`
    pub events: String,
    pub created_at: Option<DateTime<Utc>>,
    /// The last delivery's status (SENT or FAILED)
    #[sqlx(default)]
    pub last_status: Option<String>,
    #[sqlx(default)]
    pub last_detail: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WebhookDto {
    pub name: String,
    pub url: String,
    /// Event names (see `GET /api/integrations/events`); empty or `["*"]` for all
    #[serde(default)]
    pub events: Vec<String>,
}

/// A created webhook, with its signing secret: shown once.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatedWebhook {
    pub id: i64,
    pub secret: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub id: i64,
    pub event: String,
    pub status: String,
    pub detail: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

/// `sha256=` and the hex HMAC-SHA256 of the body.
pub fn sign(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes any key length");
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

fn subscribed(events: &str, event: &str) -> bool {
    event == event::TEST || events.split(',').map(str::trim).any(|e| e == "*" || e == event)
}

async fn post_event(url: &str, secret: &str, event: &str, body: &[u8]) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .post(url)
        .header("Content-Type", "application/json")
        .header(EVENT_HEADER, event)
        .header(SIGNATURE_HEADER, sign(secret, body))
        .body(body.to_vec())
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if response.status().is_success() { Ok(()) } else { Err(format!("The webhook answered {}", response.status())) }
}

async fn deliver(pool: &SqlitePool, id: i64, url: &str, secret: &str, event: &str, body: &[u8]) -> Result<(), String> {
    let result = post_event(url, secret, event, body).await;
    let (status, detail) = match &result {
        Ok(()) => ("SENT", None),
        Err(e) => ("FAILED", Some(e.chars().take(500).collect::<String>())),
    };
    if let Err(e) = query("INSERT INTO integration_deliveries (webhook_id, event, status, detail) VALUES (?, ?, ?, ?)")
        .bind(id)
        .bind(event)
        .bind(status)
        .bind(detail)
        .execute(pool)
        .await
    {
        warn!("Couldn't record an integration delivery: {e}");
    }
    result
}

fn envelope(event: &str, tenant: &str, data: &serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({ "event": event, "tenant": tenant, "occurredAt": Utc::now(), "data": data }))
        .expect("JSON values serialize")
}

/// Sends an event to every webhook subscribed to it, in the background. Never fails.
pub fn emit(app_state: &AppState, event: &'static str, data: serde_json::Value) {
    let pool = app_state.pool.clone();
    let tenant = app_state.tenant.clone();
    tokio::spawn(async move {
        let hooks: Vec<(i64, String, String, String)> =
            match query_as("SELECT id, url, secret, events FROM integration_webhooks WHERE active").fetch_all(&pool).await {
                Ok(h) => h,
                Err(e) => return warn!("Couldn't read integration webhooks: {e}"),
            };
        let body = envelope(event, &tenant, &data);
        for (id, url, secret, _) in hooks.into_iter().filter(|h| subscribed(&h.3, event)) {
            if let Err(e) = deliver(&pool, id, &url, &secret, event, &body).await {
                warn!("Integration webhook {id} failed for {event}: {e}");
            }
        }
    });
}

/// A load's events after a status change.
pub fn load_status_changed(app_state: &AppState, load: &crate::loads::Load) {
    let data = serde_json::json!({ "loadId": load.id, "type": load.load_type, "status": load.status,
        "warehouseId": load.warehouse_id, "referenceNumber": load.reference_number, "carrierCompanyId": load.carrier_company_id });
    emit(app_state, event::LOAD_STATUS_CHANGED, data.clone());
    if load.status == "COMPLETED" {
        emit(app_state, event::LOAD_COMPLETED, data);
    }
}

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

// ------------------------------------------------------------------------------ webhooks

/// The integration events
#[utoipa::path(get, tag = "Integrations", path = "/api/integrations/events", responses((status = 200, body = Vec<String>)))]
#[get("/integrations/events")]
async fn get_events(_user: AuthenticatedUser) -> HttpResponse {
    HttpResponse::Ok().json(event::ALL)
}

/// Integration webhooks, with each one's last delivery. Needs MANAGE_INTEGRATIONS.
#[utoipa::path(get, tag = "Integrations", path = "/api/integrations/webhooks", responses((status = 200, body = Vec<Webhook>), (status = 403)))]
#[get("/integrations/webhooks")]
async fn get_webhooks(user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageIntegrations)?;
    let hooks: Vec<Webhook> = query_as(
        "SELECT w.id, w.name, w.url, w.events, w.created_at,
            (SELECT d.status FROM integration_deliveries d WHERE d.webhook_id = w.id ORDER BY d.id DESC LIMIT 1) AS last_status,
            (SELECT d.detail FROM integration_deliveries d WHERE d.webhook_id = w.id ORDER BY d.id DESC LIMIT 1) AS last_detail
         FROM integration_webhooks w WHERE w.active ORDER BY w.id",
    )
    .fetch_all(&app.pool)
    .await
    .map_err(internal)?;
    Ok(HttpResponse::Ok().json(hooks))
}

pub async fn create_webhook(dto: &WebhookDto, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<CreatedWebhook> {
    let name = dto.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(FlowError::Invalid("A webhook needs a name of 1 to 64 characters".to_string()));
    }
    let url = dto.url.trim();
    if !crate::notifications::is_webhook_url(url) || url.len() > 1024 {
        return Err(FlowError::Invalid(format!("{url} isn't an http or https URL")));
    }
    let events: Vec<&str> = dto.events.iter().map(|e| e.trim()).filter(|e| !e.is_empty()).collect();
    if let Some(bad) = events.iter().find(|e| **e != "*" && !event::ALL.contains(e)) {
        return Err(FlowError::Invalid(format!("Unknown event {bad}; the events are {}", event::ALL.join(", "))));
    }
    let events = if events.is_empty() || events.contains(&"*") { "*".to_string() } else { events.join(",") };
    let secret = format!("whsec_{}", uuid::Uuid::new_v4().simple());
    let id = query("INSERT INTO integration_webhooks (name, url, events, secret, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(name)
        .bind(url)
        .bind(&events)
        .bind(&secret)
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(pool)
        .await?
        .last_insert_rowid();
    Ok(CreatedWebhook { id, secret, message: "Check signatures with this secret; it won't be shown again".to_string() })
}

/// Add an integration webhook. The answer holds its signing secret, shown once.
#[utoipa::path(
    post, tag = "Integrations", path = "/api/integrations/webhooks", request_body = WebhookDto,
    responses((status = 200, body = CreatedWebhook), (status = 400, description = "Bad name, URL or event"), (status = 403)),
)]
#[post("/integrations/webhooks")]
async fn post_webhook(web::Json(body): web::Json<WebhookDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageIntegrations)?;
    Ok(HttpResponse::Ok().json(create_webhook(&body, &user, &app.pool).await?))
}

/// Remove an integration webhook
#[utoipa::path(
    delete, tag = "Integrations", path = "/api/integrations/webhooks/{id}", params(("id" = i64, Path)),
    responses((status = 200, body = CreateResponseDto), (status = 404)),
)]
#[delete("/integrations/webhooks/{id}")]
async fn delete_webhook(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageIntegrations)?;
    let id = path.into_inner();
    let changed = query("UPDATE integration_webhooks SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active")
        .bind(user.user_id)
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(internal)?
        .rows_affected();
    if changed == 0 {
        return Err(ServiceError::NotFound(format!("Webhook {id}")).into());
    }
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Removed".to_string() }))
}

/// A webhook's last 50 deliveries
#[utoipa::path(
    get, tag = "Integrations", path = "/api/integrations/webhooks/{id}/deliveries", params(("id" = i64, Path)),
    responses((status = 200, body = Vec<Delivery>)),
)]
#[get("/integrations/webhooks/{id}/deliveries")]
async fn get_deliveries(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageIntegrations)?;
    let rows: Vec<Delivery> =
        query_as("SELECT id, event, status, detail, created_at FROM integration_deliveries WHERE webhook_id = ? ORDER BY id DESC LIMIT 50")
            .bind(path.into_inner())
            .fetch_all(&app.pool)
            .await
            .map_err(internal)?;
    Ok(HttpResponse::Ok().json(rows))
}

/// Send a `test` event now and report the result
#[utoipa::path(
    post, tag = "Integrations", path = "/api/integrations/webhooks/{id}/test", params(("id" = i64, Path)),
    responses((status = 200, body = CreateResponseDto), (status = 400, description = "The delivery failed"), (status = 404)),
)]
#[post("/integrations/webhooks/{id}/test")]
async fn post_test_webhook(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageIntegrations)?;
    let id = path.into_inner();
    let hook: Option<(String, String)> = query_as("SELECT url, secret FROM integration_webhooks WHERE id = ? AND active")
        .bind(id)
        .fetch_optional(&app.pool)
        .await
        .map_err(internal)?;
    let (url, secret) = hook.ok_or_else(|| ServiceError::NotFound(format!("Webhook {id}")))?;
    let body = envelope(event::TEST, &app.tenant, &serde_json::json!({ "webhookId": id }));
    deliver(&app.pool, id, &url, &secret, event::TEST, &body)
        .await
        .map_err(|e| ServiceError::BadRequest(format!("The test event failed: {e}")))?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Sent".to_string() }))
}

// ------------------------------------------------------------------------------ ASN import

/// An advance ship notice: an inbound shipment, its pallets (SSCC / license plates) and what is
/// on each. Imported as a receiving load.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AsnDto {
    /// The shipper's ASN or shipment number; must be new for the warehouse
    pub asn_number: String,
    pub warehouse_id: i64,
    pub expected_delivery: DateTime<Utc>,
    /// A carrier company (`isCarrier`)
    #[serde(default)]
    pub carrier_company_id: Option<i64>,
    pub pallets: Vec<AsnPalletDto>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AsnPalletDto {
    /// The pallet's SSCC or license plate, used as its scan code
    pub sscc: String,
    pub lines: Vec<AsnLineDto>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AsnLineDto {
    /// May be left empty when `gtin` is given
    #[serde(default)]
    pub sku: String,
    /// In `uom`, or the item's base unit
    pub qty: i64,
    /// A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gtin: Option<String>,
    /// The unit the quantity is in (e.g. CS); absent means the item's base unit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uom: Option<String>,

    #[serde(default)]
    pub best_by: Option<DateTime<Utc>>,
    /// Lot or batch code, used as the lot's scan code
    #[serde(default)]
    pub lot: Option<String>,
}

pub fn asn_to_load(asn: AsnDto) -> FlowResult<CreateLoadDto> {
    let reference = asn.asn_number.trim().to_string();
    if reference.is_empty() {
        return Err(FlowError::Invalid("The ASN needs a number".to_string()));
    }
    if asn.pallets.is_empty() {
        return Err(FlowError::Invalid("The ASN has no pallets".to_string()));
    }
    let pallets = asn
        .pallets
        .into_iter()
        .map(|p| {
            if p.lines.is_empty() {
                return Err(FlowError::Invalid(format!("Pallet {} has no lines", p.sscc)));
            }
            Ok(PalletDto {
                id: None,
                scan_code: p.sscc,
                warehouse_id: Some(asn.warehouse_id),
                load_id: None,
                lots: p
                    .lines
                    .into_iter()
                    .map(|l| LotDto {
                        id: None,
                        status: None,
                        warehouse_id: Some(asn.warehouse_id),
                        sku: l.sku.trim().to_string(),
                        item_best_by_date: l.best_by,
                        item_qty: l.qty,
                        scan_code: l.lot.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                        pallet_id: None,
                        storage_id: None,
                        gtin: l.gtin,
                        uom: l.uom,
                        qty_display: None,
                    })
                    .collect(),
            })
        })
        .collect::<FlowResult<Vec<_>>>()?;
    Ok(CreateLoadDto {
        load: LoadDto {
            id: None,
            load_type: "RECEIVING".to_string(),
            status: String::new(),
            warehouse_id: asn.warehouse_id,
            customer_address_id: None,
            dock_id: None,
            reference_number: reference,
            expected_delivery: asn.expected_delivery,
            actual_delivery: None,
            number_of_pallets: None,
            carrier_company_id: asn.carrier_company_id,
            created_at: None,
            updated_at: None,
            created_by: None,
            updated_by: None,
            active: None,
        },
        pallets,
        lines: vec![],
    })
}

/// Import an ASN as a receiving load. Needs MANAGE_OPERATIONS (an ERP uses an API key).
#[utoipa::path(
    post, tag = "Integrations", path = "/api/loads/asn", request_body = AsnDto,
    responses(
        (status = 200, body = crate::loads::CreateLoadResponseDto),
        (status = 400, description = "Unknown warehouse, SKU or carrier, or a bad pallet"),
        (status = 403),
        (status = 409, description = "The ASN was imported before, or a pallet already exists"),
    ),
)]
#[post("/loads/asn")]
async fn post_asn(web::Json(body): web::Json<AsnDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageOperations)?;
    let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM loads WHERE warehouse_id = ? AND reference_number = ? AND load_type = 'RECEIVING' AND active)")
        .bind(body.warehouse_id)
        .bind(body.asn_number.trim())
        .fetch_one(&app.pool)
        .await
        .map_err(internal)?;
    if exists {
        return Err(ServiceError::Conflict(format!("ASN {} was already imported", body.asn_number.trim())).into());
    }
    let create = asn_to_load(body)?;
    let reference = create.load.reference_number.clone();
    let (id, dock_id) = crate::loads::save_load(&user, create, &app).await?;
    info!("Imported ASN {reference} as load {id}");
    Ok(HttpResponse::Ok().json(crate::loads::CreateLoadResponseDto { id, dock_id, message: format!("Imported ASN {reference}") }))
}

// ------------------------------------------------------------------------------ carriers

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Carrier {
    pub id: i64,
    pub name: String,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
}

/// Carrier companies
#[utoipa::path(get, tag = "Integrations", path = "/api/carriers", responses((status = 200, body = Vec<Carrier>)))]
#[get("/carriers")]
async fn get_carriers(_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let rows: Vec<Carrier> =
        query_as("SELECT id, name, contact_name, contact_phone, contact_email FROM companies WHERE is_carrier AND active ORDER BY name")
            .fetch_all(&app.pool)
            .await
            .map_err(internal)?;
    Ok(HttpResponse::Ok().json(rows))
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadCarrierDto {
    /// A carrier company, or null to clear
    pub carrier_company_id: Option<i64>,
}

/// Set a load's carrier
#[utoipa::path(
    put, tag = "Integrations", path = "/api/loads/{id}/carrier", params(("id" = i64, Path)), request_body = LoadCarrierDto,
    responses((status = 200, body = CreateResponseDto), (status = 400, description = "Not a carrier"), (status = 404)),
)]
#[put("/loads/{id}/carrier")]
async fn put_load_carrier(
    path: web::Path<i64>,
    web::Json(body): web::Json<LoadCarrierDto>,
    user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    if let Some(carrier) = body.carrier_company_id {
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND is_carrier AND active)")
            .bind(carrier)
            .fetch_one(&app.pool)
            .await
            .map_err(internal)?;
        if !ok {
            return Err(ServiceError::BadRequest(format!("Company {carrier} isn't a carrier")).into());
        }
    }
    let changed = query("UPDATE loads SET carrier_company_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active")
        .bind(body.carrier_company_id)
        .bind(user.user_id)
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(internal)?
        .rows_affected();
    if changed == 0 {
        return Err(ServiceError::NotFound(format!("Load {id}")).into());
    }
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Carrier set".to_string() }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_events)
        .service(get_webhooks)
        .service(post_webhook)
        .service(delete_webhook)
        .service(get_deliveries)
        .service(post_test_webhook)
        .service(post_asn)
        .service(get_carriers)
        .service(put_load_carrier);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_are_hex_hmacs_and_subscriptions_match() {
        // RFC 4231 test case 2
        assert_eq!(
            sign("Jefe", b"what do ya want for nothing?"),
            "sha256=5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert!(subscribed("*", event::LOAD_CREATED));
        assert!(subscribed("load.created,pallet.received", event::PALLET_RECEIVED));
        assert!(!subscribed("load.created", event::PALLET_RECEIVED));
    }
}
