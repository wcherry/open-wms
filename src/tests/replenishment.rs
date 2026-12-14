//! Group B step B6: pick faces and replenishment (agent_docs/design.md §16.6).
//!
//! Demo data: strawberries on DEMO-S-0001 (50, best by in 20 days) and DEMO-S-0002 (60, in 5
//! days) in Fresh Veggies, warehouse 1; DEMO-SHIP-1 wants 80. A cooler COOL-F becomes the face.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::moves::{cooler, lot_on};
use super::packing::{call, scalar, STRAWBERRIES};
use crate::common::AppState;

fn face(body: Value) -> test::TestRequest {
    test::TestRequest::post().uri("/api/pick-faces").set_json(body)
}

fn run(wh: i64) -> test::TestRequest {
    test::TestRequest::post().uri("/api/replenishment/run").set_json(json!({ "warehouseId": wh }))
}

async fn replenish_tasks(state: &AppState) -> Vec<(i64, i64, i64, String)> {
    sqlx::query_as("SELECT lot_id, qty, priority, status FROM work_tasks WHERE kind = 'REPLENISH' AND active ORDER BY id")
        .fetch_all(&state.pool)
        .await
        .unwrap()
}

#[actix_web::test]
async fn a_face_below_min_is_refilled_from_reserve_first_to_expire() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let cool = cooler(&state, "COOL-F", 2).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;

    call(&app, face(json!({ "storageId": cool, "sku": STRAWBERRIES, "minQty": 20, "maxQty": 60 })), &picker, StatusCode::FORBIDDEN).await;
    call(&app, face(json!({ "storageId": cool, "sku": STRAWBERRIES, "minQty": 70, "maxQty": 60 })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, face(json!({ "storageId": cool, "sku": "NOPE", "minQty": 1, "maxQty": 2 })), &admin, StatusCode::BAD_REQUEST).await;
    let f = call(&app, face(json!({ "storageId": cool, "sku": STRAWBERRIES, "minQty": 20, "maxQty": 60 })), &admin, StatusCode::OK).await;
    assert_eq!((f["onHand"].as_i64(), f["available"].as_i64(), f["storageName"].as_str()), (Some(0), Some(0), Some("Cooler COOL-F")));
    call(&app, face(json!({ "storageId": cool, "sku": "1000-1002-01", "minQty": 1, "maxQty": 2 })), &admin, StatusCode::CONFLICT).await;

    // Empty: one task, from the lot that expires first, up to max; not duplicated.
    let first = call(&app, run(1), &admin, StatusCode::OK).await;
    assert_eq!(first["created"].as_array().unwrap().len(), 1);
    assert_eq!(replenish_tasks(&state).await, vec![(soon, 60, 2, "OPEN".to_string())]);
    assert!(call(&app, run(1), &admin, StatusCode::OK).await["created"].as_array().unwrap().is_empty());
    let listed = call(&app, test::TestRequest::get().uri("/api/pick-faces?warehouseId=1"), &picker, StatusCode::OK).await;
    assert_eq!(listed[0]["taskStatus"], "OPEN");

    // The worker takes it to the face; the ledger says why.
    let task = call(&app, test::TestRequest::get().uri("/api/mobile/move-tasks/next?warehouseId=1"), &picker, StatusCode::OK).await;
    assert_eq!(task["kind"], "REPLENISH");
    let confirm = test::TestRequest::put().uri(&format!("/api/inventory/move-tasks/{}/confirm", task["id"])).set_json(json!({ "toStorageScanCode": "COOL-F" }));
    call(&app, confirm, &picker, StatusCode::OK).await;
    let after = call(&app, test::TestRequest::get().uri(&format!("/api/pick-faces?storageId={cool}")), &picker, StatusCode::OK).await;
    assert_eq!((after[0]["onHand"].as_i64(), after[0]["taskId"].as_i64()), (Some(60), None));
    let reason = scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {soon} AND txn_type = 'MOVE' AND reason_code = 'REPLENISH' AND to_storage_id = {cool}")).await;
    assert_eq!(reason, 1);

    // Retiring the face.
    call(&app, test::TestRequest::delete().uri(&format!("/api/pick-faces/{}", f["id"])), &admin, StatusCode::NO_CONTENT).await;
    assert!(call(&app, test::TestRequest::get().uri("/api/pick-faces?warehouseId=1"), &picker, StatusCode::OK).await.as_array().unwrap().is_empty());
}

#[actix_web::test]
async fn allocation_prefers_the_face_and_picking_refills_it() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let cool = cooler(&state, "COOL-F", 2).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    call(&app, test::TestRequest::post().uri("/api/inventory/moves").set_json(json!({ "lotId": later, "toStorageScanCode": "COOL-F" })), &picker, StatusCode::OK).await;
    call(&app, face(json!({ "storageId": cool, "sku": STRAWBERRIES, "minQty": 20, "maxQty": 60 })), &admin, StatusCode::OK).await;

    // The face's 50 first (though it expires later), then 30 from reserve.
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let picks: Vec<(i64, i64, i64)> = allocation["picks"].as_array().unwrap().iter().map(|p| (p["id"].as_i64().unwrap(), p["lotId"].as_i64().unwrap(), p["qty"].as_i64().unwrap())).collect();
    assert_eq!(picks.iter().map(|p| (p.1, p.2)).collect::<Vec<_>>(), vec![(later, 50), (soon, 30)]);

    // Picking the face empty: a REPLENISH task for what reserve has free.
    let face_pick = picks[0].0;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{face_pick}")).set_json(json!({ "palletScanCode": "OUT-1" })), &picker, StatusCode::OK).await;
    assert_eq!(replenish_tasks(&state).await, vec![(soon, 30, 2, "OPEN".to_string())]);
    super::moves::ledger_ok(&state).await;
}

#[actix_web::test]
async fn large_lines_come_from_reserve_and_a_short_face_is_urgent() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let cool = cooler(&state, "COOL-F", 2).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    call(&app, test::TestRequest::post().uri("/api/inventory/moves").set_json(json!({ "lotId": later, "toStorageScanCode": "COOL-F" })), &picker, StatusCode::OK).await;
    call(&app, face(json!({ "storageId": cool, "sku": STRAWBERRIES, "minQty": 20, "maxQty": 60 })), &admin, StatusCode::OK).await;
    sqlx::query("INSERT INTO settings (warehouse_id, name, value) VALUES (1, 'pick_from_reserve_threshold', '40')").execute(&state.pool).await.unwrap();

    // 80 is over the threshold: reserve (60) first, then the face (20).
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let picks: Vec<(i64, i64)> = allocation["picks"].as_array().unwrap().iter().map(|p| (p["lotId"].as_i64().unwrap(), p["qty"].as_i64().unwrap())).collect();
    assert_eq!(picks, vec![(soon, 60), (later, 20)]);

    // The face's pick is short: the face is refilled at once, urgently, though above min.
    // Reserve's lot is all allocated, so another reserve lot arrives first.
    sqlx::query("INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, pallet_id, storage_id)
         SELECT 'STORED', 1, ?, datetime('now', '+30 days'), 25, (SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0002'), storage_id FROM lots WHERE id = ?")
        .bind(STRAWBERRIES)
        .bind(soon)
        .execute(&state.pool)
        .await
        .unwrap();
    let extra = scalar(&state, "SELECT MAX(id) FROM lots").await;
    crate::inventory::ledger::backfill(&state.pool).await.unwrap();
    let task = scalar(&state, &format!("SELECT id FROM work_tasks WHERE kind = 'PICK' AND lot_id = {later}")).await;
    let short = test::TestRequest::put().uri(&format!("/api/pick-tasks/{task}/short")).set_json(json!({ "qty": 0, "reason": "Face empty", "locationScan": "COOL-F" }));
    call(&app, short, &picker, StatusCode::OK).await;
    let tasks = replenish_tasks(&state).await;
    assert_eq!(tasks, vec![(extra, 10, 1, "OPEN".to_string())], "urgent, up to max (50 on hand), from the only free reserve");
}

#[actix_web::test]
async fn a_face_with_no_reserve_raises_low_stock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    // Warehouse 2's Fresh Veggies has no strawberries anywhere.
    let fresh2 = scalar(&state, "SELECT id FROM storage_space WHERE warehouse_id = 2 AND name = 'Fresh Veggies'").await;
    call(&app, face(json!({ "storageId": fresh2, "sku": STRAWBERRIES, "minQty": 10, "maxQty": 20 })), &admin, StatusCode::OK).await;
    let result = call(&app, run(2), &admin, StatusCode::OK).await;
    assert_eq!(result["noReserve"].as_array().unwrap().len(), 1);
    let item = scalar(&state, &format!("SELECT id FROM items WHERE sku = '{STRAWBERRIES}'")).await;
    let message: String = sqlx::query_scalar("SELECT message FROM exceptions WHERE code = 5 AND ref_id = ? AND warehouse_id = 2 AND status = 'NEW'")
        .bind(item)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert!(message.contains("no reserve stock"), "{message}");
}
