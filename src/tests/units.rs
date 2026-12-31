//! Group B step B5: units of measure (agent_docs/design.md §16.2). Quantities are stored in the
//! item's base unit and converted from any of its units, or from a GTIN, at the API edge.
//!
//! Demo data: strawberries (1000-1000-01, `default_uom` Case, so base unit CS) are stored in
//! Fresh Veggies in warehouse 1: 60 (DEMO-S-0002) and 50 (DEMO-S-0001), and inbound on DEMO-RECV-1.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

const STRAWBERRIES: &str = "1000-1000-01";
const LARGE: &str = "1000-1000-02";
/// A valid GTIN-14 (a pallet of strawberries in these tests).
const PALLET_GTIN: &str = "10036000291459";
/// A valid UPC-A (a single punnet).
const PUNNET_GTIN: &str = "036000291452";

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

fn put_units(sku: &str, units: Value) -> test::TestRequest {
    test::TestRequest::put().uri(&format!("/api/items/{sku}/uoms")).set_json(units)
}

/// Strawberries: CS (base) and PL = 48 CS with a GTIN.
fn with_pallets() -> Value {
    json!([
        { "uomCode": "CS", "name": "Case", "qtyInBase": 1, "isBase": true },
        { "uomCode": "pl", "name": "Pallet", "qtyInBase": 48, "gtin": PALLET_GTIN, "isReceivingDefault": true },
    ])
}

#[actix_web::test]
async fn every_item_has_a_base_unit_from_its_default_uom() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM items WHERE id NOT IN (SELECT item_id FROM item_uoms WHERE is_base AND active)").await, 0);
    let units = call(&app, test::TestRequest::get().uri(&format!("/api/items/{STRAWBERRIES}/uoms")), &user, StatusCode::OK).await;
    assert_eq!(units, json!([{
        "id": units[0]["id"], "sku": STRAWBERRIES, "uomCode": "CS", "name": "Case", "qtyInBase": 1, "isBase": true, "gtin": null,
        "weight": null, "height": null, "width": null, "depth": null, "isReceivingDefault": true, "isPickingDefault": true,
    }]));
    call(&app, test::TestRequest::get().uri("/api/items/NOPE/uoms"), &user, StatusCode::NOT_FOUND).await;
    let mut conn = state.pool.acquire().await.unwrap();
    assert_eq!(crate::inventory::uom::ensure_base_units(&mut conn).await.unwrap(), 0, "a second run adds nothing");
}

#[actix_web::test]
async fn units_are_edited_and_checked() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    call(&app, put_units(STRAWBERRIES, with_pallets()), &user, StatusCode::FORBIDDEN).await;
    let units = call(&app, put_units(STRAWBERRIES, with_pallets()), &admin, StatusCode::OK).await;
    let codes: Vec<(&str, i64, bool)> = units.as_array().unwrap().iter().map(|u| (u["uomCode"].as_str().unwrap(), u["qtyInBase"].as_i64().unwrap(), u["isReceivingDefault"].as_bool().unwrap())).collect();
    assert_eq!(codes, vec![("PL", 48, true), ("CS", 1, false)], "largest first; codes in upper case; one receiving default");
    assert_eq!(units[1]["isPickingDefault"], true, "the base unit is the picking default when none is chosen");

    let found = call(&app, test::TestRequest::get().uri(&format!("/api/gtin/{PALLET_GTIN}")), &user, StatusCode::OK).await;
    assert_eq!((found["sku"].as_str(), found["uomCode"].as_str(), found["qtyInBase"].as_i64()), (Some(STRAWBERRIES), Some("PL"), Some(48)));
    call(&app, test::TestRequest::get().uri(&format!("/api/gtin/{PUNNET_GTIN}")), &user, StatusCode::NOT_FOUND).await;

    let bad = [
        (json!([{ "uomCode": "PL", "qtyInBase": 48 }]), "base unit"),
        (json!([{ "uomCode": "CS", "qtyInBase": 2, "isBase": true }]), "holds exactly 1"),
        (json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true }, { "uomCode": "BX", "qtyInBase": 1 }]), "at least 2"),
        (json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true }, { "uomCode": "cs", "qtyInBase": 6 }]), "listed twice"),
        (json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true, "gtin": "10036000291458" }]), "valid GTIN"),
        (json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true, "weight": -1 }]), "negative"),
    ];
    for (body, message) in bad {
        let resp = call(&app, put_units(STRAWBERRIES, body), &admin, StatusCode::BAD_REQUEST).await;
        assert!(resp["message"].as_str().unwrap().contains(message), "{resp}");
    }
    // A GTIN belongs to one item; strawberries are stocked in cases, so their base stays CS.
    let taken = json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true, "gtin": PALLET_GTIN }]);
    let resp = call(&app, put_units(LARGE, taken), &admin, StatusCode::CONFLICT).await;
    assert!(resp["message"].as_str().unwrap().contains(STRAWBERRIES), "{resp}");
    let rebase = json!([{ "uomCode": "EA", "qtyInBase": 1, "isBase": true }, { "uomCode": "CS", "qtyInBase": 12 }]);
    let resp = call(&app, put_units(STRAWBERRIES, rebase), &admin, StatusCode::CONFLICT).await;
    assert!(resp["message"].as_str().unwrap().contains("has stock"), "{resp}");
    call(&app, put_units("NOPE", with_pallets()), &admin, StatusCode::NOT_FOUND).await;

    // Leaving a unit out retires it, and its GTIN is free again.
    call(&app, put_units(STRAWBERRIES, json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true }])), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::get().uri(&format!("/api/gtin/{PALLET_GTIN}")), &user, StatusCode::NOT_FOUND).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM item_uoms WHERE uom_code = 'PL' AND NOT active").await, 1);
}

#[actix_web::test]
async fn loads_and_asns_take_any_unit_or_a_gtin() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, put_units(STRAWBERRIES, with_pallets()), &admin, StatusCode::OK).await;
    let create = |body: Value, expected| call(&app, test::TestRequest::post().uri("/api/loads").set_json(body), &admin, expected);
    let load = |kind: &str, reference: &str| json!({ "type": kind, "warehouseId": 1, "referenceNumber": reference, "expectedDelivery": "2031-05-01T08:00:00Z" });

    // Shipping lines: 2 pallets (96 cases); a scanned pallet GTIN in the SKU field (48); cases (5).
    let ship = create(json!({ "load": load("SHIPPING", "U-SHIP"), "lines": [
        { "sku": STRAWBERRIES, "qty": 2, "uom": "pl" },
        { "sku": PALLET_GTIN, "qty": 1 },
        { "sku": LARGE, "qty": 5 },
    ] }), StatusCode::OK).await;
    let lines = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{}/lines", ship["id"])), &admin, StatusCode::OK).await;
    let saved: Vec<(&str, i64)> = lines.as_array().unwrap().iter().map(|l| (l["sku"].as_str().unwrap(), l["qty"].as_i64().unwrap())).collect();
    assert_eq!(saved, vec![(STRAWBERRIES, 96), (STRAWBERRIES, 48), (LARGE, 5)]);

    // A receiving lot by GTIN alone.
    create(json!({ "load": load("RECEIVING", "U-RECV"), "pallets": [{ "scanCode": "U-P1", "lots": [{ "gtin": PALLET_GTIN, "itemQty": 1 }] }] }), StatusCode::OK).await;
    let (sku, qty): (String, i64) = sqlx::query_as("SELECT l.sku, l.item_qty FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = 'U-P1'")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!((sku.as_str(), qty), (STRAWBERRIES, 48));

    let bad = [
        (json!([{ "sku": STRAWBERRIES, "qty": 1, "uom": "BOX" }]), "has no unit BOX (its units: PL, CS)"),
        (json!([{ "sku": LARGE, "qty": 1, "gtin": PALLET_GTIN }]), "not 1000-1000-02"),
        (json!([{ "sku": STRAWBERRIES, "qty": 1, "gtin": PALLET_GTIN, "uom": "CS" }]), "not a CS"),
        (json!([{ "sku": "", "qty": 1, "gtin": PUNNET_GTIN }]), "No item has the GTIN"),
        (json!([{ "sku": "NOPE", "qty": 1, "uom": "CS" }]), "Unknown SKU"),
        (json!([{ "sku": STRAWBERRIES, "qty": 0, "uom": "PL" }]), "above 0"),
    ];
    for (lines, message) in bad {
        let resp = create(json!({ "load": load("SHIPPING", "U-BAD"), "lines": lines }), StatusCode::BAD_REQUEST).await;
        assert!(resp["message"].as_str().unwrap().contains(message), "{resp}");
    }

    // An ASN line by GTIN and unit.
    let asn = json!({ "asnNumber": "U-ASN", "warehouseId": 1, "expectedDelivery": "2031-05-02T08:00:00Z", "pallets": [
        { "sscc": "U-SSCC-1", "lines": [{ "gtin": PALLET_GTIN, "qty": 2, "uom": "PL", "lot": "B-77" }, { "sku": LARGE, "qty": 3 }] },
    ] });
    call(&app, test::TestRequest::post().uri("/api/loads/asn").set_json(asn), &admin, StatusCode::OK).await;
    let lots: Vec<(String, i64)> = sqlx::query_as("SELECT l.sku, l.item_qty FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = 'U-SSCC-1' ORDER BY l.id")
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert_eq!(lots, vec![(STRAWBERRIES.to_string(), 96), (LARGE.to_string(), 3)]);
}

#[actix_web::test]
async fn counts_take_a_unit_and_inventory_shows_quantities_in_units() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let units = json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true }, { "uomCode": "PL", "qtyInBase": 48 }]);
    call(&app, put_units(STRAWBERRIES, units), &admin, StatusCode::OK).await;

    // 60 + 50 stored and 40 inbound: 150 cases = 3 PL + 6 CS.
    let inventory = call(&app, test::TestRequest::get().uri("/api/inventory?warehouseId=1"), &user, StatusCode::OK).await;
    let row = inventory.as_array().unwrap().iter().find(|i| i["sku"] == STRAWBERRIES).unwrap().clone();
    assert_eq!(row["qtyDisplay"], crate::inventory::uom::display(
        &crate::inventory::uom::units_for(&mut state.pool.acquire().await.unwrap(), STRAWBERRIES).await.unwrap(),
        row["itemQty"].as_i64().unwrap(),
    ));
    let lots = call(&app, test::TestRequest::get().uri(&format!("/api/inventory/{STRAWBERRIES}/lots")), &user, StatusCode::OK).await;
    let sixty = lots.as_array().unwrap().iter().find(|l| l["itemQty"] == 60).unwrap();
    assert_eq!(sixty["qtyDisplay"], "1 PL + 12 CS");

    // The 60-case lot counted as 1 pallet: a variance of 12.
    let pending = call(&app, test::TestRequest::get().uri("/api/cycle-counts?warehouseId=1&status=PENDING"), &user, StatusCode::OK).await;
    let id = pending.as_array().unwrap().iter().find(|c| c["storageName"] == "Fresh Veggies").unwrap()["id"].as_i64().unwrap();
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/cycle-counts/{id}")), &user, StatusCode::OK).await;
    let lines: Vec<Value> = detail["lines"].as_array().unwrap().iter().map(|l| {
        if l["expectedQty"] == 60 { json!({ "lotId": l["lotId"], "countedQty": 1, "uom": "PL" }) } else { json!({ "lotId": l["lotId"], "countedQty": l["expectedQty"] }) }
    }).collect();
    let bad: Vec<Value> = lines.iter().map(|l| { let mut l = l.clone(); if l["uom"] == "PL" { l["uom"] = json!("BOX"); } l }).collect();
    call(&app, test::TestRequest::put().uri(&format!("/api/cycle-counts/{id}")).set_json(json!({ "lines": bad })), &user, StatusCode::BAD_REQUEST).await;
    let done = call(&app, test::TestRequest::put().uri(&format!("/api/cycle-counts/{id}")).set_json(json!({ "lines": lines })), &user, StatusCode::OK).await;
    assert_eq!(done["variances"], 1);
    assert_eq!(scalar(&state, &format!("SELECT counted_qty FROM cycle_count_lines WHERE cycle_count_id = {id} AND expected_qty = 60")).await, 48);
}

#[actix_web::test]
async fn item_sync_adds_units_and_keeps_the_others() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let sync = |body: Value, expected| call(&app, test::TestRequest::patch().uri("/api/items").set_json(body), &admin, expected);

    // A new item without units gets EA; one with units gets them.
    sync(json!([
        { "sku": "NEW-1", "name": "Napkins" },
        { "sku": "NEW-2", "name": "Cups", "defaultUom": "Each", "uoms": [{ "uomCode": "CS", "qtyInBase": 50, "gtin": PUNNET_GTIN }] },
    ]), StatusCode::OK).await;
    let units = call(&app, test::TestRequest::get().uri("/api/items/NEW-1/uoms"), &user, StatusCode::OK).await;
    assert_eq!((units[0]["uomCode"].as_str(), units[0]["isBase"].as_bool()), (Some("EA"), Some(true)));
    let units = call(&app, test::TestRequest::get().uri("/api/items/NEW-2/uoms"), &user, StatusCode::OK).await;
    let codes: Vec<&str> = units.as_array().unwrap().iter().map(|u| u["uomCode"].as_str().unwrap()).collect();
    assert_eq!(codes, ["CS", "EA"]);

    // Sending one unit again updates it and keeps the base.
    sync(json!([{ "sku": "NEW-2", "name": "Cups", "uoms": [{ "uomCode": "CS", "qtyInBase": 24 }] }]), StatusCode::OK).await;
    let units = call(&app, test::TestRequest::get().uri("/api/items/NEW-2/uoms"), &user, StatusCode::OK).await;
    assert_eq!((units[0]["qtyInBase"].as_i64(), units.as_array().unwrap().len()), (Some(24), 2));
    // A bad unit refuses the whole sync.
    let resp = sync(json!([{ "sku": "NEW-3", "name": "Plates", "uoms": [{ "uomCode": "CS", "qtyInBase": 1 }] }]), StatusCode::BAD_REQUEST).await;
    assert!(resp["message"].as_str().unwrap().contains("at least 2"), "{resp}");
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM items WHERE sku = 'NEW-3'").await, 0);

    // POST /items gives a base unit too.
    call(&app, test::TestRequest::post().uri("/api/items").set_json(json!({ "sku": "NEW-4", "name": "Forks", "defaultUom": "box" })), &admin, StatusCode::OK).await;
    let units = call(&app, test::TestRequest::get().uri("/api/items/NEW-4/uoms"), &user, StatusCode::OK).await;
    assert_eq!((units[0]["uomCode"].as_str(), units[0]["name"].as_str()), (Some("BX"), Some("box")));
    // Refused with a reason, not a 500 (KI-119's form shows it)
    let post = |body: Value| test::TestRequest::post().uri("/api/items").set_json(body);
    let taken = call(&app, post(json!({ "sku": " NEW-4 ", "name": "Spoons" })), &admin, StatusCode::CONFLICT).await;
    assert!(taken["message"].as_str().unwrap().contains("already an item"), "{taken}");
    for bad in [json!({ "sku": " ", "name": "x" }), json!({ "sku": "NEW-5", "name": "" }), json!({ "sku": "NEW-5", "name": "x", "unitCost": -1 }),
        json!({ "sku": "NEW-5", "name": "x", "tempertureMin": 40, "tempertureMax": 32 })] {
        call(&app, post(bad), &admin, StatusCode::BAD_REQUEST).await;
    }
    call(&app, post(json!({ "sku": "NEW-5", "name": "x" })), &user, StatusCode::FORBIDDEN).await;
}
