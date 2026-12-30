//! Sessions: short-lived access tokens with rotating refresh tokens (design.md §24.1, KI-55).
//!
//! A sign-in issues an access token (a JWT, `access_token_minutes`, default 5) and a refresh
//! token: a random value stored hashed in `refresh_tokens`. `POST /api/auth/refresh` trades a
//! refresh token for a new pair and revokes the old one; the new access token carries the user's
//! current role. Presenting a rotated refresh token again means it was copied, so its whole family
//! (every token from that sign-in) is revoked. A role change, deactivation, a password or PIN
//! change, and "log out everywhere" revoke the user's refresh tokens, so they stop within
//! `access_token_minutes`.

use actix_web::{cookie::{time::Duration as CookieDuration, Cookie, SameSite}, post, web, Error, HttpRequest, HttpResponse};
use chrono::{Duration, Utc};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::{SqliteConnection, SqlitePool};
use utoipa::ToSchema;

use super::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError};

pub const REFRESH_COOKIE: &str = "refresh_token";
/// The refresh cookie is only sent to the sign-in endpoints.
pub const REFRESH_COOKIE_PATH: &str = "/api/auth";

pub const WEB: &str = "WEB";
pub const MOBILE: &str = "MOBILE";

/// Why a user's refresh tokens were revoked.
pub mod reason {
    pub const ROTATED: &str = "ROTATED";
    pub const LOGOUT: &str = "LOGOUT";
    pub const REUSED: &str = "REUSED";
    pub const ROLE_CHANGED: &str = "ROLE_CHANGED";
    pub const DEACTIVATED: &str = "DEACTIVATED";
    pub const PASSWORD_CHANGED: &str = "PASSWORD_CHANGED";
    pub const PIN_CHANGED: &str = "PIN_CHANGED";
    pub const LOGOUT_EVERYWHERE: &str = "LOGOUT_EVERYWHERE";
}

/// A rotated token presented again within this many seconds is a race between two tabs or
/// retries, not a stolen token: it is refused without revoking the family.
const ROTATION_GRACE_SECONDS: i64 = 30;

fn internal(err: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(err.to_string()).into()
}

fn unauthorized(message: &str) -> Error {
    ServiceError::Unauthorized(message.to_string()).into()
}

pub fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// The tenant a refresh token was issued by: tokens are `<tenant>~<random>`.
pub fn tenant_of(token: &str) -> Option<&str> {
    token.split_once('~').map(|(tenant, _)| tenant).filter(|t| crate::tenancy::is_valid_code(t))
}

fn new_token(tenant: &str) -> String {
    format!("{tenant}~{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

pub fn access_minutes(app: &AppState) -> i64 {
    app.get_setting_as_i64_or_default(0, "access_token_minutes", 5).max(1)
}

/// How long a refresh token lasts from its last use.
pub fn refresh_lifetime(app: &AppState, client: &str) -> Duration {
    if client == MOBILE {
        Duration::days(app.get_setting_as_i64_or_default(0, "refresh_mobile_days", 30).max(1))
    } else {
        Duration::hours(app.get_setting_as_i64_or_default(0, "refresh_web_hours", 12).max(1))
    }
}

/// A new refresh token in `family` (a new sign-in starts a family). Returns the token.
pub async fn issue(
    conn: &mut SqliteConnection,
    app: &AppState,
    user_id: i64,
    family: &str,
    client: &str,
    device_id: Option<&str>,
) -> Result<String, sqlx::Error> {
    let token = new_token(&app.tenant);
    let expires = Utc::now() + refresh_lifetime(app, client);
    sqlx::query("INSERT INTO refresh_tokens (token_hash, user_id, family_id, client, device_id, expires_at) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(hash(&token))
        .bind(user_id)
        .bind(family)
        .bind(client)
        .bind(device_id)
        .bind(crate::common::db_time(expires))
        .execute(&mut *conn)
        .await?;
    Ok(token)
}

/// Revokes every live refresh token of a user. Returns how many.
pub async fn revoke_user(conn: &mut SqliteConnection, user_id: i64, why: &str) -> Result<u64, sqlx::Error> {
    let done = sqlx::query("UPDATE refresh_tokens SET revoked_at = CURRENT_TIMESTAMP, revoked_reason = ? WHERE user_id = ? AND revoked_at IS NULL")
        .bind(why)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    if done.rows_affected() > 0 {
        log::info!("Revoked {} sessions of user {user_id}: {why}", done.rows_affected());
    }
    // Signed out everywhere: no more pushes to their devices (design.md §24.5).
    crate::push::clear_user(&mut *conn, user_id).await?;
    Ok(done.rows_affected())
}

/// The same, on the pool.
pub async fn revoke_user_now(pool: &SqlitePool, user_id: i64, why: &str) -> Result<u64, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    revoke_user(&mut conn, user_id, why).await
}

/// Revokes every live token of a family (one sign-in on one device).
pub async fn revoke_family(conn: &mut SqliteConnection, family: &str, why: &str) -> Result<u64, sqlx::Error> {
    // Signed out on that device: no more pushes to it (design.md §24.5).
    let device: Option<(i64, Option<String>)> = sqlx::query_as("SELECT user_id, device_id FROM refresh_tokens WHERE family_id = ? LIMIT 1")
        .bind(family)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some((user_id, Some(device_id))) = device {
        crate::push::clear_device(&mut *conn, user_id, &device_id).await?;
    }
    Ok(sqlx::query("UPDATE refresh_tokens SET revoked_at = CURRENT_TIMESTAMP, revoked_reason = ? WHERE family_id = ? AND revoked_at IS NULL")
        .bind(why)
        .bind(family)
        .execute(&mut *conn)
        .await?
        .rows_affected())
}

/// The refresh cookie: HttpOnly, sent only to `/api/auth`.
pub fn refresh_cookie<'a>(value: String, max_age: CookieDuration, app: &AppState) -> Cookie<'a> {
    Cookie::build(REFRESH_COOKIE, value)
        .path(REFRESH_COOKIE_PATH)
        .max_age(max_age)
        .http_only(true)
        .secure(app.config.cookie_secure)
        .same_site(SameSite::Strict)
        .finish()
}

/// A handheld or other API client sends its refresh token in the body; the web app's is a cookie.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RefreshDto {
    pub refresh_token: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    user_id: i64,
    family_id: String,
    client: String,
    device_id: Option<String>,
    expires_at: chrono::NaiveDateTime,
    revoked_at: Option<chrono::NaiveDateTime>,
    revoked_reason: Option<String>,
}

///
/// Exchange a refresh token for a new access token and a new refresh token
///
/// The refresh token comes from the `refresh_token` cookie (web) or the body (handhelds). The old
/// token is revoked. Presenting a token that was already exchanged revokes every token of that
/// sign-in: someone else has a copy.
#[utoipa::path(
    post,
    tag = "Authentication",
    path = "/api/auth/refresh",
    request_body(content = RefreshDto, description = "Optional: the web app's token is a cookie"),
    responses(
        (status = 200, body = super::dto::LoginResponseDto),
        (status = 401, description = "The refresh token is unknown, expired or revoked; sign in again"),
    )
)]
#[post("/auth/refresh")]
pub async fn post_refresh(req: HttpRequest, body: Option<web::Json<RefreshDto>>, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let from_body = body.and_then(|b| b.into_inner().refresh_token).filter(|t| !t.trim().is_empty());
    let from_cookie = req.cookie(REFRESH_COOKIE).map(|c| c.value().to_string()).filter(|t| !t.is_empty());
    let web_client = from_body.is_none();
    let Some(token) = from_body.or(from_cookie) else { return Err(unauthorized("Sign in again")) };
    let token = token.trim().to_string();
    if tenant_of(&token).map(crate::tenancy::normalize) != Some(app.tenant.as_str()) {
        return Err(unauthorized("Sign in again"));
    }

    let mut tx = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let row: Option<Row> = sqlx::query_as(
        "SELECT id, user_id, family_id, client, device_id, expires_at, revoked_at, revoked_reason FROM refresh_tokens WHERE token_hash = ?",
    )
    .bind(hash(&token))
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?;
    let Some(row) = row else { return Err(unauthorized("Sign in again")) };

    let now = Utc::now().naive_utc();
    if let Some(revoked_at) = row.revoked_at {
        let racing = (now - revoked_at).num_seconds() <= ROTATION_GRACE_SECONDS;
        if row.revoked_reason.as_deref() == Some(reason::ROTATED) && !racing {
            let n = revoke_family(&mut tx, &row.family_id, reason::REUSED).await.map_err(internal)?;
            tx.commit().await.map_err(internal)?;
            log::warn!("A rotated refresh token of user {} was used again; revoked {n} tokens of its sign-in", row.user_id);
        }
        return Err(unauthorized("Sign in again"));
    }
    if row.expires_at <= now {
        return Err(unauthorized("Your session expired; sign in again"));
    }
    let user: Option<super::domain::User> = sqlx::query_as("SELECT * FROM users WHERE id = ? AND active").bind(row.user_id).fetch_optional(&mut *tx).await.map_err(internal)?;
    let Some(user) = user else {
        revoke_user(&mut tx, row.user_id, reason::DEACTIVATED).await.map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        return Err(unauthorized("Your account is disabled"));
    };
    let changed = sqlx::query("UPDATE refresh_tokens SET revoked_at = CURRENT_TIMESTAMP, revoked_reason = ? WHERE id = ? AND revoked_at IS NULL")
        .bind(reason::ROTATED)
        .bind(row.id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if changed == 0 {
        return Err(unauthorized("Sign in again"));
    }
    let next = issue(&mut tx, &app, user.id, &row.family_id, &row.client, row.device_id.as_deref()).await.map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    super::session_response(user, &app, next, row.family_id, &row.client, web_client).await
}

///
/// Log a user out on every device
///
/// Revokes all of the user's sessions; each device stops within `access_token_minutes`. Needs
/// MANAGE_USERS, or the user doing it for themselves.
#[utoipa::path(
    post,
    tag = "Users",
    path = "/api/users/{id}/logout-everywhere",
    params(("id" = i64, Path, description = "Id of the user")),
    responses(
        (status = 200, body = crate::dto::CreateResponseDto),
        (status = 403, description = "Another user, and the caller may not manage users"),
    )
)]
#[post("/users/{id}/logout-everywhere")]
pub async fn post_logout_everywhere(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    if user.api_key_id.is_some() || id != user.user_id {
        super::rbac::require(&user, super::rbac::Permission::ManageUsers)?;
    }
    let n = revoke_user_now(&app.pool, id, reason::LOGOUT_EVERYWHERE).await.map_err(internal)?;
    let minutes = access_minutes(&app);
    Ok(HttpResponse::Ok().json(crate::dto::CreateResponseDto {
        id,
        message: format!("Ended {n} sessions; each device stops within {minutes} minutes"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_name_their_tenant() {
        let token = new_token("acme");
        assert_eq!(tenant_of(&token), Some("acme"));
        assert_eq!(token.len(), "acme~".len() + 64);
        assert_eq!(tenant_of("no-tilde"), None);
        assert_eq!(tenant_of("Bad Tenant~x"), None);
        assert_ne!(hash(&token), token);
    }
}
