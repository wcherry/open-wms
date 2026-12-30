use std::future::Future;
use std::pin::Pin;

use super::dto::TokenClaims;
use super::rbac::{CARRIER, REPORTING};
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
                    let mut user = from_token(&token, &state)?;
                    // A user disabled since the token was issued is logged out at once; so is a
                    // carrier user whose company is no longer an active carrier.
                    let found: Option<(bool, String, Option<bool>)> = sqlx::query_as(
                        "SELECT u.active, u.role, (SELECT c.active AND c.is_carrier FROM companies c WHERE c.id = u.company_id) FROM users u WHERE u.id = ?",
                    )
                    .bind(user.user_id)
                    .fetch_optional(&state.pool)
                    .await
                    .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
                    let Some((active, role, company_ok)) = found else { return Err(unauthorized("Your account is disabled")) };
                    if !active {
                        return Err(unauthorized("Your account is disabled"));
                    }
                    // A carrier in the token or in the database is a carrier (the safe side while
                    // a role change waits for the next login).
                    if role == CARRIER || user.role == CARRIER {
                        if company_ok != Some(true) {
                            return Err(unauthorized("Your company's access has ended"));
                        }
                        user.role = CARRIER.to_string();
                    }
                    user
                }
                (None, Some(key)) => super::api_keys::authenticate(&key, &state.pool)
                    .await
                    .map_err(|e| ServiceError::InternalServerError(e.to_string()))?
                    .ok_or_else(|| unauthorized("Invalid API key"))?,
                (None, None) => return Err(unauthorized("You are not logged in, please provide token")),
            };
            if user.role == CARRIER && !carrier_may_call(req.path()) {
                log::info!("Carrier user {} refused {}", user.user_id, req.path());
                return Err(ServiceError::Forbidden("Carrier accounts may only use the carrier portal".to_string()).into());
            }
            if user.role == REPORTING && !reporting_may_call(req.path()) {
                log::info!("Reporting key {:?} refused {}", user.api_key_id, req.path());
                return Err(ServiceError::Forbidden("A reporting key may only read /api/reporting".to_string()).into());
            }
            req.extensions_mut().insert::<i64>(user.user_id);
            Ok(user)
        })
    }
}

/// The only paths a carrier user may call (design.md §19.1): the carrier portal, and their own
/// sign-in details. Everything else is refused here, before any handler runs, so a staff
/// endpoint that only asks for a signed-in user can't leak to them.
pub fn carrier_may_call(path: &str) -> bool {
    path.starts_with("/api/carrier/") || matches!(path, "/api/me" | "/api/me/password" | "/api/logout")
}

/// The only paths a reporting key may call (design.md §22.3).
pub fn reporting_may_call(path: &str) -> bool {
    path == "/api/reporting" || path.starts_with("/api/reporting/")
}

fn from_token(token: &str, state: &AppState) -> Result<AuthenticatedUser, ActixWebError> {
    let key = DecodingKey::from_secret(state.config.jwt_secret.as_ref())
        .map_err(|_| actix_web::error::ErrorInternalServerError("invalid JWT secret"))?;
    let claims = decode::<TokenClaims>(token, &key, &Validation::default()).map_err(|_| unauthorized("Invalid token"))?.claims;
    // Only access tokens (design.md §24.1): older long-lived tokens are refused.
    if claims.typ != super::dto::ACCESS_TOKEN {
        return Err(unauthorized("Invalid token"));
    }
    // A token is only good for the tenant that issued it.
    if crate::tenancy::normalize(&claims.tenant_id) != state.tenant {
        return Err(unauthorized("Invalid token"));
    }
    let user_id = claims.sub.parse::<i64>().map_err(|_| unauthorized("Invalid token"))?;
    Ok(AuthenticatedUser { user_id, role: claims.role, api_key_id: None })
}

/// The claims of the request's token, checked for signature and tenant but not expiry: who an
/// expired session belonged to (for logging out, and to pick the tenant before a refresh).
pub fn claims_ignoring_expiry(token: &str, secret: &str) -> Option<TokenClaims> {
    let key = DecodingKey::from_secret(secret.as_ref()).ok()?;
    let mut validation = Validation::default();
    validation.validate_exp = false;
    decode::<TokenClaims>(token, &key, &validation).ok().map(|d| d.claims)
}

/// The sign-in (refresh token family) of the request's access token, if any.
pub fn session_of(req: &HttpRequest, state: &AppState) -> Option<String> {
    let claims = claims_ignoring_expiry(&token_from_request(req)?, &state.config.jwt_secret)?;
    (crate::tenancy::normalize(&claims.tenant_id) == state.tenant && !claims.sid.is_empty()).then_some(claims.sid)
}
