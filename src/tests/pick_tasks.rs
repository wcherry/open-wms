//! Group A step A3: stored pick tasks and picking on the handheld (agent_docs/design.md §17.3).
//!
//! Demo data: DEMO-SHIP-1 (warehouse 1) ships 80 strawberries. Fresh Veggies holds 60 in a lot
//! expiring in 5 days (pallet DEMO-S-0002) and 50 expiring in 20 days (DEMO-S-0001), so FEFO
//! allocation makes two picks: 60, then 20. jblack (user 2) is a worker; admin can do floor work.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

const STRAWBERRIES: &str = "1000-1000-01";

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

async fn text(state: &AppState, sql: &str) -> String {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

struct Setup {
    load: i64,
    /// The scan code of Fresh Veggies
    location: String,
}

/// Gives the two strawberry lots codes (LOT-SOON, LOT-LATER) and allocates DEMO-SHIP-1.
async fn allocated<S, B>(state: &AppState, app: &S, admin: &str) -> Setup
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    for (pallet, code) in [("DEMO-S-0002", "LOT-SOON"), ("DEMO-S-0001", "LOT-LATER")] {
        sqlx::query("UPDATE lots SET scan_code = ? WHERE pallet_id = (SELECT id FROM pallets WHERE scan_code = ?)")
            .bind(code)
            .bind(pallet)
            .execute(&state.pool)
            .await
            .unwrap();
    }
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), admin, StatusCode::OK).await;
    let location = text(state, "SELECT scan_code FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").await;
    Setup { load, location }
}

fn next() -> test::TestRequest {
    test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1&kinds=PICK")
}

fn confirm(task: i64, location: &str, item: &str, to: &str) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/tasks/{task}/confirm")).set_json(json!({ "locationScan": location, "itemScan": item, "toScanCode": to }))
}

#[actix_web::test]
async fn allocation_creates_tasks_that_pickers_claim_one_each() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = allocated(&state, &app, &admin).await;

    let tasks = call(&app, test::TestRequest::get().uri(&format!("/api/tasks/picks?loadId={}", s.load)), &picker, StatusCode::OK).await;
    let tasks: Vec<(i64, i64, &str)> = tasks.as_array().unwrap().iter().map(|t| (t["id"].as_i64().unwrap(), t["qty"].as_i64().unwrap(), t["status"].as_str().unwrap())).collect();
    assert_eq!(tasks.iter().map(|t| (t.1, t.2)).collect::<Vec<_>>(), vec![(60, "OPEN"), (20, "OPEN")]);
    let (a, b) = (tasks[0].0, tasks[1].0);

    // Two pickers never get the same task; asking again returns your own.
    let mine = call(&app, next(), &picker, StatusCode::OK).await;
    assert_eq!((mine["taskId"].as_i64(), mine["key"].as_str(), mine["scanCode"].as_str()), (Some(a), Some(format!("PICK:{a}").as_str()), Some(s.location.as_str())));
    assert!(mine["title"].as_str().unwrap().contains(STRAWBERRIES), "{mine}");
    let theirs = call(&app, next(), &admin, StatusCode::OK).await;
    assert_eq!(theirs["taskId"].as_i64(), Some(b));
    assert_eq!(call(&app, next(), &picker, StatusCode::OK).await["taskId"].as_i64(), Some(a));
    let task = call(&app, test::TestRequest::get().uri(&format!("/api/tasks/{a}")), &picker, StatusCode::OK).await;
    assert_eq!((task["status"].as_str(), task["assignedToName"].as_str(), task["lotScanCode"].as_str()), (Some("ASSIGNED"), Some("Jack Black"), Some("LOT-SOON")));

    // Skipping hands the task back; the other is taken, so there is nothing left.
    let resp = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/mobile/tasks/next?warehouseId=1&kinds=PICK&skip=PICK:{a}")).insert_header(bearer(&picker)).to_request()).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    assert_eq!(text(&state, &format!("SELECT status FROM work_tasks WHERE id = {a}")).await, "OPEN");

    // Someone else's task can't be started; the load's pick list shows who has what.
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{b}/start")), &picker, StatusCode::CONFLICT).await;
    let started = call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{a}/start")), &picker, StatusCode::OK).await;
    assert_eq!(started["status"], "IN_PROGRESS");
    let picks = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{}/picks", s.load)), &picker, StatusCode::OK).await;
    let shown: Vec<(&str, Option<&str>)> = picks.as_array().unwrap().iter().map(|p| (p["taskStatus"].as_str().unwrap(), p["assignedToName"].as_str())).collect();
    assert_eq!(shown, vec![("IN_PROGRESS", Some("Jack Black")), ("ASSIGNED", Some("Admin Warehose"))]);

    // Cancelling a pick cancels its task.
    let pick_b = scalar(&state, &format!("SELECT pick_id FROM work_tasks WHERE id = {b}")).await;
    call(&app, test::TestRequest::delete().uri(&format!("/api/loads/{}/picks/{pick_b}", s.load)), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT status FROM work_tasks WHERE id = {b}")).await, "CANCELLED");
    // Allocating again makes a new task for the new pick, not a second one for the old.
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{}/picks", s.load)), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE load_id = {} AND status = 'OPEN'", s.load)).await, 1);

    // Cancelling the load cancels every live task on it.
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{}/status", s.load)).set_json(json!({ "status": "CANCELLED" })), &admin, StatusCode::OK).await;
    let live = format!("SELECT COUNT(*) FROM work_tasks WHERE load_id = {} AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')", s.load);
    assert_eq!(scalar(&state, &live).await, 0);
}

#[actix_web::test]
async fn confirming_checks_every_scan() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    // The load ships an order, so the order follows the picking.
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();
    let order = json!({ "warehouseId": 1, "orderNumber": "PT-1", "lines": [{ "sku": STRAWBERRIES, "qty": 80 }] });
    let order = call(&app, test::TestRequest::post().uri("/api/orders").set_json(order), &admin, StatusCode::OK).await["id"].as_i64().unwrap();
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "orderIds": [order] })), &admin, StatusCode::OK).await;
    let s = allocated(&state, &app, &admin).await;
    let units = json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true }, { "uomCode": "PL", "qtyInBase": 48, "gtin": "10036000291459" }]);
    call(&app, test::TestRequest::put().uri(&format!("/api/items/{STRAWBERRIES}/uoms")).set_json(units), &admin, StatusCode::OK).await;

    let task = call(&app, next(), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    let wrong = [
        (confirm(task, "NOWHERE", STRAWBERRIES, "OUT-1"), "Wrong location: you scanned NOWHERE; go to Fresh Veggies"),
        (confirm(task, &s.location, "1000-1002-01", "OUT-1"), "Wrong item: 1000-1002-01 isn't 1000-1000-01"),
        (confirm(task, &s.location, "LOT-LATER", "OUT-1"), "Wrong lot: you scanned lot LOT-LATER; pick lot LOT-SOON"),
        (confirm(task, &s.location, "LOT-SOON", "").set_json(json!({ "locationScan": s.location, "itemScan": "LOT-SOON", "qty": 59, "toScanCode": "OUT-1" })), "Pick all 60"),
    ];
    for (req, message) in wrong {
        let resp = call(&app, req, &picker, StatusCode::BAD_REQUEST).await;
        assert!(resp["message"].as_str().unwrap().contains(message), "{message}: {resp}");
    }
    // Not yours: someone else can't confirm it.
    call(&app, confirm(task, &s.location, "LOT-SOON", "OUT-1"), &admin, StatusCode::CONFLICT).await;

    // A case or pallet GTIN of the right item is accepted (location codes in any case).
    let done = call(&app, confirm(task, &s.location.to_lowercase(), "10036000291459", "OUT-1"), &picker, StatusCode::OK).await;
    assert_eq!((done["task"]["status"].as_str(), done["pick"]["status"].as_str(), done["pick"]["palletScanCode"].as_str()), (Some("DONE"), Some("PICKED"), Some("OUT-1")));
    call(&app, confirm(task, &s.location, "LOT-SOON", "OUT-1"), &picker, StatusCode::CONFLICT).await;
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{order}")), &admin, StatusCode::OK).await;
    assert_eq!((detail["order"]["status"].as_str(), detail["order"]["qtyPicked"].as_i64()), (Some("PICKING"), Some(60)));

    // The second task, by SKU; the order is picked.
    let task = call(&app, next(), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    call(&app, confirm(task, &s.location, STRAWBERRIES, "OUT-1"), &picker, StatusCode::OK).await;
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{order}")), &admin, StatusCode::OK).await;
    assert_eq!(detail["order"]["status"], "PICKED");
    let resp = test::call_service(&app, next().insert_header(bearer(&picker)).to_request()).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
}

#[actix_web::test]
async fn a_short_pick_takes_what_is_there_and_reallocates_the_rest() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = allocated(&state, &app, &admin).await;
    let task = call(&app, next(), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    let short = |body: Value| test::TestRequest::put().uri(&format!("/api/tasks/{task}/short")).set_json(body);

    let bad = [
        (json!({ "qty": 60, "reason": "x", "locationScan": s.location, "toScanCode": "OUT-1" }), "0 to 59"),
        (json!({ "qty": 50, "reason": " ", "locationScan": s.location, "toScanCode": "OUT-1" }), "reason"),
        (json!({ "qty": 50, "reason": "Damaged", "locationScan": s.location }), "Scan the pallet"),
        (json!({ "qty": 50, "reason": "Damaged", "locationScan": "NOWHERE", "toScanCode": "OUT-1" }), "Wrong location"),
    ];
    for (body, message) in bad {
        let resp = call(&app, short(body), &picker, StatusCode::BAD_REQUEST).await;
        assert!(resp["message"].as_str().unwrap().contains(message), "{message}: {resp}");
    }

    // 50 of 60 found: 50 are picked, 10 come from the other lot (it had 30 free), and the
    // location is counted.
    let result = call(&app, short(json!({ "qty": 50, "reason": "Damaged", "locationScan": s.location, "toScanCode": "OUT-1", "recount": true })), &picker, StatusCode::OK).await;
    assert_eq!((result["task"]["status"].as_str(), result["foundQty"].as_i64(), result["shortQty"].as_i64(), result["stillShort"].as_i64()), (Some("SHORT"), Some(50), Some(10), Some(0)));
    assert_eq!(result["task"]["shortReason"], "Damaged");
    let reallocated = result["reallocated"].as_array().unwrap();
    assert_eq!(reallocated.len(), 1);
    assert_eq!((reallocated[0]["qty"].as_i64(), reallocated[0]["taskStatus"].as_str()), (Some(10), Some("OPEN")));
    let later = scalar(&state, "SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = 'DEMO-S-0001'").await;
    assert_eq!(reallocated[0]["lotId"].as_i64(), Some(later), "never the short lot");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM picks WHERE load_id = {} AND status = 'PICKED' AND qty = 50", s.load)).await, 1);
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM cycle_counts c JOIN storage_space s ON s.id = c.storage_id WHERE s.name = 'Fresh Veggies' AND c.status = 'PENDING'").await, 1);

    // The exception offers a recount, another allocation, or shipping without the rest.
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 14 AND ref_id = {task} AND status = 'NEW'")).await;
    let message = text(&state, &format!("SELECT message FROM exceptions WHERE id = {ex}")).await;
    assert!(message.contains("10 of 60") && message.contains("Damaged"), "{message}");
    let offered = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let actions: Vec<i64> = offered.as_array().unwrap().iter().map(|a| a["actionId"].as_i64().unwrap()).collect();
    assert_eq!(actions, [140, 141, 142, 0]);
    let resolved = call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 141, "refId": task })), &admin, StatusCode::OK).await;
    assert!(resolved["message"].as_str().unwrap().contains("0 still short"), "{resolved}");

    // Nothing at all found: the pick is cancelled and the rest allocated elsewhere.
    let other = call(&app, next(), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    let result = call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{other}/short")).set_json(json!({ "qty": 0, "reason": "Empty", "locationScan": s.location })), &picker, StatusCode::OK).await;
    assert_eq!(result["shortQty"], 20);
    // The later lot is the short one now, and the 10 missing from the first are held until
    // Fresh Veggies is counted: nothing is left to allocate.
    assert_eq!((result["reallocated"].as_array().unwrap().len(), result["stillShort"].as_i64()), (0, Some(20)));

    // Counting Fresh Veggies (the stock turned up after all) releases both holds.
    let count = scalar(&state, "SELECT c.id FROM cycle_counts c JOIN storage_space s ON s.id = c.storage_id WHERE s.name = 'Fresh Veggies' AND c.status = 'PENDING'").await;
    let lots: Vec<(i64, i64)> = sqlx::query_as("SELECT l.id, l.item_qty FROM lots l JOIN cycle_counts c ON c.storage_id = l.storage_id WHERE c.id = ? AND l.active AND l.status IN ('RECEIVED', 'STORED')")
        .bind(count)
        .fetch_all(&state.pool)
        .await
        .unwrap();
    let lines: Vec<Value> = lots.iter().map(|(id, qty)| json!({ "lotId": id, "countedQty": qty })).collect();
    call(&app, test::TestRequest::put().uri(&format!("/api/cycle-counts/{count}")).set_json(json!({ "lines": lines })), &admin, StatusCode::OK).await;
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{}/picks", s.load)), &admin, StatusCode::OK).await;
    let soon = scalar(&state, "SELECT id FROM lots WHERE scan_code = 'LOT-SOON' AND status = 'STORED'").await;
    let picks: Vec<(i64, i64)> = allocation["picks"].as_array().unwrap().iter().map(|p| (p["lotId"].as_i64().unwrap(), p["qty"].as_i64().unwrap())).collect();
    assert_eq!(picks, [(soon, 10), (later, 10)]);
}

#[actix_web::test]
async fn a_confirm_replayed_from_the_offline_queue_is_applied_once() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = allocated(&state, &app, &admin).await;
    let task = call(&app, next(), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    let send = || {
        confirm(task, &s.location, "LOT-SOON", "OUT-9")
            .insert_header(("X-Device-Id", "handheld-1"))
            .insert_header(("X-Client-Request-Id", "req-1"))
            .insert_header(bearer(&picker))
            .to_request()
    };
    let first = test::call_service(&app, send()).await;
    assert_eq!(first.status(), StatusCode::OK);
    let first: Value = test::read_body_json(first).await;
    let again = test::call_service(&app, send()).await;
    assert_eq!((again.status(), again.headers().get("x-replayed").map(|v| v.to_str().unwrap().to_string())), (StatusCode::OK, Some("true".to_string())));
    let again: Value = test::read_body_json(again).await;
    assert_eq!(first, again);
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = 'OUT-9'").await, 1);
}

#[actix_web::test]
async fn supervisors_assign_and_reprioritise_tasks() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = allocated(&state, &app, &admin).await;
    let second = scalar(&state, &format!("SELECT MAX(id) FROM work_tasks WHERE load_id = {}", s.load)).await;
    let assign = |body: Value| test::TestRequest::put().uri(&format!("/api/tasks/{second}/assign")).set_json(body);
    let priority = |p: i64| test::TestRequest::put().uri(&format!("/api/tasks/{second}/priority")).set_json(json!({ "priority": p }));

    call(&app, assign(json!({ "userId": 2 })), &picker, StatusCode::FORBIDDEN).await;
    call(&app, assign(json!({ "userId": 999 })), &admin, StatusCode::BAD_REQUEST).await;
    let task = call(&app, assign(json!({ "userId": 2 })), &admin, StatusCode::OK).await;
    assert_eq!((task["status"].as_str(), task["assignedTo"].as_i64()), (Some("ASSIGNED"), Some(2)));
    // An assigned task comes before the queue, even though the other is first in the walk.
    assert_eq!(call(&app, next(), &picker, StatusCode::OK).await["taskId"].as_i64(), Some(second));
    let task = call(&app, assign(json!({ "userId": null })), &admin, StatusCode::OK).await;
    assert_eq!((task["status"].as_str(), task["assignedTo"].as_i64()), (Some("OPEN"), None));

    call(&app, priority(9), &admin, StatusCode::BAD_REQUEST).await;
    assert_eq!(call(&app, priority(1), &admin, StatusCode::OK).await["priority"], 1);
    // Most urgent first: the admin now gets it ahead of the first task in the walk.
    assert_eq!(call(&app, next(), &admin, StatusCode::OK).await["taskId"].as_i64(), Some(second));
    let open = call(&app, test::TestRequest::get().uri("/api/tasks/picks?warehouseId=1&status=OPEN,ASSIGNED"), &admin, StatusCode::OK).await;
    assert_eq!(open.as_array().unwrap().len(), 2);
    call(&app, test::TestRequest::get().uri("/api/tasks/picks?status=LOST"), &admin, StatusCode::BAD_REQUEST).await;

    // The people tasks can go to: floor roles and workers, not office users.
    let pickers = call(&app, test::TestRequest::get().uri("/api/tasks/workers"), &admin, StatusCode::OK).await;
    let names: Vec<&str> = pickers.as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Jack Black") && !names.contains(&"Harold Warehouse"), "{names:?}");
}

#[actix_web::test]
async fn a_pallet_waiting_to_move_whole_is_not_allocated() {
    // KI-81: DEMO-S-0002 (the 60 expiring first) is to move whole; allocation takes the 50 on
    // DEMO-S-0001 instead, and part of its lot can't be moved separately meanwhile.
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0002'").await;
    let soon = scalar(&state, &format!("SELECT id FROM lots WHERE pallet_id = {pallet} AND sku = '{STRAWBERRIES}'")).await;
    let task = call(&app, test::TestRequest::post().uri("/api/tasks/moves").set_json(json!({ "palletId": pallet })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri("/api/tasks/moves").set_json(json!({ "lotId": soon, "qty": 5 })), &admin, StatusCode::CONFLICT).await;

    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM picks WHERE load_id = {load} AND lot_id = {soon} AND active")).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT COALESCE(SUM(qty), 0) FROM picks WHERE load_id = {load} AND active")).await, 50);

    // Once the move is cancelled, the pallet's stock is free again
    let cancel = test::TestRequest::put().uri(&format!("/api/tasks/{}/cancel", task["id"]));
    call(&app, cancel, &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri("/api/tasks/moves").set_json(json!({ "lotId": soon, "qty": 5 })), &admin, StatusCode::OK).await;
}

#[actix_web::test]
async fn picked_stock_is_put_back_and_the_order_can_then_be_cancelled() {
    // KI-67: an order of 70 strawberries picked onto OUT-1 (the 60 lot whole, 10 split off the
    // next); it can't be cancelled until both are put back
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (load, orders) = super::packing::picked(&state, &app, &admin, &[("UNPICK-1", 70, 70)]).await;
    let order = orders[0];
    let location = text(&state, "SELECT scan_code FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").await;
    let pick_of = |qty: i64| format!("SELECT id FROM picks WHERE load_id = {load} AND qty = {qty} AND status = 'PICKED'");
    let (whole, part) = (scalar(&state, &pick_of(60)).await, scalar(&state, &pick_of(10)).await);
    let cancel = || test::TestRequest::put().uri(&format!("/api/orders/{order}/status")).set_json(json!({ "action": "CANCEL", "reason": "Customer changed their mind" }));
    let refused = call(&app, cancel(), &admin, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("put its picks back"), "{refused}");

    let unpick = |id: i64, to: &str| test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{id}/unpick")).set_json(json!({ "toStorageScanCode": to }));
    // Not by a worker, nor to a location that doesn't exist
    let picker = login_user(&app).await;
    call(&app, unpick(whole, &location), &picker, StatusCode::FORBIDDEN).await;
    call(&app, unpick(whole, "NO-SUCH-PLACE"), &admin, StatusCode::NOT_FOUND).await;
    // Packed in a carton: take it out first
    let lot = scalar(&state, &format!("SELECT picked_lot_id FROM picks WHERE id = {whole}")).await;
    let carton = scalar(&state, &format!("INSERT INTO cartons (warehouse_id, order_id, load_id, status) VALUES (1, {order}, {load}, 'OPEN') RETURNING id")).await;
    let content = scalar(&state, &format!(
        "INSERT INTO carton_contents (carton_id, pick_id, order_line_id, lot_id, sku, qty) SELECT {carton}, id, order_line_id, {lot}, '{STRAWBERRIES}', 60 FROM picks WHERE id = {whole} RETURNING id"
    )).await;
    let packed = call(&app, unpick(whole, &location), &admin, StatusCode::CONFLICT).await;
    assert!(packed["message"].as_str().unwrap().contains("take it out of the carton"), "{packed}");
    sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM carton_contents WHERE id = {content}"))).execute(&state.pool).await.unwrap();

    // Put back: stored in Fresh Veggies on a new pallet, the pick cancelled, the ledger says so
    let back = call(&app, unpick(whole, &location), &admin, StatusCode::OK).await;
    assert_eq!(back["status"], "CANCELLED", "{back}");
    let (status, at, pallet): (String, String, String) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.status, ss.scan_code, p.scan_code FROM lots l JOIN storage_space ss ON ss.id = l.storage_id JOIN pallets p ON p.id = l.pallet_id WHERE l.id = {lot}"
    )))
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!((status.as_str(), at.as_str()), ("STORED", location.as_str()));
    assert!(pallet.starts_with("UP-"), "{pallet}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'UNPICK' AND ref_id = {whole} AND lot_id = {lot}")).await, 1);
    // Once is enough
    call(&app, unpick(whole, &location), &admin, StatusCode::BAD_REQUEST).await;
    // Still 10 picked: still refused
    call(&app, cancel(), &admin, StatusCode::CONFLICT).await;
    call(&app, unpick(part, &location), &admin, StatusCode::OK).await;
    super::moves::ledger_ok(&state).await;

    // Nothing picked now: the order is cancelled, and the stock is free to allocate again
    call(&app, cancel(), &admin, StatusCode::OK).await;
    let on_hand = scalar(&state, &format!("SELECT COALESCE(SUM(item_qty), 0) FROM lots WHERE sku = '{STRAWBERRIES}' AND status = 'STORED' AND storage_id = (SELECT id FROM storage_space WHERE scan_code = '{location}')")).await;
    assert_eq!(on_hand, 110, "the 60 and the 50 (40 left + 10 put back) are all stored again");
}
