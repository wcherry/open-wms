//! User administration (Admin → Users): add users, change their name and email, disable and
//! enable them, set a new password and lift a lockout. Every route needs MANAGE_USERS.
//!
//! A disabled user can't log in by password, badge or SSO, the tokens they already hold stop
//! working (see `jwt_auth`), and so do the API keys they created.

use actix_web::{get, post, put, web, Error, HttpResponse};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, SqlitePool};
use utoipa::ToSchema;

use super::jwt_auth::AuthenticatedUser;
use super::{events, rbac, service::hash_secret, MIN_PASSWORD_LENGTH};
use crate::common::{AppState, FlowError, FlowResult};
use crate::dto::CreateResponseDto;


/// A user as the Users page shows them, with when they last logged in and whether they are
/// locked out after too many failed logins.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct UserAccount {
    pub id: i64,
    pub username: String,
    pub email_address: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub role: String,
    pub active: bool,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_login_at: Option<chrono::DateTime<chrono::Utc>>,
    pub locked: bool,
}

/// A new user (`POST /api/users`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewUserDto {
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    pub email_address: String,
    pub role: String,
    pub password: String,
}

/// A user's name and email (`PUT /api/users/{id}`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UserDetailsDto {
    pub first_name: String,
    pub last_name: String,
    pub email_address: String,
}

/// Disable or enable a user (`PUT /api/users/{id}/active`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UserActiveDto {
    pub active: bool,
}

/// A new password set by an admin (`PUT /api/users/{id}/password`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PasswordResetDto {
    pub password: String,
}

/// Every user, or with `workers` those not yet linked to a worker record.
pub async fn find_accounts(pool: &SqlitePool, lockout_min: i64, without_workers: bool) -> Result<Vec<UserAccount>, sqlx::Error> {
    let filter = if without_workers { "WHERE u.id NOT IN (SELECT user_id FROM workers)" } else { "" };
    query_as(sqlx::AssertSqlSafe(format!(
        "SELECT u.id, u.username, u.email_address, u.first_name, u.last_name, u.role, u.active, u.created_at,
            (SELECT MAX(created_at) FROM auth_events e WHERE e.user_id = u.id AND e.type = 'LOGIN') AS last_login_at,
            EXISTS(SELECT 1 FROM auth_events e WHERE e.user_id = u.id AND e.type = 'ACCOUNT_LOCKED'
                AND datetime(e.created_at) > datetime('now', ?)
                AND e.id > COALESCE((SELECT MAX(id) FROM auth_events x WHERE x.user_id = u.id AND x.type = 'ACCOUNT_UNLOCKED'), 0)) AS locked
         FROM users u {filter} ORDER BY u.username COLLATE NOCASE"
    )))
    .bind(format!("-{lockout_min} minutes"))
    .fetch_all(pool)
    .await
}

fn clean_details(first_name: &str, last_name: &str, email: &str) -> FlowResult<(String, String, String)> {
    let (first_name, last_name, email) = (first_name.trim(), last_name.trim(), email.trim());
    if first_name.is_empty() || last_name.is_empty() {
        return Err(FlowError::Invalid("First and last name are required".to_string()));
    }
    let valid_email = email.split_once('@').is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'))
        && !email.contains(char::is_whitespace);
    if !valid_email {
        return Err(FlowError::Invalid(format!("{email} is not an email address")));
    }
    Ok((first_name.to_string(), last_name.to_string(), email.to_string()))
}

pub(crate) fn check_password(password: &str) -> FlowResult<()> {
    if password.chars().count() < MIN_PASSWORD_LENGTH {
        return Err(FlowError::Invalid(format!("A password needs at least {MIN_PASSWORD_LENGTH} characters")));
    }
    Ok(())
}

async fn email_taken(pool: &SqlitePool, email: &str, other_than: i64) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = query_scalar("SELECT id FROM users WHERE lower(email_address) = lower(?) AND id <> ?")
        .bind(email)
        .bind(other_than)
        .fetch_optional(pool)
        .await?;
    Ok(found.is_some())
}

async fn require_user(pool: &SqlitePool, id: i64) -> FlowResult<()> {
    let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id = ?)").bind(id).fetch_one(pool).await?;
    if exists { Ok(()) } else { Err(FlowError::NotFound(format!("User {id}"))) }
}

pub async fn create_user(dto: &NewUserDto, by: i64, pool: &SqlitePool) -> FlowResult<i64> {
    let username = dto.username.trim();
    if username.is_empty() || username.len() > 64 || username.contains(char::is_whitespace) {
        return Err(FlowError::Invalid("A username needs 1 to 64 characters and no spaces".to_string()));
    }
    let (first_name, last_name, email) = clean_details(&dto.first_name, &dto.last_name, &dto.email_address)?;
    let role = dto.role.trim().to_lowercase();
    if !rbac::is_role(&role) {
        return Err(FlowError::Invalid(format!("Unknown role {role}")));
    }
    if role == rbac::REPORTING {
        return Err(FlowError::Invalid("The reporting role is for API keys only".to_string()));
    }
    if role == rbac::CARRIER {
        return Err(FlowError::Invalid("Carrier users are invited from their carrier company's page".to_string()));
    }
    check_password(&dto.password)?;
    let username_taken: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE lower(username) = lower(?))")
        .bind(username)
        .fetch_one(pool)
        .await?;
    if username_taken {
        return Err(FlowError::Conflict(format!("The username {username} is taken")));
    }
    if email_taken(pool, &email, 0).await? {
        return Err(FlowError::Conflict("Another user has that email address".to_string()));
    }
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO users (username, email_address, first_name, last_name, password, role, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(username)
    .bind(&email)
    .bind(&first_name)
    .bind(&last_name)
    .bind(hash_secret(&dto.password))
    .bind(&role)
    .bind(by)
    .bind(by)
    .fetch_one(pool)
    .await?
    ;
    Ok(id)
}

pub async fn update_details(id: i64, dto: &UserDetailsDto, by: i64, pool: &SqlitePool) -> FlowResult<()> {
    require_user(pool, id).await?;
    let (first_name, last_name, email) = clean_details(&dto.first_name, &dto.last_name, &dto.email_address)?;
    if email_taken(pool, &email, id).await? {
        return Err(FlowError::Conflict("Another user has that email address".to_string()));
    }
    query("UPDATE users SET first_name = ?, last_name = ?, email_address = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(first_name)
        .bind(last_name)
        .bind(email)
        .bind(by)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn set_active(id: i64, active: bool, by: i64, pool: &SqlitePool) -> FlowResult<()> {
    if id == by && !active {
        return Err(FlowError::Invalid("You can't disable your own account".to_string()));
    }
    require_user(pool, id).await?;
    query("UPDATE users SET active = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(active)
        .bind(by)
        .bind(id)
        .execute(pool)
        .await?;
    if !active {
        super::sessions::revoke_user_now(pool, id, super::sessions::reason::DEACTIVATED).await?;
    }
    Ok(())
}

fn caller(auth_user: &AuthenticatedUser) -> Result<i64, Error> {
    rbac::require(auth_user, rbac::Permission::ManageUsers)?;
    Ok(auth_user.user_id)
}

fn done(id: i64, message: impl Into<String>) -> HttpResponse {
    HttpResponse::Ok().json(CreateResponseDto { id, message: message.into() })
}

///
/// Users, with their last login and whether they are locked out. With `filter=workers`, only the
/// users not yet linked to a worker. Needs MANAGE_USERS.
///
#[utoipa::path(
    get,
    tag = "Users",
    path = "/api/users",
    params(("filter" = Option<String>, Query, description = "`workers`: only users without a worker record")),
    responses((status = 200, body = Vec<UserAccount>), (status = 403, description = "The caller may not manage users")),
)]
#[get("/users")]
pub async fn get_users(
    web::Query(query): web::Query<std::collections::HashMap<String, String>>,
    auth_user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    caller(&auth_user)?;
    let lockout = app.get_setting_as_i64_or_default(0, "login_lockout_min", 15);
    let without_workers = query.get("filter").is_some_and(|f| f == "workers");
    let users = find_accounts(&app.pool, lockout, without_workers).await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(users))
}

///
/// Add a user with a role and a first password. Needs MANAGE_USERS.
///
#[utoipa::path(
    post,
    tag = "Users",
    path = "/api/users",
    request_body = NewUserDto,
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 400, description = "Missing or bad details, an unknown role or a short password"),
        (status = 403, description = "The caller may not manage users"),
        (status = 409, description = "The username or email is taken"),
    ),
)]
#[post("/users")]
pub async fn post_user(web::Json(body): web::Json<NewUserDto>, auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let by = caller(&auth_user)?;
    let id = create_user(&body, by, &app.pool).await?;
    Ok(done(id, format!("Added {}", body.username.trim())))
}

///
/// Change a user's name and email. Needs MANAGE_USERS.
///
#[utoipa::path(
    put,
    tag = "Users",
    path = "/api/users/{id}",
    params(("id" = i64, Path, description = "Id of the user")),
    request_body = UserDetailsDto,
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 400, description = "A blank name or a bad email address"),
        (status = 403, description = "The caller may not manage users"),
        (status = 404, description = "No such user"),
        (status = 409, description = "Another user has that email address"),
    ),
)]
#[put("/users/{id}")]
pub async fn put_user(path: web::Path<i64>, web::Json(body): web::Json<UserDetailsDto>, auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let by = caller(&auth_user)?;
    let id = path.into_inner();
    update_details(id, &body, by, &app.pool).await?;
    Ok(done(id, "Saved"))
}

///
/// Disable or enable a user. A disabled user can't log in, and their tokens and API keys stop
/// working. Nobody can disable their own account. Needs MANAGE_USERS.
///
#[utoipa::path(
    put,
    tag = "Users",
    path = "/api/users/{id}/active",
    params(("id" = i64, Path, description = "Id of the user")),
    request_body = UserActiveDto,
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 400, description = "The caller's own account"),
        (status = 403, description = "The caller may not manage users"),
        (status = 404, description = "No such user"),
    ),
)]
#[put("/users/{id}/active")]
pub async fn put_user_active(path: web::Path<i64>, web::Json(body): web::Json<UserActiveDto>, auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let by = caller(&auth_user)?;
    let id = path.into_inner();
    set_active(id, body.active, by, &app.pool).await?;
    log::info!("User {by} {} user {id}", if body.active { "enabled" } else { "disabled" });
    Ok(done(id, if body.active { "Enabled" } else { "Disabled" }))
}

///
/// Set a new password for a user (one who forgot theirs). Needs MANAGE_USERS.
///
#[utoipa::path(
    put,
    tag = "Users",
    path = "/api/users/{id}/password",
    params(("id" = i64, Path, description = "Id of the user")),
    request_body = PasswordResetDto,
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 400, description = "The password is too short"),
        (status = 403, description = "The caller may not manage users"),
        (status = 404, description = "No such user"),
    ),
)]
#[put("/users/{id}/password")]
pub async fn put_user_password(path: web::Path<i64>, web::Json(body): web::Json<PasswordResetDto>, auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let by = caller(&auth_user)?;
    let id = path.into_inner();
    require_user(&app.pool, id).await?;
    check_password(&body.password)?;
    query("UPDATE users SET password = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(hash_secret(&body.password))
        .bind(by)
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(FlowError::from)?;
    events::record(&app, Some(id), events::PASSWORD_RESET, false, None).await.map_err(FlowError::from)?;
    super::sessions::revoke_user_now(&app.pool, id, super::sessions::reason::PASSWORD_CHANGED).await.map_err(FlowError::from)?;
    log::info!("User {by} set a new password for user {id}");
    Ok(done(id, "Password set"))
}

///
/// Lift a lockout after too many failed logins, so the user can try again at once. Needs MANAGE_USERS.
///
#[utoipa::path(
    post,
    tag = "Users",
    path = "/api/users/{id}/unlock",
    params(("id" = i64, Path, description = "Id of the user")),
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 403, description = "The caller may not manage users"),
        (status = 404, description = "No such user"),
    ),
)]
#[post("/users/{id}/unlock")]
pub async fn post_user_unlock(path: web::Path<i64>, auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let by = caller(&auth_user)?;
    let id = path.into_inner();
    require_user(&app.pool, id).await?;
    events::record(&app, Some(id), events::ACCOUNT_UNLOCKED, false, None).await.map_err(FlowError::from)?;
    log::info!("User {by} unlocked user {id}");
    Ok(done(id, "Unlocked"))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_users)
        .service(post_user)
        .service(put_user)
        .service(put_user_active)
        .service(put_user_password)
        .service(post_user_unlock);
}
