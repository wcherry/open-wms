//! Group B step B2: moves, move tasks and transfers (agent_docs/design.md §16.5).
//!
//! Demo data: Fresh Veggies (warehouse 1, 36°F, 4 pallets) holds strawberry lots on DEMO-S-0001
//! (50, best by in 20 days) and DEMO-S-0002 (60, in 5 days); Frozen Veggies is 10°F, too cold for
//! them. DEMO-SHIP-1 wants 80 strawberries.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::packing::{call, scalar, STRAWBERRIES};
use crate::common::AppState;

pub(super) async fn lot_on(state: &AppState, pallet_code: &str) -> i64 {
    scalar(state, &format!("SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = '{pallet_code}' ORDER BY l.id LIMIT 1")).await
}

/// A second cold location in warehouse 1.
pub(super) async fn cooler(state: &AppState, code: &str, capacity: i64) -> i64 {
    sqlx::query(
        "INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES (?, 'Produce', 'RACK', ?, 1, ?, 48, 60, 48, 36)",
    )
    .bind(format!("Cooler {code}"))
    .bind(code)
    .bind(capacity)
    .execute(&state.pool)
    .await
    .unwrap();
    scalar(state, &format!("SELECT id FROM storage_space WHERE scan_code = '{code}'")).await
}

fn mv(body: Value) -> test::TestRequest {
    test::TestRequest::post().uri("/api/inventory/moves").set_json(body)
}

pub(super) async fn ledger_ok(state: &AppState) {
    let mut conn = state.pool.acquire().await.unwrap();
    assert!(crate::inventory::ledger::mismatches(&mut conn).await.unwrap().is_empty(), "the ledger matches the lots");
}

async fn exception(state: &AppState, code: i64, ref_id: i64) -> Option<String> {
    sqlx::query_scalar("SELECT status FROM exceptions WHERE code = ? AND ref_id = ? ORDER BY id DESC LIMIT 1")
        .bind(code)
        .bind(ref_id)
        .fetch_optional(&state.pool)
        .await
        .unwrap()
}

#[actix_web::test]
async fn moves_check_the_destination_split_lots_and_keep_picks() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let cool = cooler(&state, "COOL-B", 2).await;
    let fresh = scalar(&state, "SELECT id FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;

    // Too cold, and not a location: refused with the reason.
    let cold = call(&app, mv(json!({ "lotId": soon, "toStorageScanCode": "123-123-124" })), &picker, StatusCode::BAD_REQUEST).await;
    assert!(cold["message"].as_str().unwrap().contains("needs 32..40"), "{cold}");
    call(&app, mv(json!({ "lotId": soon, "toStorageScanCode": "NOWHERE" })), &picker, StatusCode::NOT_FOUND).await;
    call(&app, mv(json!({ "lotId": soon, "palletId": 1, "toStorageScanCode": "COOL-B" })), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, mv(json!({ "lotId": soon, "toStorageScanCode": "123-123-123" })), &picker, StatusCode::BAD_REQUEST).await;

    // Allocate, then move the second lot whole: it keeps its pallet, and its pick task follows it.
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let moved = call(&app, mv(json!({ "lotId": later, "toStorageScanCode": "COOL-B", "note": "make room" })), &picker, StatusCode::OK).await;
    assert_eq!(moved["lots"][0]["palletScanCode"], "DEMO-S-0001");
    assert_eq!(moved["to"]["occupied"], 1);
    let task_from = scalar(&state, &format!("SELECT from_storage_id FROM work_tasks WHERE kind = 'PICK' AND lot_id = {later}")).await;
    assert_eq!(task_from, cool);
    let (txn, from, to, note): (String, i64, i64, String) =
        sqlx::query_as("SELECT txn_type, from_storage_id, to_storage_id, note FROM inventory_transactions WHERE lot_id = ? ORDER BY id DESC LIMIT 1")
            .bind(later)
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!((txn.as_str(), from, to, note.as_str()), ("MOVE", fresh, cool, "make room"));

    // Allocated stock can't be split off; what is free can, onto a new pallet.
    let taken = call(&app, mv(json!({ "lotId": soon, "qty": 10, "toStorageScanCode": "COOL-B" })), &picker, StatusCode::CONFLICT).await;
    assert!(taken["message"].as_str().unwrap().contains("Only 0 of lot"), "{taken}");
    call(&app, mv(json!({ "lotId": later, "qty": 31, "toStorageScanCode": "123-123-123" })), &picker, StatusCode::CONFLICT).await;
    let split = call(&app, mv(json!({ "lotId": later, "qty": 30, "toStorageScanCode": "123-123-123" })), &picker, StatusCode::OK).await;
    let new_lot = split["lots"][0]["lotId"].as_i64().unwrap();
    assert_ne!(new_lot, later);
    assert!(split["lots"][0]["palletScanCode"].as_str().unwrap().starts_with("MV-"), "{split}");
    assert_eq!(scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {later}")).await, 20);
    assert_eq!(scalar(&state, &format!("SELECT storage_id FROM lots WHERE id = {new_lot}")).await, fresh);

    // Held stock goes only to quarantine, and only held stock goes there.
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES ('QC cage', 'Dock', 'QUARANTINE', 'QC-1', 1, 4, 48, 60, 48, 36)")
        .execute(&state.pool)
        .await
        .unwrap();
    call(&app, test::TestRequest::post().uri("/api/inventory/holds").set_json(json!({ "scopeType": "LOT", "scopeId": new_lot, "reason": "DAMAGE" })), &admin, StatusCode::OK).await;
    call(&app, mv(json!({ "lotId": new_lot, "toStorageScanCode": "COOL-B" })), &picker, StatusCode::CONFLICT).await;
    call(&app, mv(json!({ "lotId": new_lot, "toStorageScanCode": "QC-1" })), &picker, StatusCode::OK).await;
    call(&app, mv(json!({ "lotId": later, "toStorageScanCode": "QC-1" })), &picker, StatusCode::BAD_REQUEST).await;

    // Everything in a location at once.
    let all = call(&app, mv(json!({ "storageId": cool, "toStorageScanCode": "123-123-123" })), &picker, StatusCode::OK).await;
    assert_eq!(all["lots"].as_array().unwrap().len(), 1);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE storage_id = {cool} AND item_qty > 0")).await, 0);
    call(&app, mv(json!({ "storageId": cool, "toStorageScanCode": "123-123-123" })), &picker, StatusCode::BAD_REQUEST).await;
    ledger_ok(&state).await;
}

#[actix_web::test]
async fn move_tasks_are_claimed_and_confirmed_at_their_destination() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let cool = cooler(&state, "COOL-B", 2).await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    let create = |body: Value| test::TestRequest::post().uri("/api/tasks/moves").set_json(body);

    call(&app, create(json!({ "lotId": later, "qty": 45, "toStorageId": cool })), &picker, StatusCode::FORBIDDEN).await;
    call(&app, create(json!({ "lotId": later, "qty": 51 })), &admin, StatusCode::CONFLICT).await;
    call(&app, create(json!({ "lotId": later, "priority": 9 })), &admin, StatusCode::BAD_REQUEST).await;
    let task = call(&app, create(json!({ "lotId": later, "qty": 45, "toStorageId": cool, "priority": 2 })), &admin, StatusCode::OK).await;
    let id = task["id"].as_i64().unwrap();
    assert_eq!((task["status"].as_str(), task["palletScanCode"].as_str(), task["toStorageName"].as_str()), (Some("OPEN"), Some("DEMO-S-0001"), Some("Cooler COOL-B")));

    // Stock being moved isn't allocated.
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let from_later: i64 = allocation["picks"].as_array().unwrap().iter().filter(|p| p["lotId"] == later).map(|p| p["qty"].as_i64().unwrap()).sum();
    assert_eq!(from_later, 5);
    assert_eq!(allocation["shortages"][0]["qty"], 15);

    // The worker claims it, and must take it where it says.
    let next = call(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1&kinds=MOVE,REPLENISH"), &picker, StatusCode::OK).await;
    assert_eq!((next["taskId"].as_i64(), next["kind"].as_str()), (Some(id), Some("MOVE")));
    let confirm = |body: Value| test::TestRequest::put().uri(&format!("/api/tasks/{id}/confirm")).set_json(body);
    let wrong = call(&app, confirm(json!({ "toStorageScanCode": "123-123-123" })), &picker, StatusCode::BAD_REQUEST).await;
    assert!(wrong["message"].as_str().unwrap().contains("Take it to Cooler COOL-B"), "{wrong}");
    let done = call(&app, confirm(json!({ "toStorageScanCode": "COOL-B" })), &picker, StatusCode::OK).await;
    assert_eq!((done["task"]["status"].as_str(), done["move"]["qty"].as_i64()), (Some("DONE"), Some(45)));
    assert_eq!(scalar(&state, &format!("SELECT COALESCE(SUM(item_qty), 0) FROM lots WHERE storage_id = {cool}")).await, 45);
    call(&app, confirm(json!({ "toStorageScanCode": "COOL-B" })), &picker, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1&kinds=MOVE,REPLENISH"), &picker, StatusCode::NO_CONTENT).await;

    // A whole-pallet task, cancelled.
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0002'").await;
    let other = call(&app, create(json!({ "palletId": pallet })), &admin, StatusCode::OK).await;
    let cancel = test::TestRequest::put().uri(&format!("/api/tasks/{}/cancel", other["id"]));
    call(&app, cancel, &picker, StatusCode::FORBIDDEN).await;
    let cancel = test::TestRequest::put().uri(&format!("/api/tasks/{}/cancel", other["id"]));
    assert_eq!(call(&app, cancel, &admin, StatusCode::OK).await["status"], "CANCELLED");

    let listed = call(&app, test::TestRequest::get().uri("/api/tasks/moves?warehouseId=1&status=DONE,CANCELLED"), &picker, StatusCode::OK).await;
    // The two above (the demo data has finished moves of its own)
    let ours = listed.as_array().unwrap().iter().filter(|t| t["id"] == id || t["id"] == other["id"]).count();
    assert_eq!(ours, 2);
    ledger_ok(&state).await;
}

#[actix_web::test]
async fn a_transfer_leaves_one_warehouse_and_arrives_in_the_other() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let create = |body: Value| test::TestRequest::post().uri("/api/transfers").set_json(body);
    let status = |id: i64, s: &str| test::TestRequest::put().uri(&format!("/api/transfers/{id}/status")).set_json(json!({ "status": s }));
    let body = json!({ "fromWarehouseId": 1, "toWarehouseId": 2, "expectedDate": "2020-01-02T00:00:00Z", "carrier": "Own truck",
        "lines": [{ "sku": STRAWBERRIES, "qty": 70 }] });

    call(&app, create(body.clone()), &picker, StatusCode::FORBIDDEN).await;
    call(&app, create(json!({ "fromWarehouseId": 1, "toWarehouseId": 1, "lines": [{ "sku": STRAWBERRIES, "qty": 1 }] })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, create(json!({ "fromWarehouseId": 1, "toWarehouseId": 2, "lines": [{ "sku": "NOPE", "qty": 1 }] })), &admin, StatusCode::BAD_REQUEST).await;
    let t = call(&app, create(body), &admin, StatusCode::OK).await;
    let id = t["id"].as_i64().unwrap();
    assert_eq!((t["status"].as_str(), t["lines"][0]["qty"].as_i64()), (Some("DRAFT"), Some(70)));
    call(&app, status(id, "RECEIVED"), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, status(id, "IN_TRANSIT"), &admin, StatusCode::BAD_REQUEST).await;

    // Picking: a shipping load in warehouse 1, allocated by FEFO.
    let picking = call(&app, status(id, "PICKING"), &admin, StatusCode::OK).await;
    assert!(picking["shortages"].as_array().unwrap().is_empty());
    let load = picking["transfer"]["shippingLoadId"].as_i64().unwrap();
    assert_eq!(picking["transfer"]["lines"][0]["allocated"], 70);
    let early = call(&app, status(id, "IN_TRANSIT"), &admin, StatusCode::BAD_REQUEST).await;
    assert!(early["message"].as_str().unwrap().contains("2 picks to make"), "{early}");
    let picks: Vec<i64> = sqlx::query_scalar("SELECT id FROM picks WHERE load_id = ? ORDER BY id").bind(load).fetch_all(&state.pool).await.unwrap();
    for pick in &picks {
        call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "TR-1" })), &picker, StatusCode::OK).await;
    }
    call(&app, status(id, "CANCELLED"), &admin, StatusCode::CONFLICT).await;

    // Ship: the stock leaves warehouse 1 and waits on a receiving load in warehouse 2.
    let shipped = call(&app, status(id, "IN_TRANSIT"), &admin, StatusCode::OK).await;
    let recv = shipped["transfer"]["receivingLoadId"].as_i64().unwrap();
    assert_eq!(shipped["transfer"]["status"], "IN_TRANSIT");
    let (load_status, recv_wh, recv_status): (String, i64, String) = sqlx::query_as(
        "SELECT (SELECT status FROM loads WHERE id = ?), warehouse_id, status FROM loads WHERE id = ?",
    )
    .bind(load)
    .bind(recv)
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!((load_status.as_str(), recv_wh, recv_status.as_str()), ("COMPLETED", 2, "IN_TRANSIT"));
    let out = scalar(&state, &format!("SELECT SUM(qty_delta) FROM inventory_transactions WHERE txn_type = 'TRANSFER_OUT' AND ref_id = {id} AND warehouse_id = 1")).await;
    assert_eq!(out, -70);
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'TR-1'").await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE pallet_id = {pallet} AND status = 'INCOMING' AND warehouse_id = 2")).await, 2);

    // Late: TRANSFER_OVERDUE in the receiving warehouse, closed when it arrives.
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    assert_eq!(exception(&state, 21, id).await.as_deref(), Some("NEW"));
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{pallet}")), &picker, StatusCode::OK).await;
    let received = call(&app, test::TestRequest::get().uri(&format!("/api/transfers/{id}")), &picker, StatusCode::OK).await;
    assert_eq!(received["status"], "RECEIVED");
    assert_eq!(exception(&state, 21, id).await.as_deref(), Some("RESOLVED"));
    let arrived = scalar(&state, "SELECT SUM(qty_delta) FROM inventory_transactions WHERE txn_type = 'TRANSFER_IN' AND warehouse_id = 2").await;
    assert_eq!(arrived, 70);

    // Each warehouse's ledger adds up to its stock.
    for wh in [1, 2] {
        let ledger = scalar(&state, &format!("SELECT COALESCE(SUM(qty_delta), 0) FROM inventory_transactions WHERE warehouse_id = {wh} AND sku = '{STRAWBERRIES}'")).await;
        let on_hand = scalar(&state, &format!("SELECT COALESCE(SUM(item_qty), 0) FROM lots WHERE warehouse_id = {wh} AND sku = '{STRAWBERRIES}' AND status IN ('RECEIVED', 'STORED', 'PICKED')")).await;
        assert_eq!(ledger, on_hand, "warehouse {wh}");
    }
    ledger_ok(&state).await;

    // A draft can be cancelled; a received transfer can't.
    call(&app, status(id, "CANCELLED"), &admin, StatusCode::BAD_REQUEST).await;
    let draft = call(&app, create(json!({ "fromWarehouseId": 2, "toWarehouseId": 1, "lines": [{ "sku": STRAWBERRIES, "qty": 5 }] })), &admin, StatusCode::OK).await;
    let cancelled = call(&app, status(draft["id"].as_i64().unwrap(), "CANCELLED"), &admin, StatusCode::OK).await;
    assert_eq!(cancelled["transfer"]["status"], "CANCELLED");
    let listed = call(&app, test::TestRequest::get().uri("/api/transfers?warehouseId=2"), &picker, StatusCode::OK).await;
    assert_eq!(listed.as_array().unwrap().len(), 2);
}
