//! Phase 2 operational intelligence (agent_docs/design.md §14): the new rules and exception
//! codes, resolve actions, notifications, cycle counts, the dashboard, reports and audit history.
//!
//! Besides the Phase 1 demo data (see `workflows.rs`), seed 9003 gives the strawberries
//! (1000-1000-01) a safety stock of 200 against 110 stored, unit costs for every item, an in-app
//! subscription for the admin (user 1), and a pending count of Fresh Veggies, which holds the
//! strawberry lots DEMO-S-0001 (50) and DEMO-S-0002 (60).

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

async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

async fn run_rules(state: &AppState) {
    crate::rules::operations_rules::operations_rules(state).await.unwrap();
}

/// The open exception with this code and ref.
async fn open_exception(state: &AppState, code: i32, ref_id: i64) -> Option<i64> {
    sqlx::query_scalar("SELECT id FROM exceptions WHERE code = ? AND ref_id = ? AND status = 'NEW'")
        .bind(code)
        .bind(ref_id)
        .fetch_optional(&state.pool)
        .await
        .unwrap()
}

/// The lot on a demo pallet, e.g. DEMO-S-0002.
async fn lot_on(state: &AppState, pallet_code: &str) -> i64 {
    sqlx::query_scalar("SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = ?")
        .bind(pallet_code)
        .fetch_one(&state.pool)
        .await
        .unwrap()
}

async fn load_id(state: &AppState, reference: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM loads WHERE reference_number = ?").bind(reference).fetch_one(&state.pool).await.unwrap()
}

// ---------------------------------------------------------------- Codes and rules

#[actix_web::test]
async fn every_exception_code_is_documented() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let codes = call(&app, test::TestRequest::get().uri("/api/exceptions/codes"), &user, StatusCode::OK).await;
    let codes = codes.as_array().unwrap();
    assert_eq!(codes.len(), 34);
    // 1–21, Group C's 22–25, Group D's from 26, Group E's 30, Group F's from 31, then Group C's recall notice 33 and Group H's KPI check 34.
    let numbers: Vec<i64> = codes.iter().map(|c| c["code"].as_i64().unwrap()).collect();
    assert_eq!(numbers, (1..=21).chain([22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34]).collect::<Vec<i64>>());
    for c in codes {
        assert!(c["name"].as_str().unwrap().chars().all(|ch| ch.is_ascii_uppercase() || ch == '_'), "{c}");
        assert!(!c["description"].as_str().unwrap().is_empty());
    }
    assert_eq!(codes[4]["name"], "LOW_STOCK");
    assert_eq!(codes[11]["name"], "CYCLE_COUNT_VARIANCE");
}

#[actix_web::test]
async fn low_stock_is_raised_once_and_escalates_to_an_error_when_empty() {
    let state = test_state().await;
    run_rules(&state).await;
    run_rules(&state).await;
    let (level, message): (i32, String) = sqlx::query_as("SELECT level, message FROM exceptions WHERE code = 5 AND ref_id = 1 AND status = 'NEW'")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(level, 1);
    assert!(message.contains("110 on hand") && message.contains("reorder 150"), "{message}");
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM exceptions WHERE code = 5").await, 1);

    // Blueberries with none in stock: an error.
    sqlx::query("UPDATE items SET safety_stock_qty = 10 WHERE sku = '1000-1002-01'").execute(&state.pool).await.unwrap();
    run_rules(&state).await;
    assert_eq!(scalar(&state, "SELECT level FROM exceptions WHERE code = 5 AND ref_id = 4").await, 0);
}

#[actix_web::test]
async fn misplaced_lots_are_reported_and_moved_by_the_resolve_action() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let lot = lot_on(&state, "DEMO-S-0002").await;
    sqlx::query("UPDATE lots SET storage_id = (SELECT id FROM storage_space WHERE name = 'Frozen Veggies' AND warehouse_id = 1) WHERE id = ?")
        .bind(lot)
        .execute(&state.pool)
        .await
        .unwrap();
    run_rules(&state).await;
    let ex = open_exception(&state, 6, lot).await.expect("a temperature mismatch");

    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let actions = actions.as_array().unwrap();
    let fresh: i64 = scalar(&state, "SELECT id FROM storage_space WHERE name = 'Fresh Veggies' AND warehouse_id = 1").await;
    let move_to_fresh = actions.iter().find(|a| a["actionId"] == 60 && a["refId"] == fresh).expect("move to Fresh Veggies is offered");
    assert!(actions.iter().all(|a| a["text"] != "" && !a["text"].as_str().unwrap().contains("Frozen")), "{actions:?}");
    assert_eq!(actions.last().unwrap()["actionId"], 0, "manual is last");

    // An action that wasn't offered is refused.
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 22, "refId": 1 })), &admin, StatusCode::BAD_REQUEST).await;
    // Workers can't resolve.
    let user = login_user(&app).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(move_to_fresh.clone()), &user, StatusCode::FORBIDDEN).await;

    let done = call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(move_to_fresh.clone()), &admin, StatusCode::OK).await;
    assert!(done["message"].as_str().unwrap().contains("Fresh Veggies"), "{done}");
    assert_eq!(scalar(&state, &format!("SELECT storage_id FROM lots WHERE id = {lot}")).await, fresh);
    let (status, action, note): (String, Option<i32>, Option<String>) =
        sqlx::query_as("SELECT status, resolve_action_id, resolve_note FROM exceptions WHERE id = ?").bind(ex).fetch_one(&state.pool).await.unwrap();
    assert_eq!((status.as_str(), action), ("RESOLVED", Some(60)));
    assert!(note.unwrap().contains("Fresh Veggies"));

    // Resolving again is a conflict.
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(move_to_fresh.clone()), &admin, StatusCode::CONFLICT).await;
}

#[actix_web::test]
async fn dock_pallet_and_empty_load_rules_follow_their_settings() {
    let state = test_state().await;
    let recv = load_id(&state, "DEMO-RECV-1").await;
    let ship = load_id(&state, "DEMO-SHIP-1").await;
    // The receiving load has waited 2 hours at its dock; a pallet from it was received 3 hours ago.
    sqlx::query("UPDATE loads SET status = 'AT_DOCK', actual_delivery = datetime('now', '-120 minutes') WHERE id = ?").bind(recv).execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE lots SET status = 'RECEIVED', updated_at = datetime('now', '-180 minutes')
        WHERE pallet_id = (SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001')").execute(&state.pool).await.unwrap();
    // A new shipping load with nothing on it, due in an hour.
    sqlx::query("INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery) VALUES ('SHIPPING', 'SCHEDULED', 1, 'EMPTY-1', datetime('now', '+1 hour'))")
        .execute(&state.pool).await.unwrap();
    let empty = load_id(&state, "EMPTY-1").await;
    run_rules(&state).await;

    assert!(open_exception(&state, 9, recv).await.is_some(), "dock idle");
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;
    assert!(open_exception(&state, 10, pallet).await.is_some(), "not put away");
    assert!(open_exception(&state, 11, empty).await.is_some(), "empty load");
    assert!(open_exception(&state, 11, ship).await.is_none(), "DEMO-SHIP-1 has a line");
    assert!(open_exception(&state, 10, scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0002'").await).await.is_none());

    // The idle-dock action starts unloading.
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let ex = open_exception(&state, 9, recv).await.unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 90, "refId": recv })), &admin, StatusCode::OK).await;
    let status: String = sqlx::query_scalar("SELECT status FROM loads WHERE id = ?").bind(recv).fetch_one(&state.pool).await.unwrap();
    assert_eq!(status, "UNLOADING");

    // With a longer threshold, a fresh wait isn't reported.
    sqlx::query("UPDATE loads SET status = 'AT_DOCK', actual_delivery = datetime('now', '-30 minutes') WHERE id = ?").bind(ship).execute(&state.pool).await.unwrap();
    run_rules(&state).await;
    assert!(open_exception(&state, 9, ship).await.is_none());
}

#[actix_web::test]
async fn two_loads_at_one_dock_is_an_error_and_missed_clock_ins_can_be_marked_absent() {
    let state = test_state().await;
    let dock: i64 = scalar(&state, "SELECT id FROM docks WHERE warehouse_id = 1 AND name = '#2'").await;
    sqlx::query("UPDATE loads SET status = 'AT_DOCK', dock_id = ?, actual_delivery = CURRENT_TIMESTAMP WHERE reference_number IN ('DEMO-RECV-1', 'DEMO-SHIP-1')")
        .bind(dock)
        .execute(&state.pool)
        .await
        .unwrap();
    run_rules(&state).await;
    assert_eq!(scalar(&state, &format!("SELECT level FROM exceptions WHERE code = 8 AND ref_id = {dock} AND status = 'NEW'")).await, 0);

    // The seeded shifts started this morning and nobody clocked in. Clocking in clears new ones.
    let missed = scalar(&state, "SELECT COUNT(*) FROM exceptions WHERE code = 7 AND status = 'NEW'").await;
    // (None are missed yet when the tests run before the first seeded shift starts.)
    if missed > 0 {
        let assignment: i64 = scalar(&state, "SELECT ref_id FROM exceptions WHERE code = 7 AND status = 'NEW' ORDER BY id LIMIT 1").await;
        let app = test_app(&state).await;
        let admin = login_admin(&app).await;
        let ex = open_exception(&state, 7, assignment).await.unwrap();
        call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 70, "refId": assignment })), &admin, StatusCode::OK).await;
        assert_eq!(scalar(&state, &format!("SELECT active FROM shift_workers WHERE id = {assignment}")).await, 0);
        run_rules(&state).await;
        assert!(open_exception(&state, 7, assignment).await.is_none(), "an absent worker isn't reported again");
    }
}

#[actix_web::test]
async fn overdue_loads_can_be_rescheduled_or_cancelled() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let ship = load_id(&state, "DEMO-SHIP-1").await;
    sqlx::query("UPDATE loads SET expected_delivery = '2030-01-01 08:00:00' WHERE id = ?").bind(ship).execute(&state.pool).await.unwrap();
    let ex = sqlx::query("INSERT INTO exceptions (status, warehouse_id, level, code, ref_id, message) VALUES ('NEW', 1, 0, 2, ?, 'late')")
        .bind(ship)
        .execute(&state.pool)
        .await
        .unwrap()
        .last_insert_rowid();
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let ids: Vec<i64> = actions.as_array().unwrap().iter().map(|a| a["actionId"].as_i64().unwrap()).collect();
    assert_eq!(ids, vec![20, 21, 22, 0]);
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 21, "refId": ship, "note": "driver called" })), &admin, StatusCode::OK).await;
    let when: String = sqlx::query_scalar("SELECT expected_delivery FROM loads WHERE id = ?").bind(ship).fetch_one(&state.pool).await.unwrap();
    assert!(when.starts_with("2030-01-02 08:00"), "{when}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exception_resolve_actions WHERE exception_id = {ex}")).await, 1);
}

// ---------------------------------------------------------------- Notifications

#[actix_web::test]
async fn raised_exceptions_reach_subscribers_feeds() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    // jblack subscribes to errors in warehouse 2 only.
    call(&app, test::TestRequest::post().uri("/api/notifications/subscriptions").set_json(json!({ "channel": "IN_APP", "warehouseId": 2, "maxLevel": 0 })), &user, StatusCode::OK).await;
    run_rules(&state).await;

    let feed = call(&app, test::TestRequest::get().uri("/api/notifications"), &admin, StatusCode::OK).await;
    let unread = feed["unread"].as_i64().unwrap();
    assert!(unread > 0, "{feed}");
    assert!(feed["items"].as_array().unwrap().iter().any(|n| n["code"] == 5), "the admin hears about low stock");
    let first = feed["items"][0]["id"].as_i64().unwrap();
    // Warehouse 1 warnings don't reach jblack.
    let theirs = call(&app, test::TestRequest::get().uri("/api/notifications"), &user, StatusCode::OK).await;
    assert_eq!(theirs["unread"], 0, "{theirs}");

    // Only the owner can mark an entry read.
    call(&app, test::TestRequest::put().uri(&format!("/api/notifications/{first}/read")), &user, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/notifications/{first}/read")), &admin, StatusCode::OK).await;
    let feed = call(&app, test::TestRequest::get().uri("/api/notifications?unreadOnly=true"), &admin, StatusCode::OK).await;
    assert_eq!(feed["unread"].as_i64().unwrap(), unread - 1);
    assert!(feed["items"].as_array().unwrap().iter().all(|n| n["id"] != first));
    let all = call(&app, test::TestRequest::put().uri("/api/notifications/read-all"), &admin, StatusCode::OK).await;
    assert_eq!(all["id"].as_i64().unwrap(), unread - 1);

    // An error in warehouse 2 reaches jblack.
    let ex = crate::exceptions::ExceptionDto::new("test".to_string(), 2, crate::exceptions::ExceptionLevel::Error, crate::exceptions::ExceptionCode::LowStock, 2);
    assert!(crate::exceptions::add_unique_exception(ex, &state).await.unwrap());
    let theirs = call(&app, test::TestRequest::get().uri("/api/notifications"), &user, StatusCode::OK).await;
    assert_eq!(theirs["unread"], 1);
}

#[actix_web::test]
async fn subscriptions_are_checked() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let add = |body: Value| test::TestRequest::post().uri("/api/notifications/subscriptions").set_json(body);

    call(&app, add(json!({ "channel": "SMS" })), &user, StatusCode::BAD_REQUEST).await;
    call(&app, add(json!({ "channel": "EMAIL", "target": "not an email" })), &user, StatusCode::BAD_REQUEST).await;
    call(&app, add(json!({ "channel": "IN_APP", "maxLevel": 3 })), &user, StatusCode::BAD_REQUEST).await;
    call(&app, add(json!({ "channel": "IN_APP", "warehouseId": 999 })), &user, StatusCode::BAD_REQUEST).await;
    call(&app, add(json!({ "channel": "WEBHOOK", "target": "https://example.com/hook" })), &user, StatusCode::BAD_REQUEST).await;
    call(&app, add(json!({ "channel": "WEBHOOK", "target": "ftp://example.com/hook" })), &admin, StatusCode::BAD_REQUEST).await;

    let created = call(&app, add(json!({ "channel": "email", "target": " ops@example.com " })), &user, StatusCode::OK).await;
    let id = created["id"].as_i64().unwrap();
    call(&app, add(json!({ "channel": "EMAIL", "target": "ops@example.com" })), &user, StatusCode::CONFLICT).await;
    let subs = call(&app, test::TestRequest::get().uri("/api/notifications/subscriptions"), &user, StatusCode::OK).await;
    assert_eq!(subs[0]["channel"], "EMAIL");
    assert_eq!(subs[0]["target"], "ops@example.com");

    // No SMTP server is configured in tests, so a test email fails and says why; it's recorded.
    let failed = call(&app, test::TestRequest::post().uri(&format!("/api/notifications/subscriptions/{id}/test")), &user, StatusCode::BAD_REQUEST).await;
    assert!(failed["message"].as_str().unwrap().contains("SMTP_URL"), "{failed}");
    let subs = call(&app, test::TestRequest::get().uri("/api/notifications/subscriptions"), &user, StatusCode::OK).await;
    assert!(subs[0]["lastDelivery"].as_str().unwrap().starts_with("FAILED"), "{subs}");

    // Someone else's subscription can't be removed or tested.
    call(&app, test::TestRequest::delete().uri(&format!("/api/notifications/subscriptions/{id}")), &admin, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::delete().uri(&format!("/api/notifications/subscriptions/{id}")), &user, StatusCode::OK).await;
    let subs = call(&app, test::TestRequest::get().uri("/api/notifications/subscriptions"), &user, StatusCode::OK).await;
    assert_eq!(subs, json!([]));
    assert!(crate::notifications::is_webhook_url("http://hooks.example.com/x"));
    assert!(!crate::notifications::is_webhook_url("https:///x"));
    assert!(!crate::notifications::is_email("a@b"));
}

// ---------------------------------------------------------------- Cycle counts

#[actix_web::test]
async fn counts_with_variances_raise_an_exception_that_corrects_stock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    let pending = call(&app, test::TestRequest::get().uri("/api/cycle-counts?warehouseId=1&status=PENDING"), &user, StatusCode::OK).await;
    let count = pending.as_array().unwrap().iter().find(|c| c["storageName"] == "Fresh Veggies").expect("the seeded count").clone();
    let id = count["id"].as_i64().unwrap();
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/cycle-counts/{id}")), &user, StatusCode::OK).await;
    let lines = detail["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "{detail}");
    let (l1, l2) = (lines[0]["lotId"].as_i64().unwrap(), lines[1]["lotId"].as_i64().unwrap());

    let submit = |body: Value| test::TestRequest::put().uri(&format!("/api/cycle-counts/{id}")).set_json(body);
    // Every lot must be counted, nothing else, and not below zero.
    call(&app, submit(json!({ "lines": [{ "lotId": l1, "countedQty": 50 }] })), &user, StatusCode::BAD_REQUEST).await;
    call(&app, submit(json!({ "lines": [{ "lotId": l1, "countedQty": 50 }, { "lotId": l2, "countedQty": -1 }] })), &user, StatusCode::BAD_REQUEST).await;
    call(&app, submit(json!({ "lines": [{ "lotId": l1, "countedQty": 50 }, { "lotId": l2, "countedQty": 1 }, { "lotId": 1, "countedQty": 1 }] })), &user, StatusCode::BAD_REQUEST).await;
    let outsider = login(&app, "hware").await;
    call(&app, submit(json!({ "lines": [] })), &outsider, StatusCode::FORBIDDEN).await;

    let expected2 = lines[1]["expectedQty"].as_i64().unwrap();
    let done = call(&app, submit(json!({ "lines": [{ "lotId": l1, "countedQty": lines[0]["expectedQty"] }, { "lotId": l2, "countedQty": expected2 - 4 }], "notes": "two cases crushed" })), &user, StatusCode::OK).await;
    assert_eq!(done["status"], "COUNTED");
    assert_eq!(done["variances"], 1);
    call(&app, submit(json!({ "lines": [] })), &user, StatusCode::CONFLICT).await;

    // The variance is an exception; accepting it corrects the lot.
    let ex = open_exception(&state, 12, id).await.expect("a variance exception");
    let done = call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 120, "refId": id })), &admin, StatusCode::OK).await;
    assert!(done["message"].as_str().unwrap().contains('1'), "{done}");
    assert_eq!(scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {l2}")).await, expected2 - 4);
    assert_eq!(scalar(&state, &format!("SELECT updated_by FROM lots WHERE id = {l2}")).await, 1);
}

#[actix_web::test]
async fn counts_are_scheduled_once_per_location() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let fresh = scalar(&state, "SELECT id FROM storage_space WHERE name = 'Fresh Veggies' AND warehouse_id = 1").await;
    let dry = scalar(&state, "SELECT id FROM storage_space WHERE name = 'Dry Goods' AND warehouse_id = 1").await;
    let schedule = |body: Value| test::TestRequest::post().uri("/api/cycle-counts").set_json(body);

    call(&app, schedule(json!({ "warehouseId": 1, "storageIds": [dry] })), &user, StatusCode::FORBIDDEN).await;
    call(&app, schedule(json!({ "warehouseId": 1, "storageIds": [99999] })), &admin, StatusCode::NOT_FOUND).await;
    let result = call(&app, schedule(json!({ "warehouseId": 1, "storageIds": [fresh, dry], "scheduledFor": "2031-01-02" })), &admin, StatusCode::OK).await;
    assert_eq!(result["skipped"], json!([fresh]));
    let created = result["created"][0].as_i64().unwrap();
    call(&app, test::TestRequest::delete().uri(&format!("/api/cycle-counts/{created}")), &admin, StatusCode::OK).await;
    let cancelled = call(&app, test::TestRequest::get().uri(&format!("/api/cycle-counts/{created}")), &admin, StatusCode::OK).await;
    assert_eq!(cancelled["status"], "CANCELLED");

    // The rules schedule counts for stocked locations that are due; Fresh Veggies already has one.
    let before = scalar(&state, "SELECT COUNT(*) FROM cycle_counts WHERE status = 'PENDING'").await;
    run_rules(&state).await;
    run_rules(&state).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM cycle_counts WHERE status = 'PENDING'").await, before);
}

// ---------------------------------------------------------------- Dashboard, reports, history

#[actix_web::test]
async fn the_dashboard_sums_up_the_warehouse() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    run_rules(&state).await;
    let d = call(&app, test::TestRequest::get().uri("/api/dashboard?warehouseId=1"), &user, StatusCode::OK).await;
    assert_eq!(d["warehouseId"], 1);
    assert!(d["exceptions"]["warnings"].as_i64().unwrap() >= 1, "{d}");
    assert!(d["exceptions"]["byCode"].as_array().unwrap().iter().any(|c| c["name"] == "LOW_STOCK"));
    assert_eq!(d["inventory"]["units"], 110);
    assert_eq!(d["inventory"]["lowStockItems"], 1);
    assert_eq!(d["inventory"]["nearExpiry"], 1, "DEMO-S-0002 expires in 5 days");
    assert!(d["docks"]["total"].as_i64().unwrap() >= 1);
    assert_eq!(d["cycleCounts"]["due"], 1);
    assert!(d["upcomingLoads"].as_array().unwrap().len() <= 8);
    call(&app, test::TestRequest::get().uri("/api/dashboard?warehouseId=x"), &user, StatusCode::BAD_REQUEST).await;
    let all = call(&app, test::TestRequest::get().uri("/api/dashboard"), &user, StatusCode::OK).await;
    assert!(all["exceptions"]["warnings"].as_i64().unwrap() >= d["exceptions"]["warnings"].as_i64().unwrap());
}

#[actix_web::test]
async fn valuation_and_timesheets_are_admin_reports() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    call(&app, test::TestRequest::get().uri("/api/reports/inventory-valuation"), &user, StatusCode::FORBIDDEN).await;
    let v = call(&app, test::TestRequest::get().uri("/api/reports/inventory-valuation?warehouseId=1"), &admin, StatusCode::OK).await;
    assert_eq!(v["totalQty"], 110);
    assert_eq!(v["totalValue"], 2695.0, "110 × 24.50");
    assert_eq!(v["rows"][0]["sku"], "1000-1000-01");

    let req = test::TestRequest::get().uri("/api/reports/inventory-valuation?warehouseId=1&format=csv").insert_header(bearer(&admin)).to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(resp.headers().get("content-type").unwrap().to_str().unwrap().starts_with("text/csv"));
    assert!(resp.headers().get("content-disposition").unwrap().to_str().unwrap().contains("inventory-valuation.csv"));
    let csv = String::from_utf8(test::read_body(resp).await.to_vec()).unwrap();
    assert!(csv.starts_with("Warehouse,SKU,Item,Lot,Method,Quantity,Unit cost,Value\r\n"), "{csv}");
    assert!(csv.contains("1000-1000-01,Strawberries 10lb,,STANDARD,110,24.50,2695.00"), "{csv}");

    call(&app, test::TestRequest::get().uri("/api/reports/timesheets"), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::get().uri("/api/reports/timesheets?startDate=2024-02-10&endDate=2024-02-01"), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::get().uri("/api/reports/timesheets?startDate=2024-02-05&endDate=2024-02-09"), &user, StatusCode::FORBIDDEN).await;
    let req = test::TestRequest::get().uri("/api/reports/timesheets?startDate=2024-02-05&endDate=2024-02-09").insert_header(bearer(&admin)).to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let csv = String::from_utf8(test::read_body(resp).await.to_vec()).unwrap();
    let rows: Vec<&str> = csv.lines().collect();
    assert_eq!(rows[0], "Date,Username,Name,Clock in,Clock out,Minutes worked");
    assert!(rows.len() > 1 && rows[1].starts_with("2024-02-05,"), "{csv}");
}

#[actix_web::test]
async fn manifests_list_every_pallet_and_lot() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let recv = load_id(&state, "DEMO-RECV-1").await;
    let m = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{recv}/manifest")), &user, StatusCode::OK).await;
    assert_eq!(m["load"]["loadType"], "RECEIVING");
    assert_eq!(m["totalPallets"], 3);
    assert_eq!(m["totalUnits"], 120);
    assert_eq!(m["lines"].as_array().unwrap().len(), 3);
    assert!(m["warehouse"]["name"].is_string(), "{m}");
    call(&app, test::TestRequest::get().uri("/api/loads/99999/manifest"), &user, StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn history_records_who_changed_what() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let recv = load_id(&state, "DEMO-RECV-1").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/status")).set_json(json!({ "status": "IN_TRANSIT" })), &user, StatusCode::OK).await;

    let h = call(&app, test::TestRequest::get().uri(&format!("/api/history/loads/{recv}")), &user, StatusCode::OK).await;
    let h = h.as_array().unwrap();
    assert_eq!(h.first().unwrap()["operation"], "INSERT");
    let last = h.last().unwrap();
    assert_eq!(last["operation"], "UPDATE");
    assert_eq!(last["status"], "IN_TRANSIT");
    assert_eq!(last["changedBy"], 2);
    assert_eq!(last["changedByName"], "Jack Black");

    let lot = lot_on(&state, "DEMO-S-0001").await;
    sqlx::query("DELETE FROM cycle_count_lines").execute(&state.pool).await.unwrap();
    let h = call(&app, test::TestRequest::get().uri(&format!("/api/history/lots/{lot}")), &user, StatusCode::OK).await;
    assert!(h[0]["detail"].as_str().unwrap().contains("1000-1000-01"), "{h}");
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0001'").await;
    let h = call(&app, test::TestRequest::get().uri(&format!("/api/history/pallets/{pallet}")), &user, StatusCode::OK).await;
    assert_eq!(h[0]["operation"], "INSERT");
    call(&app, test::TestRequest::get().uri("/api/history/users/1"), &user, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn the_new_rule_settings_are_numbers() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    for name in ["putaway_overdue_min", "dock_idle_min", "empty_load_warning_hours", "cycle_count_interval_days"] {
        let put = |value: &str| test::TestRequest::put().uri("/api/settings").set_json(json!({ "warehouseId": 1, "name": name, "value": value }));
        call(&app, put("soon"), &admin, StatusCode::BAD_REQUEST).await;
        call(&app, put("0"), &admin, StatusCode::OK).await;
    }
    // A cycle count interval of 0 turns automatic scheduling off.
    sqlx::query("UPDATE cycle_counts SET status = 'CANCELLED'").execute(&state.pool).await.unwrap();
    run_rules(&state).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM cycle_counts WHERE status = 'PENDING' AND warehouse_id = 1").await, 0);
}
