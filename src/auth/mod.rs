pub mod dto;
pub mod events;
pub mod jwt_auth;
pub mod service;
pub mod domain;

use std::collections::HashMap;
use log::{info, warn};

use actix_web::{
    cookie::{time::Duration as ActixWebDuration, Cookie, SameSite},
    get, post, web, Error, HttpResponse,
};

use chrono::{prelude::*, Duration};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde_json::json;

use crate::{common::{has_admin_role, AppState, ServiceError}, auth::{service::create_user, jwt_auth::AuthenticatedUser}};
use domain::User;
use dto::{LoginRequestDto, LoginResponseDto, TokenClaims, CreatePinLoginRequestDto};
use service::{find_user, find_user_by_badge, find_user_by_username, verify_secret};

/// The same answer for an unknown user and a wrong password, so logins don't reveal which
/// usernames exist.
fn invalid_credentials(message: &str) -> HttpResponse {
    HttpResponse::BadRequest().json(json!({"status": "fail", "message": message}))
}

fn too_many_attempts() -> HttpResponse {
    HttpResponse::TooManyRequests()
        .json(json!({"status": "fail", "message": "Too many failed attempts. Try again later."}))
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
fn login_response(mut user: User, app_state: &AppState) -> Result<HttpResponse, Error> {
    let config = &app_state.config;
    let now = Utc::now();
    let claims = TokenClaims {
        sub: user.id.to_string(),
        role: user.role.clone(),
        tenant_id: String::from("0"),
        iat: now.timestamp() as usize,
        exp: (now + Duration::minutes(config.jwt_expires_in_min)).timestamp() as usize,
    };
    let key = EncodingKey::from_secret(config.jwt_secret.as_ref()).map_err(internal)?;
    let token = encode(&Header::default(), &claims, &key).map_err(internal)?;

    let cookie = token_cookie(token.clone(), ActixWebDuration::minutes(config.jwt_maxage_min), app_state);
    user.password = None;
    info!("User {} logged in", user.username);
    Ok(HttpResponse::Ok().cookie(cookie).json(LoginResponseDto {
        status: String::from("success"),
        token,
        user,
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
    has_admin_role(&user)?;
    let mut conn = app_state
        .pool
        .acquire().await
        .map_err(|err| ServiceError::NotFound(err.to_string()))?;

    let user_result = find_user(&mut conn, body.username.to_owned()).await;

    if user_result.is_ok() {
        return Ok(HttpResponse::Conflict().json(
            serde_json::json!({"status": "fail","message": "User with that username already exists"}),
        ));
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
    login_response(user, &app_state)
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
    login_response(user, &app_state)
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
    has_admin_role(&auth_user)?;
    let mut filter = query.get("filter").unwrap_or(&String::from("none")).to_string();
    let users =service::find_all_users(&mut filter, &app.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().json(users))
}


pub fn configure(conf: &mut web::ServiceConfig) {
    conf
        .service(register_user_handler)
        .service(login_user_handler)
        .service(pin_login_handler)
        .service(get_all_users)
        .service(logout_handler);
}
