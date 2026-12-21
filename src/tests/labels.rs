//! Group D step D4: receiving labels on arrival (agent_docs/design.md §19.4).

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;
use crate::containers::service::{sscc, LPN_EXTENSION};

const PREFIX: &str = "0614141";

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

/// Warehouse 3 with its demo loads off, a company prefix, and strawberries in cases (their base
/// unit, a GTIN) and layers of 12 cases (another).
async fn setup(state: &AppState) {
    exec(state, "UPDATE loads SET active = false WHERE warehouse_id = 3").await;
    exec(state, &format!("INSERT INTO settings (warehouse_id, name, value) VALUES (0, 'gs1_company_prefix', '{PREFIX}') ON CONFLICT DO NOTHING")).await;
    exec(state, &format!("UPDATE settings SET value = '{PREFIX}' WHERE name = 'gs1_company_prefix' AND warehouse_id = 0")).await;
    let item = scalar(state, "SELECT id FROM items WHERE sku = '1000-1000-01'").await;
    exec(state, &format!("UPDATE item_uoms SET gtin = '00614141000012' WHERE item_id = {item} AND is_base AND active")).await;
    exec(state, &format!("INSERT INTO item_uoms (item_id, uom_code, qty_in_base, gtin) VALUES ({item}, 'LY', 12, '10614141000019')")).await;
}

/// A receiving load AT_DOCK in warehouse 3 with one pallet (code `code`) of `qty` strawberries.
async fn load(state: &AppState, reference: &str, code: &str, qty: i64) -> (i64, i64) {
    let id = exec(
        state,
        &format!(
            "INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery, dock_id, created_by, updated_by)
             VALUES ('RECEIVING', 'AT_DOCK', 3, '{reference}', datetime('now'), 8, 1, 1)"
        ),
    )
    .await;
    let pallet = exec(state, &format!("INSERT INTO pallets (warehouse_id, load_id, scan_code) VALUES (3, {id}, '{code}')")).await;
    exec(
        state,
        &format!(
            "INSERT INTO lots (status, warehouse_id, sku, item_qty, scan_code, item_best_by_date, pallet_id)
             VALUES ('INCOMING', 3, '1000-1000-01', {qty}, 'LOT-{reference}', '2027-03-09 00:00:00', {pallet})"
        ),
    )
    .await;
    (id, pallet)
}

#[actix_web::test]
async fn a_pallet_without_a_barcode_is_labelled_and_received_in_one_pass() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let (id, pallet) = load(&state, "PO-L1", "", 48).await;
    let lpn = sscc(LPN_EXTENSION, PREFIX, pallet).unwrap();

    // The handheld lists it among the pallets still to receive at the docks
    let open = call(&app, test::TestRequest::get().uri("/api/mobile/receiving/open-pallets?warehouseId=3"), &admin, StatusCode::OK).await;
    let row = open.as_array().unwrap().iter().find(|l| l["loadId"] == id).cloned().unwrap_or_else(|| panic!("{open}"));
    assert_eq!(row["referenceNumber"], "PO-L1");
    assert_eq!(row["dockName"], "#1");
    assert_eq!(row["pallets"][0]["palletId"], pallet);
    assert!(row["pallets"][0]["scanCode"].is_null());
    assert_eq!(row["pallets"][0]["contents"], "48 × 1000-1000-01");

    // Labelled: its SSCC, and a GS1 label with 4 layers (02 + 37), the lot (10) and best-by (15)
    let label = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{id}/pallets/{pallet}/label")), &admin, StatusCode::OK).await;
    assert_eq!(label["lpn"], lpn.as_str());
    assert_eq!(label["sscc"], lpn.as_str());
    assert_eq!(label["message"], format!("Pallet labelled {lpn}"));
    assert!(label["replacedCode"].is_null());
    assert_eq!(label["format"], "GS1_128");
    assert_eq!((label["gtin"].as_str(), label["gtinAi"].as_str(), label["count"].as_i64()), (Some("10614141000019"), Some("02"), Some(4)));
    assert_eq!((label["sku"].as_str(), label["qty"].as_i64(), label["qtyDisplay"].as_str()), (Some("1000-1000-01"), Some(48), Some("4 LY")));
    assert_eq!(label["itemName"], "Strawberries 10lb");
    assert_eq!(label["lotCode"], "LOT-PO-L1");
    assert_eq!(label["loadReference"], "PO-L1");
    assert_eq!(label["warehouseName"], "San Jose");
    assert_eq!(label["barcodes"][0]["data"], "02106141410000191527030937" .to_string() + "4\u{1d}10LOT-PO-L1");
    assert_eq!(label["barcodes"][0]["text"], "(02) 10614141000019 (15) 270309 (37) 4 (10) LOT-PO-L1");
    assert_eq!(label["barcodes"][1]["data"], format!("00{lpn}"));
    assert_eq!(text(&state, &format!("SELECT scan_code FROM pallets WHERE id = {pallet}")).await, lpn);

    // It scans at once, also as the GS1 bar code reads, and is received
    let scanned = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/scan/00{lpn}")), &admin, StatusCode::OK).await;
    assert_eq!((scanned["id"].as_i64(), scanned["nextStep"].as_str()), (Some(pallet), Some("RECEIVE")), "{scanned}");
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{id}/scan/%5DC100{lpn}")), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{id}/receive/{pallet}")), &admin, StatusCode::OK).await;
    let open = call(&app, test::TestRequest::get().uri("/api/mobile/receiving/open-pallets?warehouseId=3"), &admin, StatusCode::OK).await;
    assert!(!open.as_array().unwrap().iter().any(|l| l["loadId"] == id), "received: nothing left to label");

    // Labelling again prints the same label; the ZPL is a 4×6 label
    let again = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{id}/pallets/{pallet}/label")).set_json(json!({"replace": true})), &admin, StatusCode::OK).await;
    assert_eq!(again["lpn"], lpn.as_str());
    assert_eq!(again["message"], format!("Label for pallet {lpn}"));
    let zpl = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/label?format=zpl")).insert_header(bearer(&admin)).to_request()).await;
    assert_eq!(zpl.status(), StatusCode::OK);
    let zpl = String::from_utf8(test::read_body(zpl).await.to_vec()).unwrap();
    assert!(zpl.starts_with("^XA") && zpl.contains(&format!("^FD(00){lpn}^FS")) && zpl.contains("^FD(02)10614141000019(15)270309(37)4(10)LOT-PO-L1^FS"), "{zpl}");

    // Not on this load: 404. A pallet without a code has no label yet: 400
    let (other, bare) = load(&state, "PO-L2", "", 10).await;
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{other}/pallets/{pallet}/label")), &admin, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{bare}/label")), &admin, StatusCode::BAD_REQUEST).await;
    // Another pallet holding the code: 409
    exec(&state, &format!("UPDATE pallets SET scan_code = '{}' WHERE id = {pallet}", sscc(LPN_EXTENSION, PREFIX, bare).unwrap())).await;
    let r = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{other}/pallets/{bare}/label")), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains(&format!("already on pallet {pallet}")), "{r}");
}

#[actix_web::test]
async fn relabelling_keeps_the_old_code_in_history_and_the_new_one_scans() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let (id, pallet) = load(&state, "PO-R1", "VEND-77", 7).await;
    let lpn = sscc(LPN_EXTENSION, PREFIX, pallet).unwrap();

    // Without replace: the vendor's code is reprinted as plain Code 128
    let same = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{id}/pallets/{pallet}/label")), &admin, StatusCode::OK).await;
    assert_eq!((same["lpn"].as_str(), same["format"].as_str()), (Some("VEND-77"), Some("CODE128")));
    assert_eq!(same["barcodes"], json!([{"data": "VEND-77", "text": "VEND-77", "gs1": false}]));
    assert!(same["sscc"].is_null());

    // Replaced: a new LPN; 7 cases is (02) of the case GTIN with a count of 7
    let new = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{id}/pallets/{pallet}/label")).set_json(json!({"replace": true})), &admin, StatusCode::OK).await;
    assert_eq!(new["lpn"], lpn.as_str());
    assert_eq!(new["replacedCode"], "VEND-77");
    assert_eq!(new["message"], format!("Pallet VEND-77 relabelled {lpn}"));
    assert_eq!((new["gtin"].as_str(), new["count"].as_i64()), (Some("00614141000012"), Some(7)));
    let history: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT scan_code FROM pallets_history WHERE id = {pallet} ORDER BY version_id")))
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert!(history.contains(&"VEND-77".to_string()) && history.last() == Some(&lpn), "{history:?}");
    // The old code no longer scans; the new one does
    call(&app, test::TestRequest::get().uri("/api/pallets/scan/VEND-77"), &admin, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::get().uri(&format!("/api/pallets/scan/{lpn}")), &admin, StatusCode::OK).await;

    // A pallet of 12 cases is one layer: the layer GTIN as (01), no count
    let (case_load, case_pallet) = load(&state, "PO-R2", "", 12).await;
    let one = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{case_load}/pallets/{case_pallet}/label")), &admin, StatusCode::OK).await;
    assert_eq!((one["gtinAi"].as_str(), one["count"].as_i64()), (Some("01"), None));
    assert!(one["barcodes"][0]["data"].as_str().unwrap().starts_with("0110614141000019"), "{one}");

    // The CODE128 format prints the LPN alone
    exec(&state, "INSERT INTO settings (warehouse_id, name, value) VALUES (3, 'receiving_label_format', 'CODE128')").await;
    let plain = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{pallet}/label")), &admin, StatusCode::OK).await;
    assert_eq!(plain["format"], "CODE128");
    assert_eq!(plain["barcodes"], json!([{"data": lpn, "text": lpn, "gs1": false}]));
}

#[actix_web::test]
async fn unexpected_stock_and_new_containers_get_the_same_label() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let (id, _) = load(&state, "PO-X1", "", 5).await;

    // An extra goes onto X-{load}-1; labelling it gives it an SSCC
    let extra = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{id}/extras")).set_json(json!({"sku": "1000-1000-01", "qty": 24, "lotCode": "EX-1"})), &admin, StatusCode::OK).await;
    let extra_pallet = extra["palletId"].as_i64().unwrap();
    let label = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{id}/pallets/{extra_pallet}/label")).set_json(json!({"replace": true})), &admin, StatusCode::OK).await;
    assert_eq!(label["lpn"], sscc(LPN_EXTENSION, PREFIX, extra_pallet).unwrap());
    assert_eq!(label["replacedCode"], extra["palletScanCode"]);
    assert_eq!((label["count"].as_i64(), label["lotCode"].as_str()), (Some(2), Some("EX-1")));

    // A new empty container: its LPN label, in the same template, with nothing on it yet
    let made = call(&app, test::TestRequest::post().uri("/api/containers").set_json(json!({"warehouseId": 3, "containerType": "PALLET", "count": 2})), &admin, StatusCode::OK).await;
    let container = made[0]["id"].as_i64().unwrap();
    let lpn = made[0]["lpn"].as_str().unwrap().to_string();
    let c = call(&app, test::TestRequest::get().uri(&format!("/api/pallets/{container}/label")), &admin, StatusCode::OK).await;
    assert_eq!((c["lpn"].as_str(), c["sscc"].as_str(), c["format"].as_str()), (Some(lpn.as_str()), Some(lpn.as_str()), Some("GS1_128")));
    assert_eq!(c["barcodes"], json!([{"data": format!("00{lpn}"), "text": format!("(00) {lpn}"), "gs1": true}]));
    assert_eq!((c["qty"].as_i64(), c["lines"].as_array().unwrap().len(), c["containerType"].as_str()), (Some(0), 0, Some("PALLET")));
    // The receiving label has the same (00) bar code at the bottom
    assert_eq!(label["barcodes"].as_array().unwrap().last().unwrap()["text"], format!("(00) {}", label["lpn"].as_str().unwrap()));
    // Its GS1 scan finds the container too
    let view = call(&app, test::TestRequest::get().uri(&format!("/api/containers/00{lpn}")), &admin, StatusCode::OK).await;
    assert_eq!(view["id"], container);
}
