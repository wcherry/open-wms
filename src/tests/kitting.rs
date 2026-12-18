//! Group B step B9: kitting and light assembly (agent_docs/design.md §16.9).
//!
//! A berry kit is 2 strawberries and 1 blueberry. Strawberries: DEMO-S-0002 (60, best by in 5
//! days) and DEMO-S-0001 (50, in 20 days); blueberries: DEMO-R-0002 (30, in 10 days), received
//! and stored first. Kits are built in cooler ASM-1.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::moves::{cooler, ledger_ok, lot_on};
use super::packing::{call, scalar, STRAWBERRIES};
use crate::common::AppState;

const BLUEBERRIES: &str = "1000-1002-01";
const KIT: &str = "KIT-BERRY";

async fn setup<S, B>(state: &AppState, app: &S, admin: &str, picker: &str) -> i64
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    sqlx::query("INSERT INTO items (sku, name, default_uom) VALUES (?, 'Berry kit', 'EA')").bind(KIT).execute(&state.pool).await.unwrap();
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let pallet = scalar(state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0002'").await;
    call(app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")), picker, StatusCode::OK).await;
    call(app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": "123-123-123" })), picker, StatusCode::OK).await;
    let bom = json!({ "lines": [{ "componentSku": STRAWBERRIES, "qty": 2 }, { "componentSku": BLUEBERRIES, "qty": 1 }] });
    call(app, test::TestRequest::put().uri(&format!("/api/kits/{KIT}/bom")).set_json(bom), admin, StatusCode::OK).await;
    cooler(state, "ASM-1", 4).await
}

fn plan(body: Value) -> test::TestRequest {
    test::TestRequest::post().uri("/api/kit-work-orders").set_json(body)
}

fn status(id: i64, s: &str) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/kit-work-orders/{id}/status")).set_json(json!({ "status": s }))
}

#[actix_web::test]
async fn a_kit_build_brings_components_by_fefo_and_makes_the_kit_lot() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    // The BOM rules first.
    sqlx::query("INSERT INTO items (sku, name, default_uom) VALUES ('KIT-X', 'X', 'EA')").execute(&state.pool).await.unwrap();
    let bom = |lines: Value| test::TestRequest::put().uri("/api/kits/KIT-X/bom").set_json(json!({ "lines": lines }));
    call(&app, bom(json!([{ "componentSku": STRAWBERRIES, "qty": 1 }])), &picker, StatusCode::FORBIDDEN).await;
    call(&app, bom(json!([{ "componentSku": "KIT-X", "qty": 1 }])), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, bom(json!([{ "componentSku": "NOPE", "qty": 1 }])), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, bom(json!([{ "componentSku": STRAWBERRIES, "qty": 0 }])), &admin, StatusCode::BAD_REQUEST).await;

    let asm = setup(&state, &app, &admin, &picker).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let blue = lot_on(&state, "DEMO-R-0002").await;
    let got = call(&app, test::TestRequest::get().uri(&format!("/api/kits/{KIT}/bom")), &picker, StatusCode::OK).await;
    assert_eq!(got["lines"].as_array().unwrap().len(), 2);

    // Held stock isn't used: the strawberries come from the later lot.
    call(&app, test::TestRequest::post().uri("/api/inventory/holds").set_json(json!({ "scopeType": "LOT", "scopeId": soon, "reason": "DAMAGE" })), &admin, StatusCode::OK).await;
    let wo = call(&app, plan(json!({ "warehouseId": 1, "kitSku": KIT, "qty": 10, "assemblyStorageId": asm })), &admin, StatusCode::OK).await;
    let id = wo["id"].as_i64().unwrap();
    assert_eq!((wo["status"].as_str(), wo["lines"][0]["needed"].as_i64()), (Some("PLANNED"), Some(20)));
    call(&app, status(id, "PICKING"), &picker, StatusCode::FORBIDDEN).await;
    let released = call(&app, status(id, "PICKING"), &admin, StatusCode::OK).await;
    assert_eq!((released["status"].as_str(), released["tasksOpen"].as_i64()), (Some("PICKING"), Some(2)));
    let tasks: Vec<(i64, i64)> = sqlx::query_as("SELECT lot_id, qty FROM work_tasks WHERE ref_type = 'KIT_WORK_ORDER' AND ref_id = ? ORDER BY id")
        .bind(id)
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert_eq!(tasks, vec![(later, 20), (blue, 10)]);

    // Too many: short, and nothing is created.
    let big = call(&app, plan(json!({ "warehouseId": 1, "kitSku": KIT, "qty": 100, "assemblyStorageId": asm })), &admin, StatusCode::OK).await;
    let short = call(&app, status(big["id"].as_i64().unwrap(), "PICKING"), &admin, StatusCode::CONFLICT).await;
    assert!(short["message"].as_str().unwrap().contains("short"), "{short}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE ref_type = 'KIT_WORK_ORDER' AND ref_id = {}", big["id"])).await, 0);
    call(&app, status(big["id"].as_i64().unwrap(), "CANCELLED"), &admin, StatusCode::OK).await;
    call(&app, status(big["id"].as_i64().unwrap(), "PICKING"), &admin, StatusCode::BAD_REQUEST).await;

    // Not yet: the moves first. The floor brings the components; then it is BUILDING.
    call(&app, status(id, "DONE"), &picker, StatusCode::BAD_REQUEST).await;
    for _ in 0..2 {
        let task = call(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1&kinds=MOVE,REPLENISH"), &picker, StatusCode::OK).await;
        let confirm = test::TestRequest::put().uri(&format!("/api/tasks/{}/confirm", task["taskId"])).set_json(json!({ "toStorageScanCode": "ASM-1" }));
        call(&app, confirm, &picker, StatusCode::OK).await;
    }
    let ready = call(&app, test::TestRequest::get().uri(&format!("/api/kit-work-orders/{id}")), &picker, StatusCode::OK).await;
    assert_eq!((ready["status"].as_str(), ready["lines"][1]["atAssembly"].as_i64()), (Some("BUILDING"), Some(10)));

    // Built at the assembly location: components gone, the kit lot made.
    let wrong = test::TestRequest::put().uri(&format!("/api/kit-work-orders/{id}/status")).set_json(json!({ "status": "DONE", "assemblyScanCode": "123-123-123" }));
    call(&app, wrong, &picker, StatusCode::BAD_REQUEST).await;
    let done_req = test::TestRequest::put().uri(&format!("/api/kit-work-orders/{id}/status")).set_json(json!({ "status": "DONE", "assemblyScanCode": "asm-1" }));
    let done = call(&app, done_req, &picker, StatusCode::OK).await;
    let kit_lot = done["resultLotId"].as_i64().unwrap();
    assert_eq!((done["status"].as_str(), done["lines"][0]["atAssembly"].as_i64()), (Some("DONE"), Some(0)));
    let (sku, qty, storage): (String, i64, i64) = sqlx::query_as("SELECT sku, item_qty, storage_id FROM lots WHERE id = ?").bind(kit_lot).fetch_one(&state.pool).await.unwrap();
    assert_eq!((sku.as_str(), qty, storage), (KIT, 10, asm));
    let kit_cost: f64 = sqlx::query_scalar("SELECT unit_cost FROM lots WHERE id = ?").bind(kit_lot).fetch_one(&state.pool).await.unwrap();
    assert_eq!(kit_cost, 81.0, "a kit costs its components: 2 × 24.50 + 32.00");
    let same_best_by = scalar(&state, &format!("SELECT (SELECT item_best_by_date FROM lots WHERE id = {kit_lot}) = (SELECT item_best_by_date FROM lots WHERE id = {blue})")).await;
    assert_eq!(same_best_by, 1, "the earliest component's best-by");
    let deltas: Vec<(String, i64)> = sqlx::query_as("SELECT sku, SUM(qty_delta) FROM inventory_transactions WHERE txn_type = 'KIT_BUILD' AND ref_id = ? GROUP BY sku ORDER BY sku")
        .bind(id)
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert_eq!(deltas, vec![(STRAWBERRIES.to_string(), -20), (BLUEBERRIES.to_string(), -10), (KIT.to_string(), 10)]);
    ledger_ok(&state).await;
}

#[actix_web::test]
async fn breaking_kits_returns_the_components() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let asm = setup(&state, &app, &admin, &picker).await;
    // Five kits already in the assembly location.
    sqlx::query("INSERT INTO pallets (scan_code, warehouse_id) VALUES ('KITS-1', 1)").execute(&state.pool).await.unwrap();
    sqlx::query("INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, pallet_id, storage_id)
         VALUES ('STORED', 1, ?, datetime('now', '+7 days'), 5, (SELECT id FROM pallets WHERE scan_code = 'KITS-1'), ?)")
        .bind(KIT)
        .bind(asm)
        .execute(&state.pool)
        .await
        .unwrap();
    crate::inventory::ledger::backfill(&state.pool).await.unwrap();
    let kits = lot_on(&state, "KITS-1").await;

    call(&app, plan(json!({ "warehouseId": 1, "direction": "BREAK", "kitSku": KIT, "qty": 6, "assemblyStorageId": asm, "lotId": kits })), &admin, StatusCode::BAD_REQUEST).await;
    let wo = call(&app, plan(json!({ "warehouseId": 1, "direction": "BREAK", "kitSku": KIT, "qty": 3, "assemblyStorageId": asm, "lotId": kits })), &admin, StatusCode::OK).await;
    let id = wo["id"].as_i64().unwrap();
    // Already at the assembly location: straight to BUILDING.
    assert_eq!(call(&app, status(id, "PICKING"), &admin, StatusCode::OK).await["status"], "BUILDING");
    call(&app, status(id, "DONE"), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {kits}")).await, 2);
    let made: Vec<(String, i64)> = sqlx::query_as(
        "SELECT sku, SUM(item_qty) FROM lots WHERE storage_id = ? AND scan_code = ? AND sku <> ? GROUP BY sku ORDER BY sku",
    )
    .bind(asm)
    .bind(format!("WO{id}"))
    .bind(KIT)
    .fetch_all(&state.pool)
    .await
    .unwrap();
    assert_eq!(made, vec![(STRAWBERRIES.to_string(), 6), (BLUEBERRIES.to_string(), 3)]);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'KIT_BREAK' AND ref_id = {id}")).await, 3);
    ledger_ok(&state).await;
}
