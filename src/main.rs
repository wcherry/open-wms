//! A Rust project template that utilizes the following crates:
//! - actix-web - the framework for web requests
//! - sqlx - the library used to connect to the database
//! - argon2 - is the authentication and authorization library
//! - utoipa - provides swagger [`documentation`] for the project
//!
//! [`documentation`]: http://localhost:8080/swagger-ui/

mod auth;
mod common;
mod config;
mod dto;
mod exceptions;
mod inventory;
mod loads;
mod mobile;
mod model;
mod rules;
mod settings;
mod swagger;
mod warehouses;

use actix_cors::Cors;
use actix_files::NamedFile;
use actix_web::middleware::Logger;
use actix_web::{get, web, App, HttpRequest, HttpServer, Responder, Result};
use config::Config;
use rules::RulesEngine;
use sqlx::mysql::MySqlPoolOptions;
use std::time::Duration;
use std::{io, path::PathBuf};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;
use log::info;

use tokio::time::sleep;
use common::load_settings;

const CLIENT_PATH: &str = "./client/frontend/build/";

async fn index(req: HttpRequest) -> Result<NamedFile> {
    let mut filename: &str = req.match_info().query("filename"); //.parse().unwrap();
    let mut path: PathBuf = PathBuf::new();
    path.push(CLIENT_PATH);
    if filename.is_empty() {
        filename = "index.html";
    }
    path.push(filename);
    info!("{:?}", &path);
    Ok(NamedFile::open(path)?)
}

#[get("/healthcheck")]
async fn health_check(_name: web::Path<String>) -> impl Responder {
    format!("WebServer Status: {}\nDatabase Status {}\n", "Ok", "Ok")
}

#[actix_web::main]
async fn main() -> io::Result<()> {
    dotenv::dotenv().ok();
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));

    let config = Config::init();
    let polling_interval = config.polling_interval * 60;
    let port = config.port;

    // set up database connection pool
    info!("Connecting to database at {}", config.database_url);
    let pool = MySqlPoolOptions::new()
        .max_connections(config.max_db_connections)
        .connect(&config.database_url)
        .await
        .expect("Invalid Database connection string");

    let settings = load_settings(&pool).await.unwrap();

    let app_state = common::AppState {
        pool,
        config,
        settings,
    };

    let rules_engine = RulesEngine {
        app_state: app_state.clone()
    };
    tokio::spawn(async move {
        loop {
            rules_engine.run_perodic_rules().await;
            sleep(Duration::from_secs(polling_interval)).await;
        }
    });

    // Start HTTP server
    HttpServer::new(move || {
        let cors = Cors::default()
            .allow_any_origin()
            .allow_any_method()
            .allow_any_header()
            .supports_credentials();
        App::new()
            .app_data(web::Data::new(app_state.clone()))
            .wrap(cors)
            .wrap(Logger::default())
            .service(
                web::scope("/api")
                    .service(auth::get_all_users) 
                    .service(auth::login_user_handler)
                    .service(auth::logout_handler)
                    .service(auth::pin_login_handler)
                    .service(auth::register_user_handler)

                    .service(exceptions::get_all_exceptions)
                    .service(exceptions::get_resolve_actions)
                    .service(exceptions::put_exception_resolve)

                    .service(inventory::get_all_inventory)
                    .service(inventory::get_all_inventory_for_item)
                    .service(inventory::post_item)

                    .service(loads::scan_pallet_for_load)
                    .service(loads::get_all_loads)
                    .service(loads::create_load)

                    .service(mobile::get_mobile_worker)
                    .service(mobile::put_worker_timecard)
                    .service(mobile::get_mobile_worker_shifts)

                    .service(settings::get_all_settings)
                    .service(settings::get_all_settings_group_by_warehouse)

                    .service(warehouses::get_all_schedules)
                    .service(warehouses::create_worker)
                    .service(warehouses::get_all_workers_for_warehouse)
                    .service(warehouses::get_all_warehouses)
                    .service(warehouses::get_all_warehouses_summary)
                    .service(warehouses::get_all_storages)
                    .service(warehouses::get_storage)
                    .service(warehouses::post_storage)
                    .service(warehouses::put_storage)
                    .service(warehouses::create_warehouse)
                    .service(warehouses::patch_worker)
            )
            .service(health_check)
            .service(
                SwaggerUi::new("/swagger-ui/{_:.*}")
                    .url("/api-docs/openapi.json", swagger::ApiDoc::openapi()),
            )
            .route("/{filename:.*}", web::get().to(index))
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
}
