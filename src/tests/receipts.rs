//! Group D step D2: receiving with discrepancies (agent_docs/design.md §19.2).
//!
//! Each test makes its own receiving loads in warehouse 1 through the API, and a vendor company.
//! The email tests run a small fake SMTP server that records what it is sent.

use std::sync::{Arc, Mutex};

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::harness::*;
use crate::common::AppState;

const STRAWBERRIES: &str = "1000-1000-01";
const LARGE: &str = "1000-1000-02";
const SMALL: &str = "1000-1000-03";
const BLUEBERRIES: &str = "1000-1002-01";

async fn call<S, B>(app: &S, req: test::TestRequest, token: &str, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    expect_status(test::call_service(app, req.insert_header(bearer(token)).to_request()).await, expected).await
}

async fn exec(state: &AppState, sql: &str) -> i64 {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap().last_insert_rowid()
}

async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

async fn text(state: &AppState, sql: &str) -> String {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

async fn setting(state: &AppState, name: &str, value: &str) {
    exec(state, &format!("DELETE FROM settings WHERE warehouse_id = 1 AND name = '{name}'")).await;
    exec(state, &format!("INSERT INTO settings (warehouse_id, name, value) VALUES (1, '{name}', '{value}')")).await;
    state.reload_settings().await.unwrap();
}

async fn vendor(state: &AppState, name: &str, email: Option<&str>) -> i64 {
    exec(
        state,
        &format!(
            "INSERT INTO companies (name, company_type, contact_email, is_vendor) VALUES ('{name}', 'Vendor', {}, true)",
            email.map(|e| format!("'{e}'")).unwrap_or("NULL".to_string())
        ),
    )
    .await
}

/// A receiving load in warehouse 1: pallets of (sku, qty) lots, each pallet's scan code
/// `{reference}-{n}`.
async fn receiving<S, B>(app: &S, token: &str, reference: &str, vendor: Option<i64>, pallets: &[&[(&str, i64)]]) -> i64
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let pallets: Vec<Value> = pallets
        .iter()
        .enumerate()
        .map(|(i, lots)| json!({ "scanCode": format!("{reference}-{}", i + 1), "lots": lots.iter().map(|(sku, qty)| json!({ "sku": sku, "itemQty": qty })).collect::<Vec<_>>() }))
        .collect();
    let body = json!({ "load": { "type": "RECEIVING", "warehouseId": 1, "referenceNumber": reference, "expectedDelivery": "2031-05-01T08:00:00Z", "vendorCompanyId": vendor }, "pallets": pallets });
    call(app, test::TestRequest::post().uri("/api/loads").set_json(body), token, StatusCode::OK).await["id"].as_i64().unwrap()
}

async fn pallet(state: &AppState, code: &str) -> i64 {
    scalar(state, &format!("SELECT id FROM pallets WHERE scan_code = '{code}'")).await
}

async fn lot(state: &AppState, pallet: i64, sku: &str) -> i64 {
    scalar(state, &format!("SELECT MIN(id) FROM lots WHERE pallet_id = {pallet} AND sku = '{sku}'")).await
}

fn receive(load: i64, pallet: i64, lots: Value) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")).set_json(json!({ "lots": lots }))
}

fn complete(load: i64) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "COMPLETED" }))
}

async fn open_exceptions(state: &AppState, code: i64, ref_id: i64) -> i64 {
    scalar(state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = {code} AND ref_id = {ref_id} AND status = 'NEW' AND active")).await
}

async fn exception(state: &AppState, code: i64, ref_id: i64) -> i64 {
    scalar(state, &format!("SELECT id FROM exceptions WHERE code = {code} AND ref_id = {ref_id} AND active ORDER BY id DESC LIMIT 1")).await
}

async fn ledger_balances(state: &AppState) {
    let mut conn = state.pool.acquire().await.unwrap();
    let off = crate::inventory::ledger::mismatches(&mut conn).await.unwrap();
    assert!(off.is_empty(), "the ledger doesn't balance: {off:?}");
}

#[actix_web::test]
async fn counted_receipts_record_short_over_damaged_and_unexpected_stock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let berries = vendor(&state, "Berry Farms", Some("sales@berry.example")).await;
    let load = receiving(&app, &admin, "PO-D2", Some(berries), &[&[(STRAWBERRIES, 10), (BLUEBERRIES, 20)], &[(LARGE, 5)], &[(SMALL, 8)]]).await;
    assert_eq!(call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}")), &admin, StatusCode::OK).await["vendorName"], "Berry Farms");
    let (p1, p2, p3) = (pallet(&state, "PO-D2-1").await, pallet(&state, "PO-D2-2").await, pallet(&state, "PO-D2-3").await);
    let (straw, blue, large, small) = (lot(&state, p1, STRAWBERRIES).await, lot(&state, p1, BLUEBERRIES).await, lot(&state, p2, LARGE).await, lot(&state, p3, SMALL).await);

    // What can't be taken is refused, and nothing changes
    for (lots, message) in [
        (json!([{ "lotId": blue, "qtyReceived": 18, "qtyDamaged": 2 }]), "say why"),
        (json!([{ "lotId": large, "qtyReceived": 5 }]), "isn't waiting to be received"),
        (json!([{ "lotId": straw, "qtyReceived": 11 }]), "record the rest as an unexpected item"),
        (json!([{ "lotId": straw, "qtyReceived": -1 }]), "below 0"),
        (json!([{ "lotId": straw, "qtyReceived": 9 }, { "lotId": straw, "qtyReceived": 9 }]), "counted twice"),
    ] {
        let r = call(&app, receive(load, p1, lots), &picker, StatusCode::BAD_REQUEST).await;
        assert!(r["message"].as_str().unwrap().contains(message), "{message}: {r}");
    }
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE pallet_id = {p1} AND status = 'INCOMING'")).await, 2);

    // Short strawberries and crushed blueberries: the damage is its own lot, on hold
    let lots = json!([
        { "lotId": straw, "qtyReceived": 8, "note": "Two cases missing" },
        { "lotId": blue, "qtyReceived": 18, "qtyDamaged": 2, "damageReason": "Crushed" },
    ]);
    let r = call(&app, receive(load, p1, lots.clone()), &picker, StatusCode::OK).await;
    assert_eq!(r["message"], "Received 3 lots");
    assert_eq!(text(&state, &format!("SELECT status || ' ' || item_qty FROM lots WHERE id = {straw}")).await, "RECEIVED 8");
    assert_eq!(text(&state, &format!("SELECT status || ' ' || item_qty FROM lots WHERE id = {blue}")).await, "RECEIVED 18");
    let damaged = scalar(&state, &format!("SELECT damaged_lot_id FROM receipt_lines WHERE lot_id = {blue}")).await;
    assert_ne!(damaged, blue);
    assert_eq!(text(&state, &format!("SELECT status || ' ' || item_qty || ' ' || sku || ' ' || pallet_id FROM lots WHERE id = {damaged}")).await, format!("RECEIVED 2 {BLUEBERRIES} {p1}"));
    assert_eq!(text(&state, &format!("SELECT GROUP_CONCAT(reason) FROM lot_holds_v WHERE lot_id = {damaged}")).await, "DAMAGE");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id IN ({straw}, {blue})")).await, 0);
    assert_eq!(open_exceptions(&state, 28, damaged).await, 1);
    // RECEIVE rows at the counted quantities
    let received = |lot: i64| format!("SELECT COALESCE(SUM(qty_delta), 0) FROM inventory_transactions WHERE lot_id = {lot} AND txn_type = 'RECEIVE'");
    assert_eq!((scalar(&state, &received(straw)).await, scalar(&state, &received(blue)).await, scalar(&state, &received(damaged)).await), (8, 18, 2));
    // Sent again (an offline replay): nothing more happens
    assert_eq!(call(&app, receive(load, p1, lots), &picker, StatusCode::OK).await["message"], "Received 0 lots");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM receipt_lines WHERE load_id = {load}")).await, 2);

    // Over: refused beyond receipt_over_pct, taken within it
    let over = json!([{ "lotId": large, "qtyReceived": 6 }]);
    call(&app, receive(load, p2, over.clone()), &picker, StatusCode::BAD_REQUEST).await;
    setting(&state, "receipt_over_pct", "20").await;
    call(&app, receive(load, p2, over), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {large}")).await, 6);

    // A photo of the first pallet
    let photo = |ct: &str| test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{p1}/photo")).insert_header(("Content-Type", ct.to_string())).set_payload(vec![1u8, 2, 3]);
    call(&app, photo("text/plain"), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, photo("image/png"), &picker, StatusCode::OK).await;
    let got = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/receive/{p1}/photo")).insert_header(bearer(&picker)).to_request()).await;
    assert_eq!(got.status(), StatusCode::OK);
    assert_eq!(test::read_body(got).await.to_vec(), vec![1u8, 2, 3]);

    // Three strawberries that weren't on the ASN, on a pallet of their own
    let extra = |body: Value| test::TestRequest::post().uri(&format!("/api/loads/{load}/extras")).set_json(body);
    let r = call(&app, extra(json!({ "sku": "NOPE", "qty": 1 })), &picker, StatusCode::BAD_REQUEST).await;
    assert!(r["message"].as_str().unwrap().contains("add the item first"), "{r}");
    call(&app, extra(json!({ "sku": STRAWBERRIES, "qty": 0 })), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, extra(json!({ "sku": STRAWBERRIES, "qty": 1, "palletScanCode": "PO-D2-1" })), &picker, StatusCode::CONFLICT).await;
    let x = call(&app, extra(json!({ "sku": STRAWBERRIES, "qty": 3, "lotCode": "LOT-X", "note": "Found behind the pallets" })), &picker, StatusCode::OK).await;
    assert_eq!(x["palletScanCode"], format!("X-{load}-1"));
    let xlot = x["lotId"].as_i64().unwrap();
    assert_eq!(text(&state, &format!("SELECT status || ' ' || item_qty || ' ' || scan_code FROM lots WHERE id = {xlot}")).await, "RECEIVED 3 LOT-X");
    assert_eq!(text(&state, &format!("SELECT txn_type || ' ' || qty_delta || ' ' || reason_code FROM inventory_transactions WHERE lot_id = {xlot}")).await, "RECEIVE 3 UNEXPECTED");
    let scanned = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/scan/X-{load}-1")), &picker, StatusCode::OK).await;
    assert_eq!(scanned["nextStep"], "PUTAWAY");

    // Completed with the third pallet never received: it is short
    let reports = || test::TestRequest::get().uri(&format!("/api/loads/{load}/receipt-report"));
    call(&app, reports(), &admin, StatusCode::NOT_FOUND).await;
    call(&app, complete(load), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT status || ' ' || item_qty FROM lots WHERE id = {small}")).await, "REMOVED 0");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {small}")).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT never_arrived FROM receipt_lines WHERE lot_id = {small}")).await, 1);
    ledger_balances(&state).await;

    let report = call(&app, reports(), &admin, StatusCode::OK).await;
    assert_eq!(report["schemaVersion"], 1);
    assert_eq!(report["vendorName"], "Berry Farms");
    assert_eq!(
        report["totals"],
        json!({ "lines": 4, "linesAsExpected": 0, "unitsExpected": 43, "unitsReceived": 32, "unitsDamaged": 2, "unitsShort": 10, "unitsOver": 1, "unitsExtra": 3, "discrepancy": true })
    );
    let line = |sku: &str| report["lines"].as_array().unwrap().iter().find(|l| l["sku"] == sku).unwrap().clone();
    assert_eq!((line(STRAWBERRIES)["short"].as_i64(), line(STRAWBERRIES)["note"].as_str()), (Some(2), Some("Two cases missing")));
    assert_eq!((line(BLUEBERRIES)["damaged"].as_i64(), line(BLUEBERRIES)["damageReason"].as_str()), (Some(2), Some("Crushed")));
    assert_eq!((line(LARGE)["over"].as_i64(), line(SMALL)["neverArrived"].as_bool()), (Some(1), Some(true)));
    assert_eq!(report["extras"][0]["qty"], 3);
    assert_eq!(report["photos"][0]["palletScanCode"], "PO-D2-1");
    // A difference: exception 27. No SMTP_URL here, so the email is skipped and says why
    assert_eq!(open_exceptions(&state, 27, load).await, 1);
    assert_eq!(report["emailStatus"], "SKIPPED");
    assert!(report["emailNote"].as_str().unwrap().contains("SMTP_URL"), "{report}");
    assert_eq!(report["status"], "OPEN");

    let csv = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/receipt-report?format=csv")).insert_header(bearer(&admin)).to_request()).await;
    let csv = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(csv.starts_with("type,pallet,sku") && csv.contains("NEVER_ARRIVED,PO-D2-3") && csv.contains("UNEXPECTED,X-"), "{csv}");
    let html = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/receipt-report?format=html")).insert_header(bearer(&admin)).to_request()).await;
    assert!(String::from_utf8(test::read_body(html).await.to_vec()).unwrap().contains("0 of 4 lines as expected"));

    let list = call(&app, test::TestRequest::get().uri(&format!("/api/receipt-reports?vendorId={berries}&discrepancyOnly=true")), &admin, StatusCode::OK).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["loadId"], load);
    call(&app, test::TestRequest::get().uri("/api/receipt-reports?from=yesterday"), &admin, StatusCode::BAD_REQUEST).await;
    let accuracy = call(&app, test::TestRequest::get().uri("/api/receipt-reports/vendor-accuracy?warehouseId=1"), &admin, StatusCode::OK).await;
    let row = accuracy.as_array().unwrap().iter().find(|r| r["vendorName"] == "Berry Farms").unwrap();
    assert_eq!((row["shipments"].as_i64(), row["lines"].as_i64(), row["unitsShort"].as_i64(), row["lineAccuracyPct"].as_f64()), (Some(1), Some(4), Some(10), Some(0.0)));

    // Only managers set the report's status; acknowledging resolves exception 27
    let ack = || test::TestRequest::put().uri(&format!("/api/loads/{load}/receipt-report")).set_json(json!({ "status": "ACKNOWLEDGED", "note": "Credit note 42" }));
    call(&app, ack(), &picker, StatusCode::FORBIDDEN).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receipt-report")).set_json(json!({ "status": "LOST" })), &admin, StatusCode::BAD_REQUEST).await;
    let done = call(&app, ack(), &admin, StatusCode::OK).await;
    assert_eq!((done["status"].as_str(), done["note"].as_str()), (Some("ACKNOWLEDGED"), Some("Credit note 42")));
    assert_eq!(open_exceptions(&state, 27, load).await, 0);
}

#[actix_web::test]
async fn receipts_within_tolerance_raise_nothing_and_nothing_received_is_refused() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let berries = vendor(&state, "Berry Farms", Some("sales@berry.example")).await;

    // Received without counts: as expected
    let exact = receiving(&app, &admin, "PO-EXACT", Some(berries), &[&[(STRAWBERRIES, 10)]]).await;
    let p = pallet(&state, "PO-EXACT-1").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{exact}/receive/{p}")), &admin, StatusCode::OK).await;
    call(&app, complete(exact), &admin, StatusCode::OK).await;
    let report = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{exact}/receipt-report")), &admin, StatusCode::OK).await;
    assert_eq!((report["totals"]["linesAsExpected"].as_i64(), report["totals"]["discrepancy"].as_bool()), (Some(1), Some(false)));
    assert_eq!(report["emailStatus"], "NONE", "DISCREPANCY_ONLY: nothing to send");
    assert_eq!(open_exceptions(&state, 27, exact).await, 0);

    // 98 of 100 is within 5%, so not a discrepancy; 94 isn't
    setting(&state, "receipt_tolerance_pct", "5").await;
    let close = receiving(&app, &admin, "PO-CLOSE", Some(berries), &[&[(STRAWBERRIES, 100)], &[(LARGE, 100)]]).await;
    let (c1, c2) = (pallet(&state, "PO-CLOSE-1").await, pallet(&state, "PO-CLOSE-2").await);
    call(&app, receive(close, c1, json!([{ "lotId": lot(&state, c1, STRAWBERRIES).await, "qtyReceived": 98 }])), &admin, StatusCode::OK).await;
    call(&app, receive(close, c2, json!([{ "lotId": lot(&state, c2, LARGE).await, "qtyReceived": 94 }])), &admin, StatusCode::OK).await;
    call(&app, complete(close), &admin, StatusCode::OK).await;
    let report = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{close}/receipt-report")), &admin, StatusCode::OK).await;
    assert_eq!((report["totals"]["linesAsExpected"].as_i64(), report["totals"]["unitsShort"].as_i64()), (Some(1), Some(8)));
    assert_eq!(open_exceptions(&state, 27, close).await, 1);

    // A truck that never came is cancelled, not completed with everything short
    let none = receiving(&app, &admin, "PO-NONE", Some(berries), &[&[(STRAWBERRIES, 10)]]).await;
    let r = call(&app, complete(none), &admin, StatusCode::BAD_REQUEST).await;
    assert!(r["message"].as_str().unwrap().contains("cancel the load"), "{r}");

    // A vendor is a vendor, and only on a receiving load
    let carrier = scalar(&state, "SELECT id FROM companies WHERE is_carrier LIMIT 1").await;
    let set = |load: i64, v: i64| test::TestRequest::put().uri(&format!("/api/loads/{load}/vendor")).set_json(json!({ "vendorCompanyId": v }));
    call(&app, set(none, carrier), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, set(none, berries), &admin, StatusCode::OK).await;
    let shipping = scalar(&state, "SELECT id FROM loads WHERE load_type = 'SHIPPING' AND active LIMIT 1").await;
    call(&app, set(shipping, berries), &admin, StatusCode::BAD_REQUEST).await;
    let body = json!({ "load": { "type": "RECEIVING", "warehouseId": 1, "expectedDelivery": "2031-05-01T08:00:00Z", "vendorCompanyId": carrier }, "pallets": [] });
    call(&app, test::TestRequest::post().uri("/api/loads").set_json(body), &admin, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn damage_and_discrepancy_exceptions_resolve_with_their_actions() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let berries = vendor(&state, "Berry Farms", Some("sales@berry.example")).await;
    let load = receiving(&app, &admin, "PO-DMG", Some(berries), &[&[(STRAWBERRIES, 10)], &[(BLUEBERRIES, 5)]]).await;
    let (p1, p2) = (pallet(&state, "PO-DMG-1").await, pallet(&state, "PO-DMG-2").await);
    let (straw, blue) = (lot(&state, p1, STRAWBERRIES).await, lot(&state, p2, BLUEBERRIES).await);
    call(&app, receive(load, p1, json!([{ "lotId": straw, "qtyReceived": 8, "qtyDamaged": 2, "damageReason": "Scuffed boxes" }])), &admin, StatusCode::OK).await;
    // All of it damaged: the lot itself goes on hold
    call(&app, receive(load, p2, json!([{ "lotId": blue, "qtyReceived": 0, "qtyDamaged": 5, "damageReason": "Wet" }])), &admin, StatusCode::OK).await;
    let scuffed = scalar(&state, &format!("SELECT damaged_lot_id FROM receipt_lines WHERE lot_id = {straw}")).await;
    assert_eq!(scalar(&state, &format!("SELECT damaged_lot_id FROM receipt_lines WHERE lot_id = {blue}")).await, blue);
    assert_eq!(text(&state, &format!("SELECT GROUP_CONCAT(reason) FROM lot_holds_v WHERE lot_id = {blue}")).await, "DAMAGE");
    // Damaged stock goes to quarantine, not into a QC inspection as well
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {blue} AND reason = 'QC_PENDING'")).await, 0);

    let actions = |id: i64| test::TestRequest::get().uri(&format!("/api/exceptions/{id}/actions"));
    let ids = |a: &Value| a.as_array().unwrap().iter().map(|x| x["actionId"].as_i64().unwrap()).collect::<Vec<_>>();
    let resolve = |id: i64, action: i64, ref_id: i64| test::TestRequest::put().uri(&format!("/api/exceptions/{id}")).set_json(json!({ "actionId": action, "refId": ref_id }));

    // Cosmetic: release the hold
    let e1 = exception(&state, 28, scuffed).await;
    let offered = call(&app, actions(e1), &admin, StatusCode::OK).await;
    // 281 sends it back to the strawberries' preferred vendor on a vendor return (Group C, design.md §18.3)
    assert_eq!(ids(&offered), vec![280, 281, 282, 0]);
    let valley = scalar(&state, "SELECT id FROM companies WHERE name = 'Valley Berry Farms'").await;
    assert_eq!(offered[1]["refId"], valley, "{offered}");
    let done = call(&app, resolve(e1, 280, scuffed), &admin, StatusCode::OK).await;
    assert!(done["message"].as_str().unwrap().contains("Released"), "{done}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {scuffed}")).await, 0);

    // Ruined: scrap it with QUALITY_REJECT, and the hold goes with it
    let e2 = exception(&state, 28, blue).await;
    let done = call(&app, resolve(e2, 282, blue), &admin, StatusCode::OK).await;
    assert!(done["message"].as_str().unwrap().contains("Scrapped 5"), "{done}");
    assert_eq!(text(&state, &format!("SELECT reason_code || ' ' || qty_delta || ' ' || status FROM adjustments WHERE lot_id = {blue}")).await, "QUALITY_REJECT -5 POSTED");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lot_holds_v WHERE lot_id = {blue}")).await, 0);
    ledger_balances(&state).await;

    // Back to the vendor: 281 starts a DRAFT vendor return of the damaged lot, still held
    let load2 = receiving(&app, &admin, "PO-DMG3", Some(berries), &[&[(STRAWBERRIES, 4)]]).await;
    let p3 = pallet(&state, "PO-DMG3-1").await;
    let crushed = lot(&state, p3, STRAWBERRIES).await;
    call(&app, receive(load2, p3, json!([{ "lotId": crushed, "qtyReceived": 0, "qtyDamaged": 4, "damageReason": "Crushed" }])), &admin, StatusCode::OK).await;
    let e4 = exception(&state, 28, crushed).await;
    let done = call(&app, resolve(e4, 281, valley), &admin, StatusCode::OK).await;
    assert!(done["message"].as_str().unwrap().contains("Started vendor return RTV-"), "{done}");
    let rtv = text(&state, &format!(
        "SELECT v.status || ' ' || l.qty || ' ' || l.reason FROM vendor_returns v JOIN vendor_return_lines l ON l.vendor_return_id = v.id WHERE l.lot_id = {crushed} AND v.vendor_id = {valley}"
    )).await;
    assert_eq!(rtv, "DRAFT 4 DAMAGE");
    assert_eq!(text(&state, &format!("SELECT GROUP_CONCAT(reason) FROM lot_holds_v WHERE lot_id = {crushed}")).await, "DAMAGE");

    // The discrepancy: without email set up, only "acknowledged" is offered
    call(&app, complete(load), &admin, StatusCode::OK).await;
    let e3 = exception(&state, 27, load).await;
    assert_eq!(ids(&call(&app, actions(e3), &admin, StatusCode::OK).await), vec![271, 0]);
    call(&app, resolve(e3, 271, load), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT status FROM receipt_reports WHERE load_id = {load}")).await, "ACKNOWLEDGED");
}

#[actix_web::test]
async fn full_serial_items_keep_only_the_serials_that_arrived() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    exec(&state, &format!("UPDATE items SET serial_tracking = 'FULL' WHERE sku = '{SMALL}'")).await;
    let load = receiving(&app, &admin, "PO-SER", None, &[&[(SMALL, 3)]]).await;
    let p = pallet(&state, "PO-SER-1").await;
    let l = lot(&state, p, SMALL).await;
    call(&app, test::TestRequest::post().uri("/api/serials").set_json(json!({ "lotId": l, "serials": ["S1", "S2", "S3"] })), &admin, StatusCode::OK).await;

    let r = call(&app, receive(load, p, json!([{ "lotId": l, "qtyReceived": 1, "qtyDamaged": 1, "damageReason": "Cracked" }])), &admin, StatusCode::BAD_REQUEST).await;
    assert!(r["message"].as_str().unwrap().contains("scan the serials"), "{r}");
    let r = call(
        &app,
        receive(load, p, json!([{ "lotId": l, "qtyReceived": 1, "qtyDamaged": 1, "damageReason": "Cracked", "serials": ["S1", "S9"], "damagedSerials": ["S9"] }])),
        &admin,
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert!(r["message"].as_str().unwrap().contains("S9 isn't registered"), "{r}");
    call(
        &app,
        receive(load, p, json!([{ "lotId": l, "qtyReceived": 1, "qtyDamaged": 1, "damageReason": "Cracked", "serials": ["S1", "S2"], "damagedSerials": ["S2"] }])),
        &admin,
        StatusCode::OK,
    )
    .await;
    let damaged = scalar(&state, &format!("SELECT damaged_lot_id FROM receipt_lines WHERE lot_id = {l}")).await;
    assert_eq!(text(&state, &format!("SELECT status || ' ' || lot_id FROM serials WHERE serial = 'S1'")).await, format!("IN_STOCK {l}"));
    assert_eq!(text(&state, &format!("SELECT status || ' ' || lot_id FROM serials WHERE serial = 'S2'")).await, format!("IN_STOCK {damaged}"));
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM serials WHERE serial = 'S3'").await, 0, "S3 never arrived");
}

// ------------------------------------------------------------------------------ email

/// A fake SMTP server: every message's recipients and data.
pub(super) async fn fake_smtp() -> (String, Arc<Mutex<Vec<(Vec<String>, String)>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("smtp://{}", listener.local_addr().unwrap());
    let got: Arc<Mutex<Vec<(Vec<String>, String)>>> = Arc::default();
    let sink = got.clone();
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else { return };
            let sink = sink.clone();
            tokio::spawn(async move {
                let (read, mut write) = socket.into_split();
                let mut lines = BufReader::new(read).lines();
                let _ = write.write_all(b"220 localhost ESMTP\r\n").await;
                let (mut to, mut data, mut in_data) = (Vec::new(), String::new(), false);
                while let Ok(Some(line)) = lines.next_line().await {
                    if in_data {
                        if line == "." {
                            in_data = false;
                            sink.lock().unwrap().push((std::mem::take(&mut to), std::mem::take(&mut data)));
                            let _ = write.write_all(b"250 OK\r\n").await;
                        } else {
                            data.push_str(&line);
                            data.push('\n');
                        }
                        continue;
                    }
                    let upper = line.to_ascii_uppercase();
                    let reply: &[u8] = if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                        b"250 localhost\r\n"
                    } else if upper.starts_with("RCPT TO:") {
                        to.push(line[8..].trim().trim_matches(['<', '>']).to_string());
                        b"250 OK\r\n"
                    } else if upper.starts_with("DATA") {
                        in_data = true;
                        b"354 Go ahead\r\n"
                    } else if upper.starts_with("QUIT") {
                        let _ = write.write_all(b"221 Bye\r\n").await;
                        return;
                    } else {
                        b"250 OK\r\n"
                    };
                    let _ = write.write_all(reply).await;
                }
            });
        }
    });
    (url, got)
}

pub(super) async fn state_with_smtp(url: &str) -> AppState {
    let pool = test_pool().await;
    let settings = crate::common::load_settings(&pool).await.unwrap();
    let mut config = test_config();
    config.smtp_url = Some(url.to_string());
    AppState::new(pool, config, settings)
}

/// Waits (up to 5 s) for the load's report email to leave PENDING with no attempt made.
async fn email_settled(state: &AppState, load: i64) -> String {
    for _ in 0..100 {
        let row: (String, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT email_status, email_attempts FROM receipt_reports WHERE load_id = {load}")))
            .fetch_one(&state.pool)
            .await
            .unwrap();
        if row.0 != "PENDING" || row.1 > 0 {
            return row.0;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the email of load {load} was never tried");
}

/// A load of ten strawberries from the vendor, received short (8) and completed.
async fn short_load<S, B>(state: &AppState, app: &S, token: &str, reference: &str, vendor: Option<i64>) -> i64
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let load = receiving(app, token, reference, vendor, &[&[(STRAWBERRIES, 10)]]).await;
    let p = pallet(state, &format!("{reference}-1")).await;
    call(app, receive(load, p, json!([{ "lotId": lot(state, p, STRAWBERRIES).await, "qtyReceived": 8 }])), token, StatusCode::OK).await;
    call(app, complete(load), token, StatusCode::OK).await;
    load
}

#[actix_web::test]
async fn receipt_reports_are_emailed_to_the_vendor_per_the_setting() {
    let (url, inbox) = fake_smtp().await;
    let state = state_with_smtp(&url).await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let berries = vendor(&state, "Berry Farms", Some("sales@berry.example")).await;
    let quiet = vendor(&state, "Quiet Co", None).await;

    // The claims desk, where set, gets it instead of the contact
    let desk = |id: i64, email: Value| test::TestRequest::put().uri(&format!("/api/companies/{id}/receiving-report-email")).set_json(json!({ "receivingReportEmail": email }));
    call(&app, desk(berries, json!("claims@berry.example")), &picker, StatusCode::FORBIDDEN).await;
    call(&app, desk(berries, json!("not an email")), &admin, StatusCode::BAD_REQUEST).await;
    let carrier = scalar(&state, "SELECT id FROM companies WHERE is_carrier LIMIT 1").await;
    call(&app, desk(carrier, json!("x@carrier.example")), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, desk(berries, json!("claims@berry.example")), &admin, StatusCode::OK).await;
    let companies = call(&app, test::TestRequest::get().uri("/api/companies"), &admin, StatusCode::OK).await;
    assert!(companies.as_array().unwrap().iter().any(|c| c["receivingReportEmail"] == "claims@berry.example"));

    let load = short_load(&state, &app, &admin, "PO-MAIL", Some(berries)).await;
    assert_eq!(email_settled(&state, load).await, "SENT");
    {
        let inbox = inbox.lock().unwrap();
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].0, vec!["claims@berry.example".to_string()]);
        let data = &inbox[0].1;
        assert!(data.contains("Receipt report PO-MAIL: differences found"), "{data}");
        assert!(data.contains(&format!("receipt-{load}.csv")) && data.contains("text/html"), "{data}");
    }
    let report = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/receipt-report")), &admin, StatusCode::OK).await;
    assert_eq!((report["status"].as_str(), report["sentTo"].as_str()), (Some("SENT"), Some("claims@berry.example")));
    assert!(!report["sentAt"].is_null());
    // With email working, exception 27 offers to send it again
    let e = exception(&state, 27, load).await;
    let offered = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{e}/actions")), &admin, StatusCode::OK).await;
    assert_eq!(offered[0]["actionId"], 270);
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/receipt-report/send")), &admin, StatusCode::OK).await;
    assert_eq!(inbox.lock().unwrap().len(), 2);

    // No address, no vendor: skipped, and why
    let none = short_load(&state, &app, &admin, "PO-QUIET", Some(quiet)).await;
    assert_eq!(text(&state, &format!("SELECT email_status || ': ' || email_note FROM receipt_reports WHERE load_id = {none}")).await, "SKIPPED: Not emailed: Quiet Co has no email address");
    let r = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{none}/receipt-report/send")), &admin, StatusCode::BAD_REQUEST).await;
    assert!(r["message"].as_str().unwrap().contains("no email address"), "{r}");
    let orphan = short_load(&state, &app, &admin, "PO-ORPHAN", None).await;
    assert!(text(&state, &format!("SELECT email_note FROM receipt_reports WHERE load_id = {orphan}")).await.contains("no vendor"));

    // ALWAYS sends a receipt with no difference; NEVER doesn't send one with
    setting(&state, "receipt_report_email", "ALWAYS").await;
    let exact = receiving(&app, &admin, "PO-ALWAYS", Some(berries), &[&[(STRAWBERRIES, 4)]]).await;
    let p = pallet(&state, "PO-ALWAYS-1").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{exact}/receive/{p}")), &admin, StatusCode::OK).await;
    call(&app, complete(exact), &admin, StatusCode::OK).await;
    assert_eq!(email_settled(&state, exact).await, "SENT");
    assert!(inbox.lock().unwrap()[2].1.contains("received as expected"));
    setting(&state, "receipt_report_email", "NEVER").await;
    let never = short_load(&state, &app, &admin, "PO-NEVER", Some(berries)).await;
    assert_eq!(text(&state, &format!("SELECT email_status FROM receipt_reports WHERE load_id = {never}")).await, "NONE");
    assert_eq!(inbox.lock().unwrap().len(), 3);
}

#[actix_web::test]
async fn a_failed_report_email_is_retried_then_given_up() {
    // Nothing listens on this port.
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("smtp://{}", closed.local_addr().unwrap());
    drop(closed);
    let state = state_with_smtp(&url).await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    exec(&state, "DELETE FROM settings WHERE warehouse_id = 0 AND name = 'webhook_max_attempts'").await;
    exec(&state, "INSERT INTO settings (warehouse_id, name, value) VALUES (0, 'webhook_max_attempts', '2')").await;
    state.reload_settings().await.unwrap();
    let berries = vendor(&state, "Berry Farms", Some("sales@berry.example")).await;

    let load = short_load(&state, &app, &admin, "PO-RETRY", Some(berries)).await;
    assert_eq!(email_settled(&state, load).await, "PENDING");
    let row = format!("SELECT email_status || ' ' || email_attempts || ' ' || (next_email_at > datetime('now')) FROM receipt_reports WHERE load_id = {load}");
    assert_eq!(text(&state, &row).await, "PENDING 1 1", "the next try waits");
    assert!(!text(&state, &format!("SELECT email_note FROM receipt_reports WHERE load_id = {load}")).await.is_empty());
    assert_eq!(crate::receipts::service::deliver_due(&state).await, 0, "not due yet");
    exec(&state, &format!("UPDATE receipt_reports SET next_email_at = datetime('now', '-1 minute') WHERE load_id = {load}")).await;
    assert_eq!(crate::receipts::service::deliver_due(&state).await, 1);
    assert_eq!(text(&state, &format!("SELECT email_status || ' ' || email_attempts FROM receipt_reports WHERE load_id = {load}")).await, "FAILED 2");
    // Sending by hand reports the failure
    let r = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/receipt-report/send")), &admin, StatusCode::BAD_GATEWAY).await;
    assert!(r["message"].as_str().unwrap().contains("will be tried again"), "{r}");
}
