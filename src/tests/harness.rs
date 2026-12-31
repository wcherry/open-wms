//! Test harness: an app wired exactly like `main`, backed by a fresh in-memory SQLite
//! database built from the real migrations and the demo seed data.

use std::sync::OnceLock;

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::{test, web, App};
use argon2::{Argon2, PasswordHasher};
use serde_json::{json, Value};
use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;

use crate::common::{load_settings, AppState};
use crate::config::Config;

/// Password given to every seeded user in tests (the seed's own hash has no known plaintext).
pub const TEST_PASSWORD: &str = "test-password";
pub const TEST_JWT_SECRET: &str = "test-jwt-secret";

/// Seeded users (see migrations/seed/9000_demo_data.sql).
pub const ADMIN_USERNAME: &str = "admin"; // id 1, role admin
pub const USER_USERNAME: &str = "jblack"; // id 2, role user

/// Builds a new, isolated in-memory database with all migrations and the demo data applied.
pub async fn test_pool() -> SqlitePool {
    // `sqlite::memory:` gives each pool its own shared in-memory database. More than one
    // connection is needed because some services use the pool while holding a transaction.
    // Keep one connection open for the life of the pool, or the database is dropped.
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .min_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect("sqlite::memory:")
        .await
        .expect("open in-memory database");

    crate::db::run_migrations(&pool, true)
        .await
        .expect("apply migrations and demo data");

    sqlx::query("UPDATE users SET password = ?")
        .bind(test_password_hash())
        .execute(&pool)
        .await
        .expect("set test passwords");

    pool
}

/// Argon2 is slow in debug builds, so hash the test password once per test binary.
fn test_password_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| {
        Argon2::default()
            .hash_password(TEST_PASSWORD.as_bytes())
            .expect("hash test password")
            .to_string()
    })
}

pub fn test_config() -> Config {
    Config {
        database_url: "sqlite::memory:".to_string(),
        polling_interval_min: 60,
        jwt_secret: TEST_JWT_SECRET.to_string(),
        allowed_origins: vec!["https://allowed.example".to_string()],
        public_url: None,
        cookie_secure: true,
        max_db_connections: 4,
        port: 0,
        client_path: "./client/frontend/build/".to_string(),
        seed_demo_data: true,
        demo_password: None,
        initial_admin_password: None,
        smtp_url: None,
        smtp_from: "OpenWMS <wms@localhost>".to_string(),
        tenants: vec![],
        oidc: None,
        parcel: None,
        // The tests' webhook receivers listen on 127.0.0.1; tests/integrations checks the block.
        allow_private_webhooks: true,
        // Each test state gets its own folder (test_state), so tests never share archive files.
        archive_dir: std::env::temp_dir().join("open-wms-test-archive"),
        push: None,
        control_database_url: "sqlite::memory:".to_string(),
        tenant_data_dir: std::env::temp_dir().join("open-wms-test-tenants"),
        tenant_idle: std::time::Duration::from_secs(30 * 60),
    }
}

/// A fresh database plus the shared state the handlers need.
pub async fn test_state() -> AppState {
    let pool = test_pool().await;
    let settings = load_settings(&pool).await.expect("load settings");
    let mut config = test_config();
    config.archive_dir = config.archive_dir.join(uuid::Uuid::new_v4().simple().to_string());
    config.tenant_data_dir = config.tenant_data_dir.join(uuid::Uuid::new_v4().simple().to_string());
    AppState::new(pool, config, settings)
}

/// The app under test, with every route registered exactly as in `main`.
pub async fn test_app(
    state: &AppState,
) -> impl Service<actix_http::Request, Response = ServiceResponse<impl MessageBody>, Error = actix_web::Error> {
    test::init_service(
        App::new()
            .app_data(web::Data::new(state.clone()))
            .configure(crate::configure_app),
    )
    .await
}

/// Logs in through `POST /api/login` and returns the bearer token.
pub async fn login<S, B>(app: &S, username: &str) -> String
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let req = test::TestRequest::post()
        .uri("/api/login")
        .set_json(json!({ "username": username, "password": TEST_PASSWORD }))
        .to_request();
    let resp = test::call_service(app, req).await;
    assert_eq!(resp.status(), StatusCode::OK, "login as {username} failed");
    let body: Value = test::read_body_json(resp).await;
    body["token"].as_str().expect("token in login response").to_string()
}

/// Logs in as the seeded admin user.
pub async fn login_admin<S, B>(app: &S) -> String
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    login(app, ADMIN_USERNAME).await
}

/// Logs in as a seeded user without the admin role.
pub async fn login_user<S, B>(app: &S) -> String
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    login(app, USER_USERNAME).await
}

/// `Authorization` header value for a token.
pub fn bearer(token: &str) -> (&'static str, String) {
    ("Authorization", format!("Bearer {token}"))
}

/// Asserts the response status and returns the body as JSON (`Value::Null` if it isn't JSON).
/// On a mismatch the panic message includes the body, so a failure shows the server's error.
pub async fn expect_status<B: MessageBody>(resp: ServiceResponse<B>, expected: StatusCode) -> Value {
    let status = resp.status();
    let bytes = test::read_body(resp).await;
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(status, expected, "unexpected status {status}; body: {text}");
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}
