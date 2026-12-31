//! Group C: returns, return to vendor and recalls (agent_docs/design.md §18).
//!
//! Demo data: seed 9012 adds a RETURNS location RET-1 and a REFURBISH location RFB-1 in
//! warehouse 1, a return checklist for every SKU there, Valley Berry Farms as the strawberries'
//! vendor and a graded item 1000-1000-01-B. Each test ships strawberries to Fresh Mart first.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::packing::{call, picked, scalar, STRAWBERRIES};
use crate::common::AppState;

const CHECKLIST: [&str; 3] = ["Packaging intact", "Product undamaged", "Within best-by date"];

fn checklist() -> Value {
    json!(CHECKLIST.iter().map(|c| json!({ "item": c, "passed": true })).collect::<Vec<_>>())
}

/// Ships `qty` strawberries (lot code LOT-A) to Fresh Mart on DEMO-SHIP-1; returns the order id
/// and its line.
async fn shipped<S, B>(state: &AppState, app: &S, admin: &str, qty: i64) -> (i64, i64)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    sqlx::query("UPDATE lots SET scan_code = 'LOT-A' WHERE sku = ? AND warehouse_id = 1").bind(STRAWBERRIES).execute(&state.pool).await.unwrap();
    let (load, orders) = picked(state, app, admin, &[("SO-R1", qty, qty)]).await;
    call(app, test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "COMPLETED" })), admin, StatusCode::OK).await;
    sqlx::query("UPDATE orders SET customer_company_id = (SELECT id FROM companies WHERE name = 'Fresh Mart') WHERE id = ?").bind(orders[0]).execute(&state.pool).await.unwrap();
    let line = scalar(state, &format!("SELECT id FROM order_lines WHERE order_id = {}", orders[0])).await;
    (orders[0], line)
}

async fn authorize<S, B>(app: &S, admin: &str, order: i64, line: i64, qty: i64) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let dto = json!({ "warehouseId": 1, "orderId": order, "lines": [{ "orderLineId": line, "qty": qty, "returnReason": "DEFECTIVE" }] });
    call(app, test::TestRequest::post().uri("/api/rmas").set_json(dto), admin, StatusCode::OK).await
}

async fn receive<S, B>(app: &S, token: &str, rma: &Value, qty: i64, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let id = rma["id"].as_i64().unwrap();
    let line = rma["lines"][0]["id"].as_i64().unwrap();
    let dto = json!({ "lines": [{ "rmaLineId": line, "qty": qty, "condition": "OPENED", "toStorageScanCode": "RET-1" }] });
    call(app, test::TestRequest::post().uri(&format!("/api/rmas/{id}/receipts")).set_json(dto), token, expected).await
}

async fn no_ledger_mismatch(state: &AppState) {
    let mut conn = state.pool.acquire().await.unwrap();
    let off = crate::inventory::ledger::mismatches(&mut conn).await.unwrap();
    assert!(off.is_empty(), "ledger mismatches: {off:?}");
}

// ---------------------------------------------------------------- C1: RMAs and receiving

#[actix_web::test]
async fn an_rma_is_capped_at_what_shipped_and_receipts_wait_on_hold() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let (order, line) = shipped(&state, &app, &admin, 6).await;

    // Read-only users can't authorize; nobody authorizes more than shipped.
    let dto = json!({ "warehouseId": 1, "orderId": order, "lines": [{ "orderLineId": line, "qty": 2, "returnReason": "DEFECTIVE" }] });
    call(&app, test::TestRequest::post().uri("/api/rmas").set_json(&dto), &user, StatusCode::FORBIDDEN).await;
    let over = json!({ "warehouseId": 1, "orderId": order, "lines": [{ "orderLineId": line, "qty": 7, "returnReason": "DEFECTIVE" }] });
    call(&app, test::TestRequest::post().uri("/api/rmas").set_json(over), &admin, StatusCode::BAD_REQUEST).await;
    let bad_reason = json!({ "warehouseId": 1, "orderId": order, "lines": [{ "orderLineId": line, "qty": 1, "returnReason": "NOPE" }] });
    call(&app, test::TestRequest::post().uri("/api/rmas").set_json(bad_reason), &admin, StatusCode::BAD_REQUEST).await;

    let rma = authorize(&app, &admin, order, line, 4).await;
    assert!(rma["rmaNumber"].as_str().unwrap().starts_with("RMA-"), "{rma}");
    assert_eq!(rma["status"], "OPEN");
    assert_eq!(rma["qtyAuthorized"], 4);
    // What is left to return counts this RMA.
    let returnable = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{order}/returnable")), &admin, StatusCode::OK).await;
    assert_eq!(returnable.to_string().contains("\"lots\""), true, "{returnable}");
    let found = call(&app, test::TestRequest::get().uri(&format!("/api/rmas/lookup?code={}", rma["rmaNumber"].as_str().unwrap())), &admin, StatusCode::OK).await;
    assert_eq!(found.as_array().unwrap().len(), 1);

    // Receive 3: a lot on a RETURN_PENDING hold in the returns cage, valued at what it shipped at.
    let result = receive(&app, &admin, &rma, 3, StatusCode::OK).await;
    assert_eq!(result["rma"]["status"], "PARTIALLY_RECEIVED", "{result}");
    let receipt = &result["rma"]["receipts"][0];
    assert_eq!(receipt["lotCode"], "LOT-A", "{receipt}");
    assert!(receipt["originalLotId"].is_i64(), "{receipt}");
    assert_eq!(receipt["qtyPending"], 3);
    let lot = receipt["lotId"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {lot} AND reason = 'RETURN_PENDING'")).await, 1);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {lot} AND txn_type = 'RETURN' AND qty_delta = 3")).await, 1);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lots l JOIN storage_space s ON s.id = l.storage_id WHERE l.id = {lot} AND s.scan_code = 'RET-1'")).await, 1);
    // A returned lot can't be picked: allocation skips held stock.
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM picks WHERE lot_id = {lot}")).await, 0);
    no_ledger_mismatch(&state).await;
    // The dashboard counts the open RMA and the lot waiting for a decision (KI-128)
    let d = call(&app, test::TestRequest::get().uri("/api/dashboard?warehouseId=1"), &admin, StatusCode::OK).await;
    let open = scalar(&state, "SELECT COUNT(*) FROM rmas WHERE warehouse_id = 1 AND status IN ('OPEN', 'PARTIALLY_RECEIVED')").await;
    assert!(open >= 1, "{d}");
    assert_eq!(d["returns"]["openRmas"].as_i64(), Some(open), "{d}");
    assert!(d["returns"]["awaitingDisposition"].as_i64().unwrap() >= 1, "{d}");

    // Over-receipt is refused unless the setting allows it; cancelling with receipts is refused.
    receive(&app, &admin, &rma, 2, StatusCode::BAD_REQUEST).await;
    let id = rma["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/rmas/{id}/status")).set_json(json!({ "status": "CANCELLED" })), &admin, StatusCode::CONFLICT).await;
    // Only a returns or quarantine location takes a return.
    let line_id = rma["lines"][0]["id"].as_i64().unwrap();
    let elsewhere = json!({ "lines": [{ "rmaLineId": line_id, "qty": 1, "condition": "SEALED", "toStorageScanCode": "123-123-123" }] });
    call(&app, test::TestRequest::post().uri(&format!("/api/rmas/{id}/receipts")).set_json(elsewhere), &admin, StatusCode::BAD_REQUEST).await;
    // Strawberries (32..40°) don't go in a returns cage that is too warm (KI-126).
    sqlx::query("UPDATE storage_space SET temperture = '70' WHERE scan_code = 'RET-1'").execute(&state.pool).await.unwrap();
    let refused = receive(&app, &admin, &rma, 1, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("Returns cage is 70°"), "{refused}");
    sqlx::query("UPDATE storage_space SET temperture = '36' WHERE scan_code = 'RET-1'").execute(&state.pool).await.unwrap();
    let result = receive(&app, &admin, &rma, 1, StatusCode::OK).await;
    assert_eq!(result["rma"]["status"], "RECEIVED");
}

#[actix_web::test]
async fn a_return_without_an_rma_is_refused_or_authorized_at_the_dock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (_, line) = shipped(&state, &app, &admin, 4).await;

    let refused = json!({ "warehouseId": 1, "orderNumber": "SO-R1", "note": "Box at the door, no paperwork", "decision": "REFUSE" });
    let a = call(&app, test::TestRequest::post().uri("/api/returns/arrivals").set_json(refused), &admin, StatusCode::OK).await;
    assert_eq!(a["arrival"]["decision"], "REFUSED", "{a}");
    assert!(a["rma"].is_null());
    let arrival = a["arrival"]["id"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 22 AND ref_id = {arrival} AND status = 'NEW'")).await, 1);

    let made = json!({ "warehouseId": 1, "orderNumber": "SO-R1", "note": "Driver dropped it off", "decision": "CREATE_RMA",
        "lines": [{ "orderLineId": line, "qty": 2, "returnReason": "NOT_NEEDED", "condition": "SEALED", "toStorageScanCode": "RET-1" }] });
    let a = call(&app, test::TestRequest::post().uri("/api/returns/arrivals").set_json(made), &admin, StatusCode::OK).await;
    assert_eq!(a["rma"]["unauthorized"], true, "{a}");
    assert_eq!(a["rma"]["qtyReceived"], 2);
    let arrival = a["arrival"]["id"].as_i64().unwrap();
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 22 AND ref_id = {arrival} AND status = 'NEW'")).await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    assert!(actions.as_array().unwrap().iter().any(|a| a["actionId"] == 220), "{actions}");
    no_ledger_mismatch(&state).await;
}

// ---------------------------------------------------------------- C2: disposition

#[actix_web::test]
async fn a_returned_lot_is_split_across_dispositions_and_the_rma_closes() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (order, line) = shipped(&state, &app, &admin, 5).await;
    let rma = authorize(&app, &admin, order, line, 5).await;
    let result = receive(&app, &admin, &rma, 5, StatusCode::OK).await;
    let lot = result["rma"]["receipts"][0]["lotId"].as_i64().unwrap();

    let pending = call(&app, test::TestRequest::get().uri("/api/returns/pending?warehouseId=1"), &admin, StatusCode::OK).await;
    let mine = pending.as_array().unwrap().iter().find(|p| p["lotId"] == lot).cloned().expect("the lot waits");
    assert_eq!(mine["checklist"].as_array().unwrap().len(), 3, "{mine}");
    assert_eq!(mine["gradedSkus"], json!(["1000-1000-01-B"]));
    assert_eq!(mine["canRestock"], true);
    assert_eq!(mine["vendorName"], "Valley Berry Farms");

    let lines = json!([
        { "qty": 2, "disposition": "RESTOCK", "gradedSku": "1000-1000-01-B" },
        { "qty": 1, "disposition": "QUARANTINE", "holdReason": "INVESTIGATION" },
        { "qty": 1, "disposition": "RETURN_TO_VENDOR" },
        { "qty": 1, "disposition": "DISPOSE" },
    ]);
    // The return rule's checklist must be answered.
    let missing = json!({ "lotId": lot, "lines": lines });
    call(&app, test::TestRequest::post().uri("/api/returns/dispositions").set_json(missing), &admin, StatusCode::BAD_REQUEST).await;
    let too_many = json!({ "lotId": lot, "checklist": checklist(), "lines": [{ "qty": 6, "disposition": "RESTOCK" }] });
    call(&app, test::TestRequest::post().uri("/api/returns/dispositions").set_json(too_many), &admin, StatusCode::BAD_REQUEST).await;

    let dto = json!({ "lotId": lot, "checklist": checklist(), "lines": lines });
    let done = call(&app, test::TestRequest::post().uri("/api/returns/dispositions").set_json(dto), &admin, StatusCode::OK).await;
    let ds = done["dispositions"].as_array().unwrap();
    assert_eq!(ds.len(), 4, "{done}");
    assert_eq!(done["rmaClosed"], true, "{done}");

    let by = |d: &str| ds.iter().find(|x| x["disposition"] == d).unwrap().clone();
    let restocked = by("RESTOCK")["lotId"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {restocked}")).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE id = {restocked} AND sku = '1000-1000-01-B' AND item_qty = 2")).await, 1);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {restocked} AND txn_type = 'RETURN_REGRADE'")).await, 2);
    let quarantined = by("QUARANTINE")["lotId"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {quarantined} AND reason = 'INVESTIGATION'")).await, 1);
    let to_vendor = by("RETURN_TO_VENDOR");
    assert!(to_vendor["vendorId"].is_i64(), "{to_vendor}");
    let rtv_lot = to_vendor["lotId"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {rtv_lot} AND reason = 'RTV_PENDING'")).await, 1);
    // One unit is below the approval threshold: the scrap posts at once and its holds close.
    let scrapped = by("DISPOSE");
    assert_eq!(scrapped["adjustmentStatus"], "POSTED", "{scrapped}");
    let scrap_lot = scrapped["lotId"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {scrap_lot}")).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_holds WHERE scope_type = 'LOT' AND scope_id = {scrap_lot} AND status = 'ACTIVE'")).await, 0);
    // Nothing waits any more; every part is valued.
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM inventory_holds WHERE reason = 'RETURN_PENDING' AND status = 'ACTIVE'").await, 0);
    assert!(ds.iter().all(|d| d["value"].is_f64()), "{done}");
    no_ledger_mismatch(&state).await;

    // The returns report, by disposition.
    let report = call(&app, test::TestRequest::get().uri("/api/reports/returns?from=2000-01-01&to=2100-01-01&groupBy=disposition"), &admin, StatusCode::BAD_REQUEST).await;
    assert!(report.to_string().contains("year"), "{report}");
    let today = chrono::Utc::now().date_naive();
    let uri = format!("/api/reports/returns?from={}&to={today}&groupBy=disposition", today - chrono::Duration::days(30));
    let report = call(&app, test::TestRequest::get().uri(&uri), &admin, StatusCode::OK).await;
    assert_eq!(report.as_array().unwrap().iter().map(|r| r["units"].as_i64().unwrap()).sum::<i64>(), 5, "{report}");
}

#[actix_web::test]
async fn a_refurbish_ends_in_a_followup_and_the_overdue_action_restocks() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (order, line) = shipped(&state, &app, &admin, 4).await;
    let rma = authorize(&app, &admin, order, line, 4).await;
    let result = receive(&app, &admin, &rma, 4, StatusCode::OK).await;
    let lot = result["rma"]["receipts"][0]["lotId"].as_i64().unwrap();

    let dto = json!({ "lotId": lot, "checklist": checklist(), "lines": [{ "qty": 2, "disposition": "REFURBISH" }] });
    let done = call(&app, test::TestRequest::post().uri("/api/returns/dispositions").set_json(dto), &admin, StatusCode::OK).await;
    let d = &done["dispositions"][0];
    assert!(d["moveTaskId"].is_i64(), "a move task to the refurbish bench: {d}");
    let bench = d["lotId"].as_i64().unwrap();
    assert_ne!(bench, lot, "the part was split off");
    // The part left on the original lot is still waiting, under its own hold.
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {lot} AND reason = 'RETURN_PENDING'")).await, 1);

    let finished = call(&app, test::TestRequest::put().uri(&format!("/api/returns/refurbish/{bench}/complete")).set_json(json!({ "outcome": "RESTOCK" })), &admin, StatusCode::OK).await;
    assert_eq!(finished["dispositions"][0]["followup"], true, "{finished}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {bench}")).await, 0);

    // Overdue: the rules raise exception 23; action 230 restocks it as it is.
    sqlx::query("UPDATE rma_receipts SET received_at = datetime('now', '-3 days')").execute(&state.pool).await.unwrap();
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 23 AND ref_id = {lot} AND status = 'NEW'")).await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let restock = actions.as_array().unwrap().iter().find(|a| a["actionId"] == 230).cloned().expect("action 230");
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 230, "refId": restock["refId"] })), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {lot}")).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT status = 'CLOSED' FROM rmas WHERE id = {}", rma["id"])).await, 1);
    no_ledger_mismatch(&state).await;
}

// ---------------------------------------------------------------- C3: return to vendor

#[actix_web::test]
async fn held_stock_goes_back_to_the_vendor_on_its_own_load() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (order, line) = shipped(&state, &app, &admin, 3).await;
    let rma = authorize(&app, &admin, order, line, 3).await;
    let result = receive(&app, &admin, &rma, 3, StatusCode::OK).await;
    let lot = result["rma"]["receipts"][0]["lotId"].as_i64().unwrap();
    let dto = json!({ "lotId": lot, "checklist": checklist(), "lines": [{ "qty": 3, "disposition": "RETURN_TO_VENDOR" }] });
    call(&app, test::TestRequest::post().uri("/api/returns/dispositions").set_json(dto), &admin, StatusCode::OK).await;

    let candidates = call(&app, test::TestRequest::get().uri("/api/vendor-returns/candidates?warehouseId=1"), &admin, StatusCode::OK).await;
    let c = candidates.as_array().unwrap().iter().find(|c| c["lotId"] == lot).cloned().expect("a candidate");
    assert_eq!(c["reason"], "RETURN");
    let vendor = c["vendorId"].as_i64().unwrap();

    let dto = json!({ "warehouseId": 1, "vendorId": vendor, "vendorRmaNumber": "VB-77", "lines": [{ "lotId": lot }] });
    let v = call(&app, test::TestRequest::post().uri("/api/vendor-returns").set_json(&dto), &admin, StatusCode::OK).await;
    assert_eq!(v["status"], "DRAFT");
    assert_eq!(v["qty"], 3);
    // A lot is on one open vendor return at a time.
    call(&app, test::TestRequest::post().uri("/api/vendor-returns").set_json(&dto), &admin, StatusCode::CONFLICT).await;
    let id = v["id"].as_i64().unwrap();

    let v = call(&app, test::TestRequest::put().uri(&format!("/api/vendor-returns/{id}/status")).set_json(json!({ "status": "PICKING" })), &admin, StatusCode::OK).await;
    let load = v["loadId"].as_i64().unwrap();
    // The load picks only what the vendor return names, and ships only from it.
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::BAD_REQUEST).await;
    let pick = v["lines"][0]["pickId"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "RTV-OUT-1" })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "COMPLETED" })), &admin, StatusCode::BAD_REQUEST).await;
    let ship_rows = scalar(&state, "SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'SHIP'").await;

    let v = call(&app, test::TestRequest::put().uri(&format!("/api/vendor-returns/{id}/status")).set_json(json!({ "status": "SHIPPED" })), &admin, StatusCode::OK).await;
    assert_eq!(v["status"], "SHIPPED", "{v}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'RTV' AND ref_id = {id}")).await, 1);
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'SHIP'").await, ship_rows, "an RTV is not a SHIP");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM loads WHERE id = {load} AND status = 'COMPLETED'")).await, 1);
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM inventory_holds WHERE reason = 'RTV_PENDING' AND status = 'ACTIVE'").await, 0);
    no_ledger_mismatch(&state).await;

    let v = call(&app, test::TestRequest::put().uri(&format!("/api/vendor-returns/{id}/status")).set_json(json!({ "status": "CLOSED", "creditAmount": 12.5 })), &admin, StatusCode::OK).await;
    assert_eq!(v["creditAmount"], 12.5);
    let today = chrono::Utc::now().date_naive();
    let report = call(&app, test::TestRequest::get().uri(&format!("/api/reports/vendor-returns?from={today}&to={today}")), &admin, StatusCode::OK).await;
    assert_eq!(report["rows"][0]["units"], 3, "{report}");
    assert_eq!(report["rows"][0]["creditReceived"], 12.5, "{report}");
}

// ---------------------------------------------------------------- C4: recalls

#[actix_web::test]
async fn a_recall_holds_its_lots_finds_the_customers_and_tracks_recovery() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let (order, _) = shipped(&state, &app, &admin, 5).await;
    sqlx::query("INSERT INTO settings (warehouse_id, name, value) VALUES (0, 'recall_auto_rma', 'true')
                 ON CONFLICT DO NOTHING").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE settings SET value = 'true' WHERE name = 'recall_auto_rma'").execute(&state.pool).await.unwrap();
    state.reload_settings().await.unwrap();

    let dto = json!({ "sku": STRAWBERRIES, "source": "VENDOR", "severity": "CLASS_II", "reason": "Possible contamination",
        "scopes": [{ "scopeType": "LOT_CODES", "values": ["LOT-A"] }] });
    call(&app, test::TestRequest::post().uri("/api/recalls").set_json(&dto), &user, StatusCode::FORBIDDEN).await;
    let preview = call(&app, test::TestRequest::post().uri("/api/recalls/preview").set_json(&dto), &admin, StatusCode::OK).await;
    assert_eq!(preview["progress"]["shipped"], 5, "{preview}");
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM recalls").await, 0, "a preview saves nothing");

    let r = call(&app, test::TestRequest::post().uri("/api/recalls").set_json(&dto), &admin, StatusCode::OK).await;
    let id = r["id"].as_i64().unwrap();
    let on_hand = r["progress"]["onHand"].as_i64().unwrap();
    assert!(on_hand > 0, "{r}");
    let r = call(&app, test::TestRequest::put().uri(&format!("/api/recalls/{id}/status")).set_json(json!({ "status": "ACTIVE" })), &admin, StatusCode::OK).await;
    assert_eq!(r["status"], "RECOVERING", "stock is out with a customer: {r}");
    assert_eq!(r["customers"][0]["qtyShipped"], 5, "{r}");
    assert!(r["customers"][0]["rmaId"].is_i64(), "a recall RMA: {r}");
    // Every lot under the code is held, and the warehouse hears about it.
    assert_eq!(
        scalar(&state, "SELECT COUNT(*) FROM lots l WHERE l.scan_code = 'LOT-A' AND l.status IN ('RECEIVED', 'STORED') AND NOT EXISTS (SELECT 1 FROM lot_holds_v v WHERE v.lot_id = l.id AND v.reason = 'RECALL')").await,
        0
    );
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 33 AND ref_id = {id} AND status = 'NEW'")).await, 1);
    // A lot arriving later under the code is held at once (holds are computed).
    sqlx::query("INSERT INTO lots (warehouse_id, sku, item_qty, scan_code, status) VALUES (1, ?, 10, 'LOT-A', 'RECEIVED')").bind(STRAWBERRIES).execute(&state.pool).await.unwrap();
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM lot_holds_v v JOIN lots l ON l.id = v.lot_id WHERE l.item_qty = 10 AND l.scan_code = 'LOT-A' AND v.reason = 'RECALL'").await, 1);

    // Units come back on the recall RMA: recovered, and never restocked.
    let rma_id = r["customers"][0]["rmaId"].as_i64().unwrap();
    let rma = call(&app, test::TestRequest::get().uri(&format!("/api/rmas/{rma_id}")), &admin, StatusCode::OK).await;
    assert_eq!(rma["rmaType"], "RECALL");
    let result = receive(&app, &admin, &rma, 5, StatusCode::OK).await;
    let lot = result["rma"]["receipts"][0]["lotId"].as_i64().unwrap();
    let restock = json!({ "lotId": lot, "checklist": checklist(), "lines": [{ "qty": 5, "disposition": "RESTOCK" }] });
    call(&app, test::TestRequest::post().uri("/api/returns/dispositions").set_json(restock), &admin, StatusCode::BAD_REQUEST).await;
    let r = call(&app, test::TestRequest::get().uri(&format!("/api/recalls/{id}")), &admin, StatusCode::OK).await;
    assert_eq!(r["customers"][0]["status"], "RECOVERED", "{r}");
    assert_eq!(r["customers"][0]["qtyRecovered"], 5);

    // The trace, as CSV.
    let csv = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/recalls/{id}/trace?format=csv")).insert_header(bearer(&admin)).to_request()).await;
    assert_eq!(csv.status(), StatusCode::OK);
    let text = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(text.starts_with("Recall,Where,"), "{text}");
    assert!(text.contains(",SHIPPED,") && text.contains(",ON_HAND,") && text.contains(",RETURNED,"), "{text}");

    // Stock still on hand: it can't close. Holds stay put either way.
    call(&app, test::TestRequest::put().uri(&format!("/api/recalls/{id}/status")).set_json(json!({ "status": "CLOSED" })), &admin, StatusCode::CONFLICT).await;

    // Recalled stock moved anywhere but quarantine trips the guard.
    let held_lot = scalar(&state, "SELECT l.id FROM lots l WHERE l.scan_code = 'LOT-A' AND l.status = 'STORED' AND l.item_qty > 0 AND l.rma_receipt_id IS NULL ORDER BY l.id LIMIT 1").await;
    sqlx::query("INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, capacity, shelf_width, shelf_height, shelf_depth, temperture)
         VALUES ('Cold spare', 'Produce', 'SHELF', 'COLD-2', 1, 4, 48, 48, 48, '32°F-40°F')").execute(&state.pool).await.unwrap();
    sqlx::query("INSERT INTO notification_subscriptions (user_id, channel, warehouse_id, max_level) VALUES (2, 'IN_APP', 0, 0)").execute(&state.pool).await.unwrap();
    let mv = json!({ "lotId": held_lot, "toStorageScanCode": "COLD-2" });
    call(&app, test::TestRequest::post().uri("/api/inventory/moves").set_json(mv), &admin, StatusCode::OK).await;
    let ex25 = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 25 AND ref_id = {held_lot}")).await;
    // Its subscribers hear of it once the move has committed (KI-125), once.
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM notifications WHERE exception_id = {ex25}")).await, 0);
    assert_eq!(crate::exceptions::notify_queued(&state).await, 1);
    assert_eq!(crate::exceptions::notify_queued(&state).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM notifications WHERE exception_id = {ex25} AND user_id = 2")).await, 1);
    let _ = order;
}

#[actix_web::test]
async fn a_date_range_recall_with_nothing_out_closes_and_keeps_its_holds() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    // Blueberries best by January 2023 (the demo lot): a range that covers it.
    let dto = json!({ "sku": "1000-1002-01", "warehouseId": 1, "source": "INTERNAL", "severity": "WITHDRAWAL", "reason": "Quality drift",
        "disposition": "DISPOSE", "scopes": [{ "scopeType": "BEST_BY", "dateFrom": "2023-01-01", "dateTo": "2023-02-28" }] });
    let r = call(&app, test::TestRequest::post().uri("/api/recalls").set_json(&dto), &admin, StatusCode::OK).await;
    let id = r["id"].as_i64().unwrap();
    let bad = json!({ "sku": "1000-1002-01", "source": "INTERNAL", "severity": "WITHDRAWAL", "reason": "x", "disposition": "RESTOCK",
        "scopes": [{ "scopeType": "BEST_BY", "dateFrom": "2023-01-01", "dateTo": "2023-02-28" }] });
    call(&app, test::TestRequest::put().uri(&format!("/api/recalls/{id}")).set_json(bad), &admin, StatusCode::BAD_REQUEST).await;

    let r = call(&app, test::TestRequest::put().uri(&format!("/api/recalls/{id}/status")).set_json(json!({ "status": "ACTIVE" })), &admin, StatusCode::OK).await;
    assert_eq!(r["status"], "ACTIVE", "{r}");
    let hold = scalar(&state, &format!("SELECT COUNT(*) FROM inventory_holds WHERE recall_id = {id} AND scope_type = 'SKU_DATE_RANGE' AND status = 'ACTIVE'")).await;
    assert_eq!(hold, 1);
    let held = scalar(&state, "SELECT COUNT(*) FROM lot_holds_v v JOIN lots l ON l.id = v.lot_id WHERE l.sku = '1000-1002-01' AND v.reason = 'RECALL'").await;
    assert!(held > 0);
    // Drafts only are edited.
    call(&app, test::TestRequest::put().uri(&format!("/api/recalls/{id}")).set_json(&dto), &admin, StatusCode::CONFLICT).await;

    // Get rid of the stock, then close: the hold stays.
    sqlx::query("UPDATE lots SET item_qty = 0, status = 'REMOVED' WHERE sku = '1000-1002-01'").execute(&state.pool).await.unwrap();
    let r = call(&app, test::TestRequest::put().uri(&format!("/api/recalls/{id}/status")).set_json(json!({ "status": "CLOSED" })), &admin, StatusCode::OK).await;
    assert_eq!(r["status"], "CLOSED");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_holds WHERE recall_id = {id} AND status = 'ACTIVE'")).await, 1);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 33 AND ref_id = {id} AND status = 'NEW'")).await, 0);
}

#[actix_web::test]
async fn a_lot_split_off_keeps_its_received_date_for_recalls() {
    // KI-124: a lot received in January, then part of it split off in December
    let state = test_state().await;
    let pallet: i64 = scalar(&state, "SELECT MIN(id) FROM pallets").await;
    let lot: i64 = sqlx::query_scalar("INSERT INTO lots (warehouse_id, sku, item_qty, scan_code, status, pallet_id, created_at) VALUES (1, ?, 10, 'LOT-J', 'STORED', ?, '2026-01-05 09:00:00') RETURNING id")
        .bind(STRAWBERRIES)
        .bind(pallet)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let mut conn = crate::db::begin_write(&state.pool).await.unwrap();
    let part = crate::moves::service::split_lot(&mut conn, lot, 4, "STORED", pallet, None, 1).await.unwrap();
    conn.commit().await.unwrap();
    let received = |id: i64| format!("SELECT date(received_at) FROM lot_received_v WHERE lot_id = {id}");
    let (whole, split): (String, String) = (
        sqlx::query_scalar(sqlx::AssertSqlSafe(received(lot))).fetch_one(&state.pool).await.unwrap(),
        sqlx::query_scalar(sqlx::AssertSqlSafe(received(part))).fetch_one(&state.pool).await.unwrap(),
    );
    assert_eq!((whole.as_str(), split.as_str()), ("2026-01-05", "2026-01-05"));

    // A hold on stock received in January covers both
    sqlx::query("INSERT INTO inventory_holds (scope_type, warehouse_id, sku, date_field, date_from, date_to, reason, status, placed_by) VALUES ('SKU_DATE_RANGE', 0, ?, 'RECEIVED', '2026-01-01', '2026-01-31', 'RECALL', 'ACTIVE', 1)")
        .bind(STRAWBERRIES)
        .execute(&state.pool)
        .await
        .unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(DISTINCT lot_id) FROM lot_holds_v WHERE lot_id IN ({lot}, {part})")).await, 2);
}
