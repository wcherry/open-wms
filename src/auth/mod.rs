pub mod dto;
pub mod jwt_auth;
pub mod service;
pub mod domain;

use std::collections::HashMap;
use log::info;

use actix_web::{
    cookie::{time::Duration as ActixWebDuration, Cookie},
    get, post, web, Error, HttpResponse,
};

use argon2::{
    password_hash::{phc::PasswordHash, PasswordVerifier},
    Argon2,
};
use chrono::{prelude::*, Duration};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde_json::json;

// use dto::RegisterUserDto;

use crate::{common::{AppState, ServiceError}, auth::{service::create_user, jwt_auth::AuthenticatedUser}};
use crate::auth::service::find_user_by_badge;
use dto::{LoginRequestDto, LoginResponseDto, TokenClaims, CreatePinLoginRequestDto};
use service::find_user;

const LOGIN_EXPIRE_TIME_MINS: i64 = 12 * 60; // 12 Hours

///
/// Registers a new user
///
/// Creates a default page and block for the user
///
#[utoipa::path(
    post,
    tag = "Authentication",
    path = "/api/register",
    request_body = dto::RegisterUserDto,
    responses(
        (status = 200, description = "Successfully registered a new user ")
    )
)]
#[post("/register")]
pub async fn register_user_handler(
    body: web::Json<dto::RegisterUserDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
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
///  Login a user
///
#[utoipa::path(
    post,
    tag = "Authentication",
    path = "/api/login",
    request_body = LoginRequestDto,
    responses(
        (status = 200, description = "Successfully registered a new user ", body = [LoginResponseDto])
    )
)]
#[post("/login")]
async fn login_user_handler(
    app_state: web::Data<AppState>,
    web::Json(body): web::Json<LoginRequestDto>,
) -> Result<HttpResponse, Error> {
    let mut conn = app_state
    .pool
    .acquire().await
    .map_err(|err| ServiceError::NotFound(err.to_string()))?;

    let secret = app_state.config.jwt_secret.clone();
    let mut user = find_user(&mut conn, body.username)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    let password = &user.password.unwrap();
    let parsed_hash = PasswordHash::new(password).unwrap();
    let is_valid = Argon2::default()
        .verify_password(body.password.as_bytes(), &parsed_hash)
        .map_or(false, |_| true);

    if !is_valid {
        return Ok(HttpResponse::BadRequest()
            .json(json!({"status": "fail", "message": "Invalid email or password"})));
    }

    let now = Utc::now();
    let iat = now.timestamp() as usize;
    let exp = (now + Duration::minutes(LOGIN_EXPIRE_TIME_MINS)).timestamp() as usize;
    let claims: TokenClaims = TokenClaims {
        sub: user.id.to_string(),
        role: user.role.clone(),
        tenant_id: String::from("0"),
        exp,
        iat,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_ref()).expect("invalid JWT secret"),
    )
    .unwrap();

    let cookie = Cookie::build("token", token.to_owned())
        .path("/")
        .max_age(ActixWebDuration::new(24 * 60 * 60, 0))
        // .http_only(true)
        .finish();
    user.password = None;

    Ok(HttpResponse::Ok().cookie(cookie).json(LoginResponseDto {
        status: String::from("success"),
        token,
        user,
    }))
}

///
///  Login a user
///
#[utoipa::path(
    post,
    tag = "Authentication",
    path = "/api/pin/login",
    request_body = CreatePinLoginRequestDto,
    responses(
        (status = 200, description = "Successfully logged in user ", body = [LoginResponseDto])
    )
)]
#[post("/pin/login")]
async fn pin_login_handler(
    app: web::Data<AppState>,
    web::Json(body): web::Json<CreatePinLoginRequestDto>,
) -> Result<HttpResponse, Error> {
    let secret = app.config.jwt_secret.clone();

    log::info!("Pin Login Request: {:?}", body);

    let mut user = find_user_by_badge(&app.pool, body.badge_code, body.badge_pin, body.device_id)
        .await
        .map_err(|err| ServiceError::BadRequest(format!("Invalid User Credentials - {err}").to_string()))?;

    let now = Utc::now();
    let iat = now.timestamp() as usize;
    let exp = (now + Duration::minutes(LOGIN_EXPIRE_TIME_MINS)).timestamp() as usize;
    let claims: TokenClaims = TokenClaims {
        sub: user.id.to_string(),
        role: user.role.clone(),
        tenant_id: String::from("0"),
        exp,
        iat,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_ref()).expect("invalid JWT secret"),
    )
    .unwrap();

    let cookie = Cookie::build("token", token.to_owned())
        .path("/")
        .max_age(ActixWebDuration::new(24 * 60 * 60, 0))
        // .http_only(true)
        .finish();
    user.password = None;

    info!("User {} logged in", user.username);

    Ok(HttpResponse::Ok().cookie(cookie).json(LoginResponseDto {
        status: String::from("success"),
        token,
        user,
    }))
}



///
/// Logout a user
///
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/logout",    
    responses(
        (status = 200, description = "Successfully logged out the current user ")
    )
)]
#[get("/logout")]
async fn logout_handler(_: jwt_auth::AuthenticatedUser) -> Result<HttpResponse, Error> {
    let cookie = Cookie::build("token", "")
        .path("/")
        .max_age(ActixWebDuration::new(-1, 0))
        .http_only(true)
        .finish();

    Ok(HttpResponse::Ok()
        .cookie(cookie)
        .json(json!({"status": "success"})))
}

///
/// Logout a user
///
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/logout",    
    responses(
        (status = 200, description = "Successfully logged out the current user ")
    )
)]
#[get("/users")]
async fn get_all_users(auth_user: jwt_auth::AuthenticatedUser, web::Query(query): web::Query<HashMap<String, String>>, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    if auth_user.role != "admin" {
        return Ok(HttpResponse::Unauthorized().json(json!({"status": "fail", "message": "Unauthorized"})));
    }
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
