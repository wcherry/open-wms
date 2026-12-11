use core::fmt;
use std::future::{ready, Ready};

use super::dto::TokenClaims;
use crate::common::AppState;
use actix_web::error::ErrorUnauthorized;
use actix_web::{dev::Payload, Error as ActixWebError};
use actix_web::{http, web, FromRequest, HttpMessage, HttpRequest};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::Serialize;

#[derive(Debug, Serialize)]
struct ErrorResponse {
    status: String,
    message: String,
}

impl fmt::Display for ErrorResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", serde_json::to_string(&self).unwrap())
    }
}

pub struct AuthenticatedUser {
    pub user_id: i64,
    pub role: String,
}

fn unauthorized(message: &str) -> ActixWebError {
    ErrorUnauthorized(ErrorResponse {
        status: "fail".to_string(),
        message: message.to_string(),
    })
}

/// The token from the `token` cookie, or from an `Authorization: Bearer <token>` header.
/// A malformed header counts as no token.
fn token_from_request(req: &HttpRequest) -> Option<String> {
    if let Some(cookie) = req.cookie("token").filter(|c| !c.value().is_empty()) {
        return Some(cookie.value().to_string());
    }
    let header = req.headers().get(http::header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.trim().split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then(|| token.to_string())
}

impl FromRequest for AuthenticatedUser {
    type Error = ActixWebError;
    type Future = Ready<Result<Self, Self::Error>>;
    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        ready(authenticate(req))
    }
}

fn authenticate(req: &HttpRequest) -> Result<AuthenticatedUser, ActixWebError> {
    let data = req
        .app_data::<web::Data<AppState>>()
        .ok_or_else(|| actix_web::error::ErrorInternalServerError("application state is missing"))?;

    let token = token_from_request(req).ok_or_else(|| unauthorized("You are not logged in, please provide token"))?;

    let key = DecodingKey::from_secret(data.config.jwt_secret.as_ref())
        .map_err(|_| actix_web::error::ErrorInternalServerError("invalid JWT secret"))?;
    let claims = decode::<TokenClaims>(&token, &key, &Validation::default())
        .map_err(|_| unauthorized("Invalid token"))?
        .claims;
    let user_id = claims.sub.parse::<i64>().map_err(|_| unauthorized("Invalid token"))?;

    req.extensions_mut().insert::<i64>(user_id);
    Ok(AuthenticatedUser {
        user_id,
        role: claims.role,
    })
}
