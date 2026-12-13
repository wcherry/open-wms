//! Group B step B3: adjustments with reason codes and approval (agent_docs/design.md §16.3).
//!
//! Demo data: Fresh Veggies (warehouse 1) holds strawberry (1000-1000-01, unit cost 24.50) lots
//! DEMO-S-0001 (50) and DEMO-S-0002 (60).

use std::time::Duration;

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::packing::{call, flaky_receiver, scalar, STRAWBERRIES};
use crate::common::AppState;

async fn lot_on(state: &AppState, pallet_code: &str) -> i64 {
    scalar(state, &format!("SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = '{pallet_code}'")).await
}

async fn setting<S, B>(app: &S, admin: &str, name: &str, value: &str)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    call(app, test::TestRequest::put().uri("/api/settings").set_json(json!({ "name": name, "value": value })), admin, StatusCode::OK).await;
}

fn adjust(lot: i64, delta: i64, reason: &str) -> test::TestRequest {
    test::TestRequest::post().uri("/api/inventory/adjustments").set_json(json!({ "lotId": lot, "qtyDelta": delta, "reasonCode": reason, "note": "test" }))
}

async fn exception_status(state: &AppState, adjustment: i64) -> String {
    sqlx::query_scalar("SELECT status FROM exceptions WHERE code = 18 AND ref_id = ?").bind(adjustment).fetch_one(&state.pool).await.unwrap()
}

async fn ledger_balanced(state: &AppState) {
    let mut conn = state.pool.acquire().await.unwrap();
    assert!(crate::inventory::ledger::mismatches(&mut conn).await.unwrap().is_empty(), "the ledger matches the lots");
}

#[actix_web::test]
async fn small_adjustments_post_and_large_ones_need_a_second_person() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    sqlx::query("UPDATE users SET role = 'supervisor' WHERE id = 6").execute(&state.pool).await.unwrap();
    let supervisor = login(&app, "hware").await;
    let (url, bodies) = flaky_receiver(0);
    call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(json!({ "name": "ERP", "url": url, "events": ["inventory.adjusted"] })), &admin, StatusCode::OK).await;
    setting(&app, &admin, "adjustment_approval_units", "10").await;
    let lot = lot_on(&state, "DEMO-S-0001").await;
    let qty = |s: &AppState| { let s = s.clone(); async move { scalar(&s, &format!("SELECT item_qty FROM lots WHERE id = {lot}")).await } };
    let start = qty(&state).await;

    // Small: posted at once, with an ADJUST ledger row carrying the reason.
    let small = call(&app, adjust(lot, -3, "DAMAGED"), &picker, StatusCode::OK).await;
    assert_eq!((small["status"].as_str(), small["qtyAfter"].as_i64(), small["value"].as_f64()), (Some("POSTED"), Some(start - 3), Some(73.5)));
    let (txn, delta, reason): (String, i64, String) = sqlx::query_as("SELECT txn_type, qty_delta, reason_code FROM inventory_transactions WHERE lot_id = ? ORDER BY id DESC LIMIT 1")
        .bind(lot)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!((txn.as_str(), delta, reason.as_str()), ("ADJUST", -3, "DAMAGED"));
    ledger_balanced(&state).await;

    // The reason must fit the direction; 0 and unknown reasons are refused.
    for (delta, reason) in [(-1, "FOUND"), (2, "LOST"), (0, "CORRECTION"), (1, "MADE_UP")] {
        call(&app, adjust(lot, delta, reason), &picker, StatusCode::BAD_REQUEST).await;
    }

    // Large (over 10 units): it waits, the stock doesn't change, and exception 18 asks.
    let large = call(&app, adjust(lot, -20, "LOST"), &picker, StatusCode::OK).await;
    let id = large["id"].as_i64().unwrap();
    assert_eq!(large["status"], "PENDING_APPROVAL");
    assert_eq!(qty(&state).await, start - 3);
    assert_eq!(exception_status(&state, id).await, "NEW");
    let approve = |id: i64| test::TestRequest::put().uri(&format!("/api/inventory/adjustments/{id}/approve")).set_json(json!({ "note": "seen it" }));
    call(&app, approve(id), &picker, StatusCode::FORBIDDEN).await;
    let done = call(&app, approve(id), &supervisor, StatusCode::OK).await;
    assert_eq!((done["status"].as_str(), done["qtyAfter"].as_i64(), done["decisionNote"].as_str()), (Some("POSTED"), Some(start - 23), Some("seen it")));
    assert_eq!(exception_status(&state, id).await, "RESOLVED");
    call(&app, approve(id), &supervisor, StatusCode::CONFLICT).await;

    // The requester can't approve their own; rejecting through the exception leaves the stock.
    let own = call(&app, adjust(lot, 15, "FOUND"), &supervisor, StatusCode::OK).await;
    let own_id = own["id"].as_i64().unwrap();
    let refused = call(&app, approve(own_id), &supervisor, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("other than the requester"), "{refused}");
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 18 AND ref_id = {own_id}")).await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    assert_eq!(actions.as_array().unwrap().iter().map(|a| a["actionId"].as_i64().unwrap()).collect::<Vec<_>>(), vec![180, 181, 0]);
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 181, "refId": own_id })), &admin, StatusCode::OK).await;
    let rejected = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/adjustments/{own_id}")), &picker, StatusCode::OK).await;
    assert_eq!((rejected["status"].as_str(), rejected["decidedByName"].as_str()), (Some("REJECTED"), Some("Admin Warehose")));
    assert_eq!(qty(&state).await, start - 23);

    // Never below what is allocated to pending picks.
    setting(&app, &admin, "adjustment_approval_units", "0").await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let pick = &allocation["picks"][0];
    let picked_lot = pick["lotId"].as_i64().expect("the demo load allocates");
    let allocated = scalar(&state, &format!("SELECT SUM(qty) FROM picks WHERE lot_id = {picked_lot} AND status = 'PENDING'")).await;
    let on_hand = scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {picked_lot}")).await;
    assert!(allocated > 0 && on_hand >= allocated);
    let below = call(&app, adjust(picked_lot, allocated - on_hand - 1, "LOST"), &picker, StatusCode::CONFLICT).await;
    assert!(below["message"].as_str().unwrap().contains("allocated"), "{below}");
    call(&app, adjust(picked_lot, 1, "FOUND"), &picker, StatusCode::OK).await;
    let down = call(&app, adjust(picked_lot, allocated - on_hand - 1, "LOST"), &picker, StatusCode::OK).await;
    assert_eq!(down["qtyAfter"].as_i64(), Some(allocated), "down to exactly what is allocated");
    ledger_balanced(&state).await;

    // A photo of the damage, by the requester.
    let small_id = small["id"].as_i64().unwrap();
    let photo = test::TestRequest::put().uri(&format!("/api/inventory/adjustments/{small_id}/photo")).insert_header(("Content-Type", "image/png")).set_payload(vec![0x89, b'P', b'N', b'G']);
    let with_photo = call(&app, photo, &picker, StatusCode::OK).await;
    assert_eq!(with_photo["hasPhoto"], true);
    let got = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/inventory/adjustments/{small_id}/photo")).insert_header(bearer(&picker)).to_request()).await;
    assert_eq!(got.status(), StatusCode::OK);
    assert_eq!(got.headers().get("content-type").unwrap(), "image/png");

    // The ERP hears about posted adjustments only.
    for _ in 0..100 {
        if bodies.lock().unwrap().len() >= 2 {
            break;
        }
        actix_rt::time::sleep(Duration::from_millis(20)).await;
    }
    let sent: Vec<Value> = bodies.lock().unwrap().iter().map(|b| serde_json::from_str(b).unwrap()).collect();
    assert_eq!(sent[0]["event"], "inventory.adjusted");
    assert_eq!((sent[0]["data"]["qtyDelta"].as_i64(), sent[0]["data"]["reasonCode"].as_str(), sent[0]["data"]["sku"].as_str()), (Some(-3), Some("DAMAGED"), Some(STRAWBERRIES)));
    assert!(sent.iter().all(|s| s["data"]["adjustmentId"].as_i64() != Some(own_id)), "a rejected adjustment isn't sent");
}

#[actix_web::test]
async fn counts_and_disposals_are_adjustments_and_the_report_adds_them_up() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;

    // An accepted count variance of -4.
    let pending = call(&app, test::TestRequest::get().uri("/api/cycle-counts?warehouseId=1&status=PENDING"), &picker, StatusCode::OK).await;
    let count = pending.as_array().unwrap().iter().find(|c| c["storageName"] == "Fresh Veggies").unwrap()["id"].as_i64().unwrap();
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/cycle-counts/{count}")), &picker, StatusCode::OK).await;
    let lines: Vec<(i64, i64)> = detail["lines"].as_array().unwrap().iter().map(|l| (l["lotId"].as_i64().unwrap(), l["expectedQty"].as_i64().unwrap())).collect();
    let counted = json!([{ "lotId": lines[0].0, "countedQty": lines[0].1 }, { "lotId": lines[1].0, "countedQty": lines[1].1 - 4 }]);
    call(&app, test::TestRequest::put().uri(&format!("/api/cycle-counts/{count}")).set_json(json!({ "lines": counted })), &picker, StatusCode::OK).await;
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 12 AND ref_id = {count} AND status = 'NEW'")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 120, "refId": count })), &admin, StatusCode::OK).await;
    let variances = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/adjustments?lotId={}", lines[1].0)), &picker, StatusCode::OK).await;
    let v = &variances[0];
    assert_eq!((v["reasonCode"].as_str(), v["qtyDelta"].as_i64(), v["status"].as_str(), v["refType"].as_str(), v["refId"].as_i64()), (Some("COUNT_VARIANCE"), Some(-4), Some("POSTED"), Some("CYCLE_COUNT"), Some(count)));
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE txn_type = 'COUNT' AND reason_code = 'COUNT_VARIANCE' AND lot_id = {}", lines[1].0)).await, 1);

    // Disposing of an expired lot is an EXPIRED adjustment of the whole lot.
    let expiring = lot_on(&state, "DEMO-S-0002").await;
    let on_hand = scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {expiring}")).await;
    let ex = crate::exceptions::ExceptionDto::new("Lot expired".into(), 1, crate::exceptions::ExceptionLevel::Error, crate::exceptions::ExceptionCode::LotExpiry, expiring);
    crate::exceptions::add_unique_exception(ex, &state).await.unwrap();
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 1 AND ref_id = {expiring} AND status = 'NEW'")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 10, "refId": expiring })), &admin, StatusCode::OK).await;
    let disposed = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/adjustments?lotId={expiring}&status=POSTED")), &picker, StatusCode::OK).await;
    assert_eq!((disposed[0]["reasonCode"].as_str(), disposed[0]["qtyDelta"].as_i64(), disposed[0]["qtyAfter"].as_i64()), (Some("EXPIRED"), Some(-on_hand), Some(0)));
    ledger_balanced(&state).await;

    // A requested one too, then the report by reason.
    call(&app, adjust(lines[0].0, 2, "FOUND"), &picker, StatusCode::OK).await;
    let today = chrono::Utc::now().date_naive();
    let report_uri = format!("/api/reports/adjustments?warehouseId=1&startDate={}&endDate={today}", today - chrono::Duration::days(1));
    call(&app, test::TestRequest::get().uri(&report_uri), &picker, StatusCode::FORBIDDEN).await;
    let report = call(&app, test::TestRequest::get().uri(&report_uri), &admin, StatusCode::OK).await;
    let by_reason = |r: &str| report.as_array().unwrap().iter().filter(|row| row["reasonCode"] == r).map(|row| row["netUnits"].as_i64().unwrap()).sum::<i64>();
    assert_eq!((by_reason("COUNT_VARIANCE"), by_reason("EXPIRED"), by_reason("FOUND")), (-4, -on_hand, 2));
    let found = report.as_array().unwrap().iter().find(|row| row["reasonCode"] == "FOUND").unwrap();
    assert_eq!((found["unitsIn"].as_i64(), found["netValue"].as_f64()), (Some(2), Some(49.0)));
    let csv = test::call_service(&app, test::TestRequest::get().uri(&format!("{report_uri}&format=csv")).insert_header(bearer(&admin)).to_request()).await;
    assert_eq!(csv.status(), StatusCode::OK);
    let text = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(text.starts_with("reason,sku,item,user,adjustments,units_in,units_out,net_units,net_value\n"), "{text}");
    assert_eq!(text.lines().count(), report.as_array().unwrap().len() + 1);

    // Reasons: admins add them; one that needs approval makes even 1 unit wait. The count and
    // disposal reasons can't be retired.
    let reasons = call(&app, test::TestRequest::get().uri("/api/adjustment-reasons"), &picker, StatusCode::OK).await;
    assert_eq!(reasons.as_array().unwrap().len(), 8);
    let spoiled = json!({ "code": "x", "description": "Spoiled in storage", "direction": "OUT", "requiresApproval": true });
    call(&app, test::TestRequest::put().uri("/api/adjustment-reasons/SPOILED").set_json(&spoiled), &picker, StatusCode::FORBIDDEN).await;
    let saved = call(&app, test::TestRequest::put().uri("/api/adjustment-reasons/spoiled").set_json(&spoiled), &admin, StatusCode::OK).await;
    assert_eq!((saved["code"].as_str(), saved["active"].as_bool()), (Some("SPOILED"), Some(true)));
    let waits = call(&app, adjust(lines[0].0, -1, "SPOILED"), &picker, StatusCode::OK).await;
    assert_eq!(waits["status"], "PENDING_APPROVAL");
    let retire = json!({ "code": "x", "description": "Count", "direction": "BOTH", "active": false });
    call(&app, test::TestRequest::put().uri("/api/adjustment-reasons/COUNT_VARIANCE").set_json(retire), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({ "name": "adjustment_approval_value", "value": "lots" })), &admin, StatusCode::BAD_REQUEST).await;
}
