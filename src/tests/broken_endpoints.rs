//! Known-failing tests for every endpoint marked ❌ (broken) or 🔌 (not routed) in
//! agent_docs/feature-index.md (task T4).
//!
//! Each test states the correct behaviour and is `#[ignore]`d with the Phase 2 task that
//! fixes it, so `cargo test` stays green. Run them with:
//!
//!     cargo test -- --ignored
//!
//! When a task's fix lands, delete the test's `#[ignore]` line so it runs with every
//! `cargo test`.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::json;
use sqlx::SqlitePool;

use super::harness::*;

// Seed facts (migrations/seed/9000_demo_data.sql): user 2 (jblack) is worker 2 in warehouse 1;
// pallet 1 is on load 1 and has one lot.
const WORKER_USER_ID: i64 = 2;
const WORKER_ID: i64 = 2;

/// Gives `user_id` a badge that the badge login can use.
async fn insert_badge(pool: &SqlitePool, user_id: i64, code: &str, pin: &str, device: &str) {
    sqlx::query("INSERT INTO user_devices (user_id, badge_code, badge_pin, device_id) VALUES (?, ?, ?, ?)")
        .bind(user_id)
        .bind(code)
        .bind(pin)
        .bind(device)
        .execute(pool)
        .await
        .expect("insert badge");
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

// ---------------------------------------------------------------- Auth

#[actix_web::test]
#[ignore = "T7 / KI-1: POST /api/pin/login is not registered in auth::configure()"]
async fn badge_pin_login_returns_a_token() {
    let state = test_state().await;
    insert_badge(&state.pool, WORKER_USER_ID, "BADGE-0002", "1234", "test-device").await;
    let app = test_app(&state).await;

    let req = test::TestRequest::post()
        .uri("/api/pin/login")
        .set_json(json!({ "badgeCode": "BADGE-0002", "badgePin": "1234", "deviceId": "test-device" }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    let body = expect_status(resp, StatusCode::OK).await;
    assert!(body["token"].as_str().is_some_and(|t| !t.is_empty()), "no token in {body}");
}

// ---------------------------------------------------------------- Warehouses / workers

#[actix_web::test]
#[ignore = "T12 / KI-9: update_pin writes workers.badge_pin, but the PIN lives in user_devices"]
async fn setting_a_worker_badge_pin_saves_it_on_the_workers_device() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let req = test::TestRequest::patch()
        .uri(&format!("/api/workers/{WORKER_ID}/pin"))
        .insert_header(bearer(&admin))
        .set_json(json!({ "badgeCode": "BADGE-0002", "badgePin": "4321" }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
    let pin: Option<String> = sqlx::query_scalar(
        "SELECT badge_pin FROM user_devices WHERE user_id = ? AND badge_code = 'BADGE-0002'",
    )
    .bind(WORKER_USER_ID)
    .fetch_optional(&state.pool)
    .await
    .unwrap()
    .flatten();
    assert_eq!(pin.as_deref(), Some("4321"));
}

#[actix_web::test]
#[ignore = "T11 / KI-6: the timesheet query uses MySQL's TIMESTAMPDIFF, which SQLite lacks"]
async fn timesheets_return_the_seeded_punches() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    // The seeded punches are in the week of Monday 5 February 2024.
    let req = test::TestRequest::get()
        .uri("/api/workers/timeclocks?startWeek=2024-02-05")
        .insert_header(bearer(&admin))
        .to_request();
    let resp = test::call_service(&app, req).await;

    let timesheets = expect_status(resp, StatusCode::OK).await;
    assert!(
        timesheets.as_array().is_some_and(|t| !t.is_empty()),
        "expected timesheets for the seeded punches, got {timesheets}"
    );
}

// ---------------------------------------------------------------- Loads

#[actix_web::test]
#[ignore = "T13 / KI-8: SQLite rejects the qualified `SET lots.updated_by` column"]
async fn receiving_a_pallet_marks_its_lots_received() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::put()
        .uri("/api/load/1/receive/1")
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
#[ignore = "T14 / KI-7: the INSERT has 13 placeholders for 7 binds"]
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
#[ignore = "T14 / KI-7: assign SQL has a mismatched quote, MySQL now(), a missing column and an extra `)`"]
async fn assigning_a_maintenance_issue_marks_it_assigned() {
    let state = test_state().await;
    let issue = insert_issue(&state.pool, "OPEN").await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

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
#[ignore = "T14 / KI-7: resolve SQL has a mismatched quote, MySQL now() and a missing comma"]
async fn resolving_a_maintenance_issue_marks_it_resolved() {
    let state = test_state().await;
    let issue = insert_issue(&state.pool, "ASSIGNED").await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::put()
        .uri(&format!("/api/maintenance/{issue}/resolve"))
        .insert_header(bearer(&user))
        .set_json(json!({ "resolver": WORKER_ID, "note": "Replaced the battery" }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
    assert_eq!(issue_status(&state.pool, issue).await.as_deref(), Some("RESOLVED"));
}

// ---------------------------------------------------------------- Mobile

#[actix_web::test]
#[ignore = "T8 / KI-2: find_worker_info joins `worker_shifts`; the table is `shift_workers`"]
async fn mobile_worker_returns_the_logged_in_workers_info() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::get()
        .uri("/api/mobile/worker")
        .insert_header(bearer(&user))
        .to_request();
    let resp = test::call_service(&app, req).await;

    let info = expect_status(resp, StatusCode::OK).await;
    assert_eq!(info["workerId"].as_i64(), Some(WORKER_ID), "body: {info}");
}

/// T9 replaces this with on-time / early / late cases, following the rules in
/// agent_docs/design.md §12 (punches go to `timeclock`, and clock-in requires a shift).
#[actix_web::test]
#[ignore = "T9 / KI-3: depends on find_worker_info (KI-2); writes shift_workers, not the punch store"]
async fn mobile_clock_in_succeeds() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::put()
        .uri("/api/mobile/worker/timecard/IN")
        .insert_header(bearer(&user))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
}

#[actix_web::test]
#[ignore = "T10 / KI-4: get_worker_timecard is not registered in mobile::configure()"]
async fn mobile_timecard_is_routed() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::get()
        .uri("/api/mobile/worker/timecard")
        .insert_header(bearer(&user))
        .to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
}

// ---------------------------------------------------------------- Health check

#[actix_web::test]
#[ignore = "T16 / KI-11: the handler extracts a path parameter the route doesn't have"]
async fn health_check_returns_ok() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let req = test::TestRequest::get().uri("/healthcheck").to_request();
    let resp = test::call_service(&app, req).await;

    expect_status(resp, StatusCode::OK).await;
}
