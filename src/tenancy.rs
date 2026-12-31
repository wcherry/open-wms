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
use std::sync::{Arc, RwLock};

use actix_web::body::{BoxBody, MessageBody};
use actix_web::dev::{Extensions, ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;
use actix_web::{http, web, Error};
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

/// Every tenant's state, by code. Shared by all workers, and changed at runtime when a platform
/// admin adds, suspends or resumes a tenant (design.md §24.6).
#[derive(Clone, Default)]
pub struct TenantRegistry {
    tenants: Arc<RwLock<HashMap<String, Tenant>>>,
}

#[derive(Clone)]
struct Tenant {
    state: web::Data<AppState>,
    suspended: bool,
}

impl TenantRegistry {
    pub fn new(states: impl IntoIterator<Item = AppState>) -> Self {
        let registry = Self::default();
        for state in states {
            registry.add(state, false);
        }
        registry
    }

    /// Adds (or replaces) a tenant; returns its shared state.
    pub fn add(&self, state: AppState, suspended: bool) -> web::Data<AppState> {
        let data = web::Data::new(state);
        self.write().insert(data.tenant.clone(), Tenant { state: data.clone(), suspended });
        data
    }

    /// An active tenant's state: none for an unknown or suspended tenant.
    pub fn get(&self, code: &str) -> Option<web::Data<AppState>> {
        self.lookup(code).filter(|(_, suspended)| !suspended).map(|(state, _)| state)
    }

    /// A tenant's state and whether it is suspended.
    pub fn lookup(&self, code: &str) -> Option<(web::Data<AppState>, bool)> {
        self.read().get(normalize(code)).map(|t| (t.state.clone(), t.suspended))
    }

    pub fn contains(&self, code: &str) -> bool {
        self.read().contains_key(normalize(code))
    }

    /// Suspends or resumes a tenant. False if there is no such tenant.
    pub fn set_suspended(&self, code: &str, suspended: bool) -> bool {
        match self.write().get_mut(normalize(code)) {
            Some(t) => {
                t.suspended = suspended;
                true
            }
            None => false,
        }
    }

    /// Whether the tenant's background work (rules engine, outboxes) should run now.
    pub fn runs(&self, code: &str) -> bool {
        self.read().get(normalize(code)).is_some_and(|t| !t.suspended)
    }

    pub fn codes(&self) -> Vec<String> {
        let mut codes: Vec<String> = self.read().keys().cloned().collect();
        codes.sort();
        codes
    }

    pub fn states(&self) -> Vec<web::Data<AppState>> {
        self.read().values().map(|t| t.state.clone()).collect()
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, HashMap<String, Tenant>> {
        self.tenants.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, Tenant>> {
        self.tenants.write().unwrap_or_else(|e| e.into_inner())
    }
}

/// Connects to a tenant's database (creating a SQLite file if needed), runs the migrations and
/// loads its settings. Demo data goes only into the default tenant. Other tenants' idle
/// connections close after `tenant_idle` and reopen on the next request (design.md §24.6).
pub async fn open_tenant(code: &str, database_url: &str, config: &crate::config::Config) -> Result<AppState, String> {
    use std::str::FromStr;
    log::info!("Tenant {code}: connecting to database at {}", redact(database_url));
    let connect_options = sqlx::sqlite::SqliteConnectOptions::from_str(database_url)
        .map_err(|e| format!("Invalid database URL for tenant {code}: {e}"))?
        .create_if_missing(true)
        .foreign_keys(true);
    let mut options = sqlx::sqlite::SqlitePoolOptions::new().max_connections(config.max_db_connections);
    let in_memory = database_url.contains(":memory:") || database_url.contains("mode=memory");
    if code != DEFAULT_TENANT && !in_memory {
        options = options.min_connections(0).idle_timeout(config.tenant_idle);
    }
    let pool = options.connect_with(connect_options).await.map_err(|e| format!("Could not connect to the database of tenant {code}: {e}"))?;
    let fresh_demo = crate::db::run_migrations(&pool, config.seed_demo_data && code == DEFAULT_TENANT)
        .await
        .map_err(|e| format!("Database migration failed for tenant {code}: {e}"))?;
    // Test passwords for a new demo database, and a first admin for a tenant with no users.
    if fresh_demo && let Some(password) = &config.demo_password {
        let users = crate::db::set_demo_passwords(&pool, password).await.map_err(|e| format!("Could not set the demo passwords: {e}"))?;
        log::info!("Tenant {code}: gave {users} demo users DEMO_PASSWORD");
    }
    if let Some(password) = &config.initial_admin_password
        && crate::db::create_initial_admin(&pool, password).await.map_err(|e| format!("Could not create the first admin: {e}"))?
    {
        log::info!("Tenant {code}: created user admin from INITIAL_ADMIN_PASSWORD");
    }
    let settings = crate::common::load_settings(&pool).await.map_err(|e| format!("Could not load settings: {e}"))?;
    Ok(AppState::new(pool, config.clone(), settings).for_tenant(code))
}

/// A database URL without its password, for logs and the platform console.
pub fn redact(url: &str) -> String {
    match (url.find("://"), url.rfind('@')) {
        (Some(scheme), Some(at)) if at > scheme => {
            let userinfo = &url[scheme + 3..at];
            let user = userinfo.split(':').next().unwrap_or("");
            format!("{}{user}:***{}", &url[..scheme + 3], &url[at..])
        }
        _ => url.to_string(),
    }
}

/// A tenant's background work: retrying the outboxes every 30 seconds and the rules engine every
/// polling interval. Both pause while the tenant is suspended and stop if it is removed.
pub fn start_background(state: web::Data<AppState>, registry: TenantRegistry) {
    let code = state.tenant.clone();
    let (outbox, outbox_registry, outbox_code) = (state.clone(), registry.clone(), code.clone());
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            if !outbox_registry.contains(&outbox_code) {
                break;
            }
            if !outbox_registry.runs(&outbox_code) {
                continue;
            }
            // Webhook deliveries that failed are retried when due (design.md §17.5).
            crate::integrations::deliver_due(&outbox).await;
            // Receipt reports to vendors, the same way (design.md §19.2).
            crate::receipts::service::deliver_due(&outbox).await;
            // Mobile pushes, the same way (design.md §24.5).
            crate::push::deliver_due(&outbox).await;
            // Exceptions raised inside a transaction, once it has committed (KI-125).
            crate::exceptions::notify_queued(&outbox).await;
        }
    });
    let polling = std::time::Duration::from_secs(state.config.polling_interval_min.max(1) as u64 * 60);
    let rules_engine = crate::rules::RulesEngine { app_state: state.get_ref().clone() };
    tokio::spawn(async move {
        loop {
            if !registry.contains(&code) {
                break;
            }
            if registry.runs(&code) {
                // Pick up settings changed in the database since the last run.
                if let Err(err) = rules_engine.app_state.reload_settings().await {
                    log::warn!("Could not reload settings for tenant {code}: {err}");
                }
                rules_engine.run_perodic_rules().await;
            }
            tokio::time::sleep(polling).await;
        }
    });
}

fn token(req: &ServiceRequest) -> Option<String> {
    if let Some(cookie) = req.cookie("token").filter(|c| !c.value().is_empty()) {
        return Some(cookie.value().to_string());
    }
    let header = req.headers().get(http::header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim().to_string())
}

/// The tenant a request is for. An invalid token is ignored here: authentication rejects it. An
/// expired one still names its tenant (it is signed), so a refresh reaches the right database; so
/// does the web app's refresh cookie (`<tenant>~...`).
fn tenant_of(req: &ServiceRequest, secret: &str) -> String {
    if let Some(token) = token(req) {
        if let Some(claims) = crate::auth::jwt_auth::claims_ignoring_expiry(&token, secret) {
            return normalize(&claims.tenant_id).to_string();
        }
    }
    if let Some(cookie) = req.cookie(crate::auth::sessions::REFRESH_COOKIE) {
        if let Some(tenant) = crate::auth::sessions::tenant_of(cookie.value()) {
            return normalize(tenant).to_string();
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
    let (state, suspended) = registry.lookup(&code).ok_or_else(|| ServiceError::BadRequest(format!("Unknown tenant {code}")))?;
    if suspended {
        return Err(ServiceError::Suspended.into());
    }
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
    fn database_passwords_are_hidden() {
        assert_eq!(super::redact("postgres://wms:s3cret@db:5432/acme"), "postgres://wms:***@db:5432/acme");
        assert_eq!(super::redact("sqlite://data/acme.db"), "sqlite://data/acme.db");
    }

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
