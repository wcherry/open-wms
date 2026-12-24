//! A Rust project template that utilizes the following crates:
//! - actix-web - the framework for web requests
//! - sqlx - the library used to connect to the database
//! - argon2 - is the authentication and authorization library
//! - utoipa - provides swagger [`documentation`] for the project
//!
//! [`documentation`]: http://localhost:8080/swagger-ui/

mod appointments;
mod receipts;
mod yard;
mod labels;
mod slotting;
mod space;
mod velocity;
mod auth;
mod common;
mod companies;
mod config;
mod db;
mod dto;
mod exceptions;
mod inventory;
mod legacy_routes;
mod loads;
mod maintenance;
mod mobile;
mod model;
mod picking;
mod receiving;
mod rules;
mod schedules;
mod settings;
mod storage;
mod swagger;
mod codegen;
mod sql;
mod tenancy;
mod sso;
mod integrations;
mod gate;
mod warehouses;
mod docks;
mod layout;
mod cycle_counts;
mod notifications;
mod dashboard;
mod reports;
mod history;
mod orders;
mod labor;
mod tasks;
mod packing;
mod shipping;
mod freight;
mod parcel;
mod adjustments;
mod quality;
mod moves;
mod transfers;
mod returns;
mod kpis;
mod reporting;
mod replenishment;
mod containers;
mod serials;
mod kitting;
mod costing;
mod waves;
mod workers;

#[cfg(test)]
mod tests;

use actix_cors::Cors;
use actix_files::NamedFile;
use actix_web::middleware::Logger;
use actix_web::error::ErrorNotFound;
use actix_web::{get, web, App, HttpRequest, HttpResponse, HttpServer, Responder, Result};
use config::Config;
use rules::RulesEngine;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use std::time::Duration;
use std::io;
use std::path::{Component, Path, PathBuf};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;
use log::info;

use tokio::time::sleep;
use common::{load_settings, AppState};

/// Serves the single-page frontend.
///
/// Existing files under `client_path` are served as-is. Any other path that looks like a
/// client-side route (no file extension, not under `api/`) gets `index.html`, so reloading
/// or deep-linking to e.g. `/inventory` works. Missing assets and unknown API paths stay 404.
async fn index(req: HttpRequest, app_state: web::Data<AppState>) -> Result<NamedFile> {
    let filename: &str = req.match_info().query("filename");
    let relative = Path::new(filename);

    // Only allow plain path segments so requests can't escape the client directory.
    if !relative.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(ErrorNotFound("Not Found"));
    }

    let root = PathBuf::from(&app_state.config.client_path);
    let path = root.join(relative);
    if path.is_file() {
        return Ok(NamedFile::open(path)?);
    }

    let is_client_route = relative.extension().is_none() && !filename.starts_with("api/");
    if filename.is_empty() || is_client_route {
        return Ok(NamedFile::open(root.join("index.html"))?);
    }

    info!("Static file not found: {:?}", &path);
    Err(ErrorNotFound("Not Found"))
}

/// Reports whether the web server and the database are up: 200 when both are, 503 when the
/// database doesn't answer within 2 seconds.
#[utoipa::path(
    tag = "Health",
    path = "/healthcheck",
    responses(
        (status = 200, description = "`{\"status\": \"ok\", \"database\": \"ok\"}`"),
        (status = 503, description = "`{\"status\": \"unavailable\", \"database\": \"unavailable\"}`"),
    ),
)]
#[get("/healthcheck")]
async fn health_check(app_state: web::Data<common::AppState>) -> impl Responder {
    let ping = sqlx::query_scalar::<_, i64>("SELECT 1").fetch_one(&app_state.pool);
    match tokio::time::timeout(Duration::from_secs(2), ping).await {
        Ok(Ok(1)) => HttpResponse::Ok().json(serde_json::json!({ "status": "ok", "database": "ok" })),
        outcome => {
            let outcome = outcome.map(|r| r.map_err(|e| e.to_string()));
            log::warn!("Health check: the database is unavailable ({outcome:?})");
            HttpResponse::ServiceUnavailable().json(serde_json::json!({ "status": "unavailable", "database": "unavailable" }))
        }
    }
}

/// CORS policy: the app's own origin and the origins in `ALLOWED_ORIGINS` may call the API
/// from a browser, with credentials. Requests from any other origin are rejected.
pub fn build_cors(allowed_origins: &[String]) -> Cors {
    let allowed = allowed_origins.to_vec();
    Cors::default()
        .allowed_origin_fn(move |origin, req| {
            let Ok(origin) = origin.to_str() else { return false };
            allowed.iter().any(|o| o == origin) || is_same_origin(origin, req)
        })
        .allowed_methods(["GET", "POST", "PUT", "PATCH", "DELETE"])
        .allowed_headers([
            actix_web::http::header::AUTHORIZATION,
            actix_web::http::header::CONTENT_TYPE,
            actix_web::http::header::ACCEPT,
        ])
        .supports_credentials()
        .block_on_origin_mismatch(true)
        .max_age(3600)
}

/// Browsers send `Origin` on same-origin POSTs too; those come from the app itself.
fn is_same_origin(origin: &str, req: &actix_web::dev::RequestHead) -> bool {
    let Some(host) = req.headers().get(actix_web::http::header::HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    origin
        .split_once("://")
        .is_some_and(|(scheme, authority)| matches!(scheme, "http" | "https") && authority.eq_ignore_ascii_case(host))
}

/// Registers every route: the `/api` scope, health check, Swagger UI and the frontend.
/// Shared by the server and the tests so both exercise the same routing.
fn bad_request(err: impl std::fmt::Display) -> actix_web::Error {
    common::ServiceError::BadRequest(err.to_string()).into()
}

pub fn configure_app(cfg: &mut web::ServiceConfig) {
    // Malformed path segments, query strings and JSON bodies are a 400 with the usual
    // `{"status", "message", "code"}` body, never a panic or a plain-text error.
    cfg.app_data(web::PathConfig::default().error_handler(|err, _| bad_request(err)))
        .app_data(web::QueryConfig::default().error_handler(|err, _| bad_request(err)))
        .app_data(web::JsonConfig::default().error_handler(|err, _| bad_request(err)));

    cfg.service(
        web::scope("/api")
            .wrap(actix_web::middleware::from_fn(mobile::work::replay))
            .wrap(actix_web::middleware::from_fn(tenancy::select_tenant))
            .wrap_fn(legacy_routes::rewrite)
            .default_service(web::to(|| async {
                Err::<actix_web::HttpResponse, _>(common::ServiceError::NotFound("Endpoint".to_string()))
            }))
            .configure(auth::configure)
            .configure(auth::users::configure)
            .configure(layout::configure)
            .configure(sso::configure)
            .configure(integrations::configure)
            .configure(gate::configure)
            .configure(companies::configure)
            .configure(exceptions::configure)
            .configure(adjustments::configure)
            .configure(quality::configure)
            .configure(moves::configure)
            .configure(transfers::configure)
            .configure(returns::configure)
            .configure(kpis::configure)
            .configure(reporting::configure)
            .configure(replenishment::configure)
            .configure(containers::configure)
            .configure(serials::configure)
            .configure(kitting::configure)
            .configure(inventory::configure)
            .configure(maintenance::configure)
            .configure(mobile::configure)
            .configure(loads::configure)
            .configure(picking::configure)
            .configure(orders::configure)
            .configure(tasks::configure)
            .configure(labor::configure)
            .configure(appointments::configure)
            .configure(receipts::configure)
            .configure(yard::configure)
            .configure(labels::configure)
            .configure(velocity::configure)
            .configure(space::configure)
            .configure(slotting::configure)
            .configure(packing::configure)
            .configure(shipping::configure)
            .configure(waves::configure)
            .configure(freight::configure)
            .configure(parcel::configure)
            .configure(receiving::configure)
            .configure(schedules::configure)
            .configure(docks::configure)
            .configure(cycle_counts::configure)
            .configure(notifications::configure)
            .configure(dashboard::configure)
            .configure(reports::configure)
            .configure(reports::library::configure)
            .configure(history::configure)
            .configure(settings::configure)
            .configure(storage::configure)
            .configure(warehouses::configure)
            .configure(workers::configure),
    )
    .service(health_check)
    .service(
        SwaggerUi::new("/swagger-ui/{_:.*}")
            .url("/api-docs/openapi.json", swagger::ApiDoc::openapi()),
    )
    .route("/{filename:.*}", web::get().to(index));
}

/// Connects to a tenant's database (creating the file if needed), runs the migrations and loads
/// its settings. Demo data goes only into the default tenant.
async fn open_tenant(code: &str, database_url: &str, config: &Config) -> AppState {
    info!("Tenant {code}: connecting to database at {database_url}");
    let connect_options = SqliteConnectOptions::from_str(database_url)
        .unwrap_or_else(|_| panic!("Invalid database URL for tenant {code}"))
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(config.max_db_connections)
        .connect_with(connect_options)
        .await
        .unwrap_or_else(|err| panic!("Could not connect to the database of tenant {code}: {err}"));
    let fresh_demo = db::run_migrations(&pool, config.seed_demo_data && code == tenancy::DEFAULT_TENANT)
        .await
        .unwrap_or_else(|err| panic!("Database migration failed for tenant {code}: {err}"));
    // Test passwords for a new demo database, and a first admin for a tenant with no users.
    if fresh_demo && let Some(password) = &config.demo_password {
        let users = db::set_demo_passwords(&pool, password).await.expect("Could not set the demo passwords");
        info!("Tenant {code}: gave {users} demo users DEMO_PASSWORD");
    }
    if let Some(password) = &config.initial_admin_password
        && db::create_initial_admin(&pool, password).await.expect("Could not create the first admin")
    {
        info!("Tenant {code}: created user admin from INITIAL_ADMIN_PASSWORD");
    }
    let settings = load_settings(&pool).await.expect("Could not load settings");
    AppState::new(pool, config.clone(), settings).for_tenant(code)
}

#[actix_web::main]
async fn main() -> io::Result<()> {
    dotenv::dotenv().ok();
    // `--generate-clients`: write the TypeScript and Dart API types and stop (design.md §15.8).
    if std::env::args().any(|a| a == "--generate-clients") {
        codegen::write_clients(std::path::Path::new("."))?;
        println!("Wrote {} and {}", codegen::TS_PATH, codegen::DART_PATH);
        return Ok(());
    }
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));

    let config = Config::init();
    let polling_interval_min = config.polling_interval_min;
    let port = config.port;

    // One database per tenant: DATABASE_URL is the default tenant, TENANTS adds more.
    let default_state = open_tenant(tenancy::DEFAULT_TENANT, &config.database_url, &config).await;
    let mut states = vec![default_state.clone()];
    for (code, url) in &config.tenants {
        states.push(open_tenant(code, url, &config).await);
    }
    let registry = tenancy::TenantRegistry::new(states.clone());

    for state in states {
        // Webhook deliveries that failed are retried when due (design.md §17.5).
        let outbox = state.clone();
        tokio::spawn(async move {
            loop {
                sleep(Duration::from_secs(30)).await;
                integrations::deliver_due(&outbox).await;
                // Receipt reports to vendors, the same way (design.md §19.2).
                receipts::service::deliver_due(&outbox).await;
            }
        });
        let rules_engine = RulesEngine { app_state: state };
        tokio::spawn(async move {
            loop {
                // Pick up settings changed in the database since the last run.
                if let Err(err) = rules_engine.app_state.reload_settings().await {
                    log::warn!("Could not reload settings for tenant {}: {err}", rules_engine.app_state.tenant);
                }
                rules_engine.run_perodic_rules().await;
                sleep(Duration::from_secs(polling_interval_min as u64 * 60)).await;
            }
        });
    }
    let app_state = default_state;

    // Start HTTP server
    HttpServer::new(move || {
        let cors = build_cors(&app_state.config.allowed_origins);
        App::new()
            .app_data(web::Data::new(app_state.clone()))
            .app_data(web::Data::new(registry.clone()))
            .wrap(cors)
            .wrap(Logger::default())
            .configure(configure_app)
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
}
