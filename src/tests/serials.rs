//! Group B step B8: serial number tracking (agent_docs/design.md §16.8).
//!
//! Demo data: DEMO-RECV-1 brings DEMO-R-0002 with 30 blueberries (1000-1002-01, made FULL here);
//! strawberries (made OUTBOUND) are stored on DEMO-S-0001/2; DEMO-SHIP-1 ships from warehouse 1.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::moves::{cooler, ledger_ok, lot_on};
use super::packing::{call, scalar, STRAWBERRIES};

const BLUEBERRIES: &str = "1000-1002-01";

fn track(sku: &str, mode: &str) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/items/{sku}/serial-tracking")).set_json(json!({ "serialTracking": mode }))
}

fn register(lot: i64, serials: Vec<String>) -> test::TestRequest {
    test::TestRequest::post().uri("/api/serials").set_json(json!({ "lotId": lot, "serials": serials }))
}

fn units(prefix: &str, from: usize, to: usize) -> Vec<String> {
    (from..=to).map(|i| format!("{prefix}-{i:03}")).collect()
}

/// An order for `qty` of `sku` planned alone onto DEMO-SHIP-1 and allocated; the load and its picks.
async fn order_picks<S, B>(state: &crate::common::AppState, app: &S, admin: &str, sku: &str, qty: i64) -> (i64, Vec<Value>)
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();
    let order = json!({ "warehouseId": 1, "orderNumber": "SER-1", "shipToName": "Fresh Mart", "lines": [{ "sku": sku, "qty": qty }] });
    let id = call(app, test::TestRequest::post().uri("/api/orders").set_json(order), admin, StatusCode::OK).await["id"].as_i64().unwrap();
    let line = scalar(state, &format!("SELECT id FROM order_lines WHERE order_id = {id}")).await;
    call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "lines": [{ "orderLineId": line, "qty": qty }] })), admin, StatusCode::OK).await;
    let allocation = call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), admin, StatusCode::OK).await;
    (load, allocation["picks"].as_array().unwrap().clone())
}

#[actix_web::test]
async fn full_tracking_follows_each_unit_from_receipt_to_the_customer() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    call(&app, track(BLUEBERRIES, "FULL"), &picker, StatusCode::FORBIDDEN).await;
    call(&app, track(BLUEBERRIES, "SOMETIMES"), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, track(BLUEBERRIES, "FULL"), &admin, StatusCode::NO_CONTENT).await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0002'").await;
    let lot = lot_on(&state, "DEMO-R-0002").await;
    let receive = || test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}"));

    // Receiving needs one serial per unit.
    let missing = call(&app, receive(), &picker, StatusCode::BAD_REQUEST).await;
    assert!(missing["message"].as_str().unwrap().contains("needs 30 serials"), "{missing}");
    call(&app, register(lot, units("B", 1, 31)), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, register(lot, vec!["B-001".into(), " B-001".into()]), &picker, StatusCode::BAD_REQUEST).await;
    let done = call(&app, register(lot, units("B", 1, 30)), &picker, StatusCode::OK).await;
    assert_eq!(done["registered"], 30);
    call(&app, register(lot, vec!["B-031".into()]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, receive(), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM serials WHERE lot_id = {lot} AND status = 'IN_STOCK'")).await, 30);
    call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": "123-123-123" })), &picker, StatusCode::OK).await;

    // Picking names the units, and they must be in the lot picked.
    let (ship, picks) = order_picks(&state, &app, &admin, BLUEBERRIES, 3).await;
    assert_eq!(picks[0]["lotId"].as_i64(), Some(lot));
    let pick = picks[0]["id"].as_i64().unwrap();
    let confirm = |serials: Vec<&str>| test::TestRequest::put().uri(&format!("/api/loads/{ship}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-S", "serials": serials }));
    let none = call(&app, confirm(vec![]), &picker, StatusCode::BAD_REQUEST).await;
    assert!(none["message"].as_str().unwrap().contains("Scan the 3 serials"), "{none}");
    call(&app, confirm(vec!["B-001", "B-002", "NOPE"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, confirm(vec!["B-001", "B-002", "B-003", "B-004"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, confirm(vec!["B-001", "B-002", "B-003"]), &picker, StatusCode::OK).await;

    // Moving part of the lot names the units too.
    cooler(&state, "COOL-S", 2).await;
    let part = |serials: Vec<String>| test::TestRequest::post().uri("/api/inventory/moves").set_json(json!({ "lotId": lot, "qty": 2, "toStorageScanCode": "COOL-S", "serials": serials }));
    let unnamed = call(&app, part(vec![]), &picker, StatusCode::BAD_REQUEST).await;
    assert!(unnamed["message"].as_str().unwrap().contains("Scan the 2 serials"), "{unnamed}");
    call(&app, part(vec!["B-001".into(), "B-010".into()]), &picker, StatusCode::BAD_REQUEST).await; // B-001 is picked
    let moved = call(&app, part(vec!["B-010".into(), "B-011".into()]), &picker, StatusCode::OK).await;
    let new_lot = moved["lots"][0]["lotId"].as_i64().unwrap();
    let in_new = call(&app, test::TestRequest::get().uri(&format!("/api/serials?lotId={new_lot}")), &picker, StatusCode::OK).await;
    assert_eq!(in_new.as_array().unwrap().iter().map(|s| s["serial"].as_str().unwrap()).collect::<Vec<_>>(), vec!["B-010", "B-011"]);

    // Shipped: the lookup names the customer.
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{ship}/status")).set_json(json!({ "status": "COMPLETED" })), &admin, StatusCode::OK).await;
    let found = call(&app, test::TestRequest::get().uri(&format!("/api/serials/{BLUEBERRIES}/B-002")), &picker, StatusCode::OK).await;
    assert_eq!((found["serial"]["status"].as_str(), found["serial"]["orderNumber"].as_str(), found["serial"]["customer"].as_str()), (Some("SHIPPED"), Some("SER-1"), Some("Fresh Mart")));
    let events: Vec<&str> = found["events"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap()).collect();
    assert_eq!(events, vec!["REGISTERED", "RECEIVED", "PICKED", "SHIPPED"]);
    call(&app, test::TestRequest::get().uri(&format!("/api/serials/{BLUEBERRIES}/B-999")), &picker, StatusCode::NOT_FOUND).await;

    // A serial count of the lot: two not scanned, one that isn't there.
    let mut scanned = units("B", 4, 30);
    scanned.retain(|s| s != "B-010" && s != "B-011" && s != "B-020" && s != "B-021");
    scanned.push("B-001".into());
    let counted = call(&app, test::TestRequest::post().uri("/api/serials/count").set_json(json!({ "lotId": lot, "serials": scanned })), &picker, StatusCode::OK).await;
    assert_eq!((counted["expected"].as_i64(), counted["missing"].clone(), counted["unexpected"].clone()), (Some(25), json!(["B-020", "B-021"]), json!(["B-001"])));
    ledger_ok(&state).await;
}

#[actix_web::test]
async fn outbound_serials_are_captured_when_picked_and_untracked_items_need_none() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;

    // Not tracked: a serial given is refused; none needed.
    let (ship, picks) = order_picks(&state, &app, &admin, STRAWBERRIES, 4).await;
    let pick = picks[0]["id"].as_i64().unwrap();
    let confirm = |serials: Vec<&str>| test::TestRequest::put().uri(&format!("/api/loads/{ship}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-S", "serials": serials }));
    call(&app, confirm(vec!["X-1"]), &picker, StatusCode::BAD_REQUEST).await;

    // OUTBOUND: captured at the pick, one per unit.
    call(&app, track(STRAWBERRIES, "OUTBOUND"), &admin, StatusCode::NO_CONTENT).await;
    call(&app, confirm(vec!["S-1", "S-2"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, confirm(vec!["S-1", "S-2", "S-3", "S-4"]), &picker, StatusCode::OK).await;
    let listed = call(&app, test::TestRequest::get().uri(&format!("/api/serials?sku={STRAWBERRIES}&status=PICKED")), &picker, StatusCode::OK).await;
    assert_eq!(listed.as_array().unwrap().len(), 4);
    assert_eq!(listed[0]["orderNumber"], "SER-1");
    ledger_ok(&state).await;
}
