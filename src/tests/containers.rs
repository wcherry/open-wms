//! Group B step B7: license plates and nested containers (agent_docs/design.md §16.7).
//!
//! Demo data: DEMO-RECV-1 brings DEMO-R-0001 (40 strawberries) and DEMO-R-0002 (30 blueberries),
//! both cold. Here they arrive as two cases on one pallet LPN.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::moves::{cooler, ledger_ok};
use super::packing::{call, scalar};

fn new(body: Value) -> test::TestRequest {
    test::TestRequest::post().uri("/api/containers").set_json(body)
}

fn nest(id: i64, parent: &str) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/containers/{id}/nest")).set_json(json!({ "parentLpn": parent }))
}

#[actix_web::test]
async fn lpns_are_sscc_codes_and_nesting_is_two_deep() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let picker = login_user(&app).await;

    call(&app, new(json!({ "warehouseId": 1, "containerType": "BOX" })), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, new(json!({ "warehouseId": 1, "containerType": "CASE", "count": 101 })), &picker, StatusCode::BAD_REQUEST).await;
    let cases = call(&app, new(json!({ "warehouseId": 1, "containerType": "case", "count": 2 })), &picker, StatusCode::OK).await;
    let lpn = cases[0]["lpn"].as_str().unwrap().to_string();
    assert_eq!((lpn.len(), &lpn[..1]), (18, "1"), "{lpn}");
    assert_eq!(crate::packing::service::gs1_check_digit(&lpn[..17]).to_string(), lpn[17..]);
    assert_eq!((cases[0]["containerType"].as_str(), cases[0]["status"].as_str()), (Some("CASE"), Some("EMPTY")));
    let pallet = call(&app, new(json!({ "warehouseId": 1, "containerType": "PALLET" })), &picker, StatusCode::OK).await;
    let other = call(&app, new(json!({ "warehouseId": 1, "containerType": "PALLET" })), &picker, StatusCode::OK).await;
    let (p_lpn, p_id) = (pallet[0]["lpn"].as_str().unwrap(), pallet[0]["id"].as_i64().unwrap());
    let (a, b) = (cases[0]["id"].as_i64().unwrap(), cases[1]["id"].as_i64().unwrap());

    let on = call(&app, nest(a, p_lpn), &picker, StatusCode::OK).await;
    assert_eq!(on["children"][0]["parentLpn"], p_lpn);
    call(&app, nest(a, p_lpn), &picker, StatusCode::CONFLICT).await;
    call(&app, nest(b, &lpn), &picker, StatusCode::BAD_REQUEST).await; // a case isn't a pallet
    call(&app, nest(other[0]["id"].as_i64().unwrap(), p_lpn), &picker, StatusCode::BAD_REQUEST).await; // pallet on pallet
    call(&app, nest(p_id, p_lpn), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, nest(b, "NOPE"), &picker, StatusCode::NOT_FOUND).await;

    // New cases straight onto the pallet.
    let more = call(&app, new(json!({ "warehouseId": 1, "containerType": "TOTE", "count": 2, "parentLpn": p_lpn })), &picker, StatusCode::OK).await;
    assert_eq!(more[0]["parentId"].as_i64(), Some(p_id));
    let tree = call(&app, test::TestRequest::get().uri(&format!("/api/containers/{p_lpn}")), &picker, StatusCode::OK).await;
    assert_eq!(tree["children"].as_array().unwrap().len(), 3);
    let off = call(&app, test::TestRequest::put().uri(&format!("/api/containers/{a}/unnest")), &picker, StatusCode::OK).await;
    assert!(off["parentId"].is_null());
    call(&app, test::TestRequest::put().uri(&format!("/api/containers/{a}/unnest")), &picker, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn a_pallet_of_cases_is_received_put_away_moved_and_held_with_one_scan() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let c1 = cooler(&state, "COOL-C", 1).await;
    cooler(&state, "COOL-D", 1).await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    // Two of the inbound pallets are really cases (as an ASN would say).
    sqlx::query("UPDATE pallets SET container_type = 'CASE' WHERE scan_code IN ('DEMO-R-0001', 'DEMO-R-0002')").execute(&state.pool).await.unwrap();
    let case1 = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;
    let case2 = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0002'").await;
    let pallet = call(&app, new(json!({ "warehouseId": 1, "containerType": "PALLET" })), &picker, StatusCode::OK).await;
    let (lpn, id) = (pallet[0]["lpn"].as_str().unwrap().to_string(), pallet[0]["id"].as_i64().unwrap());
    call(&app, nest(case1, &lpn), &picker, StatusCode::OK).await;
    let built = call(&app, nest(case2, &lpn), &picker, StatusCode::OK).await;
    assert_eq!((built["status"].as_str(), built["totalQty"].as_i64(), built["loadId"].as_i64()), (Some("INCOMING"), Some(70), Some(load)));

    // The old pallet scan shows everything on it; receiving it receives both cases.
    let scanned = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/scan/{lpn}")), &picker, StatusCode::OK).await;
    assert_eq!(scanned["lots"].as_array().unwrap().len(), 2);
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{id}")), &picker, StatusCode::OK).await;
    let received = scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE pallet_id IN ({case1}, {case2}) AND status = 'RECEIVED'")).await;
    assert_eq!(received, 2);

    // Put away: one slot for the pallet and its cases.
    call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{id}/putaway")).set_json(json!({ "storageScanCode": "COOL-C" })), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE storage_id = {c1} AND status = 'STORED'")).await, 2);
    let full = call(&app, test::TestRequest::post().uri("/api/inventory/moves").set_json(json!({ "palletId": scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0001'").await, "toStorageScanCode": "COOL-C" })), &picker, StatusCode::BAD_REQUEST).await;
    assert!(full["message"].as_str().unwrap().to_lowercase().contains("full"), "{full}");

    // Move the whole pallet: every lot in it goes.
    let moved = call(&app, test::TestRequest::post().uri("/api/inventory/moves").set_json(json!({ "palletId": id, "toStorageScanCode": "COOL-D" })), &picker, StatusCode::OK).await;
    assert_eq!((moved["lots"].as_array().unwrap().len(), moved["to"]["occupied"].as_i64()), (2, Some(1)));

    // A hold on the pallet holds its cases.
    let hold = call(&app, test::TestRequest::post().uri("/api/inventory/holds").set_json(json!({ "scopeType": "PALLET", "scopeId": id, "reason": "DAMAGE" })), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE hold_id = {}", hold["id"])).await, 2);
    call(&app, test::TestRequest::put().uri(&format!("/api/inventory/holds/{}/release", hold["id"])).set_json(json!({})), &admin, StatusCode::OK).await;

    // Pull one case: it leaves the pallet.
    call(&app, test::TestRequest::post().uri("/api/inventory/moves").set_json(json!({ "palletId": case2, "toStorageScanCode": "123-123-123" })), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM pallets WHERE id = {case2} AND parent_id IS NULL")).await, 1);
    let left = call(&app, test::TestRequest::get().uri(&format!("/api/containers/{lpn}")), &picker, StatusCode::OK).await;
    assert_eq!((left["children"].as_array().unwrap().len(), left["totalQty"].as_i64()), (1, Some(40)));
    ledger_ok(&state).await;
}
