//! ERP and carrier integration (agent_docs/design.md §15.6): signed event webhooks, ASN import
//! and carriers.
//!
//! Events are POSTed as `{"event", "tenant", "occurredAt", "data"}` with headers
//! `X-OpenWMS-Event` and `X-OpenWMS-Signature: sha256=<hex HMAC-SHA256 of the body, keyed by the
//! webhook's secret>`. Delivery runs in the background (5 s timeout, no redirects). Each event
//! for each webhook is a row in `integration_outbox`: a failed delivery is retried with growing
//! delays (`retry_delay_secs`) up to `webhook_max_attempts`, then it is DEAD until someone
//! retries it from the Integrations page. Every attempt is recorded in `integration_deliveries`.
//! (design.md §15.6, §17.5)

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
    /// A shipping load left: what shipped, per order, line, lot and carton (design.md §17.5)
    pub const SHIPMENT_CONFIRMED: &str = "shipment.confirmed";
    /// The parcel carrier delivered a carton (design.md §17.9)
    pub const PARCEL_DELIVERED: &str = "parcel.delivered";
    /// A stock adjustment was posted: a lot's quantity changed with a reason (design.md §16.3)
    pub const INVENTORY_ADJUSTED: &str = "inventory.adjusted";
    /// A hold was placed on stock: it can't be picked, moved out of quarantine or shipped (design.md §16.4)
    pub const HOLD_PLACED: &str = "inventory.hold_placed";
    /// A hold was released
    pub const HOLD_RELEASED: &str = "inventory.hold_released";
    /// Stock was moved to another location (design.md §16.5)
    pub const INVENTORY_MOVED: &str = "inventory.moved";
    /// A transfer left its warehouse
    pub const TRANSFER_SHIPPED: &str = "transfer.shipped";
    /// A transfer was received in full in the other warehouse
    pub const TRANSFER_RECEIVED: &str = "transfer.received";
    /// A warehouse layout was published, with the locations it added, changed and removed (design.md §25)
    pub const LAYOUT_PUBLISHED: &str = "layout.published";
    /// A dock appointment was booked, by staff or a carrier (design.md §19.1)
    pub const APPOINTMENT_BOOKED: &str = "appointment.booked";
    /// Moved, changed, or marked a no-show
    pub const APPOINTMENT_CHANGED: &str = "appointment.changed";
    pub const APPOINTMENT_CANCELLED: &str = "appointment.cancelled";
    /// The truck checked in at the gate
    pub const APPOINTMENT_ARRIVED: &str = "appointment.arrived";
    /// A receiving load was completed: its receipt report (design.md §19.2)
    pub const RECEIPT_COMPLETED: &str = "receipt.completed";
    /// A trailer came on site at the gate (design.md §19.3)
    pub const YARD_TRAILER_ARRIVED: &str = "yard.trailer_arrived";
    /// A yard move put a trailer at a spot or a dock
    pub const YARD_TRAILER_MOVED: &str = "yard.trailer_moved";
    /// A trailer left with a truck at gate check-out
    pub const YARD_TRAILER_DEPARTED: &str = "yard.trailer_departed";
    /// An RMA was authorized (design.md §18.1)
    pub const RETURN_AUTHORIZED: &str = "return.authorized";
    /// Units were received against an RMA
    pub const RETURN_RECEIVED: &str = "return.received";
    /// Returned units got their disposition (§18.2): the ERP issues the credit (decision D5)
    pub const RETURN_DISPOSITIONED: &str = "return.dispositioned";
    /// A vendor return left (§18.3)
    pub const VENDOR_RETURN_SHIPPED: &str = "vendor_return.shipped";
    /// A recall was activated (§18.4)
    pub const RECALL_ACTIVATED: &str = "recall.activated";
    pub const RECALL_CLOSED: &str = "recall.closed";
    pub const TEST: &str = "test";
    pub const ALL: [&str; 32] = [
        LOAD_CREATED,
        LOAD_STATUS_CHANGED,
        LOAD_COMPLETED,
        PALLET_RECEIVED,
        GATE_CHECKED_IN,
        GATE_CHECKED_OUT,
        ORDER_CREATED,
        ORDER_STATUS_CHANGED,
        ORDER_CANCELLED,
        SHIPMENT_CONFIRMED,
        PARCEL_DELIVERED,
        INVENTORY_ADJUSTED,
        HOLD_PLACED,
        HOLD_RELEASED,
        INVENTORY_MOVED,
        TRANSFER_SHIPPED,
        TRANSFER_RECEIVED,
        LAYOUT_PUBLISHED,
        APPOINTMENT_BOOKED,
        APPOINTMENT_CHANGED,
        APPOINTMENT_CANCELLED,
        APPOINTMENT_ARRIVED,
        RECEIPT_COMPLETED,
        YARD_TRAILER_ARRIVED,
        YARD_TRAILER_MOVED,
        YARD_TRAILER_DEPARTED,
        RETURN_AUTHORIZED,
        RETURN_RECEIVED,
        RETURN_DISPOSITIONED,
        VENDOR_RETURN_SHIPPED,
        RECALL_ACTIVATED,
        RECALL_CLOSED,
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

async fn post_event(url: &str, allow_private: bool, secret: &str, event: &str, body: &[u8]) -> Result<(), String> {
    // Checked again at each delivery, and connected to the checked address (design.md §24.2).
    let client = crate::net_guard::client_for(url, allow_private, Duration::from_secs(5)).await?;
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

async fn deliver(pool: &SqlitePool, allow_private: bool, id: i64, url: &str, secret: &str, event: &str, body: &[u8]) -> Result<(), String> {
    let result = post_event(url, allow_private, secret, event, body).await;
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

/// Seconds to wait after the `attempts`th failed attempt: 30 s, 2 min, 8 min, 32 min, then
/// about 2 h, capped at 6 h.
pub fn retry_delay_secs(attempts: i64) -> i64 {
    let exp = (attempts.max(1) - 1).min(10) as u32;
    (30 * 4_i64.pow(exp)).min(6 * 3600)
}

/// One attempt at an outbox row; marks it SENT, schedules the next try, or makes it DEAD.
async fn attempt(pool: &SqlitePool, allow_private: bool, outbox_id: i64, max_attempts: i64) -> Result<(), String> {
    let row: Option<(i64, String, String, String, String, i64)> = query_as(
        "SELECT o.webhook_id, w.url, w.secret, o.event, o.body, o.attempts FROM integration_outbox o
         JOIN integration_webhooks w ON w.id = o.webhook_id WHERE o.id = ? AND o.status = 'PENDING' AND w.active",
    )
    .bind(outbox_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?;
    let Some((webhook_id, url, secret, event, body, attempts)) = row else { return Ok(()) };
    let result = deliver(pool, allow_private, webhook_id, &url, &secret, &event, body.as_bytes()).await;
    let attempts = attempts + 1;
    let update = match &result {
        Ok(()) => query("UPDATE integration_outbox SET status = 'SENT', attempts = ?, last_error = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(attempts)
            .bind(outbox_id),
        Err(e) => query(
            "UPDATE integration_outbox SET status = CASE WHEN ? >= ? THEN 'DEAD' ELSE 'PENDING' END, attempts = ?, last_error = ?,
                next_attempt_at = datetime('now', '+' || ? || ' seconds'), updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(attempts)
        .bind(max_attempts)
        .bind(attempts)
        .bind(e.chars().take(500).collect::<String>())
        .bind(retry_delay_secs(attempts))
        .bind(outbox_id),
    };
    if let Err(e) = update.execute(pool).await {
        warn!("Couldn't update webhook outbox row {outbox_id}: {e}");
    }
    result
}

fn max_attempts(app_state: &AppState) -> i64 {
    app_state.get_setting_as_i64_or_default(0, "webhook_max_attempts", 6).max(1)
}

/// Queues an event for every webhook subscribed to it and tries each delivery at once, in the
/// background; failures are retried by [`deliver_due`]. Never fails.
pub fn emit(app_state: &AppState, event: &'static str, data: serde_json::Value) {
    let pool = app_state.pool.clone();
    let tenant = app_state.tenant.clone();
    let max = max_attempts(app_state);
    let allow_private = app_state.config.allow_private_webhooks;
    tokio::spawn(async move {
        let hooks: Vec<(i64, String)> = match query_as("SELECT id, events FROM integration_webhooks WHERE active").fetch_all(&pool).await {
            Ok(h) => h,
            Err(e) => return warn!("Couldn't read integration webhooks: {e}"),
        };
        let body = String::from_utf8(envelope(event, &tenant, &data)).expect("JSON is UTF-8");
        for (id, _) in hooks.into_iter().filter(|h| subscribed(&h.1, event)) {
            let queued = query("INSERT INTO integration_outbox (webhook_id, event, body) VALUES (?, ?, ?)").bind(id).bind(event).bind(&body).execute(&pool).await;
            match queued {
                Ok(done) => {
                    if let Err(e) = attempt(&pool, allow_private, done.last_insert_rowid(), max).await {
                        warn!("Integration webhook {id} failed for {event}; it will be retried: {e}");
                    }
                }
                Err(e) => warn!("Couldn't queue {event} for webhook {id}: {e}"),
            }
        }
    });
}

/// Retries the deliveries that are due. Returns how many were tried. A loop in main runs it
/// every 30 seconds.
pub async fn deliver_due(app_state: &AppState) -> usize {
    let due: Vec<i64> = match query_scalar(
        "SELECT id FROM integration_outbox WHERE status = 'PENDING' AND datetime(next_attempt_at) <= datetime('now') ORDER BY id LIMIT 200",
    )
    .fetch_all(&app_state.pool)
    .await
    {
        Ok(d) => d,
        Err(e) => {
            warn!("Couldn't read the webhook outbox: {e}");
            return 0;
        }
    };
    let max = max_attempts(app_state);
    for id in &due {
        if let Err(e) = attempt(&app_state.pool, app_state.config.allow_private_webhooks, *id, max).await {
            warn!("Webhook delivery {id} failed again: {e}");
        }
    }
    due.len()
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

pub async fn create_webhook(dto: &WebhookDto, user: &AuthenticatedUser, pool: &SqlitePool, allow_private: bool) -> FlowResult<CreatedWebhook> {
    let name = dto.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(FlowError::Invalid("A webhook needs a name of 1 to 64 characters".to_string()));
    }
    let url = dto.url.trim();
    if !crate::notifications::is_webhook_url(url) || url.len() > 1024 {
        return Err(FlowError::Invalid(format!("{url} isn't an http or https URL")));
    }
    crate::net_guard::check(url, allow_private).await.map_err(FlowError::Invalid)?;
    let events: Vec<&str> = dto.events.iter().map(|e| e.trim()).filter(|e| !e.is_empty()).collect();
    if let Some(bad) = events.iter().find(|e| **e != "*" && !event::ALL.contains(e)) {
        return Err(FlowError::Invalid(format!("Unknown event {bad}; the events are {}", event::ALL.join(", "))));
    }
    let events = if events.is_empty() || events.contains(&"*") { "*".to_string() } else { events.join(",") };
    let secret = format!("whsec_{}", uuid::Uuid::new_v4().simple());
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO integration_webhooks (name, url, events, secret, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(name)
        .bind(url)
        .bind(&events)
        .bind(&secret)
        .bind(user.user_id)
        .bind(user.user_id)
        .fetch_one(pool)
        .await?
        ;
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
    Ok(HttpResponse::Ok().json(create_webhook(&body, &user, &app.pool, app.config.allow_private_webhooks).await?))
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

/// A queued webhook delivery.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OutboxEntry {
    pub id: i64,
    pub webhook_id: i64,
    pub webhook_name: String,
    pub event: String,
    /// PENDING, SENT or DEAD
    pub status: String,
    pub attempts: i64,
    pub next_attempt_at: Option<String>,
    pub last_error: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

/// Webhook deliveries by status: DEAD (gave up; the default) or PENDING (waiting to retry).
/// Needs MANAGE_INTEGRATIONS.
#[utoipa::path(
    get, tag = "Integrations", path = "/api/integrations/outbox", params(("status" = Option<String>, Query, description = "DEAD (default), PENDING or SENT")),
    responses((status = 200, body = Vec<OutboxEntry>, description = "Newest first, at most 200"), (status = 400)),
)]
#[get("/integrations/outbox")]
async fn get_outbox(web::Query(q): web::Query<std::collections::HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageIntegrations)?;
    let status = q.get("status").map(|s| s.trim().to_uppercase()).unwrap_or_else(|| "DEAD".to_string());
    if !["DEAD", "PENDING", "SENT"].contains(&status.as_str()) {
        return Err(ServiceError::BadRequest(format!("status must be DEAD, PENDING or SENT: {status}")).into());
    }
    let rows: Vec<OutboxEntry> = query_as(
        "SELECT o.id, o.webhook_id, w.name AS webhook_name, o.event, o.status, o.attempts, o.next_attempt_at, o.last_error, o.created_at
         FROM integration_outbox o JOIN integration_webhooks w ON w.id = o.webhook_id WHERE o.status = ? ORDER BY o.id DESC LIMIT 200",
    )
    .bind(&status)
    .fetch_all(&app.pool)
    .await
    .map_err(internal)?;
    Ok(HttpResponse::Ok().json(rows))
}

/// Send a dead (or waiting) delivery again now; it gets a fresh set of attempts. Needs
/// MANAGE_INTEGRATIONS.
#[utoipa::path(
    put, tag = "Integrations", path = "/api/integrations/outbox/{id}/retry", params(("id" = i64, Path)),
    responses((status = 200, body = OutboxEntry), (status = 404), (status = 409, description = "Already sent")),
)]
#[put("/integrations/outbox/{id}/retry")]
async fn put_retry_outbox(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageIntegrations)?;
    let id = path.into_inner();
    let status: Option<String> = query_scalar("SELECT status FROM integration_outbox WHERE id = ?").bind(id).fetch_optional(&app.pool).await.map_err(internal)?;
    match status.as_deref() {
        None => return Err(ServiceError::NotFound(format!("Delivery {id}")).into()),
        Some("SENT") => return Err(ServiceError::Conflict(format!("Delivery {id} was sent already")).into()),
        _ => {}
    }
    query("UPDATE integration_outbox SET status = 'PENDING', attempts = 0, next_attempt_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(internal)?;
    if let Err(e) = attempt(&app.pool, app.config.allow_private_webhooks, id, max_attempts(&app)).await {
        info!("Retried delivery {id} failed: {e}");
    }
    let row: OutboxEntry = query_as(
        "SELECT o.id, o.webhook_id, w.name AS webhook_name, o.event, o.status, o.attempts, o.next_attempt_at, o.last_error, o.created_at
         FROM integration_outbox o JOIN integration_webhooks w ON w.id = o.webhook_id WHERE o.id = ?",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .map_err(internal)?;
    Ok(HttpResponse::Ok().json(row))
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
    deliver(&app.pool, app.config.allow_private_webhooks, id, &url, &secret, event::TEST, &body)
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
    /// The vendor company (`isVendor`) sending it; its receipt report goes to the vendor (design.md §19.2)
    #[serde(default)]
    pub vendor_company_id: Option<i64>,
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
    /// What one base unit cost (design.md §16.10); absent means the item's standard cost
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_cost: Option<f64>,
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
                        unit_cost: l.unit_cost,
                        holds: None,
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
            vendor_company_id: asn.vendor_company_id,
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
        .service(get_outbox)
        .service(put_retry_outbox)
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
