//! Group A step A8: cross-docking (agent_docs/design.md §17.8).
//!
//! Demo data: pallet DEMO-R-0001 on DEMO-RECV-1 (warehouse 1) brings 40 strawberries, best by in
//! 14 days. Orders are planned onto DEMO-SHIP-1 (its demo lines retired). Each test adds a
//! cross-dock lane, XD-1, that holds two pallets.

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

/// A lane, an order of `qty` strawberries due to ship in `hours` planned onto DEMO-SHIP-1, and
/// DEMO-R-0001 received. Turns cross-docking on when `on`. Returns the pallet id.
async fn setup<S, B>(state: &AppState, app: &S, admin: &str, qty: i64, hours: i64, on: bool) -> i64
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES ('XD lane 1', 'DOCK', 'CROSS_DOCK', 'XD-1', 1, 2, 48, 60, 48, 36)")
        .execute(&state.pool)
        .await
        .unwrap();
    if on {
        call(app, test::TestRequest::put().uri("/api/settings").set_json(json!({ "name": "cross_dock_enabled", "value": "true" })), admin, StatusCode::OK).await;
    }
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();
    let ship = (chrono::Utc::now() + chrono::Duration::hours(hours)).to_rfc3339();
    let order = json!({ "warehouseId": 1, "orderNumber": "XD-ORDER", "shipToName": "Fresh Mart", "requestedShipDate": ship, "lines": [{ "sku": STRAWBERRIES, "qty": qty }] });
    let id = call(app, test::TestRequest::post().uri("/api/orders").set_json(order), admin, StatusCode::OK).await["id"].as_i64().unwrap();
    let line = scalar(state, &format!("SELECT id FROM order_lines WHERE order_id = {id}")).await;
    call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "lines": [{ "orderLineId": line, "qty": qty }] })), admin, StatusCode::OK).await;

    let recv = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let pallet = scalar(state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;
    call(app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{pallet}")), admin, StatusCode::OK).await;
    pallet
}

fn scan() -> test::TestRequest {
    test::TestRequest::get().uri("/api/pallets/scan/DEMO-R-0001")
}

fn cross_dock(pallet: i64) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/cross-dock")).set_json(json!({}))
}

#[actix_web::test]
async fn cross_docking_is_off_by_default() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let pallet = setup(&state, &app, &admin, 10, 2, false).await;
    let scanned = call(&app, scan(), &admin, StatusCode::OK).await;
    assert_eq!((scanned["nextStep"].as_str(), scanned["crossDock"].is_null()), (Some("PUTAWAY"), true));
    call(&app, cross_dock(pallet), &admin, StatusCode::BAD_REQUEST).await;
    // The lane is never a putaway suggestion.
    let suggestion = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/putaway")), &admin, StatusCode::OK).await;
    assert_ne!(suggestion["scanCode"], "XD-1");
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({ "name": "cross_dock_enabled", "value": "yes" })), &admin, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn demand_outside_the_window_is_put_away() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state, &app, &admin, 10, 48, true).await;
    assert_eq!(call(&app, scan(), &admin, StatusCode::OK).await["nextStep"], "PUTAWAY");
}

#[actix_web::test]
async fn part_of_a_pallet_is_split_off_to_the_lane_and_picked_from_there() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let worker = login_user(&app).await;
    let pallet = setup(&state, &app, &admin, 10, 2, true).await;

    let scanned = call(&app, scan(), &worker, StatusCode::OK).await;
    assert_eq!(scanned["nextStep"], "CROSS_DOCK");
    let plan = &scanned["crossDock"];
    assert_eq!((plan["qty"].as_i64(), plan["remainder"].as_i64(), plan["lane"]["scanCode"].as_str()), (Some(10), Some(30), Some("XD-1")));
    let summary = plan["summary"].as_str().unwrap();
    assert!(summary.starts_with("Cross-dock 10 to XD lane 1 for order XD-ORDER (load DEMO-SHIP-1") && summary.ends_with("put the other 30 away"), "{summary}");

    let done = call(&app, cross_dock(pallet), &worker, StatusCode::OK).await;
    assert_eq!(done["lanePalletScanCode"], "XD-DEMO-R-0001");
    let lane_pallet = done["lanePalletId"].as_i64().unwrap();
    assert_ne!(lane_pallet, pallet);
    // 10 sit in the lane; 30 stay on the pallet for putaway.
    let lane_lot = scalar(&state, &format!("SELECT id FROM lots WHERE pallet_id = {lane_pallet}")).await;
    assert_eq!(text(&state, &format!("SELECT status || ' ' || item_qty || ' ' || (SELECT scan_code FROM storage_space WHERE id = storage_id) FROM lots WHERE id = {lane_lot}")).await, "STORED 10 XD-1");
    assert_eq!(text(&state, &format!("SELECT status || ' ' || item_qty FROM lots WHERE pallet_id = {pallet}")).await, "RECEIVED 30");
    assert_eq!(call(&app, scan(), &worker, StatusCode::OK).await["nextStep"], "PUTAWAY");

    // The order's pick is from the lane lot, marked cross-docked, and its task sends the picker to the lane.
    let pick = done["pickIds"][0].as_i64().unwrap();
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    let picks = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/picks")), &worker, StatusCode::OK).await;
    let p = picks.as_array().unwrap().iter().find(|p| p["id"].as_i64() == Some(pick)).unwrap();
    assert_eq!((p["lotId"].as_i64(), p["crossDocked"].as_bool(), p["storageScanCode"].as_str(), p["qty"].as_i64()), (Some(lane_lot), Some(true), Some("XD-1"), Some(10)));
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE pick_id = {pick} AND status = 'OPEN'")).await, 1);
    // The ledger still adds up.
    let mut conn = state.pool.acquire().await.unwrap();
    let mismatches = crate::inventory::ledger::mismatches(&mut conn).await.unwrap();
    assert!(mismatches.is_empty(), "{mismatches:?}");
    // Nothing is left to cross-dock.
    call(&app, cross_dock(pallet), &worker, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn a_pallet_needed_whole_moves_to_the_lane() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let pallet = setup(&state, &app, &admin, 50, 2, true).await;
    let done = call(&app, cross_dock(pallet), &admin, StatusCode::OK).await;
    assert_eq!((done["lanePalletId"].as_i64(), done["plan"]["qty"].as_i64(), done["plan"]["remainder"].as_i64()), (Some(pallet), Some(40), Some(0)));
    assert_eq!(text(&state, &format!("SELECT status FROM lots WHERE pallet_id = {pallet}")).await, "STORED");
}

#[actix_web::test]
async fn stock_left_in_a_lane_raises_an_exception() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let pallet = setup(&state, &app, &admin, 40, 2, true).await;
    call(&app, cross_dock(pallet), &admin, StatusCode::OK).await;
    let lot = scalar(&state, &format!("SELECT id FROM lots WHERE pallet_id = {pallet}")).await;
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 16 AND ref_id = {lot}")).await, 0);
    sqlx::query("UPDATE cross_docks SET created_at = datetime('now', '-5 hours')").execute(&state.pool).await.unwrap();
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 16 AND ref_id = {lot}")).await, 1);
}

#[actix_web::test]
async fn a_cold_item_is_never_cross_docked_to_a_warm_or_small_lane() {
    // KI-77: an ambient lane with more room, and a cold lane too small, are passed over for XD-1
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let pallet = setup(&state, &app, &admin, 10, 2, true).await;
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES ('XD warm', 'DOCK', 'CROSS_DOCK', 'XD-WARM', 1, 10, 48, 60, 48, 70), ('XD small', 'DOCK', 'CROSS_DOCK', 'XD-SMALL', 1, 10, 10, 10, 10, 36)")
        .execute(&state.pool)
        .await
        .unwrap();
    let scanned = call(&app, scan(), &admin, StatusCode::OK).await;
    assert_eq!(scanned["crossDock"]["lane"]["scanCode"], "XD-1", "{scanned}");

    // Scanning an unsuitable lane says why
    let to = |code: &str| test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/cross-dock")).set_json(json!({ "storageScanCode": code }));
    let warm = call(&app, to("XD-WARM"), &admin, StatusCode::BAD_REQUEST).await;
    assert!(warm["message"].as_str().unwrap().contains("XD warm is 70°"), "{warm}");
    let small = call(&app, to("XD-SMALL"), &admin, StatusCode::BAD_REQUEST).await;
    assert!(small["message"].as_str().unwrap().contains("too big for XD small"), "{small}");
    // With no suitable lane, the pallet is put away instead
    let lane = |on: bool| sqlx::query(if on { "UPDATE storage_space SET active = true WHERE scan_code = 'XD-1'" } else { "UPDATE storage_space SET active = false WHERE scan_code = 'XD-1'" }).execute(&state.pool);
    lane(false).await.unwrap();
    let none = call(&app, scan(), &admin, StatusCode::OK).await;
    assert_eq!((none["nextStep"].as_str(), none["crossDock"].is_null()), (Some("PUTAWAY"), true), "{none}");
    lane(true).await.unwrap();
    let done = call(&app, to("XD-1"), &admin, StatusCode::OK).await;
    assert_eq!(done["plan"]["lane"]["scanCode"], "XD-1", "{done}");
}
