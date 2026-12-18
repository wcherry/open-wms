//! Group F step F3: labor planning (agent_docs/design.md §21.3).
//!
//! Warehouse 3 has no shifts in the demo data; each test clears its open orders and receiving
//! loads, gives it two shifts tomorrow (08:00–16:00 and 16:00–24:00) and engineered standards,
//! so the only known work is what the test adds.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::Value;

use super::harness::*;
use crate::common::AppState;

async fn exec(state: &AppState, sql: &str) -> i64 {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap().last_insert_rowid()
}

/// Two shifts tomorrow in warehouse 3, jblack and tjones on the first; standards PICK 60 s +
/// 6 s a unit, RECEIVE 120 s, PUTAWAY 180 s. Returns tomorrow's date.
async fn setup(state: &AppState) -> String {
    exec(state, "UPDATE orders SET active = false WHERE warehouse_id = 3").await;
    exec(state, "UPDATE loads SET active = false WHERE warehouse_id = 3").await;
    exec(state, "UPDATE cycle_counts SET active = false WHERE warehouse_id = 3").await;
    exec(state, "UPDATE work_tasks SET active = false WHERE warehouse_id = 3").await;
    for (n, start) in [(1, 8), (2, 16)] {
        exec(
            state,
            &format!(
                "INSERT INTO shifts (warehouse_id, shift_id, start_time, end_time)
                 VALUES (3, date('now', '+1 day') || '-{n}', datetime(date('now', '+1 day'), '+{start} hours'), datetime(date('now', '+1 day'), '+{} hours'))",
                start + 8
            ),
        )
        .await;
    }
    exec(
        state,
        "INSERT INTO shift_workers (shift_id, worker_id)
         SELECT s.id, w.id FROM shifts s, workers w WHERE s.warehouse_id = 3 AND s.shift_id LIKE '%-1' AND w.user_id IN (2, 3)",
    )
    .await;
    for (kind, base, unit) in [("PICK", 60, 6), ("RECEIVE", 120, 0), ("PUTAWAY", 180, 0)] {
        exec(
            state,
            &format!(
                "INSERT INTO labor_standards (warehouse_id, kind, base_seconds, per_unit_seconds, per_line_seconds, per_distance_seconds, source, samples, effective_from)
                 VALUES (3, '{kind}', {base}, {unit}, 0, 0, 'ENGINEERED', 0, datetime('now', '-1 day'))"
            ),
        )
        .await;
    }
    sqlx::query_scalar("SELECT date('now', '+1 day')").fetch_one(&state.pool).await.unwrap()
}

/// An order due tomorrow at noon (100 units to pick) and a receiving load expected tomorrow at
/// 18:00 with one pallet of 10.
async fn add_work(state: &AppState) {
    let order = exec(
        state,
        "INSERT INTO orders (warehouse_id, order_number, requested_ship_date, status) VALUES (3, 'PLAN-1', datetime(date('now', '+1 day'), '+12 hours'), 'NEW')",
    )
    .await;
    exec(state, &format!("INSERT INTO order_lines (order_id, line_number, sku, qty_ordered) VALUES ({order}, 1, '1000-1000-01', 100)")).await;
    let load = exec(
        state,
        "INSERT INTO loads (load_type, status, warehouse_id, expected_delivery) VALUES ('RECEIVING', 'SCHEDULED', 3, datetime(date('now', '+1 day'), '+18 hours'))",
    )
    .await;
    let pallet = exec(state, &format!("INSERT INTO pallets (warehouse_id, load_id) VALUES (3, {load})")).await;
    exec(state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, pallet_id) VALUES ('INCOMING', 3, '1000-1000-01', 10, {pallet})")).await;
}

fn kind<'a>(shift: &'a Value, k: &str) -> &'a Value {
    shift["kinds"].as_array().unwrap().iter().find(|x| x["kind"] == k).unwrap_or(&Value::Null)
}

#[actix_web::test]
async fn plan_places_known_work_and_schedules() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let token = login_admin(&app).await;
    let day = setup(&state).await;
    add_work(&state).await;

    let req = test::TestRequest::get().uri(&format!("/api/labor/plan?warehouseId=3&from={day}&to={day}&utilization=50")).insert_header(bearer(&token));
    let plan = expect_status(test::call_service(&app, req.to_request()).await, StatusCode::OK).await;
    assert_eq!(plan["utilization"], 50.0);
    let shifts = plan["shifts"].as_array().unwrap();
    assert_eq!(shifts.len(), 2, "{plan}");
    let (first, second) = (&shifts[0], &shifts[1]);
    assert_eq!(first["number"], 1);

    // The order is picked in the last shift starting before noon: (60 + 6 × 100) s ÷ 50%
    let pick = kind(first, "PICK");
    assert_eq!(pick["tasks"], 1);
    assert_eq!(pick["units"], 100);
    assert_eq!(pick["requiredHours"], 0.37, "{first}");
    assert_eq!(pick["ableWorkers"], 2);
    // The pallet arrives in the second: receive 120 s and put away 180 s, ÷ 50%
    assert_eq!(kind(second, "RECEIVE")["requiredHours"], 0.07);
    assert_eq!(kind(second, "PUTAWAY")["requiredHours"], 0.1);
    assert!(kind(first, "RECEIVE").is_null());

    // Two workers × (8 h less a 30-minute break); one person covers the work
    assert_eq!(first["workers"], 2);
    assert_eq!(first["hoursPerWorker"], 7.5);
    assert_eq!(first["scheduledHours"], 15.0);
    assert_eq!(first["peopleNeeded"], 1);
    assert_eq!(first["gapPeople"], 1);
    assert_eq!(first["gapHours"], 15.0 - first["neededHours"].as_f64().unwrap());
    // Nobody on the second: short by one person
    assert_eq!(second["workers"], 0);
    assert_eq!(second["peopleNeeded"], 1);
    assert_eq!(second["gapPeople"], -1);
    assert!(second["gapHours"].as_f64().unwrap() < 0.0);

    // What-if: at 100% the same work takes half the hours
    let req = test::TestRequest::get().uri(&format!("/api/labor/plan?warehouseId=3&from={day}&to={day}&utilization=100")).insert_header(bearer(&token));
    let plan = expect_status(test::call_service(&app, req.to_request()).await, StatusCode::OK).await;
    assert_eq!(kind(&plan["shifts"][0], "PICK")["requiredHours"], 0.18);
}

#[actix_web::test]
async fn baseline_is_the_same_shift_in_past_weeks() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let token = login_admin(&app).await;
    let day = setup(&state).await;
    // An hour of standard pick work done a week before, in the first shift's hours
    exec(
        &state,
        "INSERT INTO work_tasks (warehouse_id, kind, status, assigned_to, finished_at, standard_id, standard_seconds, created_by, updated_by)
         VALUES (3, 'PICK', 'DONE', 2, datetime(date('now', '+1 day', '-7 days'), '+10 hours'), 1, 3600, 1, 1)",
    )
    .await;
    let req = test::TestRequest::get().uri(&format!("/api/labor/plan?warehouseId=3&from={day}&to={day}&utilization=50")).insert_header(bearer(&token));
    let plan = expect_status(test::call_service(&app, req.to_request()).await, StatusCode::OK).await;
    let first = &plan["shifts"][0];
    // 1 h at 50% = 2 h, averaged over four weeks
    assert_eq!(kind(first, "PICK")["baselineHours"], 0.5, "{first}");
    assert_eq!(first["requiredHours"], 0.0);
    assert_eq!(first["neededHours"], 0.5);
    assert!(kind(&plan["shifts"][1], "PICK").is_null());
}

#[actix_web::test]
async fn plan_checks_its_input_and_permission() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let req = test::TestRequest::get().uri("/api/labor/plan?warehouseId=1").insert_header(bearer(&user));
    expect_status(test::call_service(&app, req.to_request()).await, StatusCode::FORBIDDEN).await;
    for q in ["utilization=200", "utilization=x", "from=2026-12-10&to=2026-12-01", "from=2026-01-01&to=2026-03-01"] {
        let req = test::TestRequest::get().uri(&format!("/api/labor/plan?warehouseId=1&{q}")).insert_header(bearer(&admin));
        expect_status(test::call_service(&app, req.to_request()).await, StatusCode::BAD_REQUEST).await;
    }
    // Defaults: seven days from today, the demo's three shifts a day in warehouse 1
    let req = test::TestRequest::get().uri("/api/labor/plan?warehouseId=1").insert_header(bearer(&admin));
    let plan = expect_status(test::call_service(&app, req.to_request()).await, StatusCode::OK).await;
    assert_eq!(plan["utilization"], 85.0);
    assert_eq!(plan["shifts"].as_array().unwrap().len(), 21, "{plan}");
}
