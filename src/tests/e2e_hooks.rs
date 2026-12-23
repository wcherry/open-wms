//! The server's hooks for end-to-end tests (agent_docs/roadmaps/group-k-e2e-testing.md, K1):
//! DEMO_PASSWORD, INITIAL_ADMIN_PASSWORD and running the rules on demand.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::Value;
use sqlx::sqlite::SqlitePoolOptions;

use super::harness::*;

async fn empty_pool() -> sqlx::SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(2)
        .min_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect("sqlite::memory:")
        .await
        .expect("open in-memory database")
}

async fn password_works(pool: &sqlx::SqlitePool, username: &str, password: &str) -> bool {
    let hash: String = sqlx::query_scalar("SELECT password FROM users WHERE username = ?")
        .bind(username)
        .fetch_one(pool)
        .await
        .expect("user");
    crate::auth::service::verify_secret(password, Some(&hash))
}

#[actix_web::test]
async fn demo_password_applies_only_to_a_fresh_demo_database() {
    let pool = empty_pool().await;
    assert!(crate::db::run_migrations(&pool, true).await.unwrap(), "demo data loaded into an empty database");
    let users = crate::db::set_demo_passwords(&pool, "e2e-secret").await.unwrap();
    assert!(users >= 6, "{users}");
    assert!(password_works(&pool, "admin", "e2e-secret").await);
    assert!(password_works(&pool, "jblack", "e2e-secret").await);
    assert!(!password_works(&pool, "admin", "something-else").await);

    // A restart finds the demo data already there: not fresh, so passwords are left alone.
    assert!(!crate::db::run_migrations(&pool, true).await.unwrap());
    // And no demo data at all is never fresh.
    let plain = empty_pool().await;
    assert!(!crate::db::run_migrations(&plain, false).await.unwrap());
}

#[actix_web::test]
async fn initial_admin_is_created_only_in_a_database_without_users() {
    let pool = empty_pool().await;
    assert!(!crate::db::run_migrations(&pool, false).await.unwrap());
    assert!(crate::db::create_initial_admin(&pool, "first-admin").await.unwrap());
    assert!(password_works(&pool, "admin", "first-admin").await);
    let role: String = sqlx::query_scalar("SELECT role FROM users WHERE username = 'admin'").fetch_one(&pool).await.unwrap();
    assert_eq!(role, "admin");
    // Never twice, and never next to real users.
    assert!(!crate::db::create_initial_admin(&pool, "again").await.unwrap());
    assert!(password_works(&pool, "admin", "first-admin").await);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(&pool).await.unwrap();
    assert_eq!(count, 1);
}

#[actix_web::test]
async fn rules_run_on_demand() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::post().uri("/api/rules/run").insert_header(bearer(&user)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::FORBIDDEN).await;

    // A setting changed in the database is picked up, and the rules raise what they find.
    sqlx::query("UPDATE settings SET value = '1' WHERE name = 'abc_window_days' AND warehouse_id = 0")
        .execute(&state.pool)
        .await
        .unwrap();
    let req = test::TestRequest::post().uri("/api/rules/run").insert_header(bearer(&admin)).to_request();
    let body: Value = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert!(body["settings"].as_u64().is_some_and(|n| n > 10), "{body}");
    assert!(body["openExceptions"].as_i64().is_some_and(|n| n >= 0), "{body}");
    assert!(body["durationMs"].as_i64().is_some(), "{body}");
    assert_eq!(state.get_setting_as_i64_or_default(0, "abc_window_days", 90), 1);
}
