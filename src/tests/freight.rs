//! Group A step A7: freight documents (agent_docs/design.md §17.7).
//!
//! Demo data: DEMO-SHIP-1 (warehouse 1) ships strawberries from Fresh Veggies. Each test retires
//! the load's demo lines, plans its own orders onto it, and picks them onto pallet OUT-1.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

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

/// Orders (number, ship-to name, qty, delivery instructions) planned onto DEMO-SHIP-1 and picked
/// onto OUT-1. A case of strawberries weighs 1. Returns the load and the order ids.
async fn picked<S, B>(state: &AppState, app: &S, admin: &str, orders: &[(&str, &str, i64, Option<&str>)]) -> (i64, Vec<i64>)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let units = json!([{ "uomCode": "CS", "qtyInBase": 1, "isBase": true, "weight": 1.0, "height": 10.0, "width": 10.0, "depth": 10.0 }]);
    call(app, test::TestRequest::put().uri(&format!("/api/items/{STRAWBERRIES}/uoms")).set_json(units), admin, StatusCode::OK).await;
    sqlx::query("UPDATE items SET default_uom_weight = 1 WHERE sku = ?").bind(STRAWBERRIES).execute(&state.pool).await.unwrap();
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();
    let mut ids = vec![];
    for (number, ship_to, qty, instructions) in orders {
        let order = json!({ "warehouseId": 1, "orderNumber": number, "customerPo": format!("PO-{number}"), "shipToName": ship_to,
            "shipToAddress1": "1 Main St", "shipToCity": "Springfield", "shipToPostalCode": "12345", "deliveryInstructions": instructions,
            "lines": [{ "sku": STRAWBERRIES, "qty": qty }] });
        let id = call(app, test::TestRequest::post().uri("/api/orders").set_json(order), admin, StatusCode::OK).await["id"].as_i64().unwrap();
        let line = scalar(state, &format!("SELECT id FROM order_lines WHERE order_id = {id}")).await;
        call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "lines": [{ "orderLineId": line, "qty": qty }] })), admin, StatusCode::OK).await;
        ids.push(id);
    }
    let allocation = call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), admin, StatusCode::OK).await;
    for pick in allocation["picks"].as_array().unwrap() {
        let pick = pick["id"].as_i64().unwrap();
        call(app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-1" })), admin, StatusCode::OK).await;
    }
    (load, ids)
}

/// Packs all of an order's strawberries into one carton (tare 0.5) and closes it at its weight.
async fn pack<S, B>(app: &S, admin: &str, box_type: i64, order: i64, qty: i64) -> String
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let carton = call(app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": order, "cartonTypeId": box_type })), admin, StatusCode::OK).await;
    let id = carton["id"].as_i64().unwrap();
    call(app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/items")).set_json(json!({ "scan": STRAWBERRIES, "qty": qty })), admin, StatusCode::OK).await;
    call(app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/close")).set_json(json!({ "weight": qty as f64 + 0.5 })), admin, StatusCode::OK).await;
    carton["scanCode"].as_str().unwrap().to_string()
}

async fn box_type<S, B>(state: &AppState, app: &S, admin: &str) -> i64
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    sqlx::query("UPDATE carton_types SET active = false").execute(&state.pool).await.unwrap();
    let body = json!({ "name": "Box", "length": 50, "width": 50, "height": 50, "maxWeight": 100, "tareWeight": 0.5 });
    call(app, test::TestRequest::post().uri("/api/carton-types").set_json(body), admin, StatusCode::OK).await["id"].as_i64().unwrap()
}

#[actix_web::test]
async fn items_carry_a_freight_description() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let worker = login_user(&app).await;
    let uri = format!("/api/items/{STRAWBERRIES}/freight");
    let shown = call(&app, test::TestRequest::get().uri(&uri), &worker, StatusCode::OK).await;
    assert_eq!((shown["freightClass"].clone(), shown["hazmat"].as_bool()), (Value::Null, Some(false)));
    let body = json!({ "freightClass": "77.5", "nmfcCode": "79300-07" });
    call(&app, test::TestRequest::put().uri(&uri).set_json(&body), &worker, StatusCode::FORBIDDEN).await;
    for bad in [json!({ "freightClass": "71" }), json!({ "hazmat": true })] {
        call(&app, test::TestRequest::put().uri(&uri).set_json(bad), &admin, StatusCode::BAD_REQUEST).await;
    }
    let saved = call(&app, test::TestRequest::put().uri(&uri).set_json(body), &admin, StatusCode::OK).await;
    assert_eq!((saved["freightClass"].as_str(), saved["nmfcCode"].as_str()), (Some("77.5"), Some("79300-07")));
    call(&app, test::TestRequest::get().uri("/api/items/NOPE/freight"), &worker, StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn a_multi_stop_load_has_a_bill_per_consignee_weighed_by_its_cartons() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let worker = login_user(&app).await;
    let box_type = box_type(&state, &app, &admin).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/items/{STRAWBERRIES}/freight")).set_json(json!({ "freightClass": "70" })), &admin, StatusCode::OK).await;
    let orders = [("F-1", "Fresh Mart", 10, Some("Dock 2, call ahead")), ("F-2", "Fresh Mart", 5, None), ("F-3", "Corner Shop", 7, None)];
    let (load, ids) = picked(&state, &app, &admin, &orders).await;
    pack(&app, &admin, box_type, ids[0], 10).await;
    pack(&app, &admin, box_type, ids[2], 7).await;
    // A trailer and seal from the gate.
    sqlx::query("INSERT INTO container_details (container_type, warehouse_id, trailer_number, seal_number) VALUES ('TRAILER', 1, 'TR-9', 'SEAL-1')").execute(&state.pool).await.unwrap();
    let container = scalar(&state, "SELECT MAX(id) FROM container_details").await;
    sqlx::query("INSERT INTO container_loads (container_id, load_id) VALUES (?, ?)").bind(container).bind(load).execute(&state.pool).await.unwrap();

    let bol = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/bol")), &worker, StatusCode::OK).await;
    assert_eq!((bol["bolNumber"].as_str(), bol["trailerNumber"].as_str(), bol["sealNumber"].as_str()), (Some("BOL-DEMO-SHIP-1"), Some("TR-9"), Some("SEAL-1")));
    let stops = bol["stops"].as_array().unwrap();
    assert_eq!(stops.len(), 2, "one underlying bill per consignee: {bol}");
    let (mart, shop) = (&stops[0], &stops[1]);
    assert_eq!((mart["bolNumber"].as_str(), mart["consignee"]["name"].as_str()), (Some("BOL-DEMO-SHIP-1-1"), Some("Fresh Mart")));
    let numbers: Vec<&str> = mart["orders"].as_array().unwrap().iter().map(|o| o["orderNumber"].as_str().unwrap()).collect();
    assert_eq!(numbers, ["F-1", "F-2"]);
    // F-1 is in a 10.5 carton; F-2's 5 cases ride loose on OUT-1.
    assert_eq!((mart["cartons"].as_i64(), mart["pallets"].as_i64(), mart["handlingUnits"].as_i64(), mart["pieces"].as_i64()), (Some(1), Some(1), Some(2), Some(15)));
    assert_eq!(mart["weight"].as_f64(), Some(15.5));
    assert_eq!(mart["instructions"], json!(["Dock 2, call ahead"]));
    assert_eq!((mart["commodities"][0]["freightClass"].as_str(), mart["commodities"][0]["pieces"].as_i64()), (Some("70"), Some(15)));
    // All packed: the weight is the cartons' weight.
    assert_eq!((shop["handlingUnits"].as_i64(), shop["weight"].as_f64()), (Some(1), Some(7.5)));
    let cartons: f64 = sqlx::query_scalar("SELECT SUM(weight) FROM cartons WHERE order_id = ?").bind(ids[2]).fetch_one(&state.pool).await.unwrap();
    assert_eq!(shop["weight"].as_f64(), Some(cartons));
    assert_eq!((bol["handlingUnits"].as_i64(), bol["pieces"].as_i64(), bol["weight"].as_f64()), (Some(3), Some(22), Some(23.0)));

    let receiving = scalar(&state, "SELECT id FROM loads WHERE load_type = 'RECEIVING' AND active LIMIT 1").await;
    call(&app, test::TestRequest::get().uri(&format!("/api/loads/{receiving}/bol")), &worker, StatusCode::CONFLICT).await;
}

#[actix_web::test]
async fn a_packing_list_matches_the_cartons() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let box_type = box_type(&state, &app, &admin).await;
    let (load, ids) = picked(&state, &app, &admin, &[("P-1", "Fresh Mart", 10, None), ("P-2", "Fresh Mart", 4, None)]).await;
    let sscc = pack(&app, &admin, box_type, ids[0], 10).await;

    let list = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{}/packing-list?loadId={load}", ids[0])), &admin, StatusCode::OK).await;
    assert_eq!((list["orderNumber"].as_str(), list["customerPo"].as_str(), list["loadReference"].as_str()), (Some("P-1"), Some("PO-P-1"), Some("DEMO-SHIP-1")));
    assert_eq!((list["cartonCount"].as_i64(), list["totalUnits"].as_i64()), (Some(1), Some(10)));
    let carton = &list["cartons"][0];
    assert_eq!((carton["number"].as_i64(), carton["sscc"].as_str(), carton["weight"].as_f64()), (Some(1), Some(sscc.as_str()), Some(10.5)));
    let contents = carton["contents"].as_array().unwrap();
    let db: i64 = scalar(&state, &format!("SELECT SUM(qty) FROM carton_contents cc JOIN cartons c ON c.id = cc.carton_id WHERE c.order_id = {}", ids[0])).await;
    assert_eq!(contents.iter().map(|c| c["qty"].as_i64().unwrap()).sum::<i64>(), db);
    assert!(contents.iter().all(|c| c["sku"] == STRAWBERRIES && c["bestBy"].is_string()), "{carton}");
    assert_eq!((list["lines"][0]["qtyOrdered"].as_i64(), list["lines"][0]["qtyShipped"].as_i64()), (Some(10), Some(10)));
    assert!(list["loose"].as_array().unwrap().is_empty());

    // Unpacked stock is listed as loose.
    let other = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{}/packing-list", ids[1])), &admin, StatusCode::OK).await;
    assert_eq!((other["cartonCount"].as_i64(), other["loose"][0]["qty"].as_i64()), (Some(0), Some(4)));
    call(&app, test::TestRequest::get().uri("/api/orders/999999/packing-list"), &admin, StatusCode::NOT_FOUND).await;
}
