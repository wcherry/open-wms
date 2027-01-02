//! Group B step B4: holds, quarantine and QC (agent_docs/design.md §16.4).
//!
//! Demo data: Fresh Veggies (warehouse 1) holds strawberry (1000-1000-01) lots on pallets
//! DEMO-S-0001 (50, best by in 20 days) and DEMO-S-0002 (60, in 5 days). DEMO-SHIP-1 wants 80
//! strawberries. DEMO-RECV-1 brings DEMO-R-0001 (40 strawberries) and DEMO-R-0002 (30 blueberries).

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::packing::{call, scalar, STRAWBERRIES};
use crate::common::AppState;

async fn lot_on(state: &AppState, pallet_code: &str) -> i64 {
    scalar(state, &format!("SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = '{pallet_code}' ORDER BY l.id LIMIT 1")).await
}

fn hold(body: Value) -> test::TestRequest {
    test::TestRequest::post().uri("/api/inventory/holds").set_json(body)
}

fn release(id: i64) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/inventory/holds/{id}/release")).set_json(json!({ "note": "checked" }))
}

async fn exception(state: &AppState, code: i64, ref_id: i64) -> Option<(i64, String)> {
    sqlx::query_as("SELECT id, status FROM exceptions WHERE code = ? AND ref_id = ? ORDER BY id DESC LIMIT 1")
        .bind(code)
        .bind(ref_id)
        .fetch_optional(&state.pool)
        .await
        .unwrap()
}

/// Places a hold, returns its label and the lots it covers, then releases it.
async fn covered<S, B>(state: &AppState, app: &S, admin: &str, body: Value) -> (String, Vec<i64>)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let h = call(app, hold(body), admin, StatusCode::OK).await;
    let id = h["id"].as_i64().unwrap();
    let lots: Vec<i64> = sqlx::query_scalar("SELECT lot_id FROM lot_holds_v WHERE hold_id = ? ORDER BY lot_id").bind(id).fetch_all(&state.pool).await.unwrap();
    call(app, release(id), admin, StatusCode::OK).await;
    (h["scopeLabel"].as_str().unwrap().to_string(), lots)
}

async fn ledger_balanced(state: &AppState) {
    let mut conn = state.pool.acquire().await.unwrap();
    assert!(crate::inventory::ledger::mismatches(&mut conn).await.unwrap().is_empty(), "the ledger matches the lots");
}

#[actix_web::test]
async fn held_stock_is_not_allocated_picked_or_shipped() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;

    // Only MANAGE_QUALITY places holds; the same hold twice is a conflict.
    let damage = json!({ "scopeType": "LOT", "scopeId": soon, "reason": "DAMAGE", "note": "forklift" });
    call(&app, hold(damage.clone()), &picker, StatusCode::FORBIDDEN).await;
    let h = call(&app, hold(damage.clone()), &admin, StatusCode::OK).await;
    let hold_id = h["id"].as_i64().unwrap();
    assert_eq!((h["lots"].as_i64(), h["units"].as_i64(), h["status"].as_str()), (Some(1), Some(60), Some("ACTIVE")));
    call(&app, hold(damage), &admin, StatusCode::CONFLICT).await;
    for bad in [json!({ "scopeType": "LOT", "reason": "DAMAGE" }), json!({ "scopeType": "LOT", "scopeId": soon, "reason": "BORED" }), json!({ "scopeType": "SHELF", "reason": "DAMAGE" })] {
        call(&app, hold(bad), &admin, StatusCode::BAD_REQUEST).await;
    }
    // The ledger records it without a quantity change.
    let (txn, delta, reason): (String, i64, String) =
        sqlx::query_as("SELECT txn_type, qty_delta, reason_code FROM inventory_transactions WHERE lot_id = ? ORDER BY id DESC LIMIT 1").bind(soon).fetch_one(&state.pool).await.unwrap();
    assert_eq!((txn.as_str(), delta, reason.as_str()), ("HOLD", 0, "DAMAGE"));
    ledger_balanced(&state).await;

    // Lots show it.
    let lots = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/{STRAWBERRIES}/lots")), &picker, StatusCode::OK).await;
    let held: Vec<i64> = lots.as_array().unwrap().iter().filter(|l| l["holds"].is_array()).map(|l| l["id"].as_i64().unwrap()).collect();
    assert_eq!(held, vec![soon]);
    let summary = call(&app, test::TestRequest::get().uri("/api/inventory?warehouseId=1"), &picker, StatusCode::OK).await;
    let row = summary.as_array().unwrap().iter().find(|r| r["sku"] == STRAWBERRIES).unwrap().clone();
    assert_eq!(row["heldQty"], 60);

    // Allocation skips the held lot (FEFO would take it first), and the shortage says why.
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let picks = allocation["picks"].as_array().unwrap();
    assert!(picks.iter().all(|p| p["lotId"] == later), "{allocation}");
    let short = &allocation["shortages"][0];
    assert_eq!(short["qty"], 30);
    assert!(short["reason"].as_str().unwrap().contains("60 1000-1000-01 on hold"), "{short}");

    // A new hold on stock with a pending pick flags the pick, and the pick can't be confirmed.
    let pick = picks[0]["id"].as_i64().unwrap();
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0001'").await;
    let investigation = call(&app, hold(json!({ "scopeType": "PALLET", "scopeId": pallet, "reason": "INVESTIGATION" })), &admin, StatusCode::OK).await;
    let (ex, status) = exception(&state, 19, pick).await.expect("PICK_ON_HELD_STOCK");
    assert_eq!(status, "NEW");
    let confirm = |pick: i64| test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-1" }));
    let refused = call(&app, confirm(pick), &picker, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("on hold"), "{refused}");

    // The exception offers to reallocate or to release; releasing needs MANAGE_QUALITY.
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let ids: Vec<i64> = actions.as_array().unwrap().iter().map(|a| a["actionId"].as_i64().unwrap()).collect();
    assert_eq!(ids, vec![190, 191, 0], "and resolving by hand");
    // Release the damage hold, then reallocate: the pick moves to the lot that is free again.
    call(&app, release(hold_id), &admin, StatusCode::OK).await;
    call(&app, release(hold_id), &admin, StatusCode::CONFLICT).await;
    let done = call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 190, "refId": pick })), &admin, StatusCode::OK).await;
    assert!(done["message"].as_str().unwrap().contains("Cancelled pick"), "{done}");
    let pending: Vec<(i64, i64)> = sqlx::query_as("SELECT lot_id, qty FROM picks WHERE load_id = ? AND status = 'PENDING' ORDER BY id").bind(load).fetch_all(&state.pool).await.unwrap();
    assert_eq!(pending, vec![(soon, 60)], "the held lot isn't used again");

    // Pick it all, then a hold on the outbound pallet stops the shipment.
    for (pick,) in sqlx::query_as::<_, (i64,)>("SELECT id FROM picks WHERE load_id = ? AND status = 'PENDING'").bind(load).fetch_all(&state.pool).await.unwrap() {
        call(&app, confirm(pick), &picker, StatusCode::OK).await;
    }
    let out = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'OUT-1'").await;
    let customer = call(&app, hold(json!({ "scopeType": "PALLET", "scopeId": out, "reason": "CUSTOMER" })), &admin, StatusCode::OK).await;
    let ship = || test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "COMPLETED" }));
    let refused = call(&app, ship(), &admin, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("can't be shipped"), "{refused}");
    call(&app, release(customer["id"].as_i64().unwrap()), &admin, StatusCode::OK).await;
    call(&app, ship(), &admin, StatusCode::OK).await;
    call(&app, release(investigation["id"].as_i64().unwrap()), &admin, StatusCode::OK).await;

    // Released holds are listed on request, newest first; the ledger still balances.
    let released = call(&app, test::TestRequest::get().uri("/api/inventory/holds?status=RELEASED"), &picker, StatusCode::OK).await;
    assert_eq!(released.as_array().unwrap().len(), 3);
    assert_eq!(released[0]["releaseNote"], "checked");
    let releases = scalar(&state, "SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'RELEASE'").await;
    assert!(releases >= 3);
    ledger_balanced(&state).await;
}

#[actix_web::test]
async fn each_scope_holds_the_right_lots() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let veggies = scalar(&state, "SELECT id FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").await;
    // A recalled batch: DEMO-S-0001 and a lot in Bakersfield (warehouse 2) share lot code BATCH-7.
    sqlx::query("UPDATE lots SET scan_code = 'BATCH-7' WHERE id = ?").bind(later).execute(&state.pool).await.unwrap();
    sqlx::query("INSERT INTO lots (status, warehouse_id, sku, item_qty, scan_code) VALUES ('STORED', 2, ?, 25, 'BATCH-7')").bind(STRAWBERRIES).execute(&state.pool).await.unwrap();
    let bakersfield = scalar(&state, "SELECT MAX(id) FROM lots").await;
    crate::inventory::ledger::backfill(&state.pool).await.unwrap();

    let mut both = vec![soon, later];
    both.sort();
    assert_eq!(covered(&state, &app, &admin, json!({ "scopeType": "LOCATION", "scopeId": veggies, "reason": "TEMPERATURE" })).await, ("Location Fresh Veggies".to_string(), both.clone()));
    let (label, lots) = covered(&state, &app, &admin, json!({ "scopeType": "SKU", "sku": STRAWBERRIES, "warehouseId": 1, "reason": "RECALL" })).await;
    assert_eq!(label, format!("SKU {STRAWBERRIES}"));
    assert!(lots.contains(&soon) && lots.contains(&later) && !lots.contains(&bakersfield));
    let mut recall = vec![later, bakersfield];
    recall.sort();
    assert_eq!(
        covered(&state, &app, &admin, json!({ "scopeType": "SKU_LOT_CODE", "sku": STRAWBERRIES, "lotCode": "BATCH-7", "reason": "RECALL" })).await,
        (format!("SKU {STRAWBERRIES} lot BATCH-7"), recall),
        "every warehouse"
    );
    assert_eq!(covered(&state, &app, &admin, json!({ "scopeType": "SKU_LOT_CODE", "sku": STRAWBERRIES, "lotCode": "BATCH-7", "warehouseId": 1, "reason": "RECALL" })).await.1, vec![later]);
    call(&app, hold(json!({ "scopeType": "SKU_LOT_CODE", "sku": STRAWBERRIES, "reason": "RECALL" })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, hold(json!({ "scopeType": "SKU", "sku": "NO-SUCH", "reason": "RECALL" })), &admin, StatusCode::NOT_FOUND).await;
    call(&app, hold(json!({ "scopeType": "PALLET", "scopeId": 999999, "reason": "DAMAGE" })), &admin, StatusCode::NOT_FOUND).await;

    // A lot's holds are listed by lot.
    let h = call(&app, hold(json!({ "scopeType": "SKU", "sku": STRAWBERRIES, "reason": "INVESTIGATION" })), &admin, StatusCode::OK).await;
    let listed = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/holds?lotId={bakersfield}")), &admin, StatusCode::OK).await;
    assert_eq!(listed.as_array().unwrap().iter().map(|h| h["id"].clone()).collect::<Vec<_>>(), vec![h["id"].clone()]);
    ledger_balanced(&state).await;
}

#[actix_web::test]
async fn qc_on_receipt_routes_to_quarantine_and_inspection_releases_or_rejects() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES ('QC cage', 'DOCK', 'QUARANTINE', 'QC-1', 1, 4, 48, 60, 48, 36)")
        .execute(&state.pool)
        .await
        .unwrap();
    let cage = scalar(&state, "SELECT id FROM storage_space WHERE scan_code = 'QC-1'").await;

    // Rules: strawberries are sampled 10% and rejected on failure; anything else, 2 units, held.
    let strawberry_rule = json!({ "name": "Berries", "scopeType": "SKU", "sku": STRAWBERRIES, "samplePct": 10, "checklist": ["Seal intact", "No mould"], "onFail": "REJECT" });
    call(&app, test::TestRequest::post().uri("/api/qc-rules").set_json(strawberry_rule.clone()), &picker, StatusCode::FORBIDDEN).await;
    let rule = call(&app, test::TestRequest::post().uri("/api/qc-rules").set_json(strawberry_rule), &admin, StatusCode::OK).await;
    assert_eq!(rule["checklist"], json!(["Seal intact", "No mould"]));
    for bad in [
        json!({ "name": "x", "scopeType": "ALL", "checklist": ["a"] }),
        json!({ "name": "x", "scopeType": "ALL", "sampleQty": 1, "samplePct": 5, "checklist": ["a"] }),
        json!({ "name": "x", "scopeType": "ALL", "sampleQty": 1, "checklist": [] }),
        json!({ "name": "x", "scopeType": "SKU", "sampleQty": 1, "checklist": ["a"] }),
        json!({ "name": "x", "scopeType": "ALL", "sampleQty": 1, "checklist": ["a"], "onFail": "SHRUG" }),
    ] {
        call(&app, test::TestRequest::post().uri("/api/qc-rules").set_json(bad), &admin, StatusCode::BAD_REQUEST).await;
    }
    let any = call(&app, test::TestRequest::post().uri("/api/qc-rules").set_json(json!({ "name": "Everything", "scopeType": "ALL", "sampleQty": 2, "checklist": ["Count matches"] })), &admin, StatusCode::OK).await;
    assert_eq!(any["onFail"], "HOLD");

    // Receiving places a QC hold; the scan says where it goes, and putaway sends it to the cage.
    let recv = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let r1 = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;
    let r2 = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0002'").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{r1}")), &picker, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{r2}")), &picker, StatusCode::OK).await;
    let scanned = call(&app, test::TestRequest::get().uri("/api/pallets/scan/DEMO-R-0001"), &picker, StatusCode::OK).await;
    assert_eq!(scanned["holdNote"], "QC hold: take it to quarantine");
    assert_eq!(scanned["lots"][0]["holds"], json!(["QC_PENDING"]));
    let suggested = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{r1}/putaway")), &picker, StatusCode::OK).await;
    assert_eq!(suggested["id"], cage);
    let putaway = |pallet: i64, code: &str| test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": code }));
    let veggies_code: String = sqlx::query_scalar("SELECT scan_code FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").fetch_one(&state.pool).await.unwrap();
    call(&app, putaway(r1, &veggies_code), &picker, StatusCode::CONFLICT).await;
    call(&app, putaway(r1, "QC-1"), &picker, StatusCode::OK).await;

    // The queue: oldest first, with the sample size and the checklist.
    let queue = call(&app, test::TestRequest::get().uri("/api/qc/pending?warehouseId=1"), &picker, StatusCode::OK).await;
    let queue = queue.as_array().unwrap();
    assert_eq!(queue.len(), 2);
    let berries = queue.iter().find(|p| p["sku"] == STRAWBERRIES).unwrap().clone();
    assert_eq!((berries["sampleQty"].as_i64(), berries["onFail"].as_str(), berries["storageName"].as_str()), (Some(4), Some("REJECT"), Some("QC cage")));
    let blue = queue.iter().find(|p| p["sku"] != STRAWBERRIES).unwrap().clone();
    assert_eq!((blue["sampleQty"].as_i64(), blue["checklist"].clone()), (Some(2), json!(["Count matches"])));

    // Overdue after qc_overdue_hours.
    let berry_hold = berries["holdId"].as_i64().unwrap();
    sqlx::query("UPDATE inventory_holds SET placed_at = datetime('now', '-2 days') WHERE id = ?").bind(berry_hold).execute(&state.pool).await.unwrap();
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    assert_eq!(exception(&state, 20, berry_hold).await.map(|e| e.1).as_deref(), Some("NEW"));

    // Every checklist item must be answered.
    let berry_lot = berries["lotId"].as_i64().unwrap();
    let inspect = |body: Value| test::TestRequest::post().uri("/api/qc/inspections").set_json(body);
    call(&app, inspect(json!({ "lotId": berry_lot, "results": [{ "item": "Seal intact", "passed": true }] })), &picker, StatusCode::BAD_REQUEST).await;

    // Pass: the hold is released and the lot can be allocated.
    let blue_lot = blue["lotId"].as_i64().unwrap();
    let passed = call(&app, inspect(json!({ "lotId": blue_lot, "results": [{ "item": "Count matches", "passed": true }] })), &picker, StatusCode::OK).await;
    assert_eq!(passed["result"], "PASS");
    let blue_holds = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/holds?lotId={blue_lot}")), &picker, StatusCode::OK).await;
    assert!(blue_holds.as_array().unwrap().is_empty());
    call(&app, inspect(json!({ "lotId": blue_lot, "results": [{ "item": "Count matches", "passed": true }] })), &picker, StatusCode::BAD_REQUEST).await;

    // Rejecting part of a lot tracked by serial names the units; refused, nothing is recorded.
    sqlx::query("UPDATE items SET serial_tracking = 'FULL' WHERE sku = ?").bind(STRAWBERRIES).execute(&state.pool).await.unwrap();
    let serials: Vec<String> = (1..=40).map(|i| format!("Q-{i}")).collect();
    call(&app, test::TestRequest::post().uri("/api/serials").set_json(json!({ "lotId": berry_lot, "serials": serials })), &picker, StatusCode::OK).await;
    let part = json!({ "lotId": berry_lot, "rejectQty": 5, "results": [{ "item": "Seal intact", "passed": true }, { "item": "No mould", "passed": false }] });
    call(&app, inspect(part), &picker, StatusCode::BAD_REQUEST).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM qc_inspections WHERE lot_id = {berry_lot}")).await, 0);

    // Fail under a REJECT rule: the stock goes out with a QUALITY_REJECT adjustment, the lot
    // stays held as QC_FAILED, and the overdue exception closes.
    let failed = call(
        &app,
        inspect(json!({ "lotId": berry_lot, "results": [{ "item": "Seal intact", "passed": true }, { "item": "No mould", "passed": false, "note": "fuzzy" }], "note": "bad batch" })),
        &picker,
        StatusCode::OK,
    )
    .await;
    assert_eq!(failed["result"], "FAIL");
    let adjustment = failed["adjustmentId"].as_i64().expect("an adjustment");
    let (reason, delta, status): (String, i64, String) = sqlx::query_as("SELECT reason_code, qty_delta, status FROM adjustments WHERE id = ?").bind(adjustment).fetch_one(&state.pool).await.unwrap();
    assert_eq!((reason.as_str(), delta, status.as_str()), ("QUALITY_REJECT", -40, "POSTED"));
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM serials WHERE lot_id = {berry_lot} AND status = 'SCRAPPED'")).await, 40);
    let (hold_reason, hold_status): (String, String) = sqlx::query_as("SELECT reason, status FROM inventory_holds WHERE id = ?").bind(berry_hold).fetch_one(&state.pool).await.unwrap();
    assert_eq!((hold_reason.as_str(), hold_status.as_str()), ("QC_FAILED", "ACTIVE"));
    assert_eq!(exception(&state, 20, berry_hold).await.map(|e| e.1).as_deref(), Some("RESOLVED"));
    let queue = call(&app, test::TestRequest::get().uri("/api/qc/pending"), &picker, StatusCode::OK).await;
    assert!(queue.as_array().unwrap().is_empty());

    // The inspector attaches a photo; the history lists both inspections.
    let id = failed["id"].as_i64().unwrap();
    let photo = test::TestRequest::put().uri(&format!("/api/qc/inspections/{id}/photo")).insert_header(("Content-Type", "image/png")).set_payload(vec![137u8, 80, 78, 71]);
    let with_photo = call(&app, photo, &picker, StatusCode::OK).await;
    assert_eq!(with_photo["hasPhoto"], true);
    let history = call(&app, test::TestRequest::get().uri("/api/qc/inspections?warehouseId=1"), &picker, StatusCode::OK).await;
    assert_eq!(history.as_array().unwrap().len(), 2);
    assert_eq!(history[0]["results"][1]["note"], "fuzzy");
    ledger_balanced(&state).await;
}

#[actix_web::test]
async fn a_temperature_mismatch_can_put_the_lot_on_hold() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let lot = lot_on(&state, "DEMO-S-0001").await;
    sqlx::query("INSERT INTO exceptions (status, warehouse_id, message, level, code, ref_id) VALUES ('NEW', 1, 'Too warm', 0, 6, ?)").bind(lot).execute(&state.pool).await.unwrap();
    let ex = scalar(&state, "SELECT MAX(id) FROM exceptions").await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let hold_action = actions.as_array().unwrap().iter().find(|a| a["actionId"] == 61).expect("a hold action").clone();
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 61, "refId": hold_action["refId"] })), &admin, StatusCode::OK).await;
    let reasons: Vec<String> = sqlx::query_scalar("SELECT reason FROM lot_holds_v WHERE lot_id = ?").bind(lot).fetch_all(&state.pool).await.unwrap();
    assert_eq!(reasons, vec!["TEMPERATURE".to_string()]);
}

/// The active holds a lot has: (reason, scope).
async fn holds_on(state: &AppState, lot: i64) -> Vec<(String, String)> {
    sqlx::query_as("SELECT reason, scope_type FROM lot_holds_v WHERE lot_id = ? ORDER BY reason, scope_type").bind(lot).fetch_all(&state.pool).await.unwrap()
}

fn own(reason: &str) -> Vec<(String, String)> {
    vec![(reason.to_string(), "LOT".to_string())]
}

#[actix_web::test]
async fn stock_keeps_its_hold_when_it_leaves_a_held_location_or_pallet() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES ('QC cage', 'DOCK', 'QUARANTINE', 'QC-1', 1, 9, 48, 60, 48, 36), ('QC cage 2', 'DOCK', 'QUARANTINE', 'QC-2', 1, 9, 48, 60, 48, 36)")
        .execute(&state.pool)
        .await
        .unwrap();
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let veggies = scalar(&state, "SELECT id FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    let mv = |body: Value| test::TestRequest::post().uri("/api/inventory/moves").set_json(body);

    // The cooler failed: everything in it is held. Taken to quarantine, whole or in part, it still is.
    let cooler = call(&app, hold(json!({ "scopeType": "LOCATION", "scopeId": veggies, "reason": "TEMPERATURE", "note": "cooler failed" })), &admin, StatusCode::OK).await;
    call(&app, mv(json!({ "lotId": soon, "toStorageScanCode": "QC-1" })), &picker, StatusCode::OK).await;
    let split = call(&app, mv(json!({ "lotId": later, "qty": 20, "toStorageScanCode": "QC-1" })), &picker, StatusCode::OK).await;
    let part = split["lots"][0]["lotId"].as_i64().unwrap();
    assert_eq!(holds_on(&state, soon).await, own("TEMPERATURE"));
    assert_eq!(holds_on(&state, part).await, own("TEMPERATURE"));
    assert_eq!(holds_on(&state, later).await, vec![("TEMPERATURE".to_string(), "LOCATION".to_string())], "the rest is still in the held location");
    let note: String = sqlx::query_scalar("SELECT note FROM inventory_holds WHERE scope_type = 'LOT' AND scope_id = ?").bind(soon).fetch_one(&state.pool).await.unwrap();
    assert!(note.contains("cooler failed") && note.contains("Location Fresh Veggies"), "{note}");

    // Releasing the location frees what is still there, not what left: allocation uses only that.
    call(&app, release(cooler["id"].as_i64().unwrap()), &admin, StatusCode::OK).await;
    assert!(holds_on(&state, later).await.is_empty());
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    assert!(allocation["picks"].as_array().unwrap().iter().all(|p| p["lotId"] != soon && p["lotId"] != part), "{allocation}");

    // A lot taken off a held pallet keeps that hold; moving again doesn't repeat it.
    let pallet = scalar(&state, &format!("SELECT pallet_id FROM lots WHERE id = {part}")).await;
    call(&app, hold(json!({ "scopeType": "PALLET", "scopeId": pallet, "reason": "DAMAGE" })), &admin, StatusCode::OK).await;
    let split = call(&app, mv(json!({ "lotId": part, "qty": 5, "toStorageScanCode": "QC-2" })), &picker, StatusCode::OK).await;
    let off = split["lots"][0]["lotId"].as_i64().unwrap();
    let both = [own("DAMAGE"), own("TEMPERATURE")].concat();
    assert_eq!(holds_on(&state, off).await, both);
    call(&app, mv(json!({ "lotId": off, "toStorageScanCode": "QC-1" })), &picker, StatusCode::OK).await;
    assert_eq!(holds_on(&state, off).await, both);

    // So does a pallet put away again from a held location.
    let cage = scalar(&state, "SELECT id FROM storage_space WHERE scan_code = 'QC-1'").await;
    call(&app, hold(json!({ "scopeType": "LOCATION", "scopeId": cage, "reason": "INVESTIGATION" })), &admin, StatusCode::OK).await;
    let pallet = scalar(&state, &format!("SELECT pallet_id FROM lots WHERE id = {soon}")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": "QC-2" })), &picker, StatusCode::OK).await;
    assert_eq!(holds_on(&state, soon).await, [own("INVESTIGATION"), own("TEMPERATURE")].concat());
    ledger_balanced(&state).await;
}

#[actix_web::test]
async fn a_case_or_a_pick_taken_off_a_held_pallet_stays_held() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let later = lot_on(&state, "DEMO-S-0001").await;
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-S-0001'").await;

    // A case on a held pallet, taken off it.
    sqlx::query("INSERT INTO pallets (scan_code, warehouse_id, container_type, parent_id) VALUES ('CASE-1', 1, 'CASE', ?)").bind(pallet).execute(&state.pool).await.unwrap();
    let case = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'CASE-1'").await;
    sqlx::query("UPDATE lots SET pallet_id = ? WHERE id = ?").bind(case).bind(later).execute(&state.pool).await.unwrap();
    let h = call(&app, hold(json!({ "scopeType": "PALLET", "scopeId": pallet, "reason": "DAMAGE" })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/containers/{case}/unnest")), &picker, StatusCode::OK).await;
    assert_eq!(holds_on(&state, later).await, own("DAMAGE"));
    call(&app, release(h["id"].as_i64().unwrap()), &admin, StatusCode::OK).await;
    let own_hold = scalar(&state, &format!("SELECT hold_id FROM lot_holds_v WHERE lot_id = {later}")).await;
    call(&app, release(own_hold), &admin, StatusCode::OK).await;

    // A pick put back from a held outbound pallet.
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let pick = allocation["picks"][0]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-1" })), &picker, StatusCode::OK).await;
    let out = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'OUT-1'").await;
    call(&app, hold(json!({ "scopeType": "PALLET", "scopeId": out, "reason": "CUSTOMER" })), &admin, StatusCode::OK).await;
    let picked = scalar(&state, &format!("SELECT picked_lot_id FROM picks WHERE id = {pick}")).await;
    let veggies: String = sqlx::query_scalar("SELECT scan_code FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").fetch_one(&state.pool).await.unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}/unpick")).set_json(json!({ "toStorageScanCode": veggies })), &admin, StatusCode::OK).await;
    assert_eq!(holds_on(&state, picked).await, own("CUSTOMER"));
    ledger_balanced(&state).await;
}

#[actix_web::test]
async fn a_held_location_takes_no_new_stock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let cool = super::moves::cooler(&state, "COOL-H", 4).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let recv = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let r1 = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;
    let mv = |body: Value| test::TestRequest::post().uri("/api/inventory/moves").set_json(body);
    let task = |body: Value| test::TestRequest::post().uri("/api/tasks/moves").set_json(body);
    let next = |kinds: &str| test::TestRequest::get().uri(&format!("/api/mobile/tasks/next?warehouseId=1&kinds={kinds}"));
    let suggest = || test::TestRequest::get().uri(&format!("/api/pallets/{r1}/putaway"));
    let putaway = |code: &str| test::TestRequest::put().uri(&format!("/api/pallets/{r1}/putaway")).set_json(json!({ "storageScanCode": code }));

    // A received pallet on its way to the location suggested, a face there, and a move to it.
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{r1}")), &picker, StatusCode::OK).await;
    let first = call(&app, suggest(), &picker, StatusCode::OK).await;
    let (held_id, held_code) = (first["id"].as_i64().unwrap(), first["scanCode"].as_str().unwrap().to_string());
    crate::tasks::floor::suggest_putaways(&state, Some(1), 50).await.unwrap();
    let to = format!("SELECT COALESCE(to_storage_id, 0) FROM work_tasks WHERE kind = 'PUTAWAY' AND pallet_id = {r1}");
    assert_eq!(scalar(&state, &to).await, held_id);
    call(&app, task(json!({ "lotId": soon, "qty": 5, "toStorageId": cool })), &admin, StatusCode::OK).await;

    let h1 = call(&app, hold(json!({ "scopeType": "LOCATION", "scopeId": held_id, "reason": "TEMPERATURE" })), &admin, StatusCode::OK).await;
    // Never suggested, and refused with the reason; the task gets another location.
    let other = call(&app, suggest(), &picker, StatusCode::OK).await;
    assert_ne!(other["id"], held_id);
    let refused = call(&app, putaway(&held_code), &picker, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("on hold (TEMPERATURE)"), "{refused}");
    crate::tasks::floor::suggest_putaways(&state, Some(1), 50).await.unwrap();
    assert_eq!(scalar(&state, &to).await, other["id"].as_i64().unwrap());
    call(&app, release(h1["id"].as_i64().unwrap()), &admin, StatusCode::OK).await;

    // Moves there are refused, and those already asked for wait for the release.
    let h2 = call(&app, hold(json!({ "scopeType": "LOCATION", "scopeId": cool, "reason": "DAMAGE" })), &admin, StatusCode::OK).await;
    let refused = call(&app, mv(json!({ "lotId": soon, "toStorageScanCode": "COOL-H" })), &picker, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("on hold (DAMAGE)"), "{refused}");
    call(&app, task(json!({ "lotId": soon, "qty": 5, "toStorageId": cool })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, next("MOVE"), &picker, StatusCode::NO_CONTENT).await;

    // A face on hold isn't refilled.
    call(&app, test::TestRequest::post().uri("/api/pick-faces").set_json(json!({ "storageId": cool, "sku": STRAWBERRIES, "minQty": 5, "maxQty": 10 })), &admin, StatusCode::OK).await;
    let refill = || test::TestRequest::post().uri("/api/replenishment/run").set_json(json!({ "warehouseId": 1 }));
    assert!(call(&app, refill(), &admin, StatusCode::OK).await["created"].as_array().unwrap().is_empty());

    call(&app, release(h2["id"].as_i64().unwrap()), &admin, StatusCode::OK).await;
    assert_eq!(call(&app, refill(), &admin, StatusCode::OK).await["created"].as_array().unwrap().len(), 1);
    assert_eq!(call(&app, next("MOVE"), &picker, StatusCode::OK).await["kind"], "MOVE");

    // Held stock can still go into a held quarantine location when it is the only one.
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES ('QC cage', 'DOCK', 'QUARANTINE', 'QC-1', 1, 9, 48, 60, 48, 36)")
        .execute(&state.pool)
        .await
        .unwrap();
    let cage = scalar(&state, "SELECT id FROM storage_space WHERE scan_code = 'QC-1'").await;
    call(&app, hold(json!({ "scopeType": "LOCATION", "scopeId": cage, "reason": "INVESTIGATION" })), &admin, StatusCode::OK).await;
    call(&app, hold(json!({ "scopeType": "PALLET", "scopeId": r1, "reason": "DAMAGE" })), &admin, StatusCode::OK).await;
    assert_eq!(call(&app, suggest(), &picker, StatusCode::OK).await["id"], cage);
    call(&app, putaway("QC-1"), &picker, StatusCode::OK).await;
    ledger_balanced(&state).await;
}
