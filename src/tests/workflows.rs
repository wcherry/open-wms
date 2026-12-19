//! Phase 1 core workflows (agent_docs/design.md §13): the load lifecycle, receiving and putaway,
//! shipping and FEFO picking, docks and the floor map, the load schedule and shift editing, the
//! settings editor, and maintenance photos.
//!
//! Demo data used (migrations/seed/9002_demo_workflows.sql), all in warehouse 1:
//! - DEMO-RECV-1: a scheduled receiving load with pallets DEMO-R-0001 (strawberries, 32-40°F),
//!   DEMO-R-0002 (blueberries, 32-40°F) and DEMO-R-0003 (rice, no temperature, region Dry);
//! - Fresh Veggies (36°F, holds 4), Frozen Veggies (10°F, 4) and Dry Goods (70°F, 6, region Dry);
//! - strawberries already stored in Fresh Veggies: 60 expiring in 5 days (DEMO-S-0002) and 50 in
//!   20 days (DEMO-S-0001);
//! - DEMO-SHIP-1: a scheduled shipping load with one line, 80 strawberries.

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

async fn id_of(state: &AppState, sql: &str, key: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).bind(key).fetch_one(&state.pool).await.unwrap()
}

async fn load_id(state: &AppState, reference: &str) -> i64 {
    id_of(state, "SELECT id FROM loads WHERE reference_number = ?", reference).await
}

async fn pallet_id(state: &AppState, scan_code: &str) -> i64 {
    id_of(state, "SELECT id FROM pallets WHERE scan_code = ?", scan_code).await
}

async fn lot_statuses(state: &AppState, pallet: i64) -> Vec<String> {
    sqlx::query_scalar("SELECT status FROM lots WHERE pallet_id = ? ORDER BY id").bind(pallet).fetch_all(&state.pool).await.unwrap()
}

async fn set_status<S, B>(app: &S, token: &str, load: i64, status: &str, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    call(app, test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": status })), token, expected).await
}

// ---------------------------------------------------------------- Load creation and lifecycle

#[actix_web::test]
async fn new_loads_are_checked_and_start_scheduled() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let create = |body: Value, expected| call(&app, test::TestRequest::post().uri("/api/loads").set_json(body), &admin, expected);
    let load = |kind: &str| json!({ "type": kind, "status": "COMPLETED", "warehouseId": 2, "referenceNumber": "NEW", "expectedDelivery": "2031-05-01T08:00:00Z" });

    let body = create(json!({ "load": load("RECEIVING"), "pallets": [{ "scanCode": "NEW-P1", "lots": [{ "sku": STRAWBERRIES, "itemQty": 5 }] }] }), StatusCode::OK).await;
    let id = body["id"].as_i64().unwrap();
    let saved = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{id}")), &admin, StatusCode::OK).await;
    assert_eq!(saved["status"], "SCHEDULED", "the requested status is ignored");
    assert_eq!(saved["nextStatuses"], json!(["IN_TRANSIT", "AT_DOCK", "UNLOADING", "COMPLETED", "CANCELLED"]));
    assert_eq!(lot_statuses(&state, pallet_id(&state, "NEW-P1").await).await, ["INCOMING"]);

    let ship = create(json!({ "load": load("shipping"), "lines": [{ "sku": STRAWBERRIES, "qty": 10 }] }), StatusCode::OK).await;
    let lines = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{}/lines", ship["id"])), &admin, StatusCode::OK).await;
    assert_eq!(lines[0]["qty"], 10);
    assert_eq!(lines[0]["name"], "Strawberries 10lb");

    let bad = [
        (json!({ "load": load("RECEIVING"), "pallets": [{ "scanCode": "X1", "lots": [{ "sku": "NOPE", "itemQty": 1 }] }] }), StatusCode::BAD_REQUEST, "Unknown SKUs: NOPE"),
        (json!({ "load": load("RECEIVING"), "pallets": [{ "scanCode": "NEW-P1" }] }), StatusCode::CONFLICT, "NEW-P1 already exists"),
        (json!({ "load": load("RECEIVING"), "pallets": [{ "scanCode": "X2" }, { "scanCode": "X2" }] }), StatusCode::BAD_REQUEST, "listed twice"),
        (json!({ "load": load("RECEIVING"), "pallets": [{ "scanCode": "X3", "lots": [{ "sku": STRAWBERRIES, "itemQty": 0 }] }] }), StatusCode::BAD_REQUEST, "above 0"),
        (json!({ "load": load("SHIPPING"), "pallets": [{ "scanCode": "X4" }] }), StatusCode::BAD_REQUEST, "built by picking"),
        (json!({ "load": load("SHIPPING") }), StatusCode::BAD_REQUEST, "at least one line"),
        (json!({ "load": load("TRANSFER") }), StatusCode::BAD_REQUEST, "Load type"),
        (json!({ "load": { "type": "RECEIVING", "warehouseId": 99, "expectedDelivery": "2031-05-01T08:00:00Z" } }), StatusCode::BAD_REQUEST, "Unknown warehouse 99"),
    ];
    for (body, status, message) in bad {
        let response = create(body, status).await;
        assert!(response["message"].as_str().unwrap().contains(message), "{response}");
    }
}

#[actix_web::test]
async fn loads_move_through_their_lifecycle() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let load = load_id(&state, "DEMO-RECV-1").await;

    let moved = set_status(&app, &user, load, "IN_TRANSIT", StatusCode::OK).await;
    assert_eq!(moved["status"], "IN_TRANSIT");
    assert!(moved["actualDelivery"].is_null());

    let moved = set_status(&app, &user, load, "at_dock", StatusCode::OK).await;
    assert_eq!(moved["status"], "AT_DOCK");
    assert!(!moved["actualDelivery"].is_null(), "arriving records the time");

    let refused = set_status(&app, &user, load, "IN_TRANSIT", StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("can move to UNLOADING, COMPLETED, CANCELLED"), "{refused}");
    let refused = set_status(&app, &user, load, "LOADING", StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("AT_DOCK"), "{refused}");
    set_status(&app, &user, load, "PARKED", StatusCode::BAD_REQUEST).await;

    // A receiving load can't complete with nothing received (pallets not received at completion
    // are recorded short: design.md §19.2).
    let refused = set_status(&app, &user, load, "COMPLETED", StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("Nothing on load"), "{refused}");

    for code in ["DEMO-R-0001", "DEMO-R-0002", "DEMO-R-0003"] {
        let pallet = pallet_id(&state, code).await;
        call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")), &user, StatusCode::OK).await;
    }
    let done = set_status(&app, &user, load, "COMPLETED", StatusCode::OK).await;
    assert_eq!(done["status"], "COMPLETED");
    assert!(!done["completedAt"].is_null());
    assert_eq!(done["nextStatuses"], json!([]));
    set_status(&app, &user, load, "CANCELLED", StatusCode::BAD_REQUEST).await;

    set_status(&app, &user, 99999, "CANCELLED", StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn only_admins_and_workers_move_loads() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let outsider = login(&app, "hware").await; // user 6 has no worker record
    let load = load_id(&state, "DEMO-RECV-1").await;
    set_status(&app, &outsider, load, "IN_TRANSIT", StatusCode::FORBIDDEN).await;
}

#[actix_web::test]
async fn overdue_rule_follows_the_lifecycle() {
    let state = test_state().await;
    let recv = load_id(&state, "DEMO-RECV-1").await;
    let ship = load_id(&state, "DEMO-SHIP-1").await;
    sqlx::query("UPDATE loads SET expected_delivery = '2001-01-01 00:00:00'").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE loads SET status = 'COMPLETED' WHERE id NOT IN (?, ?)").bind(recv).bind(ship).execute(&state.pool).await.unwrap();

    crate::rules::RulesEngine { app_state: state.clone() }.run_perodic_rules().await;
    let late: Vec<i64> = sqlx::query_scalar("SELECT ref_id FROM exceptions WHERE code = 2 ORDER BY ref_id").fetch_all(&state.pool).await.unwrap();
    assert_eq!(late, vec![recv, ship]);

    // Once the receiving load is at the dock it isn't late any more.
    sqlx::query("UPDATE exceptions SET status = 'RESOLVED' WHERE code = 2").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE loads SET status = 'AT_DOCK', actual_delivery = CURRENT_TIMESTAMP WHERE id = ?").bind(recv).execute(&state.pool).await.unwrap();
    crate::rules::RulesEngine { app_state: state.clone() }.run_perodic_rules().await;
    let late: Vec<i64> = sqlx::query_scalar("SELECT ref_id FROM exceptions WHERE code = 2 AND status = 'NEW'").fetch_all(&state.pool).await.unwrap();
    assert_eq!(late, vec![ship]);
}

// ---------------------------------------------------------------- Receiving and putaway

#[actix_web::test]
async fn a_pallet_is_received_and_put_away() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let load = load_id(&state, "DEMO-RECV-1").await;
    let pallet = pallet_id(&state, "DEMO-R-0001").await;

    let scanned = call(&app, test::TestRequest::get().uri("/api/pallets/scan/DEMO-R-0001"), &user, StatusCode::OK).await;
    assert_eq!((scanned["id"].as_i64(), scanned["loadId"].as_i64()), (Some(pallet), Some(load)));
    assert_eq!(scanned["nextStep"], "RECEIVE");
    assert_eq!(scanned["loadType"], "RECEIVING");
    assert_eq!(scanned["lots"][0]["sku"], STRAWBERRIES);

    // Putaway needs the pallet received first.
    call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/putaway")), &user, StatusCode::BAD_REQUEST).await;

    let received = call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")), &user, StatusCode::OK).await;
    assert_eq!(received["message"], "Received 1 lots");
    let again = call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")), &user, StatusCode::OK).await;
    assert_eq!(again["message"], "Received 0 lots", "receiving twice changes nothing");
    let (status, arrived): (String, Option<String>) = sqlx::query_as("SELECT status, actual_delivery FROM loads WHERE id = ?").bind(load).fetch_one(&state.pool).await.unwrap();
    assert_eq!(status, "UNLOADING");
    assert!(arrived.is_some());

    let scanned = call(&app, test::TestRequest::get().uri("/api/pallets/scan/DEMO-R-0001"), &user, StatusCode::OK).await;
    assert_eq!(scanned["nextStep"], "PUTAWAY");

    // Strawberries keep at 32-40°F and prefer Produce: Fresh Veggies (36°F) fits.
    let suggestion = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/putaway")), &user, StatusCode::OK).await;
    assert_eq!(suggestion["name"], "Fresh Veggies");
    assert_eq!((suggestion["capacity"].as_i64(), suggestion["occupied"].as_i64()), (Some(4), Some(2)));

    // The freezer is the wrong temperature; an unknown code isn't found.
    let refused = call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": "123-123-124" })), &user, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("Frozen Veggies is 10°"), "{refused}");
    call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": "NOWHERE" })), &user, StatusCode::NOT_FOUND).await;

    let stored = call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": suggestion["scanCode"] })), &user, StatusCode::OK).await;
    assert_eq!(stored["lots"], 1);
    assert_eq!(stored["storage"]["occupied"], 3);
    assert_eq!(lot_statuses(&state, pallet).await, ["STORED"]);

    let scanned = call(&app, test::TestRequest::get().uri("/api/pallets/scan/DEMO-R-0001"), &user, StatusCode::OK).await;
    assert_eq!(scanned["nextStep"], "NONE");
    assert_eq!(scanned["storage"]["name"], "Fresh Veggies");

    // Rice has no temperature range and prefers the Dry region.
    let rice = pallet_id(&state, "DEMO-R-0003").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{rice}")), &user, StatusCode::OK).await;
    let suggestion = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{rice}/putaway")), &user, StatusCode::OK).await;
    assert_eq!(suggestion["name"], "Dry Goods");
}

#[actix_web::test]
async fn putaway_skips_full_locations_and_reports_when_none_fit() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let load = load_id(&state, "DEMO-RECV-1").await;
    let pallet = pallet_id(&state, "DEMO-R-0002").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")), &user, StatusCode::OK).await;

    // Fresh Veggies holds 2 of 4 pallets; with room for 2 it is full.
    sqlx::query("UPDATE storage_space SET capacity = 2 WHERE name = 'Fresh Veggies' AND warehouse_id = 1").execute(&state.pool).await.unwrap();
    let missing = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/putaway")), &user, StatusCode::NOT_FOUND).await;
    assert!(missing["message"].as_str().unwrap().contains("Fresh Veggies is full (2 of 2 pallets)"), "{missing}");
    let raised: Vec<(i64, i32)> = sqlx::query_as("SELECT ref_id, code FROM exceptions WHERE code = 4 AND ref_id IS NOT NULL").fetch_all(&state.pool).await.unwrap();
    assert_eq!(raised, vec![(pallet, 4)], "a no-storage exception for the pallet");

    // A second cold room with space is suggested instead.
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, temperture, capacity)
        VALUES ('Cold Room 2', 'Overflow', 'FLOOR', 'COLD-2', 1, 96.0, 96.0, 96.0, 34.0, 10)").execute(&state.pool).await.unwrap();
    let suggestion = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/putaway")), &user, StatusCode::OK).await;
    assert_eq!(suggestion["name"], "Cold Room 2");
}

#[actix_web::test]
async fn shipping_loads_and_finished_loads_are_not_received() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    // The seed's load 1 is a shipping load.
    let refused = call(&app, test::TestRequest::put().uri("/api/loads/1/receive/1"), &user, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("only receiving loads"), "{refused}");

    let load = load_id(&state, "DEMO-RECV-1").await;
    let pallet = pallet_id(&state, "DEMO-R-0001").await;
    set_status(&app, &user, load, "CANCELLED", StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")), &user, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::get().uri("/api/pallets/scan/NO-SUCH-PALLET"), &user, StatusCode::NOT_FOUND).await;
}

// ---------------------------------------------------------------- Shipping and picking

#[actix_web::test]
async fn shipping_picks_first_expiring_lots_builds_pallets_and_ships() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let load = load_id(&state, "DEMO-SHIP-1").await;
    let soon = id_of(&state, "SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = ?", "DEMO-S-0002").await;
    let later = id_of(&state, "SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = ?", "DEMO-S-0001").await;

    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &user, StatusCode::OK).await;
    let picks: Vec<(i64, i64)> = allocation["picks"].as_array().unwrap().iter().map(|p| (p["lotId"].as_i64().unwrap(), p["qty"].as_i64().unwrap())).collect();
    assert_eq!(picks, vec![(soon, 60), (later, 20)], "all 60 expiring soonest, then 20 more");
    assert_eq!(allocation["shortages"], json!([]));
    assert_eq!(allocation["picks"][0]["storageName"], "Fresh Veggies");
    let again = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &user, StatusCode::OK).await;
    assert_eq!(again["picks"], json!([]), "nothing left to allocate");
    let loaded = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}")), &user, StatusCode::OK).await;
    assert_eq!(loaded["status"], "PICKING");

    // The load can't complete with picks pending.
    set_status(&app, &user, load, "COMPLETED", StatusCode::BAD_REQUEST).await;

    // Whole lot: the lot moves onto the new outbound pallet.
    let first = allocation["picks"][0]["id"].as_i64().unwrap();
    let picked = call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{first}")).set_json(json!({ "palletScanCode": "OUT-1" })), &user, StatusCode::OK).await;
    assert_eq!((picked["status"].as_str(), picked["palletScanCode"].as_str()), (Some("PICKED"), Some("OUT-1")));
    let (status, on_pallet): (String, i64) = sqlx::query_as("SELECT status, pallet_id FROM lots WHERE id = ?").bind(soon).fetch_one(&state.pool).await.unwrap();
    assert_eq!((status.as_str(), on_pallet), ("PICKED", pallet_id(&state, "OUT-1").await));
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{first}")).set_json(json!({ "palletScanCode": "OUT-1" })), &user, StatusCode::BAD_REQUEST).await;

    // Part of a lot: 20 are split off; 30 stay stored. A pallet from another load is refused.
    let second = allocation["picks"][1]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{second}")).set_json(json!({ "palletScanCode": "DEMO-R-0001" })), &user, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{second}")).set_json(json!({ "palletScanCode": "OUT-1" })), &user, StatusCode::OK).await;
    let (left, status): (i64, String) = sqlx::query_as("SELECT item_qty, status FROM lots WHERE id = ?").bind(later).fetch_one(&state.pool).await.unwrap();
    assert_eq!((left, status.as_str()), (30, "STORED"));

    let lines = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/lines")), &user, StatusCode::OK).await;
    assert_eq!((lines[0]["allocated"].as_i64(), lines[0]["picked"].as_i64()), (Some(80), Some(80)));
    let pallets = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/pallets")), &user, StatusCode::OK).await;
    assert_eq!(pallets.as_array().unwrap().len(), 1);
    let on_out: i64 = pallets[0]["lots"].as_array().unwrap().iter().map(|l| l["itemQty"].as_i64().unwrap()).sum();
    assert_eq!(on_out, 80);

    set_status(&app, &user, load, "LOADING", StatusCode::OK).await;
    set_status(&app, &user, load, "COMPLETED", StatusCode::OK).await;
    let shipped: Vec<String> = sqlx::query_scalar("SELECT DISTINCT status FROM lots WHERE pallet_id = ?").bind(pallet_id(&state, "OUT-1").await).fetch_all(&state.pool).await.unwrap();
    assert_eq!(shipped, ["SHIPPED"]);

    // Shipped stock leaves the inventory: 30 strawberries remain in warehouse 1 (+ the inbound 40).
    let inventory = call(&app, test::TestRequest::get().uri("/api/inventory?warehouseId=1"), &user, StatusCode::OK).await;
    let strawberries = inventory.as_array().unwrap().iter().find(|i| i["sku"] == STRAWBERRIES).unwrap().clone();
    assert_eq!(strawberries["itemQty"], 100 + 30 + 40, "seed lot 1 (100) + 30 stored + 40 inbound: {strawberries}");
}

#[actix_web::test]
async fn picking_reports_shortages_skips_expired_stock_and_releases_cancelled_picks() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let load = load_id(&state, "DEMO-SHIP-1").await;
    // The lot expiring in 5 days is now expired; only 50 are left to pick.
    sqlx::query("UPDATE lots SET item_best_by_date = '2001-01-01 00:00:00' WHERE pallet_id = (SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0002')")
        .execute(&state.pool).await.unwrap();

    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    assert_eq!(allocation["picks"].as_array().unwrap().len(), 1);
    assert_eq!(allocation["picks"][0]["qty"], 50);
    let shortages = allocation["shortages"].as_array().unwrap();
    assert_eq!(shortages.len(), 1);
    assert_eq!((shortages[0]["sku"].as_str(), shortages[0]["qty"].as_i64(), shortages[0]["orderId"].as_i64()), (Some(STRAWBERRIES), Some(30), None));

    // Another load can't take stock that is already allocated.
    let other = call(&app, test::TestRequest::post().uri("/api/loads").set_json(json!({
        "load": { "type": "SHIPPING", "warehouseId": 1, "referenceNumber": "OTHER", "expectedDelivery": "2031-05-01T08:00:00Z" },
        "lines": [{ "sku": STRAWBERRIES, "qty": 10 }],
    })), &admin, StatusCode::OK).await["id"].as_i64().unwrap();
    let starved = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{other}/picks")), &admin, StatusCode::OK).await;
    assert_eq!(starved["shortages"][0]["qty"], 10);

    // Cancelling releases it.
    let pick = allocation["picks"][0]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::delete().uri(&format!("/api/loads/{load}/picks/{pick}")), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::delete().uri(&format!("/api/loads/{load}/picks/{pick}")), &admin, StatusCode::BAD_REQUEST).await;
    let fed = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{other}/picks")), &admin, StatusCode::OK).await;
    assert_eq!(fed["picks"][0]["qty"], 10);

    // Receiving loads aren't picked.
    let recv = load_id(&state, "DEMO-RECV-1").await;
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{recv}/picks")), &admin, StatusCode::BAD_REQUEST).await;
}

// ---------------------------------------------------------------- Docks and the floor map

#[actix_web::test]
async fn docks_are_managed_and_removed_docks_get_no_loads() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    let docks = call(&app, test::TestRequest::get().uri("/api/warehouses/2/docks"), &user, StatusCode::OK).await;
    assert_eq!(docks.as_array().unwrap().iter().map(|d| d["name"].as_str().unwrap()).collect::<Vec<_>>(), ["#1", "#2", "#3"]);

    call(&app, test::TestRequest::post().uri("/api/warehouses/2/docks").set_json(json!({ "name": "#4" })), &user, StatusCode::FORBIDDEN).await;
    let added = call(&app, test::TestRequest::post().uri("/api/warehouses/2/docks").set_json(json!({ "name": "#4", "mapX": 0, "mapY": 0, "mapWidth": 100, "mapHeight": 50 })), &admin, StatusCode::OK).await;
    let dock = added["id"].as_i64().unwrap();
    call(&app, test::TestRequest::post().uri("/api/warehouses/2/docks").set_json(json!({ "name": "#4" })), &admin, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::post().uri("/api/warehouses/2/docks").set_json(json!({ "name": "#5", "mapX": 1 })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::post().uri("/api/warehouses/2/docks").set_json(json!({ "name": "a-very-long-dock-name" })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::post().uri("/api/warehouses/99/docks").set_json(json!({ "name": "#1" })), &admin, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/warehouses/2/docks/{dock}")).set_json(json!({ "name": "North" })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/warehouses/1/docks/{dock}")).set_json(json!({ "name": "North" })), &admin, StatusCode::NOT_FOUND).await;

    // Remove docks 5-7, leaving only North; a new load gets it.
    for id in [5, 6, 7] {
        call(&app, test::TestRequest::delete().uri(&format!("/api/warehouses/2/docks/{id}")), &admin, StatusCode::OK).await;
    }
    let created = call(&app, test::TestRequest::post().uri("/api/loads").set_json(json!({
        "load": { "type": "RECEIVING", "warehouseId": 2, "referenceNumber": "D", "expectedDelivery": "2031-05-01T08:00:00Z" },
    })), &admin, StatusCode::OK).await;
    assert_eq!(created["dockId"].as_i64(), Some(dock));

    // A dock with an open load can't be removed.
    let refused = call(&app, test::TestRequest::delete().uri(&format!("/api/warehouses/2/docks/{dock}")), &admin, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("1 open loads"), "{refused}");
    let docks = call(&app, test::TestRequest::get().uri("/api/warehouses/2/docks"), &user, StatusCode::OK).await;
    assert_eq!(docks, json!([{ "id": dock, "name": "North", "warehouseId": 2, "mapX": null, "mapY": null, "mapWidth": null, "mapHeight": null, "openLoads": 1,
        "direction": "BOTH", "liveAppointments": 0 }]));
}

#[actix_web::test]
async fn the_floor_map_shows_placed_spaces_with_occupancy() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let layout = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layout"), &admin, StatusCode::OK).await;
    assert_eq!((layout["layoutWidth"].as_i64(), layout["layoutHeight"].as_i64()), (Some(1200), Some(720)));
    let fresh = layout["storage"].as_array().unwrap().iter().find(|s| s["name"] == "Fresh Veggies").unwrap();
    assert_eq!((fresh["occupied"].as_i64(), fresh["capacity"].as_i64(), fresh["mapX"].as_i64()), (Some(2), Some(4), Some(60)));
    assert_eq!(layout["docks"].as_array().unwrap().len(), 4);

    let empty = call(&app, test::TestRequest::get().uri("/api/warehouses/3/layout"), &admin, StatusCode::OK).await;
    assert!(empty["layoutWidth"].is_null());
    call(&app, test::TestRequest::put().uri("/api/warehouses/3/layout").set_json(json!({ "layoutWidth": 600, "layoutHeight": 400 })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri("/api/warehouses/3/layout").set_json(json!({ "layoutWidth": 800, "layoutHeight": 400 })), &admin, StatusCode::OK).await;
    let sized = call(&app, test::TestRequest::get().uri("/api/warehouses/3/layout"), &admin, StatusCode::OK).await;
    assert_eq!(sized["layoutWidth"], 800);
    call(&app, test::TestRequest::put().uri("/api/warehouses/3/layout").set_json(json!({ "layoutWidth": 0, "layoutHeight": 400 })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::get().uri("/api/warehouses/99/layout"), &admin, StatusCode::NOT_FOUND).await;

    // Storage spaces carry capacity and a map position, all four values or none.
    let space = json!({ "name": "Rack A", "spaceType": "RACK", "scanCode": "RACK-A", "warehouseId": 3, "shelfWidth": 48.0, "shelfHeight": 60.0,
        "shelfDepth": 40.0, "capacity": 8, "mapX": 10, "mapY": 10, "mapWidth": 40, "mapHeight": 20 });
    call(&app, test::TestRequest::post().uri("/api/warehouses/3/storage").set_json(&space), &admin, StatusCode::OK).await;
    let mut bad = space.clone();
    bad["mapHeight"] = Value::Null;
    call(&app, test::TestRequest::post().uri("/api/warehouses/3/storage").set_json(&bad), &admin, StatusCode::BAD_REQUEST).await;
    bad = space.clone();
    bad["capacity"] = json!(0);
    call(&app, test::TestRequest::post().uri("/api/warehouses/3/storage").set_json(&bad), &admin, StatusCode::BAD_REQUEST).await;
    bad = space.clone();
    bad["shelfDepth"] = Value::Null;
    let refused = call(&app, test::TestRequest::post().uri("/api/warehouses/3/storage").set_json(&bad), &admin, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("Shelf width"), "{refused}");
    let map = call(&app, test::TestRequest::get().uri("/api/warehouses/3/layout"), &admin, StatusCode::OK).await;
    let rack = map["storage"].as_array().unwrap().iter().find(|s| s["name"] == "Rack A").unwrap();
    assert_eq!((rack["capacity"].as_i64(), rack["mapWidth"].as_i64()), (Some(8), Some(40)));
}

// ---------------------------------------------------------------- Schedules

/// The worker's active shift codes in warehouse 2.
async fn shifts_of(state: &AppState, worker: i64) -> Vec<String> {
    sqlx::query_scalar("SELECT s.shift_id FROM shift_workers sw JOIN shifts s ON s.id = sw.shift_id
        WHERE sw.worker_id = ? AND sw.active AND s.warehouse_id = 2 ORDER BY s.shift_id")
        .bind(worker)
        .fetch_all(&state.pool)
        .await
        .unwrap()
}

#[actix_web::test]
async fn shifts_are_edited_and_copied() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    macro_rules! assign {
        ($worker:expr, $date:expr, $shift:expr, $token:expr, $expected:expr) => {
            call(&app, test::TestRequest::put().uri("/api/schedules/assignments")
                .set_json(json!({ "warehouseId": 2, "workerId": $worker, "date": $date, "shiftNumber": $shift })), $token, $expected).await
        };
    }
    assign!(3, "2031-03-03", json!(2), &user, StatusCode::FORBIDDEN);
    assign!(3, "2031-03-03", json!(2), &admin, StatusCode::OK);
    assert_eq!(shifts_of(&state, 3).await, ["2031-03-03-2"]);
    let (start, end): (String, String) = sqlx::query_as("SELECT start_time, end_time FROM shifts WHERE warehouse_id = 2 AND shift_id = '2031-03-03-2'").fetch_one(&state.pool).await.unwrap();
    assert_eq!((start.as_str(), end.as_str()), ("2031-03-03 16:00:00", "2031-03-04 00:00:00"));

    // Moving the worker to shift 3 replaces shift 2; the night shift runs past midnight.
    assign!(3, "2031-03-03", json!(3), &admin, StatusCode::OK);
    assert_eq!(shifts_of(&state, 3).await, ["2031-03-03-3"]);
    let (start, end): (String, String) = sqlx::query_as("SELECT start_time, end_time FROM shifts WHERE warehouse_id = 2 AND shift_id = '2031-03-03-3'").fetch_one(&state.pool).await.unwrap();
    assert_eq!((start.as_str(), end.as_str()), ("2031-03-04 00:00:00", "2031-03-04 08:00:00"));

    assign!(4, "2031-03-04", json!(1), &admin, StatusCode::OK);
    assign!(4, "2031-03-05", json!(1), &admin, StatusCode::OK);
    assign!(4, "2031-03-05", Value::Null, &admin, StatusCode::OK);
    assert_eq!(shifts_of(&state, 4).await, ["2031-03-04-1"], "a null shift is a day off");

    assign!(4, "2031-03-04", json!(4), &admin, StatusCode::BAD_REQUEST);
    assign!(999, "2031-03-04", json!(1), &admin, StatusCode::NOT_FOUND);

    // Copy the week of Monday 2031-03-03 onto the next. Worker 3 already works on the 10th, so
    // keeps that shift; worker 4 gets the 4th's shift on the 11th.
    assign!(3, "2031-03-10", json!(1), &admin, StatusCode::OK);
    let copied = call(&app, test::TestRequest::post().uri("/api/schedules/copy").set_json(json!({ "warehouseId": 2, "fromDate": "2031-03-03", "toDate": "2031-03-10" })), &admin, StatusCode::OK).await;
    assert_eq!(copied["copied"], 1);
    assert_eq!(shifts_of(&state, 3).await, ["2031-03-03-3", "2031-03-10-1"]);
    assert_eq!(shifts_of(&state, 4).await, ["2031-03-04-1", "2031-03-11-1"]);
    call(&app, test::TestRequest::post().uri("/api/schedules/copy").set_json(json!({ "fromDate": "2031-03-03", "toDate": "2031-03-03" })), &admin, StatusCode::BAD_REQUEST).await;

    // The worker schedule grid only shows active assignments.
    let week = call(&app, test::TestRequest::get().uri("/api/schedules?warehouseId=2&startDate=2031-03-03&endDate=2031-03-09"), &admin, StatusCode::OK).await;
    let codes: Vec<&str> = week.as_array().unwrap().iter().map(|s| s["shiftId"].as_str().unwrap()).collect();
    assert_eq!(codes, ["2031-03-03-3", "2031-03-04-1"]);
}

#[actix_web::test]
async fn the_load_schedule_shows_workers_per_load() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let today: String = sqlx::query_scalar("SELECT date('now')").fetch_one(&state.pool).await.unwrap();
    // The demo receiving load (3 pallets) arrives at 09:00 today, during shift 1.
    sqlx::query("UPDATE loads SET expected_delivery = datetime(date('now'), '+9 hours') WHERE reference_number = 'DEMO-RECV-1'").execute(&state.pool).await.unwrap();
    let load = load_id(&state, "DEMO-RECV-1").await;

    let before = call(&app, test::TestRequest::get().uri(&format!("/api/schedules/loads?warehouseId=1&date={today}")), &admin, StatusCode::OK).await;
    let shift1 = &before[0];
    assert_eq!(shift1["shiftCode"], format!("{today}-1"));
    let entry = shift1["loads"].as_array().unwrap().iter().find(|l| l["loadId"] == load).unwrap();
    assert_eq!(entry["workers"], json!([]), "not scheduled yet");

    let user = login_user(&app).await;
    call(&app, test::TestRequest::post().uri("/api/schedules/loads").set_json(json!({ "warehouseId": 1, "shiftId": format!("{today}-1") })), &user, StatusCode::FORBIDDEN).await;
    let built = call(&app, test::TestRequest::post().uri("/api/schedules/loads").set_json(json!({ "warehouseId": 1, "shiftId": format!("{today}-1") })), &admin, StatusCode::OK).await;
    assert!(built["message"].as_str().unwrap().starts_with("Scheduled 3 units"), "{built}");
    call(&app, test::TestRequest::post().uri("/api/schedules/loads").set_json(json!({ "warehouseId": 1, "shiftId": "1999-01-01-1" })), &admin, StatusCode::NOT_FOUND).await;

    let after = call(&app, test::TestRequest::get().uri(&format!("/api/schedules/loads?warehouseId=1&date={today}")), &admin, StatusCode::OK).await;
    let entry = after[0]["loads"].as_array().unwrap().iter().find(|l| l["loadId"] == load).unwrap().clone();
    let workers = entry["workers"].as_array().unwrap();
    assert_eq!(workers.len(), 3, "{entry}");
    assert!(workers.iter().all(|w| w["units"] == 1 && !w["name"].as_str().unwrap().is_empty()));
    assert_eq!(entry["startTime"], entry["expectedDelivery"]);
    call(&app, test::TestRequest::get().uri("/api/schedules/loads?date=tomorrow"), &admin, StatusCode::BAD_REQUEST).await;
}

// ---------------------------------------------------------------- Settings editor

#[actix_web::test]
async fn settings_are_edited_and_take_effect_at_once() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    macro_rules! put {
        ($body:expr, $token:expr, $expected:expr) => {
            call(&app, test::TestRequest::put().uri("/api/settings").set_json($body), $token, $expected)
        };
    }

    put!(json!({ "name": "pallet_unload_time_min", "value": "12" }), &user, StatusCode::FORBIDDEN).await;
    put!(json!({ "name": "pallet_unload_time_min", "value": "12" }), &admin, StatusCode::OK).await;
    put!(json!({ "warehouseId": 2, "name": "pallet_unload_time_min", "value": " 15 " }), &admin, StatusCode::OK).await;
    assert_eq!(state.get_setting_as_i64_or_default(1, "pallet_unload_time_min", 0), 12, "global, no restart needed");
    assert_eq!(state.get_setting_as_i64_or_default(2, "pallet_unload_time_min", 0), 15, "warehouse override");

    for (body, message) in [
        (json!({ "name": "pallet_unload_time_min", "value": "ten" }), "whole number"),
        (json!({ "name": "shift_1_start_time", "value": "25:00" }), "HH:MM"),
        (json!({ "name": "Bad Name", "value": "1" }), "lower_snake_case"),
        (json!({ "warehouseId": 99, "name": "time_zone", "value": "UTC" }), "Unknown warehouse"),
    ] {
        let refused = put!(body, &admin, StatusCode::BAD_REQUEST).await;
        assert!(refused["message"].as_str().unwrap().contains(message), "{refused}");
    }

    call(&app, test::TestRequest::delete().uri("/api/settings/2/pallet_unload_time_min"), &admin, StatusCode::OK).await;
    assert_eq!(state.get_setting_as_i64_or_default(2, "pallet_unload_time_min", 0), 12, "back to the global value");
    call(&app, test::TestRequest::delete().uri("/api/settings/2/pallet_unload_time_min"), &admin, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::delete().uri("/api/settings/0/pallet_unload_time_min"), &admin, StatusCode::BAD_REQUEST).await;

    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM settings WHERE name = 'pallet_unload_time_min'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(rows, 1, "saving updates the row instead of adding one");
}

// ---------------------------------------------------------------- Maintenance photos

#[actix_web::test]
async fn maintenance_issues_take_a_photo() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let issue = id_of(&state, "SELECT id FROM maintenance_issues WHERE description = ?", "Dock #3 door sticks halfway").await;
    let png: &[u8] = b"\x89PNG\r\n\x1a\nnot-really-a-png";
    let upload = |id: i64, content_type: &str, body: &'static [u8]| {
        test::TestRequest::put().uri(&format!("/api/maintenance/{id}/photo")).insert_header(("Content-Type", content_type.to_string())).set_payload(body)
    };

    call(&app, test::TestRequest::get().uri(&format!("/api/maintenance/{issue}/photo")), &user, StatusCode::NOT_FOUND).await;
    call(&app, upload(issue, "image/png", b"\x89PNG\r\n\x1a\nnot-really-a-png"), &user, StatusCode::OK).await;
    call(&app, upload(issue, "text/plain", b"hello"), &user, StatusCode::BAD_REQUEST).await;
    call(&app, upload(issue, "image/png", b""), &user, StatusCode::BAD_REQUEST).await;
    call(&app, upload(99999, "image/png", b"x"), &user, StatusCode::NOT_FOUND).await;

    let resp = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/maintenance/{issue}/photo")).insert_header(bearer(&user)).to_request()).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers().get("content-type").unwrap(), "image/png");
    assert_eq!(test::read_body(resp).await.as_ref(), png);

    let issues = call(&app, test::TestRequest::get().uri("/api/maintenance?warehouseId=1"), &user, StatusCode::OK).await;
    let listed = issues.as_array().unwrap().iter().find(|i| i["id"] == issue).unwrap();
    assert_eq!(listed["hasPhoto"], true);

    let outsider = login(&app, "hware").await;
    call(&app, upload(issue, "image/png", b"x"), &outsider, StatusCode::FORBIDDEN).await;
}

#[actix_web::test]
async fn demo_loads_only_use_lifecycle_statuses() {
    let state = test_state().await;
    let odd: Vec<String> = sqlx::query_scalar("SELECT DISTINCT status FROM loads WHERE status NOT IN
        ('SCHEDULED', 'IN_TRANSIT', 'PICKING', 'AT_DOCK', 'UNLOADING', 'LOADING', 'COMPLETED', 'CANCELLED')")
        .fetch_all(&state.pool).await.unwrap();
    assert!(odd.is_empty(), "{odd:?}");
}
