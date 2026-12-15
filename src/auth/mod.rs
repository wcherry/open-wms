pub mod dto;
pub mod events;
pub mod jwt_auth;
pub mod service;
pub mod domain;
pub mod rbac;
pub mod api_keys;

use std::collections::HashMap;
use log::{info, warn};

use actix_web::{
    cookie::{time::Duration as ActixWebDuration, Cookie, SameSite},
    delete, get, post, put, web, Error, HttpResponse,
};

use chrono::{prelude::*, Duration};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde_json::json;

use actix_web::ResponseError;
use crate::{common::{AppState, ServiceError}, auth::{service::create_user, jwt_auth::AuthenticatedUser}};
use domain::User;
use dto::{LoginRequestDto, LoginResponseDto, TokenClaims, CreatePinLoginRequestDto};
use service::{find_user, find_user_by_badge, find_user_by_username, verify_secret};

/// The same answer for an unknown user and a wrong password, so logins don't reveal which
/// usernames exist.
fn invalid_credentials(message: &str) -> HttpResponse {
    ServiceError::BadRequest(message.to_string()).error_response()
}

fn too_many_attempts() -> HttpResponse {
    ServiceError::TooManyRequests("Too many failed attempts. Try again later.".to_string()).error_response()
}

fn internal(err: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(err.to_string()).into()
}

/// The login cookie: not readable from JavaScript, sent only over HTTPS unless
/// `COOKIE_SECURE=false`, and not sent on cross-site subrequests.
fn token_cookie<'a>(value: String, max_age: ActixWebDuration, app_state: &AppState) -> Cookie<'a> {
    Cookie::build("token", value)
        .path("/")
        .max_age(max_age)
        .http_only(true)
        .secure(app_state.config.cookie_secure)
        .same_site(SameSite::Lax)
        .finish()
}

/// Issues a token for the user: as the `token` cookie (for the web app) and in the body
/// (for the mobile app and other API clients, which send it as a bearer token).
pub(crate) async fn login_response(mut user: User, app_state: &AppState) -> Result<HttpResponse, Error> {
    let config = &app_state.config;
    let now = Utc::now();
    let claims = TokenClaims {
        sub: user.id.to_string(),
        role: user.role.clone(),
        tenant_id: app_state.tenant.clone(),
        iat: now.timestamp() as usize,
        exp: (now + Duration::minutes(config.jwt_expires_in_min)).timestamp() as usize,
    };
    let key = EncodingKey::from_secret(config.jwt_secret.as_ref()).map_err(internal)?;
    let token = encode(&Header::default(), &claims, &key).map_err(internal)?;

    let cookie = token_cookie(token.clone(), ActixWebDuration::minutes(config.jwt_maxage_min), app_state);
    user.password = None;
    info!("User {} logged in to tenant {}", user.username, app_state.tenant);
    let caller = AuthenticatedUser { user_id: user.id, role: user.role.clone(), api_key_id: None };
    let permissions = rbac::effective_permissions(&caller, &app_state.pool).await?;
    Ok(HttpResponse::Ok().cookie(cookie).json(LoginResponseDto {
        status: String::from("success"),
        token,
        user,
        permissions,
        tenant: app_state.tenant.clone(),
    }))
}

///
/// Registers a new user. Admin only.
///
#[utoipa::path(
    post,
    tag = "Authentication",
    path = "/api/register",
    request_body = dto::RegisterUserDto,
    responses(
        (status = 200, description = "Successfully registered a new user "),
        (status = 403, description = "The caller is not an admin"),
    )
)]
#[post("/register")]
pub async fn register_user_handler(
    body: web::Json<dto::RegisterUserDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&user, crate::auth::rbac::Permission::ManageUsers)?;
    let mut conn = app_state
        .pool
        .acquire().await
        .map_err(|err| ServiceError::NotFound(err.to_string()))?;

    let user_result = find_user(&mut conn, body.username.to_owned()).await;

    if user_result.is_ok() {
        return Err(ServiceError::Conflict("User with that username already exists".to_string()).into());
    }

    let _user = 
        create_user(
            &mut conn,
            body.username.to_owned(),
            body.first_name.to_owned(),
            body.last_name.to_owned(),  
            body.email.to_owned(),
            body.password.to_owned(),
            user.user_id,
        )
    .await
    .map_err(|err| ServiceError::NotFound(err.to_string()))?;
    Ok(HttpResponse::Ok().finish())
}

///
///  Login a user with username and password
///
#[utoipa::path(
    post,
    tag = "Authentication",
    path = "/api/login",
    request_body = LoginRequestDto,
    responses(
        (status = 200, description = "Successfully logged in", body = [LoginResponseDto]),
        (status = 400, description = "Invalid username or password"),
        (status = 429, description = "Locked out after too many failed attempts"),
    )
)]
#[post("/login")]
async fn login_user_handler(
    app_state: web::Data<AppState>,
    web::Json(body): web::Json<LoginRequestDto>,
) -> Result<HttpResponse, Error> {
    let user = find_user_by_username(&app_state.pool, &body.username).await.map_err(internal)?;

    if let Some(user) = &user {
        if events::is_locked_out(&app_state, user.id).await.map_err(internal)? {
            warn!("Login refused: user {} is locked out", user.id);
            return Ok(too_many_attempts());
        }
    }

    let hash = user.as_ref().and_then(|u| u.password.as_deref());
    if !verify_secret(&body.password, hash) {
        events::record_failure(&app_state, user.as_ref().map(|u| u.id), false, None).await.map_err(internal)?;
        return Ok(invalid_credentials("Invalid username or password"));
    }

    let user = user.expect("verified a password, so the user exists");
    events::record(&app_state, Some(user.id), events::LOGIN, false, None).await.map_err(internal)?;
    login_response(user, &app_state).await
}

///
///  Login a user with a badge and PIN (mobile)
///
#[utoipa::path(
    post,
    tag = "Authentication",
    path = "/api/pin/login",
    request_body = CreatePinLoginRequestDto,
    responses(
        (status = 200, description = "Successfully logged in user ", body = [LoginResponseDto]),
        (status = 400, description = "Invalid badge or PIN"),
        (status = 429, description = "Too many failed attempts for this user or device"),
    )
)]
#[post("/pin/login")]
async fn pin_login_handler(
    app_state: web::Data<AppState>,
    web::Json(body): web::Json<CreatePinLoginRequestDto>,
) -> Result<HttpResponse, Error> {
    let device = body.device_id.as_str();
    if events::is_device_rate_limited(&app_state, device).await.map_err(internal)? {
        warn!("Badge login refused: device {device} has too many failed attempts");
        return Ok(too_many_attempts());
    }

    let found = find_user_by_badge(&app_state.pool, &body.badge_code, device).await.map_err(internal)?;
    if let Some((user, _)) = &found {
        if events::is_locked_out(&app_state, user.id).await.map_err(internal)? {
            warn!("Badge login refused: user {} is locked out", user.id);
            return Ok(too_many_attempts());
        }
    }

    let pin_hash = found.as_ref().and_then(|(_, hash)| hash.as_deref());
    if !verify_secret(&body.badge_pin, pin_hash) {
        let user_id = found.as_ref().map(|(user, _)| user.id);
        events::record_failure(&app_state, user_id, true, Some(device)).await.map_err(internal)?;
        return Ok(invalid_credentials("Invalid badge or PIN"));
    }

    let (user, _) = found.expect("verified a PIN, so the badge exists");
    events::record(&app_state, Some(user.id), events::LOGIN, true, Some(device)).await.map_err(internal)?;
    login_response(user, &app_state).await
}

///
/// Log out: clears the login cookie.
///
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/logout",
    responses(
        (status = 200, description = "Logged out; the token cookie is cleared"),
        (status = 401, description = "Not logged in"),
    )
)]
#[get("/logout")]
async fn logout_handler(_: jwt_auth::AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let cookie = token_cookie(String::new(), ActixWebDuration::ZERO, &app_state);
    Ok(HttpResponse::Ok()
        .cookie(cookie)
        .json(json!({"status": "success"})))
}

///
/// List users. Admin only.
///
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/users",
    responses(
        (status = 200, description = "Successfully returned users"),
        (status = 403, description = "The caller is not an admin"),
    )
)]
#[get("/users")]
async fn get_all_users(auth_user: jwt_auth::AuthenticatedUser, web::Query(query): web::Query<HashMap<String, String>>, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth_user, crate::auth::rbac::Permission::ManageUsers)?;
    let mut filter = query.get("filter").unwrap_or(&String::from("none")).to_string();
    let users =service::find_all_users(&mut filter, &app.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().json(users))
}


///
/// The caller: their user record, permissions and tenant.
///
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/me",
    responses((status = 200, body = dto::MeDto), (status = 401, description = "Not logged in")),
)]
#[get("/me")]
pub async fn get_me(auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(me(&auth_user, &app).await?))
}

/// The caller's profile, permissions and tenant.
async fn me(auth_user: &AuthenticatedUser, app: &AppState) -> Result<dto::MeDto, Error> {
    let mut user = service::find_user_by_id(auth_user.user_id, &app.pool)
        .await
        .map_err(internal)?
        .ok_or_else(|| ServiceError::NotFound(format!("User {}", auth_user.user_id)))?;
    user.password = None;
    if auth_user.api_key_id.is_some() {
        user.role = auth_user.role.clone();
    }
    let permissions = rbac::effective_permissions(auth_user, &app.pool).await?;
    let is_worker = rbac::is_worker(auth_user, &app.pool).await?;
    Ok(dto::MeDto { user, permissions, tenant: app.tenant.clone(), is_worker })
}

/// The shortest password `PUT /api/me/password` accepts.
pub const MIN_PASSWORD_LENGTH: usize = 8;

/// Refuses an API key: it acts for the admin who made it, and must not change their account.
fn require_own_login(auth_user: &AuthenticatedUser) -> Result<(), Error> {
    if auth_user.api_key_id.is_some() {
        return Err(ServiceError::Forbidden("An API key can't change an account".to_string()).into());
    }
    Ok(())
}

///
/// Change the caller's own name and email.
///
#[utoipa::path(
    put,
    tag = "Authentication",
    path = "/api/me",
    request_body = dto::ProfileUpdateDto,
    responses(
        (status = 200, body = dto::MeDto),
        (status = 400, description = "A blank name or a bad email address"),
        (status = 401, description = "Not logged in"),
        (status = 403, description = "The caller is an API key"),
        (status = 409, description = "Another user has that email address"),
    ),
)]
#[put("/me")]
pub async fn put_me(
    web::Json(body): web::Json<dto::ProfileUpdateDto>,
    auth_user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require_own_login(&auth_user)?;
    let first_name = body.first_name.trim();
    let last_name = body.last_name.trim();
    let email = body.email_address.trim();
    if first_name.is_empty() || last_name.is_empty() {
        return Err(ServiceError::BadRequest("First and last name are required".to_string()).into());
    }
    let valid_email = email.split_once('@').is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.') && !email.contains(char::is_whitespace));
    if !valid_email {
        return Err(ServiceError::BadRequest(format!("{email} is not an email address")).into());
    }
    let taken: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE lower(email_address) = lower(?) AND id <> ?")
        .bind(email)
        .bind(auth_user.user_id)
        .fetch_optional(&app.pool)
        .await
        .map_err(internal)?;
    if taken.is_some() {
        return Err(ServiceError::Conflict("Another user has that email address".to_string()).into());
    }
    let changed = sqlx::query(
        "UPDATE users SET first_name = ?, last_name = ?, email_address = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active",
    )
    .bind(first_name)
    .bind(last_name)
    .bind(email)
    .bind(auth_user.user_id)
    .bind(auth_user.user_id)
    .execute(&app.pool)
    .await
    .map_err(internal)?
    .rows_affected();
    if changed == 0 {
        return Err(ServiceError::NotFound(format!("User {}", auth_user.user_id)).into());
    }
    Ok(HttpResponse::Ok().json(me(&auth_user, &app).await?))
}

///
/// Change the caller's own password. A wrong current password counts as a failed login.
///
#[utoipa::path(
    put,
    tag = "Authentication",
    path = "/api/me/password",
    request_body = dto::PasswordChangeDto,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto),
        (status = 400, description = "Wrong current password, or the new one is too short or the same"),
        (status = 401, description = "Not logged in"),
        (status = 403, description = "The caller is an API key"),
        (status = 429, description = "Locked out after too many failed attempts"),
    ),
)]
#[put("/me/password")]
pub async fn put_my_password(
    web::Json(body): web::Json<dto::PasswordChangeDto>,
    auth_user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require_own_login(&auth_user)?;
    let id = auth_user.user_id;
    if events::is_locked_out(&app, id).await.map_err(internal)? {
        return Ok(too_many_attempts());
    }
    let user = service::find_user_by_id(id, &app.pool)
        .await
        .map_err(internal)?
        .ok_or_else(|| ServiceError::NotFound(format!("User {id}")))?;
    if !verify_secret(&body.current_password, user.password.as_deref()) {
        events::record_failure(&app, Some(id), false, None).await.map_err(internal)?;
        return Err(ServiceError::BadRequest("The current password is wrong".to_string()).into());
    }
    if body.new_password.chars().count() < MIN_PASSWORD_LENGTH {
        return Err(ServiceError::BadRequest(format!("The new password needs at least {MIN_PASSWORD_LENGTH} characters")).into());
    }
    if body.new_password == body.current_password {
        return Err(ServiceError::BadRequest("The new password is the same as the current one".to_string()).into());
    }
    sqlx::query("UPDATE users SET password = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(service::hash_secret(&body.new_password))
        .bind(id)
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(internal)?;
    events::record(&app, Some(id), events::PASSWORD_CHANGE, false, None).await.map_err(internal)?;
    info!("User {id} changed their password");
    Ok(HttpResponse::Ok().json(crate::dto::CreateResponseDto { id, message: "Password changed".to_string() }))
}

///
/// The roles and their permissions.
///
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/roles",
    responses((status = 200, body = Vec<rbac::RoleInfo>)),
)]
#[get("/roles")]
pub async fn get_roles(_user: AuthenticatedUser) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(rbac::role_infos()))
}

///
/// Change a user's role. Needs MANAGE_USERS; nobody can change their own role.
///
#[utoipa::path(
    put,
    tag = "Authentication",
    path = "/api/users/{id}/role",
    params(("id" = i64, Path, description = "Id of the user")),
    request_body = dto::RoleChangeDto,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto),
        (status = 400, description = "Unknown role, or the caller's own account"),
        (status = 403, description = "The caller may not manage users"),
        (status = 404, description = "No such user"),
    ),
)]
#[put("/users/{id}/role")]
pub async fn put_user_role(
    path: web::Path<i64>,
    web::Json(body): web::Json<dto::RoleChangeDto>,
    auth_user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    rbac::require(&auth_user, rbac::Permission::ManageUsers)?;
    let id = path.into_inner();
    let role = body.role.trim().to_lowercase();
    if !rbac::is_role(&role) {
        return Err(ServiceError::BadRequest(format!("Unknown role {role}")).into());
    }
    if id == auth_user.user_id {
        return Err(ServiceError::BadRequest("You can't change your own role".to_string()).into());
    }
    let changed = sqlx::query("UPDATE users SET role = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active")
        .bind(&role)
        .bind(auth_user.user_id)
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(internal)?
        .rows_affected();
    if changed == 0 {
        return Err(ServiceError::NotFound(format!("User {id}")).into());
    }
    Ok(HttpResponse::Ok().json(crate::dto::CreateResponseDto { id, message: format!("Role set to {role}; it applies from the user's next login") }))
}

///
/// API keys. Needs MANAGE_INTEGRATIONS.
///
#[utoipa::path(
    get,
    tag = "Integrations",
    path = "/api/api-keys",
    responses((status = 200, body = Vec<api_keys::ApiKey>), (status = 403, description = "The caller may not manage integrations")),
)]
#[get("/api-keys")]
pub async fn get_api_keys(auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&auth_user, rbac::Permission::ManageIntegrations)?;
    Ok(HttpResponse::Ok().json(api_keys::find_keys(&app.pool).await.map_err(internal)?))
}

///
/// Create an API key. The key is in the answer and is never shown again.
///
#[utoipa::path(
    post,
    tag = "Integrations",
    path = "/api/api-keys",
    request_body = api_keys::ApiKeyDto,
    responses(
        (status = 200, body = api_keys::CreatedApiKey),
        (status = 400, description = "Bad name or role (admin can't be given to a key)"),
        (status = 403, description = "The caller may not manage integrations"),
    ),
)]
#[post("/api-keys")]
pub async fn post_api_key(web::Json(body): web::Json<api_keys::ApiKeyDto>, auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&auth_user, rbac::Permission::ManageIntegrations)?;
    Ok(HttpResponse::Ok().json(api_keys::create_key(&body, &auth_user, &app.pool).await?))
}

///
/// Revoke an API key.
///
#[utoipa::path(
    delete,
    tag = "Integrations",
    path = "/api/api-keys/{id}",
    params(("id" = i64, Path, description = "Id of the key")),
    responses((status = 200, body = crate::dto::CreateResponseDto), (status = 404, description = "No such key")),
)]
#[delete("/api-keys/{id}")]
pub async fn delete_api_key(path: web::Path<i64>, auth_user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&auth_user, rbac::Permission::ManageIntegrations)?;
    let id = path.into_inner();
    api_keys::revoke_key(id, &auth_user, &app.pool).await?;
    Ok(HttpResponse::Ok().json(crate::dto::CreateResponseDto { id, message: "Revoked".to_string() }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf
        .service(get_me)
        .service(put_me)
        .service(put_my_password)
        .service(get_roles)
        .service(put_user_role)
        .service(get_api_keys)
        .service(post_api_key)
        .service(delete_api_key)
        .service(register_user_handler)
        .service(login_user_handler)
        .service(pin_login_handler)
        .service(get_all_users)
        .service(logout_handler);
}
