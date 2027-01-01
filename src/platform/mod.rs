//! Tenant administration (design.md §24.6; KI-54): add, suspend, resume and inspect tenants
//! without a restart.
//!
//! The control database (`CONTROL_DATABASE_URL`) lists the tenants and the platform admins. A
//! platform admin signs in at `/platform` with a password and a TOTP code and can only manage
//! tenants: their token is a different kind (`typ` "platform"), which tenant APIs refuse, and
//! tenant tokens are refused here. They see counts (users, database size, last activity), never
//! a tenant's data.

pub mod totp;

use actix_web::cookie::{time::Duration as CookieDuration, Cookie, SameSite};
use actix_web::dev::Payload;
use actix_web::{get, post, put, web, Error, FromRequest, HttpRequest, HttpResponse};
use chrono::{NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqlitePool};
use std::future::{ready, Ready};
use utoipa::ToSchema;

use crate::auth::dto::TokenClaims;
use crate::common::{AppState, FlowError, ServiceError};
use crate::config::Config;
use crate::tenancy::{self, TenantRegistry};

pub mod status {
    pub const ACTIVE: &str = "ACTIVE";
    pub const SUSPENDED: &str = "SUSPENDED";
}

/// The `typ` of a platform admin's token.
pub const PLATFORM_TOKEN: &str = "platform";
const COOKIE: &str = "platform_token";
const COOKIE_PATH: &str = "/api/platform";
const SESSION_MINUTES: i64 = 60;
const MAX_FAILURES: i64 = 5;
const LOCK_MINUTES: i64 = 15;

/// The control database.
#[derive(Clone)]
pub struct Control {
    pub pool: SqlitePool,
    /// Start each new tenant's rules engine and outboxes (off in tests)
    pub run_background: bool,
}

#[derive(Debug, Clone, FromRow)]
pub struct TenantRow {
    pub code: String,
    pub name: String,
    pub database_url: String,
    pub status: String,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
}

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

impl Control {
    /// Opens (creating if needed) and migrates the control database.
    pub async fn open(config: &Config) -> Result<Control, String> {
        Control::open_url(&config.control_database_url).await
    }

    pub async fn open_url(url: &str) -> Result<Control, String> {
        use std::str::FromStr;
        let options = sqlx::sqlite::SqliteConnectOptions::from_str(url).map_err(|e| format!("Invalid CONTROL_DATABASE_URL: {e}"))?.create_if_missing(true).foreign_keys(true);
        // One connection: an in-memory control database (the tests) must stay the same one.
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(4).min_connections(1).connect_with(options).await.map_err(|e| format!("Could not open the control database: {e}"))?;
        sqlx::migrate!("./migrations_control").run(&pool).await.map_err(|e| format!("Control database migration failed: {e}"))?;
        Ok(Control { pool, run_background: true })
    }

    /// Adds the `TENANTS` entries that aren't there yet (existing ones keep their status).
    pub async fn add_env_tenants(&self, tenants: &[(String, String)]) -> Result<(), String> {
        for (code, url) in tenants {
            query("INSERT INTO tenants (code, name, database_url) VALUES (?, ?, ?) ON CONFLICT (code) DO NOTHING")
                .bind(code)
                .bind(code)
                .bind(url)
                .execute(&self.pool)
                .await
                .map_err(|e| format!("Could not add tenant {code} to the control database: {e}"))?;
        }
        Ok(())
    }

    pub async fn tenants(&self) -> Result<Vec<TenantRow>, sqlx::Error> {
        query_as("SELECT code, name, database_url, status, created_at FROM tenants ORDER BY code").fetch_all(&self.pool).await
    }

    /// Creates a platform admin; returns their TOTP secret (shown once, for their authenticator).
    pub async fn create_admin(&self, username: &str, password: &str) -> Result<String, String> {
        let username = username.trim();
        if username.is_empty() || username.len() > 64 {
            return Err("The username must be 1 to 64 characters".to_string());
        }
        crate::auth::users::check_password(password).map_err(|e| format!("{e:?}"))?;
        let secret = totp::new_secret();
        query("INSERT INTO platform_admins (username, password_hash, totp_secret) VALUES (?, ?, ?)")
            .bind(username)
            .bind(crate::auth::service::hash_secret(password))
            .bind(&secret)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Could not create platform admin {username}: {e}"))?;
        Ok(secret)
    }

    async fn audit(&self, admin: i64, action: &str, tenant: Option<&str>, detail: &str) {
        if let Err(e) = query("INSERT INTO platform_audit (admin_id, action, tenant_code, detail) VALUES (?, ?, ?, ?)")
            .bind(admin)
            .bind(action)
            .bind(tenant)
            .bind(detail)
            .execute(&self.pool)
            .await
        {
            log::warn!("Couldn't record platform action {action}: {e}");
        }
    }
}

// ------------------------------------------------------------------------------ sign-in

/// A signed-in platform admin.
pub struct PlatformAdmin {
    pub id: i64,
}

fn bearer(req: &HttpRequest) -> Option<String> {
    if let Some(c) = req.cookie(COOKIE).filter(|c| !c.value().is_empty()) {
        return Some(c.value().to_string());
    }
    let header = req.headers().get(actix_web::http::header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim().to_string())
}

impl FromRequest for PlatformAdmin {
    type Error = Error;
    type Future = Ready<Result<Self, Error>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let refused = || Err(ServiceError::Unauthorized("Sign in as a platform admin".to_string()).into());
        let Some(app) = req.app_data::<web::Data<AppState>>() else { return ready(refused()) };
        let Some(token) = bearer(req) else { return ready(refused()) };
        let mut validation = jsonwebtoken::Validation::default();
        validation.validate_exp = true;
        let Ok(key) = jsonwebtoken::DecodingKey::from_secret(app.config.jwt_secret.as_bytes()) else { return ready(refused()) };
        let claims = jsonwebtoken::decode::<TokenClaims>(&token, &key, &validation);
        ready(match claims {
            Ok(data) if data.claims.typ == PLATFORM_TOKEN => match data.claims.sub.parse() {
                Ok(id) => Ok(PlatformAdmin { id }),
                Err(_) => refused(),
            },
            _ => refused(),
        })
    }
}

fn control(req: &HttpRequest) -> Result<web::Data<Control>, Error> {
    req.app_data::<web::Data<Control>>().cloned().ok_or_else(|| ServiceError::NotFound("Platform administration".to_string()).into())
}

fn registry(req: &HttpRequest) -> Result<web::Data<TenantRegistry>, Error> {
    req.app_data::<web::Data<TenantRegistry>>().cloned().ok_or_else(|| ServiceError::NotFound("Platform administration".to_string()).into())
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlatformLoginDto {
    pub username: String,
    pub password: String,
    /// The 6-digit code from their authenticator app
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlatformSession {
    pub token: String,
    /// Seconds until it expires
    pub expires_in: i64,
    pub username: String,
}

fn cookie<'a>(value: String, max_age: CookieDuration, secure: bool) -> Cookie<'a> {
    Cookie::build(COOKIE, value).path(COOKIE_PATH).max_age(max_age).http_only(true).secure(secure).same_site(SameSite::Strict).finish()
}

/// Sign in as a platform admin: password and TOTP code. Five failures lock the account for 15 minutes.
#[utoipa::path(post, tag = "Platform", path = "/api/platform/login", request_body = PlatformLoginDto,
    responses((status = 200, body = PlatformSession), (status = 401, description = "Wrong username, password or code"), (status = 429, description = "Locked for a while")))]
#[post("/login")]
pub async fn post_login(req: HttpRequest, web::Json(dto): web::Json<PlatformLoginDto>, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let control = control(&req)?;
    let wrong = || -> Error { ServiceError::Unauthorized("Wrong username, password or code".to_string()).into() };
    let found: Option<(i64, String, String, String, i64, i64, Option<NaiveDateTime>)> = query_as(
        "SELECT id, username, password_hash, totp_secret, last_totp_step, failed_attempts, locked_until FROM platform_admins WHERE username = ? AND active",
    )
    .bind(dto.username.trim())
    .fetch_optional(&control.pool)
    .await
    .map_err(internal)?;
    let Some((id, username, hash, secret, last_step, failures, locked_until)) = found else {
        // The same work as a real check, so a missing account isn't told apart by timing.
        crate::auth::service::verify_secret(&dto.password, None);
        return Err(wrong());
    };
    let now = Utc::now();
    if locked_until.is_some_and(|t| t > now.naive_utc()) {
        return Err(ServiceError::TooManyRequests(format!("Too many failed sign-ins; try again within {LOCK_MINUTES} minutes")).into());
    }
    let step = totp::verify(&secret, &dto.code, now.timestamp()).filter(|s| *s > last_step);
    if !crate::auth::service::verify_secret(&dto.password, Some(&hash)) || step.is_none() {
        let failures = failures + 1;
        let lock = (failures >= MAX_FAILURES).then(|| (now + chrono::Duration::minutes(LOCK_MINUTES)).naive_utc());
        query("UPDATE platform_admins SET failed_attempts = ?, locked_until = COALESCE(?, locked_until), updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(if lock.is_some() { 0 } else { failures })
            .bind(lock)
            .bind(id)
            .execute(&control.pool)
            .await
            .map_err(internal)?;
        log::warn!("Failed platform sign-in for {username}");
        return Err(wrong());
    }
    query("UPDATE platform_admins SET failed_attempts = 0, locked_until = NULL, last_totp_step = ?, last_login_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(step)
        .bind(id)
        .execute(&control.pool)
        .await
        .map_err(internal)?;
    let iat = now.timestamp() as usize;
    let claims = TokenClaims {
        sub: id.to_string(),
        iat,
        exp: iat + (SESSION_MINUTES * 60) as usize,
        role: PLATFORM_TOKEN.to_string(),
        tenant_id: String::new(),
        typ: PLATFORM_TOKEN.to_string(),
        sid: String::new(),
    };
    let key = jsonwebtoken::EncodingKey::from_secret(app.config.jwt_secret.as_bytes()).map_err(internal)?;
    let token = jsonwebtoken::encode(&jsonwebtoken::Header::default(), &claims, &key).map_err(internal)?;
    control.audit(id, "LOGIN", None, "").await;
    Ok(HttpResponse::Ok()
        .cookie(cookie(token.clone(), CookieDuration::minutes(SESSION_MINUTES), app.config.cookie_secure))
        .json(PlatformSession { token, expires_in: SESSION_MINUTES * 60, username }))
}

/// Sign out of the platform console.
#[utoipa::path(post, tag = "Platform", path = "/api/platform/logout", responses((status = 200)))]
#[post("/logout")]
pub async fn post_logout(app: web::Data<AppState>) -> HttpResponse {
    HttpResponse::Ok().cookie(cookie(String::new(), CookieDuration::ZERO, app.config.cookie_secure)).json(serde_json::json!({ "status": "success" }))
}

// ------------------------------------------------------------------------------ tenants

/// A tenant as the platform console shows it: counts, not data.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TenantInfo {
    pub code: String,
    pub name: String,
    /// ACTIVE or SUSPENDED
    pub status: String,
    /// Without any password
    pub database_url: String,
    pub database_bytes: Option<i64>,
    /// Active users
    pub users: Option<i64>,
    /// The latest sign-in or token refresh
    pub last_activity: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
}

async fn info(row: &TenantRow, registry: &TenantRegistry) -> TenantInfo {
    let mut out = TenantInfo {
        code: row.code.clone(),
        name: row.name.clone(),
        status: row.status.clone(),
        database_url: tenancy::redact(&row.database_url),
        database_bytes: None,
        users: None,
        last_activity: None,
        created_at: row.created_at,
    };
    if let Some((state, _)) = registry.lookup(&row.code) {
        let pool = &state.pool;
        let pages: Option<i64> = query_scalar("PRAGMA page_count").fetch_optional(pool).await.ok().flatten();
        let size: Option<i64> = query_scalar("PRAGMA page_size").fetch_optional(pool).await.ok().flatten();
        out.database_bytes = pages.zip(size).map(|(p, s)| p * s);
        out.users = query_scalar("SELECT COUNT(*) FROM users WHERE active").fetch_one(pool).await.ok();
        out.last_activity = query_scalar("SELECT MAX(created_at) FROM refresh_tokens").fetch_one(pool).await.ok().flatten();
    }
    out
}

/// The tenants: status, database size, users and last activity.
#[utoipa::path(get, tag = "Platform", path = "/api/platform/tenants", responses((status = 200, body = Vec<TenantInfo>), (status = 401)))]
#[get("/tenants")]
pub async fn get_tenants(req: HttpRequest, _admin: PlatformAdmin) -> Result<HttpResponse, Error> {
    let (control, registry) = (control(&req)?, registry(&req)?);
    let mut rows = control.tenants().await.map_err(internal)?;
    if !rows.iter().any(|r| r.code == tenancy::DEFAULT_TENANT) {
        let url = registry.lookup(tenancy::DEFAULT_TENANT).map(|(s, _)| s.config.database_url.clone()).unwrap_or_default();
        rows.insert(0, TenantRow { code: tenancy::DEFAULT_TENANT.to_string(), name: "Default".to_string(), database_url: url, status: status::ACTIVE.to_string(), created_at: None });
    }
    let mut out = vec![];
    for row in &rows {
        out.push(info(row, &registry).await);
    }
    Ok(HttpResponse::Ok().json(out))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewTenantDto {
    /// 1-32 lowercase letters, digits or dashes; what users type as their organization
    pub code: String,
    pub name: String,
    /// A SQLite URL; empty: a new file `<code>.db` in TENANT_DATA_DIR
    #[serde(default)]
    pub database_url: Option<String>,
    /// The tenant's first admin, who gets an invitation to set a password
    pub admin_email: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatedTenant {
    pub tenant: TenantInfo,
    /// The first admin's page to set a password (`/invite/<token>?tenant=<code>`). Shown once.
    pub invite_path: String,
    /// Whether the invitation was emailed (needs SMTP_URL)
    pub emailed: bool,
}

/// Creates a tenant: its database, migrations and first admin, live without a restart.
#[utoipa::path(post, tag = "Platform", path = "/api/platform/tenants", request_body = NewTenantDto,
    responses((status = 201, body = CreatedTenant), (status = 400), (status = 401), (status = 409, description = "The code is taken")))]
#[post("/tenants")]
pub async fn post_tenant(req: HttpRequest, admin: PlatformAdmin, web::Json(dto): web::Json<NewTenantDto>, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let (control, registry) = (control(&req)?, registry(&req)?);
    let code = dto.code.trim().to_lowercase();
    let name = dto.name.trim();
    let email = dto.admin_email.trim().to_lowercase();
    if !tenancy::is_valid_code(&code) || code == tenancy::DEFAULT_TENANT {
        return Err(FlowError::Invalid("The code must be 1-32 lowercase letters, digits or dashes (and not \"default\")".to_string()).into());
    }
    if name.is_empty() || name.len() > 128 {
        return Err(FlowError::Invalid("A name of up to 128 characters is needed".to_string()).into());
    }
    if !crate::notifications::is_email(&email) {
        return Err(FlowError::Invalid(format!("{email} isn't an email address")).into());
    }
    let taken: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM tenants WHERE code = ?)").bind(&code).fetch_one(&control.pool).await.map_err(internal)?;
    if taken || registry.contains(&code) {
        return Err(FlowError::Conflict(format!("There is already a tenant {code}")).into());
    }
    let url = match dto.database_url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        Some(u) if u.starts_with("sqlite:") => u.to_string(),
        Some(_) => return Err(FlowError::Invalid("Only SQLite databases (sqlite://...) for now".to_string()).into()),
        None => {
            std::fs::create_dir_all(&app.config.tenant_data_dir).map_err(internal)?;
            format!("sqlite://{}", app.config.tenant_data_dir.join(format!("{code}.db")).display())
        }
    };
    let state = tenancy::open_tenant(&code, &url, &app.config).await.map_err(|e| Error::from(FlowError::Invalid(e)))?;

    // The first admin, with a password nobody knows until the invitation is used.
    let mut trans = crate::db::begin_write(&state.pool).await.map_err(internal)?;
    let existing: Option<i64> = query_scalar("SELECT id FROM users WHERE lower(email_address) = ? OR lower(username) = ?").bind(&email).bind(&email).fetch_optional(&mut *trans).await.map_err(internal)?;
    let user_id = match existing {
        Some(id) => id,
        None => query_scalar(
            "INSERT INTO users (username, email_address, first_name, last_name, password, role) VALUES (?, ?, 'Organization', 'Admin', ?, 'admin') RETURNING id",
        )
        .bind(&email)
        .bind(&email)
        .bind(crate::auth::service::hash_secret(&format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())))
        .fetch_one(&mut *trans)
        .await
        .map_err(internal)?,
    };
    let (token, _) = crate::appointments::accounts::invite(&mut trans, user_id, 0).await?;
    trans.commit().await.map_err(internal)?;

    query("INSERT INTO tenants (code, name, database_url) VALUES (?, ?, ?)").bind(&code).bind(name).bind(&url).execute(&control.pool).await.map_err(internal)?;
    let data = registry.add(state.clone(), false);
    if control.run_background {
        tenancy::start_background(data, registry.get_ref().clone());
    }
    let invite_path = format!("/invite/{token}?tenant={code}");
    let emailed = email_invitation(&state, &email, name, &invite_path).await;
    control.audit(admin.id, "CREATE", Some(&code), name).await;
    log::info!("Tenant {code} created by platform admin {}", admin.id);
    let row = TenantRow { code: code.clone(), name: name.to_string(), database_url: url, status: status::ACTIVE.to_string(), created_at: Some(Utc::now()) };
    Ok(HttpResponse::Created().json(CreatedTenant { tenant: info(&row, &registry).await, invite_path, emailed }))
}

async fn email_invitation(state: &AppState, to: &str, organization: &str, path: &str) -> bool {
    if state.config.smtp_url.is_none() {
        return false;
    }
    let Some(base) = state.config.web_url() else {
        log::warn!("Tenant invitation not emailed: PUBLIC_URL and ALLOWED_ORIGINS are empty, so the link would have no host");
        return false;
    };
    let text = format!(
        "OpenWMS is ready for {organization}.\n\nSet your password within {} hours: {base}{path}\n\nThen sign in as {to}.\n",
        crate::appointments::accounts::INVITATION_HOURS
    );
    match crate::notifications::send_email(state, to, "Your OpenWMS organization", text).await {
        Ok(()) => true,
        Err(e) => {
            log::warn!("Tenant invitation email failed: {e}");
            false
        }
    }
}

async fn set_status(req: &HttpRequest, admin: &PlatformAdmin, code: &str, suspended: bool) -> Result<HttpResponse, Error> {
    let (control, registry) = (control(req)?, registry(req)?);
    if code == tenancy::DEFAULT_TENANT {
        return Err(FlowError::Invalid("The default tenant can't be suspended".to_string()).into());
    }
    let status = if suspended { status::SUSPENDED } else { status::ACTIVE };
    let done = query("UPDATE tenants SET status = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ?").bind(status).bind(code).execute(&control.pool).await.map_err(internal)?;
    if done.rows_affected() == 0 || !registry.set_suspended(code, suspended) {
        return Err(FlowError::NotFound(format!("Tenant {code}")).into());
    }
    control.audit(admin.id, if suspended { "SUSPEND" } else { "RESUME" }, Some(code), "").await;
    log::info!("Tenant {code} {} by platform admin {}", status.to_lowercase(), admin.id);
    let row: TenantRow = query_as("SELECT code, name, database_url, status, created_at FROM tenants WHERE code = ?").bind(code).fetch_one(&control.pool).await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(info(&row, &registry).await))
}

/// Suspends a tenant: its requests get 503 and its rules engine stops.
#[utoipa::path(put, tag = "Platform", path = "/api/platform/tenants/{code}/suspend", params(("code" = String, Path)),
    responses((status = 200, body = TenantInfo), (status = 400, description = "The default tenant"), (status = 401), (status = 404)))]
#[put("/tenants/{code}/suspend")]
pub async fn put_suspend(req: HttpRequest, admin: PlatformAdmin, path: web::Path<String>) -> Result<HttpResponse, Error> {
    set_status(&req, &admin, &path.into_inner(), true).await
}

/// Resumes a suspended tenant.
#[utoipa::path(put, tag = "Platform", path = "/api/platform/tenants/{code}/resume", params(("code" = String, Path)),
    responses((status = 200, body = TenantInfo), (status = 401), (status = 404)))]
#[put("/tenants/{code}/resume")]
pub async fn put_resume(req: HttpRequest, admin: PlatformAdmin, path: web::Path<String>) -> Result<HttpResponse, Error> {
    set_status(&req, &admin, &path.into_inner(), false).await
}

/// The `/api/platform` scope. Registered before `/api`, so tenant selection doesn't apply.
pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(
        web::scope("/api/platform")
            .default_service(web::to(|| async { Err::<HttpResponse, _>(ServiceError::NotFound("Endpoint".to_string())) }))
            .service(post_login)
            .service(post_logout)
            .service(get_tenants)
            .service(post_tenant)
            .service(put_suspend)
            .service(put_resume),
    );
}
