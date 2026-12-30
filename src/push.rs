//! Mobile push through Firebase Cloud Messaging (design.md §24.5; KI-45).
//!
//! Off unless `FCM_CREDENTIALS` names a Google service account file; without it nothing is
//! pushed and the in-app feed works as before. The app sends its token after sign-in
//! (`PUT /api/me/device`); signing out, or the user's sessions being revoked, clears it.
//!
//! A push carries a title, a short body and a link, nothing more: no warehouse data leaves in
//! it. Pushes go through `push_outbox` and are retried like webhooks (design.md §17.5); a token
//! FCM says is no longer registered is removed.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use actix_web::{delete, get, put, web, Error, HttpRequest, HttpResponse};
use chrono::Utc;
use log::{info, warn};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, SqliteConnection, SqlitePool};
use tokio::sync::Mutex;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, ServiceError};

/// What a push is about; each can be turned off in the app's settings.
pub mod kind {
    /// An error (level 0) exception the user subscribes to (design.md §14.3)
    pub const EXCEPTION: &str = "EXCEPTION";
    /// A task a supervisor assigned to the user (design.md §21)
    pub const TASK: &str = "TASK";
    /// One of the user's print jobs failed
    pub const PRINT_JOB: &str = "PRINT_JOB";
}

const SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const DEFAULT_API_URL: &str = "https://fcm.googleapis.com";

/// The service account FCM is called with.
#[derive(Clone)]
pub struct PushConfig {
    pub project_id: String,
    pub client_email: String,
    /// The account's private key, PEM. Read from the credentials file, never logged.
    pub private_key: String,
    /// Where access tokens come from (`token_uri` in the file)
    pub token_uri: String,
    /// FCM's base URL (`FCM_API_URL`, default `https://fcm.googleapis.com`)
    pub api_url: String,
}

impl std::fmt::Debug for PushConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushConfig").field("project_id", &self.project_id).field("client_email", &self.client_email).finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct ServiceAccount {
    project_id: String,
    client_email: String,
    private_key: String,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

fn default_token_uri() -> String {
    "https://oauth2.googleapis.com/token".to_string()
}

impl PushConfig {
    /// From `FCM_CREDENTIALS` (a service account JSON file) and `FCM_API_URL`. A file that can't
    /// be read turns push off, with an error in the log.
    pub fn from_env() -> Option<PushConfig> {
        let path = std::env::var("FCM_CREDENTIALS").ok().filter(|p| !p.trim().is_empty())?;
        let api_url = std::env::var("FCM_API_URL").ok().filter(|u| !u.trim().is_empty()).unwrap_or_else(|| DEFAULT_API_URL.to_string());
        let parsed = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|json| PushConfig::from_service_account(&json, &api_url));
        match parsed {
            Ok(config) => {
                info!("Mobile push is on (FCM project {})", config.project_id);
                Some(config)
            }
            Err(e) => {
                log::error!("FCM_CREDENTIALS ({path}) can't be used, so mobile push is off: {e}");
                None
            }
        }
    }

    pub fn from_service_account(json: &str, api_url: &str) -> Result<PushConfig, String> {
        let account: ServiceAccount = serde_json::from_str(json).map_err(|e| format!("not a service account file: {e}"))?;
        jsonwebtoken::EncodingKey::from_rsa_pem(account.private_key.as_bytes()).map_err(|e| format!("its private_key isn't an RSA key: {e}"))?;
        Ok(PushConfig {
            project_id: account.project_id,
            client_email: account.client_email,
            private_key: account.private_key,
            token_uri: account.token_uri,
            api_url: api_url.trim_end_matches('/').to_string(),
        })
    }
}

/// Access tokens by service account, kept until a minute before they expire.
static TOKENS: LazyLock<Mutex<HashMap<String, (String, Instant)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())
}

async fn access_token(config: &PushConfig, client: &reqwest::Client) -> Result<String, String> {
    let key = format!("{}|{}", config.client_email, config.token_uri);
    let mut tokens = TOKENS.lock().await;
    if let Some((token, until)) = tokens.get(&key) {
        if Instant::now() < *until {
            return Ok(token.clone());
        }
    }
    #[derive(Serialize)]
    struct Claims<'a> {
        iss: &'a str,
        scope: &'a str,
        aud: &'a str,
        iat: i64,
        exp: i64,
    }
    let now = Utc::now().timestamp();
    let claims = Claims { iss: &config.client_email, scope: SCOPE, aud: &config.token_uri, iat: now, exp: now + 3600 };
    let signing = jsonwebtoken::EncodingKey::from_rsa_pem(config.private_key.as_bytes()).map_err(|e| e.to_string())?;
    let assertion = jsonwebtoken::encode(&jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256), &claims, &signing).map_err(|e| e.to_string())?;
    // The JWT is base64url and dots, so it needs no escaping.
    let body = format!("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={assertion}");
    let response = client
        .post(&config.token_uri)
        .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|e| format!("the token request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("the token request was refused: {}", response.status()));
    }
    #[derive(Deserialize)]
    struct Granted {
        access_token: String,
        #[serde(default)]
        expires_in: Option<u64>,
    }
    let granted: Granted = response.json().await.map_err(|e| format!("the token response wasn't understood: {e}"))?;
    let lasts = Duration::from_secs(granted.expires_in.unwrap_or(3600).saturating_sub(60).max(1));
    tokens.insert(key, (granted.access_token.clone(), Instant::now() + lasts));
    Ok(granted.access_token)
}

/// Why a push didn't go.
#[derive(Debug)]
enum SendError {
    /// FCM no longer knows the token (the app was removed, or the token was replaced)
    Unregistered(String),
    /// Anything else: tried again later
    Failed(String),
}

async fn send(config: &PushConfig, token: &str, title: &str, body: &str, link: &str) -> Result<(), SendError> {
    let client = http().map_err(SendError::Failed)?;
    let bearer = access_token(config, &client).await.map_err(SendError::Failed)?;
    let message = serde_json::json!({
        "message": {
            "token": token,
            "notification": { "title": title, "body": body },
            "data": { "link": link },
        }
    });
    let url = format!("{}/v1/projects/{}/messages:send", config.api_url, config.project_id);
    let response = client.post(url).bearer_auth(bearer).json(&message).send().await.map_err(|e| SendError::Failed(e.to_string()))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let text = response.text().await.unwrap_or_default();
    let detail: String = text.chars().take(300).collect();
    let unregistered = status == reqwest::StatusCode::NOT_FOUND
        || text.contains("UNREGISTERED")
        || (status == reqwest::StatusCode::BAD_REQUEST && text.contains("registration token"));
    if unregistered {
        Err(SendError::Unregistered(format!("{status}: {detail}")))
    } else {
        Err(SendError::Failed(format!("{status}: {detail}")))
    }
}

/// Whether the user wants pushes of this kind (no row: everything).
async fn wants(pool: &SqlitePool, user_id: i64, what: &str) -> bool {
    let prefs: Option<(bool, bool, bool)> = query_as("SELECT exceptions, tasks, print_jobs FROM push_preferences WHERE user_id = ?")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .unwrap_or(None);
    match (prefs, what) {
        (None, _) => true,
        (Some((e, _, _)), kind::EXCEPTION) => e,
        (Some((_, t, _)), kind::TASK) => t,
        (Some((_, _, p)), kind::PRINT_JOB) => p,
        _ => true,
    }
}

fn max_attempts(app: &AppState) -> i64 {
    app.get_setting_as_i64_or_default(0, "push_max_attempts", 5).max(1)
}

/// Queues a push to each of the user's devices with a token and tries it at once, in the
/// background. Does nothing when push is off or the user turned this kind off. Never fails.
pub fn notify(app: &AppState, user_id: i64, what: &'static str, title: &str, body: &str, link: &str) {
    if app.config.push.is_none() {
        return;
    }
    let app = app.clone();
    let (title, body, link) = (cut(title, 128), cut(body, 256), cut(link, 256));
    tokio::spawn(async move {
        if !wants(&app.pool, user_id, what).await {
            return;
        }
        let devices: Vec<i64> = match query_scalar("SELECT id FROM push_devices WHERE user_id = ? AND push_token IS NOT NULL").bind(user_id).fetch_all(&app.pool).await {
            Ok(d) => d,
            Err(e) => return warn!("Couldn't read the push devices of user {user_id}: {e}"),
        };
        for device in devices {
            let queued: Result<i64, sqlx::Error> = query_scalar("INSERT INTO push_outbox (device_id, kind, title, body, link) VALUES (?, ?, ?, ?, ?) RETURNING id")
                .bind(device)
                .bind(what)
                .bind(&title)
                .bind(&body)
                .bind(&link)
                .fetch_one(&app.pool)
                .await;
            match queued {
                Ok(id) => attempt(&app, id).await,
                Err(e) => warn!("Couldn't queue a push to device {device}: {e}"),
            }
        }
    });
}

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Tries one queued push and records the outcome.
async fn attempt(app: &AppState, id: i64) {
    let Some(config) = app.config.push.as_ref() else { return };
    let row: Option<(String, String, String, i64, i64, Option<String>)> = match query_as(
        "SELECT o.title, o.body, o.link, o.attempts, d.id, d.push_token FROM push_outbox o JOIN push_devices d ON d.id = o.device_id
         WHERE o.id = ? AND o.status = 'PENDING'",
    )
    .bind(id)
    .fetch_optional(&app.pool)
    .await
    {
        Ok(r) => r,
        Err(e) => return warn!("Couldn't read push {id}: {e}"),
    };
    let Some((title, body, link, attempts, device, token)) = row else { return };
    let attempts = attempts + 1;
    let outcome = match token {
        None => Err(SendError::Unregistered("the device has no push token".to_string())),
        Some(token) => send(config, &token, &title, &body, &link).await,
    };
    let done = match outcome {
        Ok(()) => query("UPDATE push_outbox SET status = 'SENT', attempts = ?, last_error = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(attempts)
            .bind(id)
            .execute(&app.pool)
            .await,
        Err(SendError::Unregistered(why)) => {
            info!("Push token of device {device} is no longer registered; removing it ({why})");
            if let Err(e) = query("UPDATE push_devices SET push_token = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(device).execute(&app.pool).await {
                warn!("Couldn't remove the push token of device {device}: {e}");
            }
            query("UPDATE push_outbox SET status = 'DEAD', attempts = ?, last_error = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(attempts)
                .bind(cut(&why, 500))
                .bind(id)
                .execute(&app.pool)
                .await
        }
        Err(SendError::Failed(why)) => {
            let dead = attempts >= max_attempts(app);
            let next = (Utc::now() + chrono::Duration::seconds(crate::integrations::retry_delay_secs(attempts))).naive_utc();
            warn!("Push {id} failed (attempt {attempts}{}): {why}", if dead { ", giving up" } else { "" });
            query("UPDATE push_outbox SET status = ?, attempts = ?, last_error = ?, next_attempt_at = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(if dead { "DEAD" } else { "PENDING" })
                .bind(attempts)
                .bind(cut(&why, 500))
                .bind(next)
                .bind(id)
                .execute(&app.pool)
                .await
        }
    };
    if let Err(e) = done {
        warn!("Couldn't record the outcome of push {id}: {e}");
    }
}

/// Retries the pushes that are due. Returns how many were tried. Run beside the webhook outbox.
pub async fn deliver_due(app: &AppState) -> usize {
    if app.config.push.is_none() {
        return 0;
    }
    let due: Vec<i64> = match query_scalar("SELECT id FROM push_outbox WHERE status = 'PENDING' AND next_attempt_at <= ? ORDER BY id LIMIT 200")
        .bind(Utc::now().naive_utc())
        .fetch_all(&app.pool)
        .await
    {
        Ok(d) => d,
        Err(e) => {
            warn!("Couldn't read the push outbox: {e}");
            return 0;
        }
    };
    for id in &due {
        attempt(app, *id).await;
    }
    due.len()
}

/// Forgets the push token of one device (sign-out there), on the caller's connection.
pub async fn clear_device(conn: &mut SqliteConnection, user_id: i64, device_id: &str) -> Result<(), sqlx::Error> {
    query("UPDATE push_devices SET push_token = NULL, updated_at = CURRENT_TIMESTAMP WHERE user_id = ? AND device_id = ? AND push_token IS NOT NULL")
        .bind(user_id)
        .bind(device_id)
        .execute(&mut *conn)
        .await
        .map(|_| ())
}

/// Forgets every push token of a user (all their sessions were revoked).
pub async fn clear_user(conn: &mut SqliteConnection, user_id: i64) -> Result<(), sqlx::Error> {
    query("UPDATE push_devices SET push_token = NULL, updated_at = CURRENT_TIMESTAMP WHERE user_id = ? AND push_token IS NOT NULL")
        .bind(user_id)
        .execute(&mut *conn)
        .await
        .map(|_| ())
}

// ------------------------------------------------------------------------------ API

const DEVICE_HEADER: &str = "X-Device-Id";

/// The app's push token for this device (the `X-Device-Id` header).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PushDeviceDto {
    /// The FCM registration token
    pub push_token: String,
    /// ANDROID or IOS
    pub platform: String,
}

/// What the user wants pushed to their devices.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct PushPreferences {
    /// Errors (level 0) on exceptions they subscribe to
    pub exceptions: bool,
    /// Tasks a supervisor assigns to them
    pub tasks: bool,
    /// Their print jobs failing
    pub print_jobs: bool,
}

/// Whether the server can push, and what the user chose.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PushSettings {
    /// False when the server has no FCM credentials: nothing is pushed
    pub enabled: bool,
    pub preferences: PushPreferences,
}

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn device_of(req: &HttpRequest) -> Result<String, FlowError> {
    req.headers()
        .get(DEVICE_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && v.len() <= 256)
        .ok_or_else(|| FlowError::Invalid(format!("Send the device's id in the {DEVICE_HEADER} header")))
}

/// Saves this device's push token for the caller. A token another user had (a shared handheld)
/// moves to the caller.
#[utoipa::path(put, tag = "Notifications", path = "/api/me/device", request_body = PushDeviceDto,
    params(("X-Device-Id" = String, Header, description = "The device's id")),
    responses((status = 204, description = "Saved"), (status = 400, description = "No device id, or an unknown platform")))]
#[put("/me/device")]
pub async fn put_device(req: HttpRequest, web::Json(body): web::Json<PushDeviceDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let device = device_of(&req)?;
    let platform = body.platform.trim().to_uppercase();
    if platform != "ANDROID" && platform != "IOS" {
        return Err(FlowError::Invalid(format!("Unknown platform {}; use ANDROID or IOS", body.platform)).into());
    }
    let token = body.push_token.trim();
    if token.is_empty() || token.len() > 4096 {
        return Err(FlowError::Invalid("The push token is empty or too long".to_string()).into());
    }
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    query("UPDATE push_devices SET push_token = NULL, updated_at = CURRENT_TIMESTAMP WHERE push_token = ? AND NOT (user_id = ? AND device_id = ?)")
        .bind(token)
        .bind(user.user_id)
        .bind(&device)
        .execute(&mut *trans)
        .await
        .map_err(internal)?;
    query(
        "INSERT INTO push_devices (user_id, device_id, push_token, push_platform) VALUES (?, ?, ?, ?)
         ON CONFLICT (user_id, device_id) DO UPDATE SET push_token = excluded.push_token, push_platform = excluded.push_platform, updated_at = CURRENT_TIMESTAMP",
    )
    .bind(user.user_id)
    .bind(&device)
    .bind(token)
    .bind(&platform)
    .execute(&mut *trans)
    .await
    .map_err(internal)?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::NoContent().finish())
}

/// Stops pushes to this device for the caller.
#[utoipa::path(delete, tag = "Notifications", path = "/api/me/device",
    params(("X-Device-Id" = String, Header, description = "The device's id")),
    responses((status = 204, description = "Removed"), (status = 400, description = "No device id")))]
#[delete("/me/device")]
pub async fn delete_device(req: HttpRequest, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let device = device_of(&req)?;
    let mut conn = app.pool.acquire().await.map_err(internal)?;
    clear_device(&mut conn, user.user_id, &device).await.map_err(internal)?;
    Ok(HttpResponse::NoContent().finish())
}

async fn preferences(pool: &SqlitePool, user_id: i64) -> Result<PushPreferences, sqlx::Error> {
    Ok(query_as("SELECT exceptions, tasks, print_jobs FROM push_preferences WHERE user_id = ?")
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .unwrap_or(PushPreferences { exceptions: true, tasks: true, print_jobs: true }))
}

/// Whether the server pushes, and what the caller wants pushed.
#[utoipa::path(get, tag = "Notifications", path = "/api/me/push-preferences", responses((status = 200, body = PushSettings)))]
#[get("/me/push-preferences")]
pub async fn get_preferences(user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let preferences = preferences(&app.pool, user.user_id).await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(PushSettings { enabled: app.config.push.is_some(), preferences }))
}

/// Chooses what is pushed to the caller's devices.
#[utoipa::path(put, tag = "Notifications", path = "/api/me/push-preferences", request_body = PushPreferences, responses((status = 200, body = PushSettings)))]
#[put("/me/push-preferences")]
pub async fn put_preferences(web::Json(body): web::Json<PushPreferences>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    query(
        "INSERT INTO push_preferences (user_id, exceptions, tasks, print_jobs) VALUES (?, ?, ?, ?)
         ON CONFLICT (user_id) DO UPDATE SET exceptions = excluded.exceptions, tasks = excluded.tasks, print_jobs = excluded.print_jobs, updated_at = CURRENT_TIMESTAMP",
    )
    .bind(user.user_id)
    .bind(body.exceptions)
    .bind(body.tasks)
    .bind(body.print_jobs)
    .execute(&app.pool)
    .await
    .map_err(internal)?;
    Ok(HttpResponse::Ok().json(PushSettings { enabled: app.config.push.is_some(), preferences: body }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(put_device).service(delete_device).service(get_preferences).service(put_preferences);
}
