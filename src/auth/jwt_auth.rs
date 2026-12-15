use std::future::Future;
use std::pin::Pin;

use super::dto::TokenClaims;
use crate::common::{AppState, ServiceError};
use actix_web::{dev::Payload, Error as ActixWebError};
use actix_web::{http, web, FromRequest, HttpMessage, HttpRequest};
use jsonwebtoken::{decode, DecodingKey, Validation};

/// The caller: a logged-in user (token cookie or bearer token), or an integration using an API
/// key (`X-Api-Key`), which acts with the key's role on behalf of the admin who created it.
#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: i64,
    pub role: String,
    /// Set when the caller is an API key (design.md §15.5).
    pub api_key_id: Option<i64>,
}

pub const API_KEY_HEADER: &str = "x-api-key";

fn unauthorized(message: &str) -> ActixWebError {
    ServiceError::Unauthorized(message.to_string()).into()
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
    type Future = Pin<Box<dyn Future<Output = Result<Self, Self::Error>>>>;
    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let state = req.app_data::<web::Data<AppState>>().cloned();
        let token = token_from_request(req);
        let api_key = req.headers().get(API_KEY_HEADER).and_then(|v| v.to_str().ok()).map(|v| v.trim().to_string());
        let req = req.clone();
        Box::pin(async move {
            let state = state.ok_or_else(|| actix_web::error::ErrorInternalServerError("application state is missing"))?;
            let user = match (token, api_key) {
                (Some(token), _) => {
                    let user = from_token(&token, &state)?;
                    // A user disabled since the token was issued is logged out at once.
                    let active: Option<bool> = sqlx::query_scalar("SELECT active FROM users WHERE id = ?")
                        .bind(user.user_id)
                        .fetch_optional(&state.pool)
                        .await
                        .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
                    if active != Some(true) {
                        return Err(unauthorized("Your account is disabled"));
                    }
                    user
                }
                (None, Some(key)) => super::api_keys::authenticate(&key, &state.pool)
                    .await
                    .map_err(|e| ServiceError::InternalServerError(e.to_string()))?
                    .ok_or_else(|| unauthorized("Invalid API key"))?,
                (None, None) => return Err(unauthorized("You are not logged in, please provide token")),
            };
            req.extensions_mut().insert::<i64>(user.user_id);
            Ok(user)
        })
    }
}

fn from_token(token: &str, state: &AppState) -> Result<AuthenticatedUser, ActixWebError> {
    let key = DecodingKey::from_secret(state.config.jwt_secret.as_ref())
        .map_err(|_| actix_web::error::ErrorInternalServerError("invalid JWT secret"))?;
    let claims = decode::<TokenClaims>(token, &key, &Validation::default()).map_err(|_| unauthorized("Invalid token"))?.claims;
    // A token is only good for the tenant that issued it.
    if crate::tenancy::normalize(&claims.tenant_id) != state.tenant {
        return Err(unauthorized("Invalid token"));
    }
    let user_id = claims.sub.parse::<i64>().map_err(|_| unauthorized("Invalid token"))?;
    Ok(AuthenticatedUser { user_id, role: claims.role, api_key_id: None })
}
