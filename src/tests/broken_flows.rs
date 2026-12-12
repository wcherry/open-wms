//! The Phase 2 broken flows (T12 to T16): badge PINs, receiving pallets, maintenance issues
//! and the health check. These began as known-failing tests (T4) and now pass.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::json;
use sqlx::SqlitePool;

use super::harness::*;
use crate::common::AppState;

// Seed facts (migrations/seed/9000_demo_data.sql): user 2 (jblack) is worker 2 in warehouse 1;
// pallet 1 is on load 1 and has one lot.
const WORKER_USER_ID: i64 = 2;
const WORKER_ID: i64 = 2;

/// The seed's load 1 is a shipping load; only receiving loads are received (Phase 1).
async fn make_load_1_receiving(state: &AppState) {
    sqlx::query("UPDATE loads SET load_type = 'RECEIVING' WHERE id = 1").execute(&state.pool).await.unwrap();
}

/// Inserts a maintenance issue directly (creating one through the API is itself broken).
async fn insert_issue(pool: &SqlitePool, status: &str) -> i64 {
    sqlx::query(
        "INSERT INTO maintenance_issues (warehouse_id, issue_type, description, status, priority) \
         VALUES (1, 'EQUIPMENT', 'Forklift 3 will not start', ?, 'HIGH')",
    )
    .bind(status)
    .execute(pool)
    .await
    .expect("insert maintenance issue")
    .last_insert_rowid()
}

async fn issue_status(pool: &SqlitePool, id: i64) -> Option<String> {
    sqlx::query_scalar("SELECT status FROM maintenance_issues WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("read issue status")
}

// ---------------------------------------------------------------- Workers

#[actix_web::test]
async fn setting_a_worker_badge_pin_saves_it_on_the_workers_device() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/api/workers/{WORKER_ID}/pin"))
        .insert_header(bearer(&admin))
        .set_json(json!({ "badgePin": "4321", "deviceId": "PHONE-0002" }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
    let pin: Option<String> = sqlx::query_scalar(
        "SELECT badge_pin FROM user_devices WHERE user_id = ? AND device_id = 'PHONE-0002' AND active",
    )
    .bind(WORKER_USER_ID)
    .fetch_optional(&state.pool)
    .await
    .unwrap()
    .flatten();
    // PINs are stored as Argon2 hashes (T21).
    assert!(
        crate::auth::service::verify_secret("4321", pin.as_deref()),
        "stored PIN {pin:?} is not a hash of the new PIN"
    );
}

// ---------------------------------------------------------------- Loads

#[actix_web::test]
async fn receiving_a_pallet_marks_its_lots_received() {
    let state = test_state().await;
    make_load_1_receiving(&state).await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::put()
        .uri("/api/loads/1/receive/1")
        .insert_header(bearer(&user))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
    let statuses: Vec<String> = sqlx::query_scalar("SELECT status FROM lots WHERE pallet_id = 1")
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert!(!statuses.is_empty(), "pallet 1 should have seeded lots");
    assert!(statuses.iter().all(|s| s == "RECEIVED"), "lot statuses: {statuses:?}");
}

// ---------------------------------------------------------------- Maintenance

#[actix_web::test]
async fn creating_a_maintenance_issue_saves_it() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::post()
        .uri("/api/maintenance")
        .insert_header(bearer(&user))
        .set_json(json!({
            "warehouseId": 1,
            "issueType": "EQUIPMENT",
            "description": "Dock door 2 is stuck",
            "status": "OPEN",
            "priority": "HIGH"
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
    let saved: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM maintenance_issues WHERE description = 'Dock door 2 is stuck'",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!(saved, 1);
}

#[actix_web::test]
async fn assigning_a_maintenance_issue_marks_it_assigned() {
    let state = test_state().await;
    let issue = insert_issue(&state.pool, "OPEN").await;
    let app = test_app(&state).await;
    let user = login_admin(&app).await; // assigning and resolving are admin-only (T20)

    let req = test::TestRequest::put()
        .uri(&format!("/api/maintenance/{issue}/assign"))
        .insert_header(bearer(&user))
        .set_json(json!({ "assignee": WORKER_ID }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
    assert_eq!(issue_status(&state.pool, issue).await.as_deref(), Some("ASSIGNED"));
    let assigned_to: Option<i64> = sqlx::query_scalar("SELECT assigned_to FROM maintenance_issues WHERE id = ?")
        .bind(issue)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(assigned_to, Some(WORKER_ID));
}

#[actix_web::test]
async fn resolving_a_maintenance_issue_marks_it_resolved() {
    let state = test_state().await;
    let issue = insert_issue(&state.pool, "ASSIGNED").await;
    let app = test_app(&state).await;
    let user = login_admin(&app).await; // assigning and resolving are admin-only (T20)

    let req = test::TestRequest::put()
        .uri(&format!("/api/maintenance/{issue}/resolve"))
        .insert_header(bearer(&user))
        .set_json(json!({ "resolver": WORKER_ID, "note": "Replaced the battery" }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
    assert_eq!(issue_status(&state.pool, issue).await.as_deref(), Some("RESOLVED"));
}

// ---------------------------------------------------------------- Health check

#[actix_web::test]
async fn health_check_returns_ok() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let req = test::TestRequest::get().uri("/healthcheck").to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
}

#[actix_web::test]
async fn receiving_a_pallet_that_is_not_on_the_load_is_not_found() {
    let state = test_state().await;
    make_load_1_receiving(&state).await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    // Pallet 1 is on load 1, not load 2.
    let req = test::TestRequest::put().uri("/api/loads/2/receive/1").insert_header(bearer(&user)).to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::NOT_FOUND).await;
    assert_eq!(body["code"], "NOT_FOUND");
    let statuses: Vec<String> = sqlx::query_scalar("SELECT status FROM lots WHERE pallet_id = 1")
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert!(statuses.iter().all(|s| s != "RECEIVED"), "nothing received: {statuses:?}");
}

#[actix_web::test]
async fn receiving_a_pallet_records_who_and_reports_the_lot_count() {
    let state = test_state().await;
    make_load_1_receiving(&state).await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let lots: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lots WHERE pallet_id = 1").fetch_one(&state.pool).await.unwrap();

    let req = test::TestRequest::put().uri("/api/loads/1/receive/1").insert_header(bearer(&user)).to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;

    assert_eq!(body["id"], 1);
    assert_eq!(body["message"], format!("Received {lots} lots"));
    let updated_by: Vec<i64> = sqlx::query_scalar("SELECT updated_by FROM lots WHERE pallet_id = 1").fetch_all(&state.pool).await.unwrap();
    assert!(updated_by.iter().all(|u| *u == WORKER_USER_ID), "{updated_by:?}");
}

// ---------------------------------------------------------------- Maintenance lifecycle

async fn put_issue<S, B>(app: &S, token: &str, uri: String, body: serde_json::Value) -> (StatusCode, serde_json::Value)
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::put().uri(&uri).insert_header(bearer(token)).set_json(body).to_request();
    let resp = test::call_service(app, req).await;
    let status = resp.status();
    let bytes = test::read_body(resp).await;
    (status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null))
}

#[actix_web::test]
async fn a_maintenance_issue_goes_from_open_to_assigned_to_resolved() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let worker = login_user(&app).await;
    let admin = login_admin(&app).await;

    // A worker reports it; the status in the request is ignored.
    let req = test::TestRequest::post()
        .uri("/api/maintenance")
        .insert_header(bearer(&worker))
        .set_json(json!({ "warehouseId": 1, "issueType": "EQUIPMENT", "description": "Pallet jack 4 leaks", "status": "RESOLVED", "priority": "LOW" }))
        .to_request();
    let created = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let issue = created["id"].as_i64().unwrap();
    assert_eq!(issue_status(&state.pool, issue).await.as_deref(), Some("OPEN"));

    let (status, body) = put_issue(&app, &admin, format!("/api/maintenance/{issue}/assign"), json!({ "assignee": 3 })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["id"], issue);
    let (assigned_to, assigned_by, assigned_at): (Option<i64>, Option<i64>, Option<String>) =
        sqlx::query_as("SELECT assigned_to, assigned_by, assigned_at FROM maintenance_issues WHERE id = ?")
            .bind(issue)
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!(assigned_to, Some(3));
    assert_eq!(assigned_by, Some(1), "the admin's worker record");
    assert!(assigned_at.is_some());

    let (status, body) = put_issue(&app, &admin, format!("/api/maintenance/{issue}/resolve"), json!({ "resolver": 3, "note": "Resealed" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["message"], "Resolved");
    let (status, resolved_by, notes, created_by): (Option<String>, Option<i64>, Option<String>, i64) =
        sqlx::query_as("SELECT status, resolved_by, resolved_notes, created_by FROM maintenance_issues WHERE id = ?")
            .bind(issue)
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!((status.as_deref(), resolved_by, notes.as_deref(), created_by), (Some("RESOLVED"), Some(3), Some("Resealed"), WORKER_USER_ID));

    // A resolved issue can't be assigned or resolved again.
    let (status, body) = put_issue(&app, &admin, format!("/api/maintenance/{issue}/assign"), json!({ "assignee": 2 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["message"].as_str().unwrap().contains("RESOLVED"), "{body}");
    let (status, _) = put_issue(&app, &admin, format!("/api/maintenance/{issue}/resolve"), json!({ "resolver": 2, "note": "again" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[actix_web::test]
async fn bad_maintenance_requests_are_rejected() {
    let state = test_state().await;
    let issue = insert_issue(&state.pool, "OPEN").await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let (status, _) = put_issue(&app, &admin, "/api/maintenance/99999/assign".to_string(), json!({ "assignee": 2 })).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, body) = put_issue(&app, &admin, format!("/api/maintenance/{issue}/assign"), json!({ "assignee": 99 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, _) = put_issue(&app, &admin, format!("/api/maintenance/{issue}/resolve"), json!({ "resolver": 99, "note": "x" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(issue_status(&state.pool, issue).await.as_deref(), Some("OPEN"));

    for body in [
        json!({ "warehouseId": 99, "issueType": "EQUIPMENT", "description": "x", "priority": "LOW" }),
        json!({ "warehouseId": 1, "issueType": " ", "description": "x", "priority": "LOW" }),
    ] {
        let req = test::TestRequest::post().uri("/api/maintenance").insert_header(bearer(&admin)).set_json(&body).to_request();
        assert_eq!(test::call_service(&app, req).await.status(), StatusCode::BAD_REQUEST, "{body}");
    }
}

// ---------------------------------------------------------------- Health check details

#[actix_web::test]
async fn health_check_reports_the_database() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let resp = test::call_service(&app, test::TestRequest::get().uri("/healthcheck").to_request()).await;
    assert_eq!(expect_status(resp, StatusCode::OK).await, json!({ "status": "ok", "database": "ok" }));
}

#[actix_web::test]
async fn health_check_is_503_when_the_database_is_down() {
    let state: AppState = test_state().await;
    let app = test_app(&state).await;
    state.pool.close().await;

    let resp = test::call_service(&app, test::TestRequest::get().uri("/healthcheck").to_request()).await;
    let body = expect_status(resp, StatusCode::SERVICE_UNAVAILABLE).await;
    assert_eq!(body["database"], "unavailable");
}
