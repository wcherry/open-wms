//! Carrier user accounts (agent_docs/design.md §19.1). Staff with MANAGE_USERS invite a carrier
//! company's people; each gets the carrier role, the company, and a single-use link (72 hours)
//! to set their password. SSO isn't offered to them. Deactivating the user, or the company,
//! ends their access on the next request.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use actix_web::{get, post, web, Error, HttpRequest, HttpResponse};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission, CARRIER};
use crate::common::{db_time, AppState, FlowError, FlowResult, ServiceError};

pub const INVITATION_HOURS: i64 = 72;
/// Failed invitation links an address may try within `ACCEPT_WINDOW_SECS` before it gets 429s.
pub const ACCEPT_MAX_FAILURES: u32 = 10;
pub const ACCEPT_WINDOW_SECS: u64 = 15 * 60;

/// Failed accepts per tenant and connecting address, in this server process.
fn accept_failures() -> &'static Mutex<HashMap<String, (Instant, u32)>> {
    static F: OnceLock<Mutex<HashMap<String, (Instant, u32)>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The connecting address (not a forwarded header, which the caller could set). Behind a
/// reverse proxy every caller shares the proxy's address, so the limit is then for everyone.
fn accept_key(req: &HttpRequest, app: &AppState) -> String {
    let ip = req.peer_addr().map(|a| a.ip().to_string()).unwrap_or_else(|| "unknown".to_string());
    format!("{}|{ip}", app.tenant)
}

fn accept_blocked(key: &str) -> bool {
    let f = accept_failures().lock().unwrap_or_else(|p| p.into_inner());
    f.get(key).is_some_and(|(since, n)| since.elapsed().as_secs() < ACCEPT_WINDOW_SECS && *n >= ACCEPT_MAX_FAILURES)
}

fn accept_failed(key: &str) {
    let mut f = accept_failures().lock().unwrap_or_else(|p| p.into_inner());
    if f.len() > 10_000 {
        f.retain(|_, (since, _)| since.elapsed().as_secs() < ACCEPT_WINDOW_SECS);
    }
    let entry = f.entry(key.to_string()).or_insert((Instant::now(), 0));
    if entry.0.elapsed().as_secs() >= ACCEPT_WINDOW_SECS {
        *entry = (Instant::now(), 0);
    }
    entry.1 += 1;
}

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

fn hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

/// 256 random bits, as 64 hex characters.
fn new_token() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CarrierUser {
    pub id: i64,
    pub username: String,
    pub email_address: String,
    pub first_name: String,
    pub last_name: String,
    pub active: bool,
    /// An unused invitation's expiry: they haven't set a password yet
    pub invitation_expires_at: Option<DateTime<Utc>>,
    /// Whether they have set their password
    pub accepted: bool,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InviteDto {
    pub email_address: String,
    pub first_name: String,
    pub last_name: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub user_id: i64,
    pub username: String,
    /// The page to set a password: `/invite/<token>`. Shown once; only its hash is kept.
    pub invite_path: String,
    pub expires_at: DateTime<Utc>,
    /// Whether the link was emailed (needs SMTP_URL)
    pub emailed: bool,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AcceptDto {
    pub token: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Accepted {
    /// Sign in with this
    pub username: String,
}

async fn require_carrier_company(conn: &mut SqliteConnection, company_id: i64) -> FlowResult<String> {
    let name: Option<String> = query_scalar("SELECT name FROM companies WHERE id = ? AND active AND is_carrier").bind(company_id).fetch_optional(&mut *conn).await?;
    name.ok_or_else(|| FlowError::Invalid(format!("Company {company_id} isn't an active carrier")))
}

/// A new single-use link for the user, ending any earlier one.
pub(crate) async fn invite(conn: &mut SqliteConnection, user_id: i64, by: i64) -> FlowResult<(String, DateTime<Utc>)> {
    let token = new_token();
    let expires = Utc::now() + Duration::hours(INVITATION_HOURS);
    query("UPDATE user_invitations SET used_at = CURRENT_TIMESTAMP WHERE user_id = ? AND used_at IS NULL").bind(user_id).execute(&mut *conn).await?;
    query("INSERT INTO user_invitations (user_id, token_hash, expires_at, created_by) VALUES (?, ?, ?, ?)")
        .bind(user_id)
        .bind(hash(&token))
        .bind(db_time(expires))
        .bind(by)
        .execute(&mut *conn)
        .await?;
    Ok((token, expires))
}

/// Emails the link, when email is set up. The address the link points at is the first allowed
/// origin (the web app's address); with none set the link would have no host, so nothing is sent
/// and staff give the link themselves.
async fn send(app: &AppState, to: &str, company: &str, token: &str, username: &str) -> bool {
    if app.config.smtp_url.is_none() {
        return false;
    }
    let Some(base) = app.config.allowed_origins.first().map(|o| o.trim_end_matches('/').to_string()).filter(|b| !b.is_empty()) else {
        log::warn!("Invitation not emailed: ALLOWED_ORIGINS is empty, so the link would have no host");
        return false;
    };
    let text = format!(
        "You have been given an account to book dock appointments for {company}.\n\nSet your password within {INVITATION_HOURS} hours: {base}/invite/{token}\n\nThen sign in as {username}.\n"
    );
    match crate::notifications::send_email(app, to, "Your dock appointment account", text).await {
        Ok(()) => true,
        Err(e) => {
            log::warn!("Invitation email failed: {e}");
            false
        }
    }
}

/// A carrier company's users
#[utoipa::path(get, tag = "Carrier portal", path = "/api/companies/{id}/users",
    params(("id" = i64, Path, description = "The carrier company")),
    responses((status = 200, body = Vec<CarrierUser>)))]
#[get("/companies/{id}/users")]
pub async fn get_users(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageUsers)?;
    let users: Vec<CarrierUser> = query_as(
        "SELECT u.id, u.username, u.email_address, u.first_name, u.last_name, u.active,
            (SELECT MAX(i.expires_at) FROM user_invitations i WHERE i.user_id = u.id AND i.used_at IS NULL AND datetime(i.expires_at) > datetime('now')) AS invitation_expires_at,
            EXISTS (SELECT 1 FROM user_invitations i WHERE i.user_id = u.id AND i.accepted_at IS NOT NULL) AS accepted
         FROM users u WHERE u.company_id = ? AND u.role = 'carrier' ORDER BY u.last_name, u.first_name",
    )
    .bind(path.into_inner())
    .fetch_all(&app.pool)
    .await
    .map_err(internal)?;
    Ok(HttpResponse::Ok().json(users))
}

/// Invite a carrier user
///
/// Creates the user (role carrier, username = their email) for the carrier company, with a
/// single-use link to set a password, emailed when SMTP is set up and returned once here.
/// MANAGE_USERS.
#[utoipa::path(post, tag = "Carrier portal", path = "/api/companies/{id}/users", request_body = InviteDto,
    params(("id" = i64, Path, description = "The carrier company")),
    responses((status = 201, body = Invitation), (status = 409, description = "The email is in use")))]
#[post("/companies/{id}/users")]
pub async fn post_user(path: web::Path<i64>, web::Json(dto): web::Json<InviteDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageUsers)?;
    let company_id = path.into_inner();
    let email = dto.email_address.trim().to_lowercase();
    if !crate::notifications::is_email(&email) {
        return Err(FlowError::Invalid(format!("{email} isn't an email address")).into());
    }
    let (first, last) = (dto.first_name.trim(), dto.last_name.trim());
    if first.is_empty() || last.is_empty() || first.len() > 128 || last.len() > 128 {
        return Err(FlowError::Invalid("A first and last name are needed".to_string()).into());
    }
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let company = require_carrier_company(&mut trans, company_id).await?;
    let taken: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE lower(email_address) = ? OR lower(username) = ?)")
        .bind(&email)
        .bind(&email)
        .fetch_one(&mut *trans)
        .await
        .map_err(internal)?;
    if taken {
        return Err(FlowError::Conflict("Another user has that email address".to_string()).into());
    }
    // A password nobody knows until the link is used
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO users (username, email_address, first_name, last_name, password, role, company_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&email)
    .bind(&email)
    .bind(first)
    .bind(last)
    .bind(crate::auth::service::hash_secret(&new_token()))
    .bind(CARRIER)
    .bind(company_id)
    .bind(user.user_id)
    .bind(user.user_id)
    .fetch_one(&mut *trans)
    .await
    .map_err(internal)?
    ;
    let (token, expires_at) = invite(&mut trans, id, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    let emailed = send(&app, &email, &company, &token, &email).await;
    let message = if emailed { format!("Invited {email}; the link was emailed") } else { format!("Invited {email}; email isn't set up, so give them the link") };
    Ok(HttpResponse::Created().json(Invitation { user_id: id, username: email, invite_path: format!("/invite/{token}"), expires_at, emailed, message }))
}

/// Send a carrier user a new link
///
/// Ends any earlier link. For a user who lost theirs or forgot their password. MANAGE_USERS.
#[utoipa::path(post, tag = "Carrier portal", path = "/api/companies/{id}/users/{user_id}/invite",
    params(("id" = i64, Path, description = "The carrier company"), ("user_id" = i64, Path, description = "The user")),
    responses((status = 200, body = Invitation), (status = 404, description = "Not a user of that company")))]
#[post("/companies/{id}/users/{user_id}/invite")]
pub async fn post_reinvite(path: web::Path<(i64, i64)>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageUsers)?;
    let (company_id, user_id) = path.into_inner();
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    let company = require_carrier_company(&mut trans, company_id).await?;
    let found: Option<(String, String)> = query_as("SELECT username, email_address FROM users WHERE id = ? AND company_id = ? AND role = 'carrier' AND active")
        .bind(user_id)
        .bind(company_id)
        .fetch_optional(&mut *trans)
        .await
        .map_err(internal)?;
    let (username, email) = found.ok_or_else(|| Error::from(FlowError::NotFound(format!("User {user_id} of company {company_id}"))))?;
    let (token, expires_at) = invite(&mut trans, user_id, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    let emailed = send(&app, &email, &company, &token, &username).await;
    let message = if emailed { format!("Sent {email} a new link") } else { "Made a new link; email isn't set up, so give it to them".to_string() };
    Ok(HttpResponse::Ok().json(Invitation { user_id, username, invite_path: format!("/invite/{token}"), expires_at, emailed, message }))
}

/// Set a password from an invitation
///
/// No sign-in. The link works once, within 72 hours; any other token gets the same 400. After
/// `ACCEPT_MAX_FAILURES` bad links in 15 minutes an address gets 429s. Setting the password ends
/// the user's other sign-ins.
#[utoipa::path(post, tag = "Carrier portal", path = "/api/invitations/accept", request_body = AcceptDto,
    responses(
        (status = 200, body = Accepted),
        (status = 400, description = "The link is unknown, used or expired, or the password is too short"),
        (status = 429, description = "Too many bad links from this address; try again later"),
    ))]
#[post("/invitations/accept")]
pub async fn post_accept(req: HttpRequest, web::Json(dto): web::Json<AcceptDto>, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let key = accept_key(&req, &app);
    if accept_blocked(&key) {
        log::warn!("Invitation accept refused for {key}: too many bad links");
        return Err(ServiceError::TooManyRequests("Too many invalid links. Try again later.".to_string()).into());
    }
    crate::auth::users::check_password(&dto.password)?;
    let token_hash = hash(dto.token.trim());
    let lookup = "SELECT i.id, u.id, u.username FROM user_invitations i JOIN users u ON u.id = i.user_id
         WHERE i.token_hash = ? AND i.used_at IS NULL AND datetime(i.expires_at) > datetime('now') AND u.active";
    let invalid = || {
        accept_failed(&key);
        Error::from(FlowError::Invalid("This link is no longer valid; ask the warehouse for a new one".to_string()))
    };
    // A bad link is turned away with a read, without taking the write lock.
    let known: Option<(i64, i64, String)> = query_as(lookup).bind(&token_hash).fetch_optional(&app.pool).await.map_err(internal)?;
    if known.is_none() {
        return Err(invalid());
    }
    let mut trans = crate::db::begin_write(&app.pool).await.map_err(internal)?;
    // Again inside the transaction: a second request with the same link may have just used it.
    let found: Option<(i64, i64, String)> = query_as(lookup).bind(&token_hash).fetch_optional(&mut *trans).await.map_err(internal)?;
    let (invitation, user_id, username) = found.ok_or_else(invalid)?;
    query("UPDATE user_invitations SET used_at = CURRENT_TIMESTAMP, accepted_at = CURRENT_TIMESTAMP WHERE id = ?").bind(invitation).execute(&mut *trans).await.map_err(internal)?;
    query("UPDATE users SET password = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(crate::auth::service::hash_secret(&dto.password))
        .bind(user_id)
        .bind(user_id)
        .execute(&mut *trans)
        .await
        .map_err(internal)?;
    trans.commit().await.map_err(internal)?;
    // A new link is how a forgotten or leaked password is replaced: end every earlier sign-in.
    crate::auth::events::record(&app, Some(user_id), crate::auth::events::PASSWORD_RESET, false, None).await.map_err(internal)?;
    crate::auth::sessions::revoke_user_now(&app.pool, user_id, crate::auth::sessions::reason::PASSWORD_CHANGED).await.map_err(internal)?;
    log::info!("User {user_id} set their password from an invitation");
    Ok(HttpResponse::Ok().json(Accepted { username }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_users).service(post_user).service(post_reinvite).service(post_accept);
}
