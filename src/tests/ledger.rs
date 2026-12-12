//! Group B step B1: the inventory ledger (agent_docs/design.md §16.1). Every stock change writes
//! ledger rows in the same transaction, and per lot the ledger adds up to the quantity on hand.
//!
//! Demo data used (migrations/seed/9002_demo_workflows.sql), all in warehouse 1: the receiving
//! load DEMO-RECV-1 (pallet DEMO-R-0001: 40 strawberries), strawberries stored in Fresh Veggies
//! (DEMO-S-0002: 60, DEMO-S-0001: 50), and DEMO-SHIP-1 shipping 80 strawberries.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;
use crate::inventory::ledger;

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

async fn id_of(state: &AppState, sql: &str, key: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).bind(key).fetch_one(&state.pool).await.unwrap()
}

async fn lot_on(state: &AppState, pallet_code: &str) -> i64 {
    id_of(state, "SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = ?", pallet_code).await
}

async fn assert_balanced(state: &AppState) {
    let mut conn = state.pool.acquire().await.unwrap();
    let mismatches = ledger::mismatches(&mut conn).await.unwrap();
    assert!(mismatches.is_empty(), "the ledger doesn't add up: {mismatches:?}");
}

/// (type, lot, qty, qty_delta) of a lot's ledger rows, oldest first.
async fn rows_for_lot(state: &AppState, lot: i64) -> Vec<(String, i64, i64)> {
    sqlx::query_as("SELECT txn_type, qty, qty_delta FROM inventory_transactions WHERE lot_id = ? ORDER BY id")
        .bind(lot)
        .fetch_all(&state.pool)
        .await
        .unwrap()
}

#[actix_web::test]
async fn existing_stock_gets_an_opening_balance_once() {
    let state = test_state().await;
    let opening = scalar(&state, "SELECT COUNT(*) FROM inventory_transactions WHERE reason_code = 'OPENING_BALANCE'").await;
    let on_hand = scalar(&state, "SELECT COUNT(*) FROM lots WHERE status IN ('RECEIVED', 'STORED', 'PICKED') AND item_qty <> 0").await;
    assert!(opening > 0);
    assert_eq!(opening, on_hand, "one opening balance per lot on hand");
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM inventory_transactions WHERE lot_id IN (SELECT id FROM lots WHERE status = 'INCOMING')").await, 0);
    assert_eq!(ledger::backfill(&state.pool).await.unwrap(), 0, "a second run adds nothing");
    assert_balanced(&state).await;
}

#[actix_web::test]
async fn receive_putaway_pick_and_ship_are_all_in_the_ledger() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let recv = id_of(&state, "SELECT id FROM loads WHERE reference_number = ?", "DEMO-RECV-1").await;
    let pallet = id_of(&state, "SELECT id FROM pallets WHERE scan_code = ?", "DEMO-R-0001").await;
    let inbound = lot_on(&state, "DEMO-R-0001").await;

    // Receiving brings the 40 on hand; putting away changes only the location.
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{pallet}")), &user, StatusCode::OK).await;
    let suggestion = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/putaway")), &user, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": suggestion["scanCode"] })), &user, StatusCode::OK).await;
    assert_eq!(rows_for_lot(&state, inbound).await, vec![("RECEIVE".to_string(), 40, 40), ("PUTAWAY".to_string(), 40, 0)]);
    let (to_storage, from_status, to_status, ref_type, created_by): (i64, String, String, String, i64) = sqlx::query_as(
        "SELECT to_storage_id, from_status, to_status, ref_type, created_by FROM inventory_transactions WHERE lot_id = ? AND txn_type = 'PUTAWAY'",
    )
    .bind(inbound)
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!(to_storage, suggestion["id"].as_i64().unwrap());
    assert_eq!((from_status.as_str(), to_status.as_str(), ref_type.as_str(), created_by), ("RECEIVED", "STORED", "PALLET", 2));

    // Each pick moves a whole lot (no change on hand) or splits one (the source goes down and the
    // picked lot comes up by the same amount).
    let ship = id_of(&state, "SELECT id FROM loads WHERE reference_number = ?", "DEMO-SHIP-1").await;
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{ship}/picks")), &user, StatusCode::OK).await;
    let mut kinds = Vec::new();
    for pick in allocation["picks"].as_array().unwrap() {
        let (id, lot, qty) = (pick["id"].as_i64().unwrap(), pick["lotId"].as_i64().unwrap(), pick["qty"].as_i64().unwrap());
        let had = scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {lot}")).await;
        call(&app, test::TestRequest::put().uri(&format!("/api/loads/{ship}/picks/{id}")).set_json(json!({ "palletScanCode": "OUT-L1" })), &user, StatusCode::OK).await;
        let picked_lot = scalar(&state, &format!("SELECT picked_lot_id FROM picks WHERE id = {id}")).await;
        if had == qty {
            assert_eq!(picked_lot, lot);
            assert_eq!(rows_for_lot(&state, lot).await.last().unwrap(), &("PICK".to_string(), qty, 0), "a whole-lot pick moves it");
            kinds.push("whole");
        } else {
            assert_eq!(rows_for_lot(&state, lot).await.last().unwrap(), &("PICK".to_string(), qty, -qty), "the source lot goes down");
            assert_eq!(rows_for_lot(&state, picked_lot).await, vec![("PICK".to_string(), qty, qty)], "and the picked lot comes up");
            kinds.push("split");
        }
    }
    assert!(kinds.contains(&"whole") && kinds.contains(&"split"), "the demo allocation has both kinds: {kinds:?}");
    assert_balanced(&state).await;

    // Completing the load ships all 80.
    for status in ["LOADING", "COMPLETED"] {
        call(&app, test::TestRequest::put().uri(&format!("/api/loads/{ship}/status")).set_json(json!({ "status": status })), &user, StatusCode::OK).await;
    }
    let shipped = scalar(&state, &format!("SELECT SUM(qty_delta) FROM inventory_transactions WHERE txn_type = 'SHIP' AND ref_type = 'LOAD' AND ref_id = {ship}")).await;
    assert_eq!(shipped, -80);
    assert_balanced(&state).await;

    // The SKU's ledger matches the lots, and the newest row's balance is the current balance.
    let sku = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/{STRAWBERRIES}/ledger?warehouseId=1")), &user, StatusCode::OK).await;
    let balance = &sku["balances"][0];
    assert_eq!(balance["ledger"], balance["onHand"], "{sku}");
    assert_eq!(sku["transactions"][0]["txnType"], "SHIP");
    assert_eq!(sku["transactions"][0]["balanceAfter"], balance["ledger"]);
    let first = sku["transactions"][0]["balanceAfter"].as_i64().unwrap() - sku["transactions"][0]["qtyDelta"].as_i64().unwrap();
    assert_eq!(sku["transactions"][1]["balanceAfter"].as_i64().unwrap(), first, "balances walk back row by row");
}

#[actix_web::test]
async fn moves_counts_and_disposals_are_in_the_ledger() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    // A cycle count variance, accepted: the lot goes down by 4.
    let pending = call(&app, test::TestRequest::get().uri("/api/cycle-counts?warehouseId=1&status=PENDING"), &user, StatusCode::OK).await;
    let id = pending.as_array().unwrap().iter().find(|c| c["storageName"] == "Fresh Veggies").unwrap()["id"].as_i64().unwrap();
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/cycle-counts/{id}")), &user, StatusCode::OK).await;
    let lines: Vec<(i64, i64)> = detail["lines"].as_array().unwrap().iter().map(|l| (l["lotId"].as_i64().unwrap(), l["expectedQty"].as_i64().unwrap())).collect();
    let counted = json!([{ "lotId": lines[0].0, "countedQty": lines[0].1 }, { "lotId": lines[1].0, "countedQty": lines[1].1 - 4 }]);
    call(&app, test::TestRequest::put().uri(&format!("/api/cycle-counts/{id}")).set_json(json!({ "lines": counted })), &user, StatusCode::OK).await;
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 12 AND ref_id = {id} AND status = 'NEW'")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 120, "refId": id })), &admin, StatusCode::OK).await;
    assert_eq!(rows_for_lot(&state, lines[1].0).await.last().unwrap(), &("COUNT".to_string(), 4, -4));
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'COUNT' AND lot_id = {}", lines[0].0)).await, 0, "a lot counted right isn't touched");

    // Disposing of an expired lot takes it off hand.
    let expiring = lot_on(&state, "DEMO-S-0002").await;
    let ex = crate::exceptions::ExceptionDto::new("Lot expired".into(), 1, crate::exceptions::ExceptionLevel::Error, crate::exceptions::ExceptionCode::LotExpiry, expiring);
    crate::exceptions::add_unique_exception(ex, &state).await.unwrap();
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 1 AND ref_id = {expiring} AND status = 'NEW'")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 10, "refId": expiring })), &admin, StatusCode::OK).await;
    let qty = scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {expiring}")).await;
    assert_eq!(rows_for_lot(&state, expiring).await.last().unwrap(), &("DISPOSE".to_string(), qty, -qty));
    let (ref_type, ref_id): (String, i64) = sqlx::query_as("SELECT ref_type, ref_id FROM inventory_transactions WHERE lot_id = ? AND txn_type = 'DISPOSE'")
        .bind(expiring)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!((ref_type.as_str(), ref_id), ("EXCEPTION", ex));

    // Moving a misplaced lot (the temperature mismatch action) is a MOVE row.
    let lot = lot_on(&state, "DEMO-S-0001").await;
    sqlx::query("UPDATE lots SET storage_id = (SELECT id FROM storage_space WHERE name = 'Frozen Veggies' AND warehouse_id = 1) WHERE id = ?")
        .bind(lot)
        .execute(&state.pool)
        .await
        .unwrap();
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 6 AND ref_id = {lot} AND status = 'NEW'")).await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let move_action = actions.as_array().unwrap().iter().find(|a| a["actionId"] == 60).unwrap().clone();
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(move_action.clone()), &admin, StatusCode::OK).await;
    let (txn, delta, to_storage): (String, i64, i64) = sqlx::query_as("SELECT txn_type, qty_delta, to_storage_id FROM inventory_transactions WHERE lot_id = ? ORDER BY id DESC LIMIT 1")
        .bind(lot)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!((txn.as_str(), delta, to_storage), ("MOVE", 0, move_action["refId"].as_i64().unwrap()));
    assert_balanced(&state).await;
}

#[actix_web::test]
async fn the_ledger_is_append_only() {
    let state = test_state().await;
    let update = sqlx::query("UPDATE inventory_transactions SET qty_delta = 0").execute(&state.pool).await;
    assert!(update.unwrap_err().to_string().contains("append-only"));
    let delete = sqlx::query("DELETE FROM inventory_transactions").execute(&state.pool).await;
    assert!(delete.unwrap_err().to_string().contains("append-only"));
}

#[actix_web::test]
async fn a_change_outside_the_ledger_raises_an_exception() {
    let state = test_state().await;
    let lot = lot_on(&state, "DEMO-S-0002").await;
    sqlx::query("UPDATE lots SET item_qty = item_qty + 5 WHERE id = ?").bind(lot).execute(&state.pool).await.unwrap();
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    let (level, message): (i64, String) = sqlx::query_as("SELECT level, message FROM exceptions WHERE code = 17 AND ref_id = ? AND status = 'NEW'")
        .bind(lot)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(level, 0);
    assert!(message.contains("ledger adds up to 60"), "{message}");
}

#[actix_web::test]
async fn transactions_are_filtered_and_paged() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let get = |uri: &str| test::TestRequest::get().uri(uri);

    let resp = test::call_service(&app, get("/api/inventory/transactions?warehouseId=1&pageSize=2").insert_header(bearer(&user)).to_request()).await;
    let total: i64 = resp.headers().get("x-total_count").unwrap().to_str().unwrap().parse().unwrap();
    let rows = expect_status(resp, StatusCode::OK).await;
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(total, scalar(&state, "SELECT COUNT(*) FROM inventory_transactions WHERE warehouse_id = 1").await);
    assert!(rows[0]["id"].as_i64() > rows[1]["id"].as_i64(), "newest first");

    let lot = lot_on(&state, "DEMO-S-0002").await;
    let rows = call(&app, get(&format!("/api/inventory/transactions?lotId={lot}&type=receive")), &user, StatusCode::OK).await;
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!((rows[0]["reasonCode"].as_str(), rows[0]["toStorageName"].as_str()), (Some("OPENING_BALANCE"), Some("Fresh Veggies")));
    let rows = call(&app, get(&format!("/api/inventory/transactions?sku={STRAWBERRIES}&from=2000-01-01&to=2999-12-31")), &user, StatusCode::OK).await;
    assert!(rows.as_array().unwrap().iter().all(|r| r["sku"] == STRAWBERRIES));
    let rows = call(&app, get("/api/inventory/transactions?to=2000-01-01"), &user, StatusCode::OK).await;
    assert_eq!(rows, json!([]));

    call(&app, get("/api/inventory/transactions?type=TELEPORT"), &user, StatusCode::BAD_REQUEST).await;
    call(&app, get("/api/inventory/transactions?from=yesterday"), &user, StatusCode::BAD_REQUEST).await;
    call(&app, get("/api/inventory/transactions?pageSize=0"), &user, StatusCode::BAD_REQUEST).await;
    call(&app, get(&format!("/api/inventory/{STRAWBERRIES}/ledger?limit=501")), &user, StatusCode::BAD_REQUEST).await;
    let anonymous = test::call_service(&app, get("/api/inventory/transactions").to_request()).await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
}
