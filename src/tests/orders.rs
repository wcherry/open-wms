//! Group A steps A1 and A2: customer orders, and planning them onto shipping loads
//! (agent_docs/design.md §17.1, §17.2).
//!
//! Demo data: strawberries (1000-1000-01) are stored in warehouse 1, 60 in a lot expiring in 5
//! days (DEMO-S-0002) and 50 in one expiring in 20 days (DEMO-S-0001). DEMO-SHIP-1 is a
//! scheduled shipping load with one line of 80 (no order). Seed 9005 adds the customers Fresh
//! Mart and Corner Grocer and orders SO-1001 and SO-1002 (due tomorrow) and SO-1003 (in 2 days).

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use super::platform::{mock_receiver, wait_for};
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

async fn company(state: &AppState, name: &str) -> i64 {
    scalar(state, &format!("SELECT id FROM companies WHERE name = '{name}'")).await
}

fn day(offset: i64) -> String {
    (chrono::Utc::now() + chrono::Duration::days(offset)).format("%Y-%m-%d").to_string()
}

fn order(number: &str, lines: Value) -> Value {
    json!({ "warehouseId": 1, "orderNumber": number, "requestedShipDate": format!("{}T15:00:00Z", day(1)), "lines": lines })
}

fn post_order(body: Value) -> test::TestRequest {
    test::TestRequest::post().uri("/api/orders").set_json(body)
}

#[actix_web::test]
async fn orders_are_created_checked_and_listed() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let fresh_mart = company(&state, "Fresh Mart").await;
    let carrier = company(&state, "Demo Freight Lines").await;

    let (hook_url, received) = mock_receiver();
    let hook = json!({ "name": "ERP", "url": hook_url, "events": ["order.created"] });
    call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(hook), &admin, StatusCode::OK).await;

    let mut body = order("PO-1", json!([{ "sku": STRAWBERRIES, "qty": 12, "uom": "cs", "minDaysToExpiry": 3 }, { "sku": "1000-1002-01", "qty": 2 }]));
    body["customerCompanyId"] = json!(fresh_mart);
    body["carrierCompanyId"] = json!(carrier);
    body["shipMethod"] = json!("ltl");
    body["shipToName"] = json!("  Fresh Mart #3 ");
    call(&app, post_order(body.clone()), &user, StatusCode::FORBIDDEN).await;
    let created = call(&app, post_order(body.clone()), &admin, StatusCode::OK).await;
    let id = created["id"].as_i64().unwrap();
    let (_, event) = wait_for(&received, "order.created").await;
    assert!(event.contains("\"orderNumber\":\"PO-1\""), "{event}");

    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{id}")), &user, StatusCode::OK).await;
    let o = &detail["order"];
    assert_eq!((o["status"].as_str(), o["priority"].as_i64(), o["shipMethod"].as_str()), (Some("NEW"), Some(3), Some("LTL")));
    assert_eq!((o["customerName"].as_str(), o["carrierName"].as_str(), o["shipToName"].as_str()), (Some("Fresh Mart"), Some("Demo Freight Lines"), Some("Fresh Mart #3")));
    assert_eq!((o["qtyOrdered"].as_i64(), o["qtyPlanned"].as_i64()), (Some(14), Some(0)));
    assert_eq!(detail["lines"][0]["minDaysToExpiry"], 3);
    assert_eq!(detail["lines"][1]["lineNumber"], 2);
    assert_eq!(detail["loads"], json!([]));

    // Sending it again is a conflict, not a second order (an ERP can resend safely).
    let resp = call(&app, post_order(body.clone()), &admin, StatusCode::CONFLICT).await;
    assert!(resp["message"].as_str().unwrap().contains(&format!("id {id}")), "{resp}");
    // The same number in another warehouse is a different order.
    let mut other = body.clone();
    other["warehouseId"] = json!(2);
    other["customerCompanyId"] = json!(null);
    other["carrierCompanyId"] = json!(null);
    call(&app, post_order(other), &admin, StatusCode::OK).await;

    let line = json!([{ "sku": STRAWBERRIES, "qty": 1 }]);
    let with = |field: &str, value: Value| {
        let mut b = order("BAD", line.clone());
        b[field] = value;
        b
    };
    let bad = [
        (order("BAD", json!([{ "sku": "NOPE", "qty": 1 }])), "Line 1: unknown SKU NOPE"),
        (order("BAD", json!([{ "sku": STRAWBERRIES, "qty": 0 }])), "Line 1: the quantity"),
        (order("BAD", json!([{ "sku": STRAWBERRIES, "qty": 1, "uom": "BOX" }])), "Line 1: "),
        (order("BAD", json!([])), "at least one line"),
        (order(" ", line.clone()), "order number"),
        (with("customerCompanyId", json!(carrier)), "isn't a customer"),
        (with("carrierCompanyId", json!(fresh_mart)), "isn't a carrier"),
        (with("shipMethod", json!("BOAT")), "ship method"),
        (with("priority", json!(9)), "priority"),
        (with("warehouseId", json!(99)), "Unknown warehouse 99"),
        (with("requestedDeliveryDate", json!("2001-01-01T00:00:00Z")), "before the ship date"),
    ];
    for (body, message) in bad {
        let resp = call(&app, post_order(body), &admin, StatusCode::BAD_REQUEST).await;
        assert!(resp["message"].as_str().unwrap().contains(message), "{message}: {resp}");
    }

    // An ERP with an API key (role supervisor) can push orders.
    let key = call(&app, test::TestRequest::post().uri("/api/api-keys").set_json(json!({"name": "ERP", "role": "supervisor"})), &admin, StatusCode::OK).await;
    let key = key["key"].as_str().unwrap().to_string();
    let resp = test::call_service(&app, post_order(order("ERP-1", line.clone())).insert_header(("X-Api-Key", key)).to_request()).await;
    expect_status(resp, StatusCode::OK).await;

    // Listing: filters and the total.
    let list = |q: &str| test::TestRequest::get().uri(&format!("/api/orders?{q}"));
    let resp = test::call_service(&app, list("warehouseId=1&status=NEW").insert_header(bearer(&user)).to_request()).await;
    assert_eq!(resp.headers().get("x-total_count").unwrap().to_str().unwrap(), "5", "SO-1001..1003, PO-1 and ERP-1");
    let found = call(&app, list("warehouseId=1&q=po-"), &user, StatusCode::OK).await;
    let numbers: Vec<&str> = found.as_array().unwrap().iter().map(|o| o["orderNumber"].as_str().unwrap()).collect();
    assert_eq!(numbers, ["PO-1"]);
    let found = call(&app, list(&format!("customerId={fresh_mart}&to={}", day(1))), &user, StatusCode::OK).await;
    let numbers: Vec<&str> = found.as_array().unwrap().iter().map(|o| o["orderNumber"].as_str().unwrap()).collect();
    assert_eq!(numbers, ["SO-1001", "PO-1"], "SO-1003 ships later; most urgent first");
    call(&app, list("status=LOST"), &user, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::get().uri("/api/orders/999999"), &user, StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn orders_are_edited_held_released_and_cancelled() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let id = call(&app, post_order(order("ED-1", json!([{ "sku": STRAWBERRIES, "qty": 5 }]))), &admin, StatusCode::OK).await["id"].as_i64().unwrap();
    let status = |action: &str| test::TestRequest::put().uri(&format!("/api/orders/{id}/status")).set_json(json!({ "action": action, "reason": "Credit check" }));

    // A new order can be edited; its lines are replaced.
    let mut edit = order("ED-1A", json!([{ "sku": STRAWBERRIES, "qty": 7 }, { "sku": "1000-1002-01", "qty": 1 }]));
    edit["priority"] = json!(1);
    let detail = call(&app, test::TestRequest::put().uri(&format!("/api/orders/{id}")).set_json(&edit), &admin, StatusCode::OK).await;
    assert_eq!((detail["order"]["orderNumber"].as_str(), detail["order"]["qtyOrdered"].as_i64()), (Some("ED-1A"), Some(8)));
    let mut taken = edit.clone();
    taken["orderNumber"] = json!("SO-1001");
    call(&app, test::TestRequest::put().uri(&format!("/api/orders/{id}")).set_json(&taken), &admin, StatusCode::CONFLICT).await;

    let held = call(&app, status("HOLD"), &admin, StatusCode::OK).await;
    assert_eq!((held["order"]["status"].as_str(), held["order"]["holdReason"].as_str()), (Some("ON_HOLD"), Some("Credit check")));
    call(&app, status("HOLD"), &admin, StatusCode::CONFLICT).await;
    let released = call(&app, status("RELEASE"), &admin, StatusCode::OK).await;
    assert_eq!((released["order"]["status"].as_str(), released["order"]["holdReason"].as_str()), (Some("NEW"), None));
    call(&app, status("RELEASE"), &admin, StatusCode::CONFLICT).await;
    call(&app, status("SHRED"), &admin, StatusCode::BAD_REQUEST).await;

    let cancelled = call(&app, status("CANCEL"), &admin, StatusCode::OK).await;
    assert_eq!(cancelled["order"]["status"], "CANCELLED");
    call(&app, status("CANCEL"), &admin, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/orders/{id}")).set_json(&edit), &admin, StatusCode::CONFLICT).await;

    // Every change is in the order's history.
    let history = call(&app, test::TestRequest::get().uri(&format!("/api/history/orders/{id}")), &admin, StatusCode::OK).await;
    let statuses: Vec<&str> = history.as_array().unwrap().iter().map(|h| h["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, ["NEW", "NEW", "ON_HOLD", "NEW", "CANCELLED"]);
}

#[actix_web::test]
async fn orders_are_planned_allocated_picked_and_shipped() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    // Only orders on the load: its own line (no order) is taken off.
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();

    let (hook_url, received) = mock_receiver();
    let hook = json!({ "name": "ERP", "url": hook_url, "events": ["order.status_changed"] });
    call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(hook), &admin, StatusCode::OK).await;

    let new = |number: &str, lines: Value| call(&app, post_order(order(number, lines)), &admin, StatusCode::OK);
    let a = new("A", json!([{ "sku": STRAWBERRIES, "qty": 70 }])).await["id"].as_i64().unwrap();
    // B only takes lots with at least 10 days left: never DEMO-S-0002 (5 days), though it expires first.
    let b = new("B", json!([{ "sku": STRAWBERRIES, "qty": 30, "minDaysToExpiry": 10 }])).await["id"].as_i64().unwrap();
    let c = new("C", json!([{ "sku": STRAWBERRIES, "qty": 50 }])).await["id"].as_i64().unwrap();
    let get = |id: i64| call(&app, test::TestRequest::get().uri(&format!("/api/orders/{id}")), &admin, StatusCode::OK);
    let c_line = get(c).await["lines"][0]["id"].as_i64().unwrap();

    let plan = |body: Value, expected| call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(body), &admin, expected);
    let lines = plan(json!({ "orderIds": [a, b], "lines": [{ "orderLineId": c_line, "qty": 15 }] }), StatusCode::OK).await;
    let on_load: Vec<(&str, i64)> = lines.as_array().unwrap().iter().map(|l| (l["orderNumber"].as_str().unwrap(), l["qty"].as_i64().unwrap())).collect();
    assert_eq!(on_load, vec![("A", 70), ("B", 30), ("C", 15)]);
    assert_eq!(get(c).await["order"]["qtyPlanned"], 15);
    let resp = plan(json!({ "lines": [{ "orderLineId": c_line, "qty": 36 }] }), StatusCode::BAD_REQUEST).await;
    assert!(resp["message"].as_str().unwrap().contains("plan 1 to 35"), "{resp}");
    let resp = plan(json!({ "orderIds": [a] }), StatusCode::BAD_REQUEST).await;
    assert!(resp["message"].as_str().unwrap().contains("planned already"), "{resp}");

    // 110 in stock: A gets 70 (FEFO), B 30 from the long-dated lot, C only 10 and is backordered.
    let allocation = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks?backorder=true")), &admin, StatusCode::OK).await;
    let shortages = allocation["shortages"].as_array().unwrap();
    assert_eq!(shortages.len(), 1);
    assert_eq!((shortages[0]["orderNumber"].as_str(), shortages[0]["qty"].as_i64(), shortages[0]["backordered"].as_bool()), (Some("C"), Some(5), Some(true)));
    let long_lot = scalar(&state, "SELECT l.id FROM lots l JOIN pallets p ON p.id = l.pallet_id WHERE p.scan_code = 'DEMO-S-0001'").await;
    let b_lots: Vec<i64> = sqlx::query_scalar("SELECT lot_id FROM picks WHERE order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?)")
        .bind(b)
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert_eq!(b_lots, vec![long_lot]);
    for (id, status, planned, allocated) in [(a, "ALLOCATED", 70, 70), (b, "ALLOCATED", 30, 30), (c, "NEW", 10, 10)] {
        let o = get(id).await;
        assert_eq!((o["order"]["status"].as_str(), o["order"]["qtyPlanned"].as_i64(), o["order"]["qtyAllocated"].as_i64()), (Some(status), Some(planned), Some(allocated)), "{o}");
    }
    let (_, event) = wait_for(&received, "order.status_changed").await;
    assert!(event.contains("\"status\":\"ALLOCATED\""), "{event}");

    // The rest of C (40) goes on another load planned for tomorrow; only 0 is left to allocate.
    let planned = call(&app, test::TestRequest::post().uri("/api/orders/plan").set_json(json!({ "warehouseId": 1, "date": day(1), "groupBy": "customer", "preview": true })), &admin, StatusCode::OK).await;
    let groups: Vec<(&str, Vec<&str>)> = planned
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (g["group"].as_str().unwrap(), g["orderNumbers"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect()))
        .collect();
    assert_eq!(groups, vec![("Corner Grocer", vec!["SO-1002"]), ("Fresh Mart", vec!["SO-1001"]), ("–", vec!["C"])], "A and B are planned; SO-1003 ships later");
    assert!(planned[2]["loadId"].is_null());
    let planned = call(&app, test::TestRequest::post().uri("/api/orders/plan").set_json(json!({ "warehouseId": 1, "date": day(1), "groupBy": "ship_method" })), &admin, StatusCode::OK).await;
    let c_load = planned.as_array().unwrap().iter().find(|g| g["orderNumbers"].to_string().contains("\"C\"")).unwrap()["loadId"].as_i64().unwrap();
    let c_lines = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{c_load}/lines")), &admin, StatusCode::OK).await;
    assert_eq!(c_lines.as_array().unwrap().iter().find(|l| l["orderNumber"] == "C").unwrap()["qty"], 40);
    let other = call(&app, test::TestRequest::post().uri(&format!("/api/loads/{c_load}/picks")), &admin, StatusCode::OK).await;
    let c_short = other["shortages"].as_array().unwrap().iter().find(|s| s["orderNumber"] == "C").unwrap().clone();
    assert_eq!(c_short["qty"], 40, "stock allocated to the first load isn't allocated twice");
    // Choosing orders plans just those, whatever their date.
    let only = json!({ "warehouseId": 1, "date": day(0), "groupBy": "carrier", "preview": true, "orderIds": [scalar(&state, "SELECT id FROM orders WHERE order_number = 'SO-1003'").await] });
    let only = call(&app, test::TestRequest::post().uri("/api/orders/plan").set_json(only), &admin, StatusCode::OK).await;
    assert_eq!(only[0]["orderNumbers"], json!(["SO-1003"]));
    // Taking C off the new load returns its 40 to unplanned.
    let order_off = |l: i64, o: i64| test::TestRequest::delete().uri(&format!("/api/loads/{l}/orders/{o}"));
    call(&app, order_off(c_load, c), &admin, StatusCode::OK).await;
    call(&app, order_off(c_load, c), &admin, StatusCode::NOT_FOUND).await;
    assert_eq!(get(c).await["order"]["qtyPlanned"], 10);

    // A held order can't be planned or allocated; one in another warehouse can't go on this load.
    let held = new("H", json!([{ "sku": STRAWBERRIES, "qty": 1 }])).await["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/orders/{held}/status")).set_json(json!({ "action": "HOLD" })), &admin, StatusCode::OK).await;
    let resp = plan(json!({ "orderIds": [held] }), StatusCode::BAD_REQUEST).await;
    assert!(resp["message"].as_str().unwrap().contains("ON_HOLD"), "{resp}");
    let mut elsewhere = order("W2", json!([{ "sku": STRAWBERRIES, "qty": 1 }]));
    elsewhere["warehouseId"] = json!(2);
    let w2 = call(&app, post_order(elsewhere), &admin, StatusCode::OK).await["id"].as_i64().unwrap();
    let resp = plan(json!({ "orderIds": [w2] }), StatusCode::BAD_REQUEST).await;
    assert!(resp["message"].as_str().unwrap().contains("another warehouse"), "{resp}");

    // Pick everything on the load: orders move to PICKING, then PICKED.
    let picks = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let pending: Vec<i64> = picks.as_array().unwrap().iter().filter(|p| p["status"] == "PENDING").map(|p| p["id"].as_i64().unwrap()).collect();
    for (i, pick) in pending.iter().enumerate() {
        call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-1" })), &admin, StatusCode::OK).await;
        if i == 0 {
            assert_eq!(get(a).await["order"]["status"], "PICKING");
        }
    }
    assert_eq!(get(b).await["order"]["status"], "PICKED");
    // Picked and not shipped: C can't be cancelled, and can't come off the load.
    call(&app, test::TestRequest::put().uri(&format!("/api/orders/{c}/status")).set_json(json!({ "action": "CANCEL" })), &admin, StatusCode::CONFLICT).await;
    call(&app, order_off(load, c), &admin, StatusCode::CONFLICT).await;

    // The load leaves: A and B are shipped, C partly.
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "COMPLETED" })), &admin, StatusCode::OK).await;
    for (id, status, shipped) in [(a, "SHIPPED", 70), (b, "SHIPPED", 30), (c, "PARTIALLY_SHIPPED", 10)] {
        let o = get(id).await;
        assert_eq!((o["order"]["status"].as_str(), o["order"]["qtyShipped"].as_i64()), (Some(status), Some(shipped)), "{o}");
    }
    let detail = get(a).await;
    assert_eq!((detail["loads"][0]["loadId"].as_i64(), detail["loads"][0]["status"].as_str()), (Some(load), Some("COMPLETED")));
    // The rest of C can now be cancelled.
    let cancelled = call(&app, test::TestRequest::put().uri(&format!("/api/orders/{c}/status")).set_json(json!({ "action": "CANCEL" })), &admin, StatusCode::OK).await;
    assert_eq!(cancelled["order"]["status"], "CANCELLED");
}

#[actix_web::test]
async fn cancelling_a_load_returns_its_orders_to_planning() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    let id = call(&app, post_order(order("X", json!([{ "sku": STRAWBERRIES, "qty": 5 }]))), &admin, StatusCode::OK).await["id"].as_i64().unwrap();
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "orderIds": [id] })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), &admin, StatusCode::OK).await;
    let get = || call(&app, test::TestRequest::get().uri(&format!("/api/orders/{id}")), &admin, StatusCode::OK);
    assert_eq!(get().await["order"]["status"], "ALLOCATED");

    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "CANCELLED" })), &admin, StatusCode::OK).await;
    let o = get().await;
    assert_eq!((o["order"]["status"].as_str(), o["order"]["qtyPlanned"].as_i64(), o["order"]["qtyAllocated"].as_i64()), (Some("NEW"), Some(0), Some(0)));
}

#[actix_web::test]
async fn orders_are_imported_from_csv() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let import = |csv: &str, expected| {
        let req = test::TestRequest::post().uri("/api/orders/import?warehouseId=1").insert_header(("content-type", "text/csv")).set_payload(csv.to_string());
        call(&app, req, &admin, expected)
    };
    let tomorrow = day(1);
    let csv = format!(
        "Order Number,Customer,Ship To Name,City,Ship Date,Priority,Ship Method,SKU,Qty,Unit,Lot\n\
         CSV-1,fresh mart,\"Fresh Mart, Uptown\",Springfield,{tomorrow},2,ltl,{STRAWBERRIES},4,CS,\n\
         CSV-1,,,,,,,1000-1002-01,2,,L-9\n\
         SO-1001,Fresh Mart,,,,,,{STRAWBERRIES},1,,\n\
         CSV-2,Corner Grocer,,,,,,{STRAWBERRIES},3,,\n"
    );
    let result = import(&csv, StatusCode::OK).await;
    let created: Vec<&str> = result["created"].as_array().unwrap().iter().map(|o| o["orderNumber"].as_str().unwrap()).collect();
    assert_eq!(created, ["CSV-1", "CSV-2"]);
    assert_eq!(result["skipped"], json!(["SO-1001"]), "already in the warehouse");
    let id = result["created"][0]["id"].as_i64().unwrap();
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{id}")), &admin, StatusCode::OK).await;
    let o = &detail["order"];
    assert_eq!((o["customerName"].as_str(), o["shipToName"].as_str(), o["priority"].as_i64(), o["shipMethod"].as_str()), (Some("Fresh Mart"), Some("Fresh Mart, Uptown"), Some(2), Some("LTL")));
    assert_eq!((detail["lines"][1]["lotScanCode"].as_str(), detail["lines"].as_array().unwrap().len()), (Some("L-9"), 2));

    // Importing again changes nothing.
    let again = import(&csv, StatusCode::OK).await;
    assert_eq!((again["created"].as_array().unwrap().len(), again["skipped"].as_array().unwrap().len()), (0, 3));

    // One bad row refuses the whole file.
    let bad = [
        (format!("order,sku,qty\nCSV-3,{STRAWBERRIES},2\nCSV-4,{STRAWBERRIES},x\n"), "Line 3: the quantity"),
        (format!("order,sku,qty,customer\nCSV-3,{STRAWBERRIES},2,Nobody\n"), "Line 2: no customer called Nobody"),
        (format!("order,sku,qty,shipDate\nCSV-3,{STRAWBERRIES},2,soon\n"), "can't read the ship date"),
        (format!("order,sku,qty\nCSV-3,NOPE,2\n"), "Order CSV-3 (line 2): Line 1: unknown SKU NOPE"),
        ("sku,qty\nA,1\n".to_string(), "needs an order column"),
        ("order,sku,qty\n".to_string(), "no order lines"),
    ];
    for (csv, message) in bad {
        let resp = import(&csv, StatusCode::BAD_REQUEST).await;
        assert!(resp["message"].as_str().unwrap().contains(message), "{message}: {resp}");
    }
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM orders WHERE order_number = 'CSV-3'").await, 0);
    let req = test::TestRequest::post().uri("/api/orders/import").set_payload("order,sku,qty\n");
    call(&app, req, &admin, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn late_orders_raise_an_exception_with_fixes() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let id = scalar(&state, "SELECT id FROM orders WHERE order_number = 'SO-1002'").await;
    sqlx::query("UPDATE orders SET requested_ship_date = datetime('now', '-2 hours') WHERE id = ?").bind(id).execute(&state.pool).await.unwrap();
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();

    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 13 AND ref_id = {id} AND status = 'NEW'")).await;
    let offered = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let actions: Vec<i64> = offered.as_array().unwrap().iter().map(|a| a["actionId"].as_i64().unwrap()).collect();
    assert_eq!(actions, [130, 131, 0]);
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 131, "refId": id })), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT priority FROM orders WHERE id = {id}")).await, 1);
}

#[actix_web::test]
async fn two_planners_at_once_plan_an_order_once() {
    let state = test_state().await;
    let order = scalar(&state, "SELECT id FROM orders WHERE order_number = 'SO-1001'").await;
    let ordered = scalar(&state, &format!("SELECT SUM(qty_ordered) FROM order_lines WHERE order_id = {order} AND active")).await;
    let admin = crate::auth::jwt_auth::AuthenticatedUser { user_id: 1, role: "admin".to_string(), api_key_id: None };
    let dto = crate::orders::PlanLoadsDto {
        warehouse_id: 1,
        date: "2030-01-01".to_string(),
        group_by: "customer".to_string(),
        preview: false,
        order_ids: vec![order],
    };
    // Both read what is left to plan before either writes, unless planning is one transaction (KI-68).
    let (a, b) = tokio::join!(crate::orders::service::plan_loads(&state, &dto, &admin), crate::orders::service::plan_loads(&state, &dto, &admin));
    let made: Vec<_> = a.unwrap().into_iter().chain(b.unwrap()).filter_map(|p| p.load_id).collect();
    assert_eq!(made.len(), 1, "one load, the other planner found nothing left: {made:?}");
    let planned = scalar(&state, &format!("SELECT SUM(ll.qty) FROM load_lines ll JOIN order_lines ol ON ol.id = ll.order_line_id WHERE ol.order_id = {order}")).await;
    assert_eq!(planned, ordered);
}
