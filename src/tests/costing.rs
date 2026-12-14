//! Group B step B10: costing by lot (agent_docs/design.md §16.10).
//!
//! Strawberries (standard cost 24.50) in warehouse 1: DEMO-S-0002 (60, best by in 5 days) and
//! DEMO-S-0001 (50, in 20 days), and DEMO-R-0001 (40, in 14 days) on DEMO-RECV-1. DEMO-SHIP-1
//! ships 80, first to expire first.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::moves::{ledger_ok, lot_on};
use super::packing::{call, scalar, STRAWBERRIES};
use crate::common::AppState;

fn method(warehouse_id: i64, value: &str) -> test::TestRequest {
    test::TestRequest::put().uri("/api/settings").set_json(json!({ "warehouseId": warehouse_id, "name": "costing_method", "value": value }))
}

async fn set_cost(state: &AppState, pallet: &str, cost: f64) {
    sqlx::query("UPDATE lots SET unit_cost = ? WHERE pallet_id = (SELECT id FROM pallets WHERE scan_code = ?)").bind(cost).bind(pallet).execute(&state.pool).await.unwrap();
}

fn valuation(by_lot: bool) -> test::TestRequest {
    test::TestRequest::get().uri(&format!("/api/reports/inventory-valuation?warehouseId=1&byLot={by_lot}"))
}

fn strawberry_value(v: &Value) -> (f64, f64) {
    let row = v["rows"].as_array().unwrap().iter().find(|r| r["sku"] == STRAWBERRIES).unwrap();
    (row["unitCost"].as_f64().unwrap(), row["value"].as_f64().unwrap())
}

/// Picks and ships DEMO-SHIP-1; the cost of goods shipped today.
async fn ship<S, B>(state: &AppState, app: &S, user: &str, admin: &str) -> f64
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    let allocation = call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), user, StatusCode::OK).await;
    for pick in allocation["picks"].as_array().unwrap() {
        let confirm = test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{}", pick["id"])).set_json(json!({ "palletScanCode": "OUT-C1" }));
        call(app, confirm, user, StatusCode::OK).await;
    }
    for status in ["LOADING", "COMPLETED"] {
        call(app, test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": status })), user, StatusCode::OK).await;
    }
    let today = chrono::Utc::now().date_naive();
    let cogs = call(app, test::TestRequest::get().uri(&format!("/api/reports/cost-of-goods-shipped?warehouseId=1&startDate={today}&endDate={today}")), admin, StatusCode::OK).await;
    assert_eq!(cogs["totalQty"], 80);
    cogs["totalCost"].as_f64().unwrap()
}

#[actix_web::test]
async fn fifo_values_each_lot_at_what_it_cost() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    call(&app, method(0, "LIFO"), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, method(1, "FIFO"), &user, StatusCode::FORBIDDEN).await;
    call(&app, method(1, "FIFO"), &admin, StatusCode::OK).await;
    set_cost(&state, "DEMO-S-0002", 20.0).await;
    set_cost(&state, "DEMO-S-0001", 30.0).await;
    set_cost(&state, "DEMO-R-0001", 25.0).await;

    // 60 × 20 + 50 × 30 = 2,700; by lot, each at its own cost.
    let v = call(&app, valuation(false), &admin, StatusCode::OK).await;
    assert_eq!(strawberry_value(&v), (24.5455, 2700.0));
    assert_eq!(v["rows"][0]["method"], "FIFO");
    let lots = call(&app, valuation(true), &admin, StatusCode::OK).await;
    let soon = lot_on(&state, "DEMO-S-0002").await;
    let row = lots["rows"].as_array().unwrap().iter().find(|r| r["lotId"] == soon).unwrap();
    assert_eq!((row["qty"].as_i64(), row["unitCost"].as_f64(), row["value"].as_f64()), (Some(60), Some(20.0), Some(1200.0)));

    // A receipt is valued at its own cost.
    let recv = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{pallet}")), &user, StatusCode::OK).await;
    let (unit, extended): (f64, f64) = sqlx::query_as("SELECT unit_cost, extended_cost FROM inventory_transactions WHERE txn_type = 'RECEIVE' AND lot_id = ?")
        .bind(lot_on(&state, "DEMO-R-0001").await)
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!((unit, extended), (25.0, 1000.0));

    // Shipping 80 costs the lots consumed, first to expire first: all of S-0002 (5 days) and
    // 20 of R-0001 (14 days): 60 × 20 + 20 × 25. Left: 50 × 30 + 20 × 25.
    assert_eq!(ship(&state, &app, &user, &admin).await, 1700.0);
    assert_eq!(strawberry_value(&call(&app, valuation(false), &admin, StatusCode::OK).await).1, 2000.0);
    let picked: f64 = sqlx::query_scalar("SELECT SUM(extended_cost) FROM inventory_transactions WHERE txn_type = 'SHIP'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(picked, -1700.0);

    // The ledger, for the ERP, with costs: finance only.
    call(&app, test::TestRequest::get().uri("/api/inventory/transactions?warehouseId=1&format=csv"), &user, StatusCode::FORBIDDEN).await;
    let req = test::TestRequest::get().uri("/api/inventory/transactions?warehouseId=1&type=SHIP&format=csv").insert_header(bearer(&admin)).to_request();
    let csv = String::from_utf8(test::read_body(test::call_service(&app, req).await).await.to_vec()).unwrap();
    assert!(csv.starts_with("Id,When,Warehouse,Type,SKU,Lot,Qty change,Unit cost,Extended cost,"), "{csv}");
    assert!(csv.contains(",SHIP,1000-1000-01,") && csv.contains(",-1200.00,"), "{csv}");
    ledger_ok(&state).await;
}

#[actix_web::test]
async fn average_cost_moves_on_each_receipt() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    call(&app, method(1, "AVERAGE"), &admin, StatusCode::OK).await;
    set_cost(&state, "DEMO-R-0001", 20.0).await;
    // Before any receipt the average is the standard cost.
    assert_eq!(strawberry_value(&call(&app, valuation(false), &admin, StatusCode::OK).await), (24.5, 2695.0));

    // 110 at 24.50 and 40 at 20: (2,695 + 800) / 150 = 23.30.
    let recv = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{pallet}")), &user, StatusCode::OK).await;
    let avg: f64 = sqlx::query_scalar("SELECT avg_cost FROM average_costs WHERE warehouse_id = 1 AND sku = ?").bind(STRAWBERRIES).fetch_one(&state.pool).await.unwrap();
    assert!((avg - 23.3).abs() < 1e-9, "{avg}");
    assert_eq!(strawberry_value(&call(&app, valuation(false), &admin, StatusCode::OK).await), (23.3, 3495.0));

    // Shipping costs the average: 80 × 23.30.
    assert_eq!(ship(&state, &app, &user, &admin).await, 1864.0);
    ledger_ok(&state).await;
}

#[actix_web::test]
async fn standard_ignores_what_lots_cost() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    set_cost(&state, "DEMO-S-0002", 20.0).await;
    set_cost(&state, "DEMO-S-0001", 30.0).await;
    let v = call(&app, valuation(false), &admin, StatusCode::OK).await;
    assert_eq!((strawberry_value(&v), v["rows"][0]["method"].as_str()), ((24.5, 2695.0), Some("STANDARD")));
    assert_eq!(ship(&state, &app, &user, &admin).await, 1960.0, "80 × 24.50");
}

#[actix_web::test]
async fn a_transfer_carries_the_senders_cost() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    // The sender averages at 22; the receiver values lots by what they cost.
    call(&app, method(1, "AVERAGE"), &admin, StatusCode::OK).await;
    call(&app, method(2, "FIFO"), &admin, StatusCode::OK).await;
    sqlx::query("INSERT INTO average_costs (warehouse_id, sku, avg_cost) VALUES (1, ?, 22)").bind(STRAWBERRIES).execute(&state.pool).await.unwrap();

    let status = |id: i64, s: &str| test::TestRequest::put().uri(&format!("/api/transfers/{id}/status")).set_json(json!({ "status": s }));
    let t = call(&app, test::TestRequest::post().uri("/api/transfers").set_json(json!({ "fromWarehouseId": 1, "toWarehouseId": 2, "lines": [{ "sku": STRAWBERRIES, "qty": 70 }] })), &admin, StatusCode::OK).await;
    let id = t["id"].as_i64().unwrap();
    let load = call(&app, status(id, "PICKING"), &admin, StatusCode::OK).await["transfer"]["shippingLoadId"].as_i64().unwrap();
    let picks: Vec<i64> = sqlx::query_scalar("SELECT id FROM picks WHERE load_id = ? ORDER BY id").bind(load).fetch_all(&state.pool).await.unwrap();
    for pick in picks {
        call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "TR-C" })), &picker, StatusCode::OK).await;
    }
    let recv = call(&app, status(id, "IN_TRANSIT"), &admin, StatusCode::OK).await["transfer"]["receivingLoadId"].as_i64().unwrap();
    let out: f64 = sqlx::query_scalar("SELECT SUM(extended_cost) FROM inventory_transactions WHERE txn_type = 'TRANSFER_OUT'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(out, -1540.0, "70 × 22 leaves");
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'TR-C'").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{recv}/receive/{pallet}")), &picker, StatusCode::OK).await;
    let arrived: f64 = sqlx::query_scalar("SELECT SUM(extended_cost) FROM inventory_transactions WHERE txn_type = 'TRANSFER_IN'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(arrived, 1540.0, "and arrives at the same cost");
    let v = call(&app, test::TestRequest::get().uri("/api/reports/inventory-valuation?warehouseId=2"), &admin, StatusCode::OK).await;
    assert_eq!(strawberry_value(&v), (22.0, 1540.0));
    ledger_ok(&state).await;
}
