//! Smoke tests for working endpoints, and checks that the harness itself behaves.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;

#[actix_web::test]
async fn get_warehouses_returns_seeded_warehouses() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let token = login_admin(&app).await;

    let req = test::TestRequest::get()
        .uri("/api/warehouses")
        .insert_header(bearer(&token))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_eq!(resp.status(), StatusCode::OK);
    let warehouses: Vec<Value> = test::read_body_json(resp).await;
    let names: Vec<&str> = warehouses.iter().filter_map(|w| w["name"].as_str()).collect();
    assert_eq!(names.len(), 3, "expected the 3 seeded warehouses, got {names:?}");
    assert!(names.contains(&"Fresno"), "got {names:?}");
}

#[actix_web::test]
async fn protected_endpoints_require_a_token() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let req = test::TestRequest::get().uri("/api/warehouses").to_request();
    let resp = test::call_service(&app, req).await;

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[actix_web::test]
async fn login_rejects_a_wrong_password() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let req = test::TestRequest::post()
        .uri("/api/login")
        .set_json(json!({ "username": ADMIN_USERNAME, "password": "wrong" }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

/// The two login helpers must produce users with different roles: `/api/users` is admin-only.
#[actix_web::test]
async fn login_helpers_log_in_as_admin_and_as_a_regular_user() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    let as_admin = test::call_service(
        &app,
        test::TestRequest::get().uri("/api/users").insert_header(bearer(&admin)).to_request(),
    )
    .await;
    let as_user = test::call_service(
        &app,
        test::TestRequest::get().uri("/api/users").insert_header(bearer(&user)).to_request(),
    )
    .await;

    assert_eq!(as_admin.status(), StatusCode::OK);
    assert!(
        as_user.status().is_client_error(),
        "a regular user should be refused, got {}",
        as_user.status()
    );
}

/// Each test gets its own database, so writes in one test never leak into another.
#[actix_web::test]
async fn each_test_gets_an_isolated_database() {
    let first = test_state().await;
    sqlx::query("DELETE FROM appointment_loads").execute(&first.pool).await.unwrap();
    sqlx::query("DELETE FROM dock_appointments").execute(&first.pool).await.unwrap();
    sqlx::query("DELETE FROM dock_hours").execute(&first.pool).await.unwrap();
    sqlx::query("DELETE FROM docks").execute(&first.pool).await.unwrap();

    let second = test_state().await;
    let docks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM docks")
        .fetch_one(&second.pool)
        .await
        .unwrap();

    assert_eq!(docks, 10);
}
