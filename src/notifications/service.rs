//! Notifications (agent_docs/design.md §14.3).
//!
//! When an exception is raised, every active subscription for its warehouse (or all
//! warehouses) whose `max_level` covers its level is notified: IN_APP adds to the user's feed
//! at once; EMAIL and WEBHOOK are sent in the background, and each attempt is recorded in
//! `notification_deliveries`. A failed delivery never stops the rule or request that raised the
//! exception.

use std::time::Duration;

use log::{info, warn};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{query, query_as, query_scalar, FromRow, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{Exception, ExceptionCode};

pub mod channel {
    pub const IN_APP: &str = "IN_APP";
    pub const EMAIL: &str = "EMAIL";
    pub const WEBHOOK: &str = "WEBHOOK";
}

/// A user's subscription.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub id: i64,
    pub user_id: i64,
    /// 0 = every warehouse
    pub warehouse_id: i64,
    /// 0 = errors only, 1 = errors and warnings
    pub max_level: i32,
    /// IN_APP, EMAIL or WEBHOOK
    pub channel: String,
    /// The email address or webhook URL
    pub target: Option<String>,
    /// The last email or webhook delivery: SENT or FAILED, and why
    pub last_delivery: Option<String>,
}

/// A new subscription.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionDto {
    #[serde(default)]
    pub warehouse_id: i64,
    #[serde(default)]
    pub max_level: i32,
    pub channel: String,
    pub target: Option<String>,
}

/// An entry in the in-app feed.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    pub id: i64,
    pub exception_id: i64,
    pub warehouse_id: i64,
    pub level: i32,
    pub code: i32,
    pub message: String,
    pub read_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// The feed: the latest entries and how many are unread.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NotificationFeed {
    pub unread: i64,
    pub items: Vec<Notification>,
}

const SUBSCRIPTION_SELECT: &str = "SELECT s.id, s.user_id, s.warehouse_id, s.max_level, s.channel, s.target,
        (SELECT d.status || COALESCE(': ' || d.detail, '') FROM notification_deliveries d
          WHERE d.subscription_id = s.id ORDER BY d.id DESC LIMIT 1) AS last_delivery
    FROM notification_subscriptions s";

pub async fn find_subscriptions(user_id: i64, pool: &SqlitePool) -> Result<Vec<Subscription>, sqlx::Error> {
    query_as(sqlx::AssertSqlSafe(format!("{SUBSCRIPTION_SELECT} WHERE s.user_id = ? AND s.active ORDER BY s.id")))
        .bind(user_id)
        .fetch_all(pool)
        .await
}

async fn find_subscription(id: i64, user_id: i64, pool: &SqlitePool) -> FlowResult<Subscription> {
    let sub: Option<Subscription> = query_as(sqlx::AssertSqlSafe(format!("{SUBSCRIPTION_SELECT} WHERE s.id = ? AND s.user_id = ? AND s.active")))
        .bind(id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    sub.ok_or_else(|| FlowError::NotFound(format!("Subscription {id}")))
}

/// A plausible email address: one `@`, something on both sides, a dot in the domain, no spaces.
pub fn is_email(value: &str) -> bool {
    let mut parts = value.split('@');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(local), Some(domain), None) => {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !value.contains(char::is_whitespace)
        }
        _ => false,
    }
}

/// An http or https URL with a host.
pub fn is_webhook_url(value: &str) -> bool {
    let rest = value.strip_prefix("https://").or_else(|| value.strip_prefix("http://"));
    matches!(rest, Some(r) if !r.is_empty() && !r.starts_with('/') && !value.contains(char::is_whitespace))
}

/// Checks a new subscription and saves it. Webhooks are admin only (they send warehouse data to
/// another server).
pub async fn add_subscription(dto: &SubscriptionDto, user: &AuthenticatedUser, pool: &SqlitePool, allow_private: bool) -> FlowResult<i64> {
    let channel = dto.channel.trim().to_uppercase();
    let target = dto.target.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    if !(0..=1).contains(&dto.max_level) {
        return Err(FlowError::Invalid("maxLevel is 0 (errors only) or 1 (errors and warnings)".to_string()));
    }
    let target = match channel.as_str() {
        channel::IN_APP => None,
        channel::EMAIL => match target {
            Some(t) if is_email(&t) => Some(t),
            _ => return Err(FlowError::Invalid("An email subscription needs a valid email address".to_string())),
        },
        channel::WEBHOOK => {
            if !crate::auth::rbac::has(user, crate::auth::rbac::Permission::ManageIntegrations) {
                return Err(FlowError::Invalid("Only users who manage integrations can add webhooks".to_string()));
            }
            match target {
                Some(t) if is_webhook_url(&t) => {
                    crate::net_guard::check(&t, allow_private).await.map_err(FlowError::Invalid)?;
                    Some(t)
                }
                _ => return Err(FlowError::Invalid("A webhook needs an http:// or https:// URL".to_string())),
            }
        }
        other => return Err(FlowError::Invalid(format!("Unknown channel {other}; use IN_APP, EMAIL or WEBHOOK"))),
    };
    if dto.warehouse_id != 0 {
        let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)")
            .bind(dto.warehouse_id)
            .fetch_one(pool)
            .await?;
        if !known {
            return Err(FlowError::Invalid(format!("Unknown warehouse {}", dto.warehouse_id)));
        }
    }
    let duplicate: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM notification_subscriptions
        WHERE user_id = ? AND warehouse_id = ? AND channel = ? AND target IS ? AND active)")
        .bind(user.user_id)
        .bind(dto.warehouse_id)
        .bind(&channel)
        .bind(&target)
        .fetch_one(pool)
        .await?;
    if duplicate {
        return Err(FlowError::Conflict("You already have that subscription".to_string()));
    }
    Ok(sqlx::query_scalar::<_, i64>("INSERT INTO notification_subscriptions (user_id, warehouse_id, max_level, channel, target, created_by, updated_by)
        VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(user.user_id)
        .bind(dto.warehouse_id)
        .bind(dto.max_level)
        .bind(&channel)
        .bind(&target)
        .bind(user.user_id)
        .bind(user.user_id)
        .fetch_one(pool)
        .await?
        )
}

pub async fn remove_subscription(id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<()> {
    find_subscription(id, user.user_id, pool).await?;
    query("UPDATE notification_subscriptions SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn find_feed(user_id: i64, unread_only: bool, pool: &SqlitePool) -> Result<NotificationFeed, sqlx::Error> {
    let items = query_as("SELECT id, exception_id, warehouse_id, level, code, message, read_at, created_at FROM notifications
        WHERE user_id = ? AND (NOT ? OR read_at IS NULL) ORDER BY id DESC LIMIT 100")
        .bind(user_id)
        .bind(unread_only)
        .fetch_all(pool)
        .await?;
    let unread = query_scalar("SELECT COUNT(*) FROM notifications WHERE user_id = ? AND read_at IS NULL")
        .bind(user_id)
        .fetch_one(pool)
        .await?;
    Ok(NotificationFeed { unread, items })
}

/// Marks one entry (or, with `None`, all of them) read. Returns how many changed.
pub async fn mark_read(user_id: i64, id: Option<i64>, pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    Ok(query("UPDATE notifications SET read_at = CURRENT_TIMESTAMP WHERE user_id = ? AND read_at IS NULL AND (? IS NULL OR id = ?)")
        .bind(user_id)
        .bind(id)
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected())
}

/// What is sent to a webhook, and the gist of an email.
fn payload(exception_id: i64, ex: &Exception) -> serde_json::Value {
    let code = ExceptionCode::from_i32(ex.code);
    json!({
        "event": "exception.raised",
        "exception": {
            "id": exception_id,
            "warehouseId": ex.warehouse_id,
            "level": ex.level,
            "levelName": if ex.level == 0 { "ERROR" } else { "WARNING" },
            "code": ex.code,
            "codeName": code.map(|c| c.name()),
            "refId": ex.ref_id,
            "message": ex.message,
        }
    })
}

async fn record_delivery(pool: &SqlitePool, subscription_id: i64, exception_id: Option<i64>, result: &Result<(), String>) {
    let (status, detail) = match result {
        Ok(()) => ("SENT", None),
        Err(e) => ("FAILED", Some(e.chars().take(500).collect::<String>())),
    };
    if let Err(e) = query("INSERT INTO notification_deliveries (subscription_id, exception_id, status, detail) VALUES (?, ?, ?, ?)")
        .bind(subscription_id)
        .bind(exception_id)
        .bind(status)
        .bind(detail)
        .execute(pool)
        .await
    {
        warn!("Couldn't record a notification delivery: {e}");
    }
}

async fn send_webhook(url: &str, allow_private: bool, body: &serde_json::Value) -> Result<(), String> {
    let client = crate::net_guard::client_for(url, allow_private, Duration::from_secs(5)).await?;
    let response = client.post(url).json(body).send().await.map_err(|e| e.to_string())?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(format!("The webhook answered {}", response.status()))
    }
}

pub(crate) async fn send_email(app_state: &AppState, to: &str, subject: &str, text: String) -> Result<(), String> {
    use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
    let url = app_state.config.smtp_url.as_deref().ok_or("SMTP_URL isn't set, so email can't be sent")?;
    let message = Message::builder()
        .from(app_state.config.smtp_from.parse().map_err(|e| format!("SMTP_FROM: {e}"))?)
        .to(to.parse().map_err(|e| format!("{to}: {e}"))?)
        .subject(subject)
        .body(text)
        .map_err(|e| e.to_string())?;
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::from_url(url).map_err(|e| e.to_string())?.timeout(Some(Duration::from_secs(10))).build();
    mailer.send(message).await.map(|_| ()).map_err(|e| e.to_string())
}

/// Sends an email with an HTML alternative to the text and, optionally, one attachment
/// (file name, content type, bytes).
pub(crate) async fn send_email_with(
    app_state: &AppState,
    to: &str,
    subject: &str,
    text: String,
    html: Option<String>,
    attachment: Option<(String, &str, Vec<u8>)>,
) -> Result<(), String> {
    use lettre::message::{header::ContentType, Attachment, MultiPart, SinglePart};
    use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
    let url = app_state.config.smtp_url.as_deref().ok_or("SMTP_URL isn't set, so email can't be sent")?;
    let body = match html {
        Some(html) => MultiPart::alternative_plain_html(text, html),
        None => MultiPart::mixed().singlepart(SinglePart::plain(text)),
    };
    let body = match attachment {
        Some((name, content_type, bytes)) => {
            let content_type = ContentType::parse(content_type).map_err(|e| e.to_string())?;
            MultiPart::mixed().multipart(body).singlepart(Attachment::new(name).body(bytes, content_type))
        }
        None => body,
    };
    let message = Message::builder()
        .from(app_state.config.smtp_from.parse().map_err(|e| format!("SMTP_FROM: {e}"))?)
        .to(to.parse().map_err(|e| format!("{to}: {e}"))?)
        .subject(subject)
        .multipart(body)
        .map_err(|e| e.to_string())?;
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::from_url(url).map_err(|e| e.to_string())?.timeout(Some(Duration::from_secs(10))).build();
    mailer.send(message).await.map(|_| ()).map_err(|e| e.to_string())
}

/// An exception's email subject; a subscription's test (no exception) says it is one (KI-117).
fn email_subject(exception_id: Option<i64>, warehouse_id: i64, level: &str, code: &str) -> String {
    let warehouse = if warehouse_id == 0 { "every warehouse".to_string() } else { format!("warehouse {warehouse_id}") };
    match exception_id {
        None => format!("[OpenWMS] Test notification for {warehouse}"),
        Some(_) => format!("[OpenWMS] {level} in {warehouse}: {code}"),
    }
}

#[cfg(test)]
mod subject_tests {
    #[test]
    fn a_test_email_says_it_is_a_test() {
        assert_eq!(super::email_subject(None, 0, "Error", "Exception"), "[OpenWMS] Test notification for every warehouse");
        assert_eq!(super::email_subject(Some(4), 2, "Warning", "Pallet not put away"), "[OpenWMS] Warning in warehouse 2: Pallet not put away");
    }
}

/// Sends one email or webhook notification and records the attempt.
async fn deliver(app_state: &AppState, sub: &Subscription, exception_id: Option<i64>, ex: &Exception) -> Result<(), String> {
    let target = sub.target.clone().unwrap_or_default();
    let result = match sub.channel.as_str() {
        channel::WEBHOOK => send_webhook(&target, app_state.config.allow_private_webhooks, &payload(exception_id.unwrap_or_default(), ex)).await,
        channel::EMAIL => {
            let code = ExceptionCode::from_i32(ex.code).map(|c| c.description()).unwrap_or("Exception");
            let level = if ex.level == 0 { "Error" } else { "Warning" };
            let subject = email_subject(exception_id, ex.warehouse_id, level, code);
            let text = format!("{}\n\nException {} (code {}, ref {}).\n", ex.message, exception_id.unwrap_or_default(), ex.code, ex.ref_id.unwrap_or_default());
            send_email(app_state, &target, &subject, text).await
        }
        _ => Ok(()),
    };
    record_delivery(&app_state.pool, sub.id, exception_id, &result).await;
    result
}

/// Notifies the subscribers of a newly raised exception. Never fails: problems are logged.
pub async fn exception_raised(exception_id: i64, ex: &Exception, app_state: &AppState) {
    let subscriptions: Vec<Subscription> = match query_as(sqlx::AssertSqlSafe(format!(
        "{SUBSCRIPTION_SELECT} WHERE s.active AND (s.warehouse_id = 0 OR s.warehouse_id = ?) AND s.max_level >= ?"
    )))
    .bind(ex.warehouse_id)
    .bind(ex.level)
    .fetch_all(&app_state.pool)
    .await
    {
        Ok(subs) => subs,
        Err(e) => {
            warn!("Couldn't read notification subscriptions: {e}");
            return;
        }
    };

    // One feed entry per user, however many in-app subscriptions match.
    let mut fed = std::collections::HashSet::new();
    for sub in subscriptions {
        if sub.channel == channel::IN_APP {
            if fed.insert(sub.user_id) {
                let added = query("INSERT INTO notifications (user_id, exception_id, warehouse_id, level, code, message) VALUES (?, ?, ?, ?, ?, ?)")
                    .bind(sub.user_id)
                    .bind(exception_id)
                    .bind(ex.warehouse_id)
                    .bind(ex.level)
                    .bind(ex.code)
                    .bind(&ex.message)
                    .execute(&app_state.pool)
                    .await;
                if let Err(e) = added {
                    warn!("Couldn't add notification for user {}: {e}", sub.user_id);
                }
                // Errors also go to the user's phone (design.md §24.5): the kind of problem
                // and a link, not the message itself.
                if ex.level == 0 {
                    let what = ExceptionCode::from_i32(ex.code).map(|c| c.description()).unwrap_or("An exception was raised");
                    crate::push::notify(app_state, sub.user_id, crate::push::kind::EXCEPTION, "OpenWMS: new error", what, &format!("/exceptions?id={exception_id}"));
                }
            }
        } else {
            let state = app_state.clone();
            let ex = ex.clone();
            tokio::spawn(async move {
                if let Err(e) = deliver(&state, &sub, Some(exception_id), &ex).await {
                    info!("Notification {} to subscription {} failed: {e}", exception_id, sub.id);
                }
            });
        }
    }
}

/// Sends a test notification through a subscription and says whether it went.
pub async fn test_subscription(id: i64, user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<String> {
    let sub = find_subscription(id, user.user_id, &app_state.pool).await?;
    let ex = Exception {
        id: None,
        status: "NEW".to_string(),
        message: "This is a test notification from OpenWMS".to_string(),
        warehouse_id: sub.warehouse_id,
        level: 0,
        code: 0,
        ref_id: None,
        created_at: None,
        updated_at: None,
        created_by: Some(user.user_id),
        updated_by: Some(user.user_id),
        active: Some(true),
    };
    if sub.channel == channel::IN_APP {
        return Ok("In-app notifications appear in the feed; nothing to send".to_string());
    }
    deliver(app_state, &sub, None, &ex)
        .await
        .map(|_| "Sent".to_string())
        .map_err(|e| FlowError::Invalid(format!("The test notification failed: {e}")))
}
