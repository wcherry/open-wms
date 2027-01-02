//! Group B step B8: serial number tracking (agent_docs/design.md §16.8).
//!
//! Demo data: DEMO-RECV-1 brings DEMO-R-0002 with 30 blueberries (1000-1002-01, made FULL here);
//! strawberries (made OUTBOUND) are stored on DEMO-S-0001/2; DEMO-SHIP-1 ships from warehouse 1.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::moves::{cooler, ledger_ok, lot_on};
use super::packing::{call, scalar, STRAWBERRIES};

const BLUEBERRIES: &str = "1000-1002-01";

fn track(sku: &str, mode: &str) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/items/{sku}/serial-tracking")).set_json(json!({ "serialTracking": mode }))
}

fn register(lot: i64, serials: Vec<String>) -> test::TestRequest {
    test::TestRequest::post().uri("/api/serials").set_json(json!({ "lotId": lot, "serials": serials }))
}

fn units(prefix: &str, from: usize, to: usize) -> Vec<String> {
    (from..=to).map(|i| format!("{prefix}-{i:03}")).collect()
}

/// An order for `qty` of `sku` planned alone onto DEMO-SHIP-1 and allocated; the load and its picks.
async fn order_picks<S, B>(state: &crate::common::AppState, app: &S, admin: &str, sku: &str, qty: i64) -> (i64, Vec<Value>)
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();
    let order = json!({ "warehouseId": 1, "orderNumber": "SER-1", "shipToName": "Fresh Mart", "lines": [{ "sku": sku, "qty": qty }] });
    let id = call(app, test::TestRequest::post().uri("/api/orders").set_json(order), admin, StatusCode::OK).await["id"].as_i64().unwrap();
    let line = scalar(state, &format!("SELECT id FROM order_lines WHERE order_id = {id}")).await;
    call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "lines": [{ "orderLineId": line, "qty": qty }] })), admin, StatusCode::OK).await;
    let allocation = call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), admin, StatusCode::OK).await;
    (load, allocation["picks"].as_array().unwrap().clone())
}

#[actix_web::test]
async fn full_tracking_follows_each_unit_from_receipt_to_the_customer() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    call(&app, track(BLUEBERRIES, "FULL"), &picker, StatusCode::FORBIDDEN).await;
    call(&app, track(BLUEBERRIES, "SOMETIMES"), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, track(BLUEBERRIES, "FULL"), &admin, StatusCode::NO_CONTENT).await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0002'").await;
    let lot = lot_on(&state, "DEMO-R-0002").await;
    let receive = || test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}"));

    // Receiving needs one serial per unit.
    let missing = call(&app, receive(), &picker, StatusCode::BAD_REQUEST).await;
    assert!(missing["message"].as_str().unwrap().contains("needs 30 serials"), "{missing}");
    call(&app, register(lot, units("B", 1, 31)), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, register(lot, vec!["B-001".into(), " B-001".into()]), &picker, StatusCode::BAD_REQUEST).await;
    let done = call(&app, register(lot, units("B", 1, 30)), &picker, StatusCode::OK).await;
    assert_eq!(done["registered"], 30);
    call(&app, register(lot, vec!["B-031".into()]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, receive(), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM serials WHERE lot_id = {lot} AND status = 'IN_STOCK'")).await, 30);
    call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": "123-123-123" })), &picker, StatusCode::OK).await;

    // Picking names the units, and they must be in the lot picked.
    let (ship, picks) = order_picks(&state, &app, &admin, BLUEBERRIES, 3).await;
    assert_eq!(picks[0]["lotId"].as_i64(), Some(lot));
    let pick = picks[0]["id"].as_i64().unwrap();
    let confirm = |serials: Vec<&str>| test::TestRequest::put().uri(&format!("/api/loads/{ship}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-S", "serials": serials }));
    let none = call(&app, confirm(vec![]), &picker, StatusCode::BAD_REQUEST).await;
    assert!(none["message"].as_str().unwrap().contains("Scan the 3 serials"), "{none}");
    call(&app, confirm(vec!["B-001", "B-002", "NOPE"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, confirm(vec!["B-001", "B-002", "B-003", "B-004"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, confirm(vec!["B-001", "B-002", "B-003"]), &picker, StatusCode::OK).await;

    // Moving part of the lot names the units too.
    cooler(&state, "COOL-S", 2).await;
    let part = |serials: Vec<String>| test::TestRequest::post().uri("/api/inventory/moves").set_json(json!({ "lotId": lot, "qty": 2, "toStorageScanCode": "COOL-S", "serials": serials }));
    let unnamed = call(&app, part(vec![]), &picker, StatusCode::BAD_REQUEST).await;
    assert!(unnamed["message"].as_str().unwrap().contains("Scan the 2 serials"), "{unnamed}");
    call(&app, part(vec!["B-001".into(), "B-010".into()]), &picker, StatusCode::BAD_REQUEST).await; // B-001 is picked
    let moved = call(&app, part(vec!["B-010".into(), "B-011".into()]), &picker, StatusCode::OK).await;
    let new_lot = moved["lots"][0]["lotId"].as_i64().unwrap();
    let in_new = call(&app, test::TestRequest::get().uri(&format!("/api/serials?lotId={new_lot}")), &picker, StatusCode::OK).await;
    assert_eq!(in_new.as_array().unwrap().iter().map(|s| s["serial"].as_str().unwrap()).collect::<Vec<_>>(), vec!["B-010", "B-011"]);

    // Shipped: the lookup names the customer.
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{ship}/status")).set_json(json!({ "status": "COMPLETED" })), &admin, StatusCode::OK).await;
    let found = call(&app, test::TestRequest::get().uri(&format!("/api/serials/{BLUEBERRIES}/B-002")), &picker, StatusCode::OK).await;
    assert_eq!((found["serial"]["status"].as_str(), found["serial"]["orderNumber"].as_str(), found["serial"]["customer"].as_str()), (Some("SHIPPED"), Some("SER-1"), Some("Fresh Mart")));
    let events: Vec<&str> = found["events"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap()).collect();
    assert_eq!(events, vec!["REGISTERED", "RECEIVED", "PICKED", "SHIPPED"]);
    call(&app, test::TestRequest::get().uri(&format!("/api/serials/{BLUEBERRIES}/B-999")), &picker, StatusCode::NOT_FOUND).await;

    // A serial count of the lot: two not scanned, one that isn't there.
    let mut scanned = units("B", 4, 30);
    scanned.retain(|s| s != "B-010" && s != "B-011" && s != "B-020" && s != "B-021");
    scanned.push("B-001".into());
    let counted = call(&app, test::TestRequest::post().uri("/api/serials/count").set_json(json!({ "lotId": lot, "serials": scanned })), &picker, StatusCode::OK).await;
    assert_eq!((counted["expected"].as_i64(), counted["missing"].clone(), counted["unexpected"].clone()), (Some(25), json!(["B-020", "B-021"]), json!(["B-001"])));
    ledger_ok(&state).await;
}

#[actix_web::test]
async fn outbound_serials_are_captured_when_picked_and_untracked_items_need_none() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;

    // Not tracked: a serial given is refused; none needed.
    let (ship, picks) = order_picks(&state, &app, &admin, STRAWBERRIES, 4).await;
    let pick = picks[0]["id"].as_i64().unwrap();
    let confirm = |serials: Vec<&str>| test::TestRequest::put().uri(&format!("/api/loads/{ship}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-S", "serials": serials }));
    call(&app, confirm(vec!["X-1"]), &picker, StatusCode::BAD_REQUEST).await;

    // OUTBOUND: captured at the pick, one per unit.
    call(&app, track(STRAWBERRIES, "OUTBOUND"), &admin, StatusCode::NO_CONTENT).await;
    call(&app, confirm(vec!["S-1", "S-2"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, confirm(vec!["S-1", "S-2", "S-3", "S-4"]), &picker, StatusCode::OK).await;
    let listed = call(&app, test::TestRequest::get().uri(&format!("/api/serials?sku={STRAWBERRIES}&status=PICKED")), &picker, StatusCode::OK).await;
    assert_eq!(listed.as_array().unwrap().len(), 4);
    assert_eq!(listed[0]["orderNumber"], "SER-1");
    ledger_ok(&state).await;
}

/// KI-85: a unit adjusted out takes its serial with it.
#[actix_web::test]
async fn adjusted_units_take_their_serials_out_of_stock_and_back() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    sqlx::query("UPDATE users SET role = 'supervisor' WHERE id = 6").execute(&state.pool).await.unwrap();
    let supervisor = login(&app, "hware").await;
    let lot = lot_on(&state, "DEMO-S-0001").await;
    sqlx::query("UPDATE lots SET item_qty = 10 WHERE id = ?").bind(lot).execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE items SET unit_cost = 1 WHERE sku = ?").bind(STRAWBERRIES).execute(&state.pool).await.unwrap();
    let adjust = |delta: i64, reason: &str, serials: &[&str]| {
        test::TestRequest::post().uri("/api/inventory/adjustments").set_json(json!({ "lotId": lot, "qtyDelta": delta, "reasonCode": reason, "serials": serials }))
    };
    let in_stock = || scalar(&state, "SELECT COUNT(*) FROM serials WHERE status = 'IN_STOCK'");
    let status = |serial: &str| {
        let (sql, pool) = (format!("SELECT status FROM serials WHERE serial = '{serial}'"), state.pool.clone());
        async move { sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(sql)).fetch_one(&pool).await.unwrap() }
    };

    // Not tracked: adding units takes no serials.
    call(&app, adjust(1, "FOUND", &["A-1"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, track(STRAWBERRIES, "FULL"), &admin, StatusCode::NO_CONTENT).await;

    // Units without a serial yet can go without naming any.
    call(&app, register(lot, units("A", 1, 8)), &picker, StatusCode::OK).await;
    call(&app, adjust(-1, "LOST", &[]), &picker, StatusCode::OK).await;
    call(&app, register(lot, vec!["A-009".into()]), &picker, StatusCode::OK).await;
    assert_eq!(in_stock().await, 9);

    // Part of the lot: one serial per unit, in this lot.
    let unnamed = call(&app, adjust(-2, "LOST", &[]), &picker, StatusCode::BAD_REQUEST).await;
    assert!(unnamed["message"].as_str().unwrap().contains("Scan the 2 serials"), "{unnamed}");
    call(&app, adjust(-2, "LOST", &["A-001"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, adjust(-2, "LOST", &["A-001", "NOPE"]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, adjust(-2, "LOST", &["A-001", "A-002", "A-003"]), &picker, StatusCode::BAD_REQUEST).await;
    assert_eq!(scalar(&state, &format!("SELECT item_qty FROM lots WHERE id = {lot}")).await, 9, "a refused adjustment changes nothing");
    let lost = call(&app, adjust(-2, "LOST", &["A-001", "A-002"]), &picker, StatusCode::OK).await;
    assert_eq!(lost["serials"], json!(["A-001", "A-002"]));
    assert_eq!((status("A-001").await.as_str(), in_stock().await), ("SCRAPPED", 7));
    let found = call(&app, test::TestRequest::get().uri(&format!("/api/serials/{STRAWBERRIES}/A-001")), &picker, StatusCode::OK).await;
    let last = found["events"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((last["event"].as_str(), last["refType"].as_str(), last["refId"].as_i64()), (Some("REMOVED"), Some("ADJUSTMENT"), lost["id"].as_i64()));

    // Found again, with a new one. One in stock already can't be added.
    call(&app, adjust(1, "FOUND", &[]), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, adjust(1, "FOUND", &["A-005"]), &picker, StatusCode::CONFLICT).await;
    call(&app, adjust(2, "FOUND", &["A-001", "A-100"]), &picker, StatusCode::OK).await;
    assert_eq!((status("A-001").await.as_str(), status("A-100").await.as_str(), in_stock().await), ("IN_STOCK", "IN_STOCK", 9));

    // Waiting for approval, the serials are checked but stay in stock until it is approved.
    sqlx::query("UPDATE adjustment_reasons SET requires_approval = true WHERE code = 'DAMAGED'").execute(&state.pool).await.unwrap();
    call(&app, adjust(-1, "DAMAGED", &[]), &picker, StatusCode::BAD_REQUEST).await;
    let waiting = call(&app, adjust(-1, "DAMAGED", &["A-100"]), &picker, StatusCode::OK).await;
    assert_eq!((waiting["status"].as_str(), waiting["serials"].clone(), in_stock().await), (Some("PENDING_APPROVAL"), json!(["A-100"]), 9));
    call(&app, test::TestRequest::put().uri(&format!("/api/inventory/adjustments/{}/approve", waiting["id"])).set_json(json!({})), &supervisor, StatusCode::OK).await;
    assert_eq!((status("A-100").await.as_str(), in_stock().await), ("SCRAPPED", 8));

    // The whole lot takes all its serials without naming them.
    let all = call(&app, adjust(-8, "LOST", &[]), &picker, StatusCode::OK).await;
    assert_eq!((all["serials"].as_array().unwrap().len(), in_stock().await), (8, 0));
}

/// KI-85: a lot counted at none or disposed of leaves no serials in stock.
#[actix_web::test]
async fn a_lot_written_off_by_a_count_takes_its_serials() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, track(STRAWBERRIES, "FULL"), &admin, StatusCode::NO_CONTENT).await;
    let lot = lot_on(&state, "DEMO-S-0001").await;
    call(&app, register(lot, units("A", 1, 50)), &admin, StatusCode::OK).await;
    let mut conn = state.pool.acquire().await.unwrap();
    let posted = |delta: i64| (lot, None, 50, delta, "COUNT_VARIANCE", "CYCLE_COUNT", 1);
    for (delta, left) in [(-5, 50), (-50, 0)] {
        let (l, s, b, d, r, t, i) = posted(delta);
        crate::adjustments::service::record_posted(&mut conn, l, s, b, d, r, t, i, 1).await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM serials WHERE lot_id = ? AND status = 'IN_STOCK'").bind(lot).fetch_one(&mut *conn).await.unwrap();
        assert_eq!(n, left);
    }
    let gone: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM serials WHERE lot_id = ? AND status = 'SCRAPPED'").bind(lot).fetch_one(&mut *conn).await.unwrap();
    assert_eq!(gone, 50);
}

/// After a count finds a FULL lot short, adjusting names the units that stay in question.
#[actix_web::test]
async fn a_unit_a_count_missed_is_added_back_by_its_serial() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, track(STRAWBERRIES, "FULL"), &admin, StatusCode::NO_CONTENT).await;
    let lot = lot_on(&state, "DEMO-S-0001").await;
    sqlx::query("UPDATE lots SET item_qty = 10 WHERE id = ?").bind(lot).execute(&state.pool).await.unwrap();
    call(&app, register(lot, units("A", 1, 10)), &admin, StatusCode::OK).await;
    sqlx::query("UPDATE lots SET item_qty = 9 WHERE id = ?").bind(lot).execute(&state.pool).await.unwrap();
    let found = json!({ "lotId": lot, "qtyDelta": 1, "reasonCode": "FOUND", "serials": ["A-004"] });
    let add = || test::TestRequest::post().uri("/api/inventory/adjustments").set_json(found.clone());
    call(&app, add(), &admin, StatusCode::OK).await;
    call(&app, add(), &admin, StatusCode::CONFLICT).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM serials WHERE lot_id = {lot} AND status = 'IN_STOCK'")).await, 10);
}

/// KI-85: a count that is off says which units it found, so accepting it corrects their serials.
#[actix_web::test]
async fn a_count_that_is_off_names_the_serials_found() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, track(STRAWBERRIES, "FULL"), &admin, StatusCode::NO_CONTENT).await;
    let lot = lot_on(&state, "DEMO-S-0001").await;
    let storage = scalar(&state, &format!("SELECT storage_id FROM lots WHERE id = {lot}")).await;
    sqlx::query("UPDATE lots SET item_qty = 10 WHERE id = ?").bind(lot).execute(&state.pool).await.unwrap();
    call(&app, register(lot, units("A", 1, 10)), &admin, StatusCode::OK).await;

    // Counts the lot as `qty` with these serials, everything else there as expected.
    let count = async |qty: i64, serials: Vec<String>, expect: StatusCode| {
        sqlx::query("UPDATE cycle_counts SET status = 'CANCELLED' WHERE status = 'PENDING'").execute(&state.pool).await.unwrap();
        let made = call(&app, test::TestRequest::post().uri("/api/cycle-counts").set_json(json!({ "warehouseId": 1, "storageIds": [storage] })), &admin, StatusCode::OK).await;
        let id = made["created"][0].as_i64().unwrap();
        let detail = call(&app, test::TestRequest::get().uri(&format!("/api/cycle-counts/{id}")), &admin, StatusCode::OK).await;
        let lines: Vec<Value> = detail["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| if l["lotId"] == lot { json!({ "lotId": lot, "countedQty": qty, "serials": serials }) } else { json!({ "lotId": l["lotId"], "countedQty": l["expectedQty"] }) })
            .collect();
        (id, call(&app, test::TestRequest::put().uri(&format!("/api/cycle-counts/{id}")).set_json(json!({ "lines": lines })), &admin, expect).await)
    };
    let accept = async |id: i64| {
        let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 12 AND ref_id = {id}")).await;
        call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 120, "refId": id })), &admin, StatusCode::OK).await;
    };
    let in_stock = || scalar(&state, "SELECT COUNT(*) FROM serials WHERE status = 'IN_STOCK'");
    let status = |serial: &'static str| scalar(&state, Box::leak(format!("SELECT COUNT(*) FROM serials WHERE serial = '{serial}' AND status = 'IN_STOCK'").into_boxed_str()));

    // A count that matches needs none; one that is off does.
    count(10, vec![], StatusCode::OK).await;
    let (_, refused) = count(8, vec![], StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("scan the serials of the 8 units found"), "{refused}");
    count(8, units("A", 1, 7), StatusCode::BAD_REQUEST).await;
    count(8, units("A", 1, 9), StatusCode::BAD_REQUEST).await;
    count(8, [units("A", 1, 7), vec!["NOPE".into()]].concat(), StatusCode::BAD_REQUEST).await;

    // Short: the two not found leave stock once the count is accepted.
    let (id, counted) = count(8, units("A", 3, 10), StatusCode::OK).await;
    let line = counted["lines"].as_array().unwrap().iter().find(|l| l["lotId"] == lot).unwrap().clone();
    assert_eq!((line["serialTracking"].as_str(), line["serialsOnHand"].as_i64(), line["serials"].as_array().map(Vec::len)), (Some("FULL"), Some(10), Some(8)));
    assert_eq!(in_stock().await, 10);
    accept(id).await;
    assert_eq!((in_stock().await, status("A-001").await, status("A-002").await), (8, 0, 0));
    let listed = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/adjustments?lotId={lot}")), &admin, StatusCode::OK).await;
    assert_eq!((listed[0]["reasonCode"].as_str(), listed[0]["serials"].clone()), (Some("COUNT_VARIANCE"), json!(["A-001", "A-002"])));

    // Over: one found again and a new one.
    count(10, units("A", 3, 10), StatusCode::BAD_REQUEST).await;
    let (id, _) = count(10, [units("A", 2, 10), vec!["A-050".into()]].concat(), StatusCode::OK).await;
    accept(id).await;
    assert_eq!((in_stock().await, status("A-002").await, status("A-050").await), (10, 1, 1));

    // A lot left with stale serials by an older count sorts them all out.
    sqlx::query("UPDATE lots SET item_qty = 9 WHERE id = ?").bind(lot).execute(&state.pool).await.unwrap();
    let (id, _) = count(8, units("A", 3, 10), StatusCode::OK).await;
    accept(id).await;
    assert_eq!(in_stock().await, 8);

    // Units that have no serial yet can be the missing ones.
    sqlx::query("UPDATE lots SET item_qty = 12 WHERE id = ?").bind(lot).execute(&state.pool).await.unwrap();
    let (id, _) = count(9, vec![], StatusCode::OK).await;
    accept(id).await;
    assert_eq!(in_stock().await, 8);

    // None found: nothing to scan.
    let (id, _) = count(0, vec![], StatusCode::OK).await;
    accept(id).await;
    assert_eq!(in_stock().await, 0);
}
