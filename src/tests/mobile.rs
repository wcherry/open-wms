//! Mobile worker flow: badge login (T7), worker profile and shifts (T8), clock in/out
//! rules (T9, agent_docs/design.md §12) and the weekly timecard (T10).

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};
use sqlx::SqlitePool;

use super::harness::*;

// Seed facts: user 2 (jblack) is worker 2, in warehouse 1, on shift 1 (08:00-16:00 UTC) for
// the seven days from the day the demo data is loaded. Every demo user has a badge
// (migrations/seed/9001_demo_badges_and_shifts.sql).
const WORKER_USER_ID: i64 = 2;
const WORKER_ID: i64 = 2;
const WORKER_BADGE: &str = "00000000-0000-4000-8000-000000000002";
const DEMO_PIN: &str = "1234";
const DEMO_DEVICE: &str = "1111-2222-3333-4444";

/// Removes the worker's seeded shift assignments, so a test controls exactly which shifts exist.
async fn clear_assignments(pool: &SqlitePool, worker_id: i64) {
    sqlx::query("DELETE FROM shift_workers WHERE worker_id = ?")
        .bind(worker_id)
        .execute(pool)
        .await
        .expect("clear assignments");
}

/// Assigns the worker to a new shift in warehouse 2 running from `start_min` to `end_min`
/// minutes from now, and returns the `shift_workers` id. `n` keeps shift ids unique.
async fn assign_shift(pool: &SqlitePool, worker_id: i64, n: i64, start_min: i64, end_min: i64) -> i64 {
    let shift_id: i64 = sqlx::query_scalar(
        "INSERT INTO shifts (warehouse_id, shift_id, start_time, end_time)
         VALUES (2, date('now') || '-' || ?, datetime('now', ? || ' minutes'), datetime('now', ? || ' minutes'))
         RETURNING id",
    )
    .bind(n)
    .bind(start_min)
    .bind(end_min)
    .fetch_one(pool)
    .await
    .expect("insert shift");
    sqlx::query_scalar("INSERT INTO shift_workers (shift_id, worker_id) VALUES (?, ?) RETURNING id")
        .bind(shift_id)
        .bind(worker_id)
        .fetch_one(pool)
        .await
        .expect("assign shift")
}

/// Starts an open punch for the user on the given assignment, an hour ago.
async fn insert_open_punch(pool: &SqlitePool, user_id: i64, shift_worker_id: i64) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO timeclock (user_id, clock_in, shift_worker_id) VALUES (?, datetime('now', '-60 minutes'), ?) RETURNING id",
    )
    .bind(user_id)
    .bind(shift_worker_id)
    .fetch_one(pool)
    .await
    .expect("insert punch")
}

/// (shift_worker_id, clock_out) of the user's punches, oldest first.
/// The user's punches made by the test (the demo data's are from yesterday or before).
async fn punches(pool: &SqlitePool, user_id: i64) -> Vec<(Option<i64>, Option<String>)> {
    sqlx::query_as("SELECT shift_worker_id, clock_out FROM timeclock WHERE user_id = ? AND clock_in > datetime('now', '-12 hours') ORDER BY id")
        .bind(user_id)
        .fetch_all(pool)
        .await
        .expect("read punches")
}

async fn clock<S, B>(app: &S, token: &str, direction: &str) -> ServiceResponse<B>
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let req = test::TestRequest::put()
        .uri(&format!("/api/mobile/worker/timecard/{direction}"))
        .insert_header(bearer(token))
        .to_request();
    test::call_service(app, req).await
}

// ---------------------------------------------------------------- T7: badge login

#[actix_web::test]
async fn badge_pin_login_returns_a_token_that_works() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let req = test::TestRequest::post()
        .uri("/api/pin/login")
        .set_json(json!({ "badgeCode": WORKER_BADGE, "badgePin": DEMO_PIN, "deviceId": DEMO_DEVICE }))
        .to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let token = body["token"].as_str().expect("token in body");
    assert_eq!(body["user"]["username"], "jblack");

    let req = test::TestRequest::get().uri("/api/mobile/worker").insert_header(bearer(token)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
}

#[actix_web::test]
async fn badge_pin_login_rejects_a_wrong_pin() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let req = test::TestRequest::post()
        .uri("/api/pin/login")
        .set_json(json!({ "badgeCode": WORKER_BADGE, "badgePin": "9999", "deviceId": DEMO_DEVICE }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

// ---------------------------------------------------------------- T8: profile, shifts, schedules

#[actix_web::test]
async fn mobile_worker_returns_the_workers_info_and_next_shift() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::get().uri("/api/mobile/worker").insert_header(bearer(&user)).to_request();
    let info = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;

    assert_eq!(info["workerId"].as_i64(), Some(WORKER_ID), "body: {info}");
    assert_eq!(info["username"], "jblack");
    assert!(info["shiftStart"].is_string() && info["shiftEnd"].is_string(), "no seeded shift in {info}");
    assert!(info["clockIn"].is_null() && info["clockOut"].is_null(), "body: {info}");
}

#[actix_web::test]
async fn mobile_worker_is_not_found_for_a_user_who_is_not_a_worker() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let token = login(&app, "hware").await; // user 6 has no worker record

    let req = test::TestRequest::get().uri("/api/mobile/worker").insert_header(bearer(&token)).to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[actix_web::test]
async fn mobile_worker_shifts_return_the_seeded_shifts() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::get()
        .uri("/api/mobile/worker/shifts?daysMax=7")
        .insert_header(bearer(&user))
        .to_request();
    let shifts = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let shifts = shifts.as_array().expect("array");

    assert!(shifts.len() >= 6, "expected about a week of shifts, got {}", shifts.len());
    for shift in shifts {
        assert_eq!(shift["shiftNumber"], 1, "shift: {shift}");
        assert_eq!(shift["warehouseId"], 1, "shift: {shift}");
    }
}

#[actix_web::test]
async fn schedules_list_the_seeded_shift_assignments() {
    let state = test_state().await;
    let (first, last): (String, String) = sqlx::query_as("SELECT date('now'), date('now', '+6 days')")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let req = test::TestRequest::get()
        .uri(&format!("/api/schedules?warehouseId=1&startDate={first}&endDate={last}"))
        .insert_header(bearer(&admin))
        .to_request();
    let schedules = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let schedules = schedules.as_array().expect("array");

    // 5 workers x 7 days, each on shift 1.
    assert_eq!(schedules.len(), 35);
    let first_row = &schedules[0];
    assert_eq!(first_row["shiftId"], format!("{first}-1"), "row: {first_row}");
    assert!(first_row["workerId"].is_i64() && first_row["startDate"].is_string(), "row: {first_row}");
}

// ---------------------------------------------------------------- T9: clock in

#[actix_web::test]
async fn clock_in_within_the_early_window_links_the_punch_to_the_shift() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    let shift = assign_shift(&state.pool, WORKER_ID, 1, 5, 485).await; // starts in 5 min; early window is 10
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let info = expect_status(clock(&app, &user, "IN").await, StatusCode::OK).await;

    assert!(info["clockIn"].is_string() && info["clockOut"].is_null(), "body: {info}");
    assert_eq!(punches(&state.pool, WORKER_USER_ID).await, vec![(Some(shift), None)]);
}

#[actix_web::test]
async fn clock_in_too_early_is_refused() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    assign_shift(&state.pool, WORKER_ID, 1, 30, 510).await; // starts in 30 min
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let resp = clock(&app, &user, "IN").await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(punches(&state.pool, WORKER_USER_ID).await.is_empty());
}

#[actix_web::test]
async fn clock_in_late_is_accepted() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    let shift = assign_shift(&state.pool, WORKER_ID, 1, -30, 450).await; // started 30 min ago
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    expect_status(clock(&app, &user, "IN").await, StatusCode::OK).await;

    assert_eq!(punches(&state.pool, WORKER_USER_ID).await, vec![(Some(shift), None)]);
}

#[actix_web::test]
async fn clock_in_without_a_shift_is_refused() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    assign_shift(&state.pool, WORKER_ID, 1, -600, -120).await; // ended 2 hours ago
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let resp = clock(&app, &user, "IN").await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(punches(&state.pool, WORKER_USER_ID).await.is_empty());
}

#[actix_web::test]
async fn clock_in_twice_is_refused() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    let shift = assign_shift(&state.pool, WORKER_ID, 1, -30, 450).await;
    insert_open_punch(&state.pool, WORKER_USER_ID, shift).await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let resp = clock(&app, &user, "IN").await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert_eq!(punches(&state.pool, WORKER_USER_ID).await.len(), 1);
}

// ---------------------------------------------------------------- T9: clock out

#[actix_web::test]
async fn clock_out_within_the_early_window_closes_the_punch() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    let shift = assign_shift(&state.pool, WORKER_ID, 1, -475, 5).await; // ends in 5 min
    insert_open_punch(&state.pool, WORKER_USER_ID, shift).await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let info = expect_status(clock(&app, &user, "OUT").await, StatusCode::OK).await;

    assert!(info["clockOut"].is_string(), "body: {info}");
    let punches = punches(&state.pool, WORKER_USER_ID).await;
    assert_eq!(punches.len(), 1);
    assert!(punches[0].1.is_some(), "punch still open");
}

#[actix_web::test]
async fn clock_out_too_early_is_refused() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    let shift = assign_shift(&state.pool, WORKER_ID, 1, -420, 60).await; // ends in an hour
    insert_open_punch(&state.pool, WORKER_USER_ID, shift).await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let resp = clock(&app, &user, "OUT").await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert_eq!(punches(&state.pool, WORKER_USER_ID).await, vec![(Some(shift), None)]);
}

#[actix_web::test]
async fn clock_out_late_is_accepted() {
    let state = test_state().await;
    clear_assignments(&state.pool, WORKER_ID).await;
    let shift = assign_shift(&state.pool, WORKER_ID, 1, -510, -30).await; // ended 30 min ago
    insert_open_punch(&state.pool, WORKER_USER_ID, shift).await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    expect_status(clock(&app, &user, "OUT").await, StatusCode::OK).await;

    assert!(punches(&state.pool, WORKER_USER_ID).await[0].1.is_some(), "punch still open");
}

#[actix_web::test]
async fn clock_out_when_not_clocked_in_is_refused() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let resp = clock(&app, &user, "OUT").await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[actix_web::test]
async fn clock_with_an_unknown_direction_is_refused() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let resp = clock(&app, &user, "SIDEWAYS").await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

// ---------------------------------------------------------------- T10: timecard

#[actix_web::test]
async fn timecard_groups_the_weeks_punches_by_day() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let token = login(&app, "tjones").await; // user 3 has seeded punches Mon 5 - Fri 9 Feb 2024

    let req = test::TestRequest::get()
        .uri("/api/mobile/worker/timecard?startDate=2024-02-05&endDate=2024-02-11")
        .insert_header(bearer(&token))
        .to_request();
    let card = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;

    let day = |name: &str| card[name].as_array().unwrap_or_else(|| panic!("no {name} in {card}")).clone();
    for weekday in ["monday", "tuesday", "wenesday", "thursday", "friday"] {
        assert_eq!(day(weekday).len(), 2, "{weekday}: {card}");
    }
    assert!(day("saturday").is_empty() && day("sunday").is_empty());

    let monday = day("monday");
    assert_eq!(monday[0], json!({ "clockIn": "12:00:00", "clockOut": "16:00:00", "hours": 4.0 }));
    // Mon 10h, Tue 8h, Wed 9h, Thu 8h, Fri 8h: overtime is time past 8 hours a day.
    assert_eq!(card["normalHours"], json!(40.0));
    assert_eq!(card["overtimeHours"], json!(3.0));
}

#[actix_web::test]
async fn timecard_is_empty_for_a_week_without_punches() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::get()
        .uri("/api/mobile/worker/timecard?startDate=2024-02-05&endDate=2024-02-11")
        .insert_header(bearer(&user))
        .to_request();
    let card: Value = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;

    assert_eq!(card["monday"], json!([]));
    assert_eq!(card["normalHours"], json!(0.0));
}
