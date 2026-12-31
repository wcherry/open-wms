//! Group E step E1: ABC velocity analysis (agent_docs/design.md §20.1).
//!
//! Warehouse 3 gets its own items, locations and stock, and a pick history written straight into
//! the ledger (it is append-only, so rows can be added with any time).

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

async fn call<S, B>(app: &S, req: test::TestRequest, token: &str, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    expect_status(test::call_service(app, req.insert_header(bearer(token)).to_request()).await, expected).await
}

async fn exec(state: &AppState, sql: &str) -> i64 {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap().last_insert_rowid()
}

async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

async fn setting(state: &AppState, name: &str, value: &str) {
    exec(state, &format!("DELETE FROM settings WHERE warehouse_id = 3 AND name = '{name}'")).await;
    exec(state, &format!("INSERT INTO settings (warehouse_id, name, value) VALUES (3, '{name}', '{value}')")).await;
    state.reload_settings().await.unwrap();
}

/// A location in warehouse 3 holding `qty` of `sku`, last counted 10 days ago.
async fn location(state: &AppState, name: &str, sku: &str, qty: i64) -> i64 {
    let id = exec(
        state,
        &format!(
            "INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, capacity)
             VALUES ('{name}', 'VEL', 'SHELF', '{name}', 3, 10, 10, 10, 1)"
        ),
    )
    .await;
    exec(state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id) VALUES ('STORED', 3, '{sku}', {qty}, {id})")).await;
    exec(state, &format!("INSERT INTO cycle_counts (warehouse_id, storage_id, scheduled_for, status, counted_at) VALUES (3, {id}, date('now', '-10 days'), 'COUNTED', datetime('now', '-10 days'))")).await;
    id
}

/// `n` picks of `qty` each of `sku`, `days` ago.
async fn picks(state: &AppState, sku: &str, n: i64, qty: i64, days: i64) {
    for _ in 0..n {
        let reference = scalar(state, "SELECT COALESCE(MAX(ref_id), 100000) + 1 FROM inventory_transactions WHERE ref_type = 'PICK'").await;
        exec(
            state,
            &format!(
                "INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, from_status, to_status, ref_type, ref_id, unit_cost, created_at)
                 VALUES (3, 'PICK', '{sku}', 0, {qty}, 0, 'STORED', 'PICKED', 'PICK', {reference}, 2.5, datetime('now', '-{days} days'))"
            ),
        )
        .await;
    }
}

async fn setup(state: &AppState) {
    exec(state, "UPDATE lots SET active = false WHERE warehouse_id = 3").await;
    for sku in ["V1", "V2", "V3", "VN"] {
        // 5 × 5 × 5: a 10 × 10 × 10 shelf holds 8
        exec(state, &format!("INSERT INTO items (sku, name, default_uom, default_uom_width, default_uom_height, default_uom_depth) VALUES ('{sku}', 'Item {sku}', 'Each', 5, 5, 5)")).await;
    }
    // 10 pick lines in the window: V1 8 (45 units each), V2 1 (100 units), V3 1 (1 unit); VN only in stock
    picks(state, "V1", 8, 45, 5).await;
    picks(state, "V2", 1, 100, 20).await;
    picks(state, "V3", 1, 1, 60).await;
    // Outside the 90-day window
    picks(state, "VN", 5, 10, 120).await;
}

fn row<'a>(page: &'a Value, sku: &str) -> &'a Value {
    page["rows"].as_array().unwrap().iter().find(|r| r["sku"] == sku).unwrap_or_else(|| panic!("{sku} in {page}"))
}

#[actix_web::test]
async fn skus_are_classed_by_pick_lines_and_a_locked_class_survives_a_run() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    setup(&state).await;
    for (name, sku) in [("VL1", "V1"), ("VL2", "V2"), ("VL3", "V3"), ("VLN", "VN")] {
        location(&state, name, sku, 20).await;
    }

    call(&app, test::TestRequest::post().uri("/api/velocity/run").set_json(json!({"warehouseId": 3})), &user, StatusCode::FORBIDDEN).await;
    let run = call(&app, test::TestRequest::post().uri("/api/velocity/run").set_json(json!({"warehouseId": 3})), &admin, StatusCode::OK).await;
    assert_eq!((run["basis"].as_str(), run["windowDays"].as_i64()), (Some("PICK_LINES"), Some(90)));
    assert_eq!((run["a"].as_i64(), run["b"].as_i64(), run["c"].as_i64(), run["n"].as_i64(), run["changed"].as_i64()), (Some(1), Some(2), Some(0), Some(1), Some(4)), "{run}");

    let page = call(&app, test::TestRequest::get().uri("/api/velocity?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!(page["total"], 4);
    let v1 = row(&page, "V1");
    assert_eq!((v1["abcClass"].as_str(), v1["rank"].as_i64(), v1["pickLines"].as_i64(), v1["units"].as_i64()), (Some("A"), Some(1), Some(8), Some(360)));
    assert_eq!(v1["avgDailyUnits"], 4.0);
    assert_eq!(v1["value"], 900.0);
    assert_eq!(v1["itemName"], "Item V1");
    // V2 and V3 tie on one line each: the same rank and class, after 80 % of the lines
    let (v2, v3) = (row(&page, "V2"), row(&page, "V3"));
    assert_eq!((v2["rank"].as_i64(), v3["rank"].as_i64(), v2["abcClass"].as_str(), v3["abcClass"].as_str()), (Some(2), Some(2), Some("B"), Some("B")));
    assert_eq!(v2["shareBefore"], 80.0);
    assert_eq!((row(&page, "VN")["abcClass"].as_str(), row(&page, "VN")["pickLines"].as_i64()), (Some("N"), Some(0)), "its picks are outside the window");
    // Filters; value only with VIEW_FINANCIALS
    let a = call(&app, test::TestRequest::get().uri("/api/velocity?warehouseId=3&class=a"), &user, StatusCode::OK).await;
    assert_eq!(a["rows"].as_array().unwrap().len(), 1);
    assert!(a["rows"][0]["value"].is_null(), "{a}");
    assert_eq!(call(&app, test::TestRequest::get().uri("/api/velocity?warehouseId=3&sku=V"), &admin, StatusCode::OK).await["total"], 4);
    call(&app, test::TestRequest::get().uri("/api/velocity?warehouseId=3&class=Z"), &admin, StatusCode::BAD_REQUEST).await;

    // Lock V3 as A; unknown SKUs and classes are refused
    call(&app, test::TestRequest::put().uri("/api/velocity/3/NOPE/class").set_json(json!({"abcClass": "A"})), &admin, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::put().uri("/api/velocity/3/V3/class").set_json(json!({"abcClass": "Q"})), &admin, StatusCode::BAD_REQUEST).await;
    let locked = call(&app, test::TestRequest::put().uri("/api/velocity/3/V3/class").set_json(json!({"abcClass": "a"})), &admin, StatusCode::OK).await;
    assert_eq!((locked["abcClass"].as_str(), locked["computedClass"].as_str(), locked["classLocked"].as_bool()), (Some("A"), Some("B"), Some(true)));

    // By units (461): V1's 360 come first, V2's 100 start at 78 %: both A; V3's 1 unit is at
    // 99.8 %, C, but it stays A, locked
    setting(&state, "abc_basis", "UNITS").await;
    let run = call(&app, test::TestRequest::post().uri("/api/velocity/run").set_json(json!({"warehouseId": 3})), &admin, StatusCode::OK).await;
    assert_eq!(run["changed"], 1, "only V2 changed; V3 is locked: {run}");
    let page = call(&app, test::TestRequest::get().uri("/api/velocity?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!(row(&page, "V2")["abcClass"], "A");
    assert_eq!(row(&page, "V1")["abcClass"], "A");
    let v3 = row(&page, "V3");
    assert_eq!((v3["abcClass"].as_str(), v3["computedClass"].as_str(), v3["classLocked"].as_bool()), (Some("A"), Some("C"), Some(true)));
    // History: the first classes, the lock, and this run's changes only
    let history: Vec<(String, Option<String>, String, String)> =
        sqlx::query_as("SELECT sku, old_class, new_class, source FROM item_velocity_history WHERE warehouse_id = 3 ORDER BY id").fetch_all(&state.pool).await.unwrap();
    assert_eq!(history.len(), 4 + 1 + 1, "{history:?}");
    assert!(history.contains(&("V3".into(), Some("B".into()), "A".into(), "MANUAL".into())));
    assert!(history.contains(&("V2".into(), Some("B".into()), "A".into(), "RUN".into())));

    // The report: per class, the curve, and the last run's changes
    let report = call(&app, test::TestRequest::get().uri("/api/velocity/report?warehouseId=3"), &user, StatusCode::OK).await;
    assert_eq!(report["settings"]["basis"], "UNITS");
    let class_a = report["classes"].as_array().unwrap().iter().find(|c| c["abcClass"] == "A").unwrap();
    assert_eq!((class_a["skus"].as_i64(), class_a["units"].as_i64()), (Some(3), Some(461)));
    assert!(class_a["value"].is_null(), "no VIEW_FINANCIALS: {class_a}");
    assert_eq!(report["pareto"][0]["sku"], "V1");
    assert_eq!(report["pareto"].as_array().unwrap().last().unwrap()["cumulativePct"], 100.0);
    let changed: Vec<&str> = report["changes"].as_array().unwrap().iter().map(|c| c["sku"].as_str().unwrap()).collect();
    assert!(changed.contains(&"V2") && !changed.contains(&"V1") && !changed.contains(&"VN"), "{changed:?}");

    // Unlocking goes back to the computed class
    let back = call(&app, test::TestRequest::put().uri("/api/velocity/3/V3/class").set_json(json!({"abcClass": null})), &admin, StatusCode::OK).await;
    assert_eq!((back["abcClass"].as_str(), back["classLocked"].as_bool()), (Some("C"), Some(false)));

    // CSV of every row
    let csv = test::call_service(&app, test::TestRequest::get().uri("/api/velocity?warehouseId=3&format=csv").insert_header(bearer(&admin)).to_request()).await;
    let body = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(body.starts_with("sku,item,class") && body.lines().count() == 5 && body.contains(",value"), "{body}");
}

#[actix_web::test]
async fn counts_follow_the_class_and_faces_get_min_and_max_from_demand() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let l1 = location(&state, "VL1", "V1", 20).await;
    let l2 = location(&state, "VL2", "V2", 20).await;
    let ln = location(&state, "VLN", "VN", 20).await;
    call(&app, test::TestRequest::post().uri("/api/velocity/run").set_json(json!({"warehouseId": 3})), &admin, StatusCode::OK).await;

    // Counted 10 days ago: A every 7 days is due, B every 60 and N (the base 30) aren't
    setting(&state, "cycle_count_interval_days_a", "7").await;
    crate::cycle_counts::schedule_due_counts(&state).await.unwrap();
    let pending = |id: i64| format!("SELECT COUNT(*) FROM cycle_counts WHERE storage_id = {id} AND status = 'PENDING'");
    assert_eq!((scalar(&state, &pending(l1)).await, scalar(&state, &pending(l2)).await, scalar(&state, &pending(ln)).await), (1, 0, 0));
    // B every 5 days
    setting(&state, "cycle_count_interval_days_b", "5").await;
    crate::cycle_counts::schedule_due_counts(&state).await.unwrap();
    assert_eq!(scalar(&state, &pending(l2)).await, 1);
    // B counts off (0): a B-only location isn't counted; N still by the base interval
    exec(&state, &format!("UPDATE cycle_counts SET status = 'CANCELLED' WHERE storage_id = {l2} AND status = 'PENDING'")).await;
    setting(&state, "cycle_count_interval_days_b", "0").await;
    setting(&state, "cycle_count_interval_days", "9").await;
    crate::cycle_counts::schedule_due_counts(&state).await.unwrap();
    assert_eq!((scalar(&state, &pending(l2)).await, scalar(&state, &pending(ln)).await), (0, 1));

    // A face for V1 (4 a day): min 4, max 12, but only 8 fit on the shelf
    let face = exec(&state, &format!("INSERT INTO pick_faces (warehouse_id, storage_id, sku, min_qty, max_qty) VALUES (3, {l1}, 'V1', 1, 2)")).await;
    exec(&state, &format!("INSERT INTO pick_faces (warehouse_id, storage_id, sku, min_qty, max_qty) VALUES (3, {ln}, 'VN', 1, 2)")).await;
    let s = call(&app, test::TestRequest::get().uri("/api/velocity/face-suggestions?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!(s.as_array().unwrap().len(), 1, "VN isn't picked: no suggestion {s}");
    let f = &s[0];
    assert_eq!(f["faceId"], face);
    assert_eq!((f["suggestedMin"].as_i64(), f["suggestedMax"].as_i64(), f["fitsUnits"].as_i64(), f["capped"].as_bool()), (Some(4), Some(8), Some(8), Some(true)), "{f}");
    assert_eq!((f["minQty"].as_i64(), f["maxQty"].as_i64()), (Some(1), Some(2)), "nothing changes by itself");
    setting(&state, "face_max_days", "1").await;
    let s = call(&app, test::TestRequest::get().uri("/api/velocity/face-suggestions?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!((s[0]["suggestedMax"].as_i64(), s[0]["capped"].as_bool()), (Some(4), Some(false)));
}

#[actix_web::test]
async fn the_daily_job_runs_once_a_day() {
    let state = test_state().await;
    setup(&state).await;
    exec(&state, "INSERT INTO settings (warehouse_id, name, value) VALUES (0, 'abc_run_hour', '0') ON CONFLICT DO NOTHING").await;
    exec(&state, "UPDATE settings SET value = '0' WHERE warehouse_id = 0 AND name = 'abc_run_hour'").await;
    state.reload_settings().await.unwrap();
    assert!(crate::rules::daily::claim(&state, "TEST", 0).await.unwrap());
    assert!(!crate::rules::daily::claim(&state, "TEST", 0).await.unwrap(), "once a day");
    // Yesterday's run doesn't stop today's
    exec(&state, "UPDATE job_runs SET last_run_on = date('now', '-1 day') WHERE job = 'TEST'").await;
    assert!(crate::rules::daily::claim(&state, "TEST", 0).await.unwrap());
    // The velocity job ranks every warehouse
    crate::rules::daily::daily_jobs(&state).await.unwrap();
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM item_velocity WHERE warehouse_id = 3 AND sku = 'V1' AND abc_class = 'A'").await, 1);
    let note: String = sqlx::query_scalar("SELECT note FROM job_runs WHERE job = 'VELOCITY'").fetch_one(&state.pool).await.unwrap();
    assert!(note.ends_with("SKUs"), "{note}");
}

#[actix_web::test]
async fn a_new_location_waits_an_interval_for_its_first_count() {
    // KI-121: never counted, made today, holding stock: not due; made 40 days ago: due (base 30)
    let state = test_state().await;
    let mut ids = Vec::new();
    for (name, age) in [("NEW-LOC", 0), ("OLD-LOC", 40)] {
        let id = exec(&state, &format!(
            "INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, capacity, created_at)
             VALUES ('{name}', 'VEL', 'SHELF', '{name}', 3, 10, 10, 10, 1, datetime('now', '-{age} days'))"
        )).await;
        exec(&state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id) VALUES ('STORED', 3, '1000-1000-01', 5, {id})")).await;
        ids.push(id);
    }
    crate::cycle_counts::schedule_due_counts(&state).await.unwrap();
    let pending = |id: i64| format!("SELECT COUNT(*) FROM cycle_counts WHERE storage_id = {id} AND status = 'PENDING'");
    assert_eq!((scalar(&state, &pending(ids[0])).await, scalar(&state, &pending(ids[1])).await), (0, 1));
}
