//! Multi-tenancy: one database per tenant (agent_docs/design.md §15.4).
//!
//! `DATABASE_URL` is the default tenant. `TENANTS=acme=sqlite://data/acme.db,beta=...` adds
//! more; each gets its own pool, migrations, settings cache and rules engine. A request's tenant
//! comes from its login token (signed, so it can't be changed), or before login from the
//! `X-Tenant` header; with neither it is the default tenant. The tenant's state replaces the
//! default `web::Data<AppState>` for the request, so handlers and queries don't change and one
//! tenant's data can't be reached from another.

use std::collections::HashMap;
use std::rc::Rc;

use actix_web::body::{BoxBody, MessageBody};
use actix_web::dev::{Extensions, ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;
use actix_web::{http, web, Error};
use jsonwebtoken::{decode, DecodingKey, Validation};

use crate::auth::dto::TokenClaims;
use crate::common::{AppState, ServiceError};

pub const DEFAULT_TENANT: &str = "default";
pub const TENANT_HEADER: &str = "x-tenant";

/// Tokens issued before tenancy carry `tenant_id` "0": the default tenant.
pub fn normalize(tenant: &str) -> &str {
    match tenant.trim() {
        "" | "0" => DEFAULT_TENANT,
        t => t,
    }
}

/// A tenant code: 1-32 lowercase letters, digits or dashes.
pub fn is_valid_code(code: &str) -> bool {
    (1..=32).contains(&code.len()) && code.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Parses `TENANTS`: `code=database_url` pairs separated by commas.
pub fn parse_tenants(value: &str) -> Result<Vec<(String, String)>, String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (code, url) = pair.split_once('=').ok_or_else(|| format!("TENANTS entry {pair:?} must be code=database_url"))?;
            let (code, url) = (code.trim(), url.trim());
            if !is_valid_code(code) || code == DEFAULT_TENANT {
                return Err(format!("Tenant code {code:?} must be 1-32 lowercase letters, digits or dashes, and not {DEFAULT_TENANT:?}"));
            }
            if url.is_empty() {
                return Err(format!("Tenant {code} has no database URL"));
            }
            Ok((code.to_string(), url.to_string()))
        })
        .collect()
}

/// Every tenant's state, by code.
#[derive(Clone, Default)]
pub struct TenantRegistry {
    tenants: HashMap<String, web::Data<AppState>>,
}

impl TenantRegistry {
    pub fn new(states: impl IntoIterator<Item = AppState>) -> Self {
        Self { tenants: states.into_iter().map(|s| (s.tenant.clone(), web::Data::new(s))).collect() }
    }

    pub fn get(&self, code: &str) -> Option<&web::Data<AppState>> {
        self.tenants.get(normalize(code))
    }

    pub fn codes(&self) -> Vec<String> {
        let mut codes: Vec<String> = self.tenants.keys().cloned().collect();
        codes.sort();
        codes
    }

    pub fn states(&self) -> impl Iterator<Item = &web::Data<AppState>> {
        self.tenants.values()
    }
}

fn token(req: &ServiceRequest) -> Option<String> {
    if let Some(cookie) = req.cookie("token").filter(|c| !c.value().is_empty()) {
        return Some(cookie.value().to_string());
    }
    let header = req.headers().get(http::header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim().to_string())
}

/// The tenant a request is for. An invalid token is ignored here: authentication rejects it.
fn tenant_of(req: &ServiceRequest, secret: &str) -> String {
    if let Some(token) = token(req) {
        if let Ok(key) = DecodingKey::from_secret(secret.as_ref()) {
            if let Ok(data) = decode::<TokenClaims>(&token, &key, &Validation::default()) {
                return normalize(&data.claims.tenant_id).to_string();
            }
        }
    }
    req.headers()
        .get(TENANT_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|v| normalize(v).to_string())
        .unwrap_or_else(|| DEFAULT_TENANT.to_string())
}

fn select(req: &mut ServiceRequest) -> Result<(), Error> {
    let Some(registry) = req.app_data::<web::Data<TenantRegistry>>().cloned() else {
        return Ok(()); // single tenant (and the tests)
    };
    let Some(default) = req.app_data::<web::Data<AppState>>().cloned() else { return Ok(()) };
    let code = tenant_of(req, &default.config.jwt_secret);
    if code == default.tenant {
        return Ok(());
    }
    let state = registry.get(&code).cloned().ok_or_else(|| ServiceError::BadRequest(format!("Unknown tenant {code}")))?;
    let mut data = Extensions::new();
    data.insert(state);
    req.add_data_container(Rc::new(data));
    Ok(())
}

/// Middleware for the `/api` scope: makes the request's tenant state the one handlers see. An
/// unknown tenant gets the usual JSON 400.
pub async fn select_tenant(mut req: ServiceRequest, next: Next<impl MessageBody + 'static>) -> Result<ServiceResponse<BoxBody>, Error> {
    match select(&mut req) {
        Ok(()) => Ok(next.call(req).await?.map_into_boxed_body()),
        Err(err) => Ok(req.error_response(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenant_lists_are_parsed_and_checked() {
        assert_eq!(
            parse_tenants(" acme=sqlite://acme.db , beta-2=sqlite://b.db,").unwrap(),
            vec![("acme".to_string(), "sqlite://acme.db".to_string()), ("beta-2".to_string(), "sqlite://b.db".to_string())]
        );
        assert!(parse_tenants("").unwrap().is_empty());
        assert!(parse_tenants("Acme=sqlite://a.db").is_err());
        assert!(parse_tenants("default=sqlite://a.db").is_err());
        assert!(parse_tenants("acme").is_err());
        assert_eq!(normalize("0"), DEFAULT_TENANT);
        assert_eq!(normalize("acme"), "acme");
    }
}
