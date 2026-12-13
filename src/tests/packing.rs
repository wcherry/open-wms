//! Group A steps A5 and A6: packing and ship confirmation (agent_docs/design.md §17.4, §17.5).
//!
//! Demo data: DEMO-SHIP-1 (warehouse 1) is a shipping load; Fresh Veggies holds 60 + 50
//! strawberries (1000-1000-01). The tests take the load's own line off and plan orders onto it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::{test, web, HttpRequest, HttpResponse};
use serde_json::{json, Value};

use super::harness::*;
use super::platform::serve;
use crate::common::AppState;

pub(super) const STRAWBERRIES: &str = "1000-1000-01";
const PALLET_GTIN: &str = "10036000291459";

pub(super) async fn call<S, B>(app: &S, req: test::TestRequest, token: &str, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    expect_status(test::call_service(app, req.insert_header(bearer(token)).to_request()).await, expected).await
}

pub(super) async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

/// Orders (number, qty of strawberries, qty to plan) planned onto DEMO-SHIP-1, allocated and
/// picked onto OUT-1. Strawberries weigh 1 and measure 10 × 10 × 10 a case; a pallet GTIN holds 48.
/// Returns the load and the order ids.
pub(super) async fn picked<S, B>(state: &AppState, app: &S, admin: &str, orders: &[(&str, i64, i64)]) -> (i64, Vec<i64>)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let units = json!([
        { "uomCode": "CS", "qtyInBase": 1, "isBase": true, "weight": 1.0, "height": 10.0, "width": 10.0, "depth": 10.0 },
        { "uomCode": "PL", "qtyInBase": 48, "gtin": PALLET_GTIN },
    ]);
    call(app, test::TestRequest::put().uri(&format!("/api/items/{STRAWBERRIES}/uoms")).set_json(units), admin, StatusCode::OK).await;
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();
    let mut ids = vec![];
    for (number, qty, plan) in orders {
        let order = json!({ "warehouseId": 1, "orderNumber": number, "shipToName": "Fresh Mart", "shipToCity": "Springfield", "lines": [{ "sku": STRAWBERRIES, "qty": qty }] });
        let detail = call(app, test::TestRequest::post().uri("/api/orders").set_json(order), admin, StatusCode::OK).await;
        let id = detail["id"].as_i64().unwrap();
        let line = scalar(state, &format!("SELECT id FROM order_lines WHERE order_id = {id}")).await;
        call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "lines": [{ "orderLineId": line, "qty": plan }] })), admin, StatusCode::OK).await;
        ids.push(id);
    }
    let allocation = call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/picks")), admin, StatusCode::OK).await;
    for pick in allocation["picks"].as_array().unwrap() {
        let pick = pick["id"].as_i64().unwrap();
        call(app, test::TestRequest::put().uri(&format!("/api/loads/{load}/picks/{pick}")).set_json(json!({ "palletScanCode": "OUT-1" })), admin, StatusCode::OK).await;
    }
    (load, ids)
}

/// Retires the demo carton types (seed 9006), so a test sees only its own.
async fn clear_carton_types(state: &AppState) {
    sqlx::query("UPDATE carton_types SET active = false").execute(&state.pool).await.unwrap();
}

/// A Small and a Large carton type, the only ones.
pub(super) async fn carton_types<S, B>(state: &AppState, app: &S, admin: &str) -> (i64, i64)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    clear_carton_types(state).await;
    let add = |body: Value| test::TestRequest::post().uri("/api/carton-types").set_json(body);
    let small = call(app, add(json!({ "name": "Small", "length": 20, "width": 20, "height": 20, "maxWeight": 10, "tareWeight": 0.5 })), admin, StatusCode::OK).await;
    let large = call(app, add(json!({ "name": "Large", "length": 50, "width": 50, "height": 50, "maxWeight": 100, "tareWeight": 1 })), admin, StatusCode::OK).await;
    (small["id"].as_i64().unwrap(), large["id"].as_i64().unwrap())
}

#[actix_web::test]
async fn carton_types_are_managed_by_supervisors() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    clear_carton_types(&state).await;
    let body = json!({ "name": "Small", "length": 20, "width": 20, "height": 20, "maxWeight": 10 });
    call(&app, test::TestRequest::post().uri("/api/carton-types").set_json(&body), &picker, StatusCode::FORBIDDEN).await;
    let small = call(&app, test::TestRequest::post().uri("/api/carton-types").set_json(&body), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri("/api/carton-types").set_json(&body), &admin, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::post().uri("/api/carton-types").set_json(json!({ "name": "Flat", "length": 0, "width": 1, "height": 1, "maxWeight": 1 })), &admin, StatusCode::BAD_REQUEST).await;
    let id = small["id"].as_i64().unwrap();
    let changed = call(&app, test::TestRequest::put().uri(&format!("/api/carton-types/{id}")).set_json(json!({ "name": "Small", "length": 25, "width": 20, "height": 20, "maxWeight": 12, "tareWeight": 0.4 })), &admin, StatusCode::OK).await;
    assert_eq!((changed["length"].as_f64(), changed["tareWeight"].as_f64()), (Some(25.0), Some(0.4)));
    assert_eq!(call(&app, test::TestRequest::get().uri("/api/carton-types?warehouseId=1"), &picker, StatusCode::OK).await.as_array().unwrap().len(), 1);
    call(&app, test::TestRequest::delete().uri(&format!("/api/carton-types/{id}")), &admin, StatusCode::NO_CONTENT).await;
    assert!(call(&app, test::TestRequest::get().uri("/api/carton-types"), &picker, StatusCode::OK).await.as_array().unwrap().is_empty());
    // The settings are checked.
    let prefix = |v: &str| test::TestRequest::put().uri("/api/settings").set_json(json!({ "name": "gs1_company_prefix", "value": v }));
    call(&app, prefix("12AB"), &admin, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn every_unit_is_scanned_into_a_weighed_carton() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let (_, large) = carton_types(&state, &app, &admin).await;
    let (load, orders) = picked(&state, &app, &admin, &[("PK-1", 80, 80)]).await;
    let order = orders[0];

    // 80 cases of 1000 and 1 kg: the large box (125 000 at 80%, 100 kg) is the smallest that fits.
    let view = call(&app, test::TestRequest::get().uri(&format!("/api/packing/{order}")), &picker, StatusCode::OK).await;
    assert_eq!((view["lines"][0]["qtyPicked"].as_i64(), view["lines"][0]["qtyToPack"].as_i64()), (Some(80), Some(80)));
    assert_eq!((view["suggested"].as_array().unwrap().len(), view["suggested"][0]["cartonTypeId"].as_i64(), view["suggested"][0]["weight"].as_f64()), (1, Some(large), Some(81.0)));
    // The station finds the order by its number or by the pallet it was picked onto.
    for scan in ["PK-1", "OUT-1"] {
        let found = call(&app, test::TestRequest::get().uri(&format!("/api/packing/find?scan={scan}")), &picker, StatusCode::OK).await;
        assert_eq!(found[0]["orderId"].as_i64(), Some(order), "{scan}");
    }

    let carton = call(&app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": order, "cartonTypeId": large })), &picker, StatusCode::OK).await;
    let id = carton["id"].as_i64().unwrap();
    let sscc = carton["scanCode"].as_str().unwrap().to_string();
    assert_eq!((sscc.len(), &sscc[..8]), (18, "00000000"), "extension 0 and the default prefix");
    assert_eq!(crate::packing::service::gs1_check_digit(&sscc[..17]).to_string(), sscc[17..]);

    let scan = |s: &str, qty: i64| test::TestRequest::put().uri(&format!("/api/cartons/{id}/items")).set_json(json!({ "scan": s, "qty": qty }));
    let refused = call(&app, scan("1000-1002-01", 1), &picker, StatusCode::BAD_REQUEST).await;
    assert_eq!(refused["message"], "1000-1002-01 is not on order PK-1");
    // A pallet GTIN counts its 48 cases.
    let packed = call(&app, scan(PALLET_GTIN, 1), &picker, StatusCode::OK).await;
    assert_eq!(packed["contents"].as_array().unwrap().iter().map(|c| c["qty"].as_i64().unwrap()).sum::<i64>(), 48);
    let over = call(&app, scan(STRAWBERRIES, 40), &picker, StatusCode::BAD_REQUEST).await;
    assert!(over["message"].as_str().unwrap().starts_with("Only 32 of 1000-1000-01 are left"), "{over}");
    call(&app, scan(STRAWBERRIES, 32), &picker, StatusCode::OK).await;
    let again = call(&app, scan(STRAWBERRIES, 1), &picker, StatusCode::BAD_REQUEST).await;
    assert!(again["message"].as_str().unwrap().contains("packed already"), "{again}");

    // 81 expected (80 + the box), ± 10%: 70 is too light; only a supervisor can accept it.
    let close = |weight: f64, note: Option<&str>| test::TestRequest::put().uri(&format!("/api/cartons/{id}/close")).set_json(json!({ "weight": weight, "overrideNote": note }));
    let light = call(&app, close(70.0, None), &picker, StatusCode::CONFLICT).await;
    assert!(light["message"].as_str().unwrap().contains("expected 81.00"), "{light}");
    call(&app, close(70.0, Some("Scale is off")), &picker, StatusCode::CONFLICT).await;
    let closed = call(&app, close(70.0, Some("Scale is off")), &admin, StatusCode::OK).await;
    assert_eq!((closed["status"].as_str(), closed["weightOverrideNote"].as_str(), closed["length"].as_f64()), (Some("CLOSED"), Some("Scale is off"), Some(50.0)));
    call(&app, scan(STRAWBERRIES, 1), &picker, StatusCode::CONFLICT).await;

    // All picked and packed: the order is PACKED; nothing is left for another carton.
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/orders/{order}")), &admin, StatusCode::OK).await;
    assert_eq!((detail["order"]["status"].as_str(), detail["order"]["qtyPacked"].as_i64()), (Some("PACKED"), Some(80)));
    call(&app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": order })), &picker, StatusCode::BAD_REQUEST).await;

    let label = call(&app, test::TestRequest::get().uri(&format!("/api/cartons/{id}/label")), &picker, StatusCode::OK).await;
    assert_eq!((label["sscc"].as_str(), label["cartonNumber"].as_i64(), label["cartonCount"].as_i64()), (Some(sscc.as_str()), Some(1), Some(1)));
    assert_eq!(label["shipTo"], json!(["Fresh Mart", "Springfield"]));
    assert_eq!(label["contents"], json!([{ "sku": STRAWBERRIES, "qty": 80 }]));
    assert_eq!(label["loadReference"], "DEMO-SHIP-1");
    let cartons = call(&app, test::TestRequest::get().uri(&format!("/api/cartons?loadId={load}")), &picker, StatusCode::OK).await;
    assert_eq!(cartons.as_array().unwrap().len(), 1);
}

#[actix_web::test]
async fn a_carton_can_be_emptied_and_cancelled() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (_, orders) = picked(&state, &app, &admin, &[("PK-2", 10, 10)]).await;
    let carton = call(&app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": orders[0] })), &admin, StatusCode::OK).await;
    let id = carton["id"].as_i64().unwrap();
    let packed = call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/items")).set_json(json!({ "scan": STRAWBERRIES, "qty": 4 })), &admin, StatusCode::OK).await;
    let content = packed["contents"][0]["id"].as_i64().unwrap();
    // No carton type: the size must be given when closing.
    let no_size = call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/close")).set_json(json!({ "weight": 4 })), &admin, StatusCode::BAD_REQUEST).await;
    assert!(no_size["message"].as_str().unwrap().contains("length"), "{no_size}");
    let emptied = call(&app, test::TestRequest::delete().uri(&format!("/api/cartons/{id}/items/{content}")), &admin, StatusCode::OK).await;
    assert!(emptied["contents"].as_array().unwrap().is_empty() && emptied["loadId"].is_null());
    call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/close")).set_json(json!({ "weight": 1, "length": 1, "width": 1, "height": 1 })), &admin, StatusCode::BAD_REQUEST).await;
    let cancelled = call(&app, test::TestRequest::delete().uri(&format!("/api/cartons/{id}")), &admin, StatusCode::OK).await;
    assert_eq!(cancelled["status"], "CANCELLED");
}

/// A receiver that answers 500 to its first `failures` deliveries, recording every body.
pub(super) fn flaky_receiver(failures: usize) -> (String, Arc<Mutex<Vec<String>>>) {
    let bodies = Arc::new(Mutex::new(vec![]));
    let seen = Arc::new(AtomicUsize::new(0));
    let (b, s) = (bodies.clone(), seen.clone());
    let url = serve(move |cfg| {
        let (b, s) = (b.clone(), s.clone());
        cfg.route(
            "/hook",
            web::post().to(move |_req: HttpRequest, body: web::Bytes| {
                let (b, s) = (b.clone(), s.clone());
                async move {
                    b.lock().unwrap().push(String::from_utf8_lossy(&body).to_string());
                    if s.fetch_add(1, Ordering::SeqCst) < failures { HttpResponse::InternalServerError().finish() } else { HttpResponse::Ok().finish() }
                }
            }),
        );
    });
    (format!("{url}/hook"), bodies)
}

async fn outbox(state: &AppState) -> (String, i64) {
    sqlx::query_as("SELECT status, attempts FROM integration_outbox WHERE event = 'shipment.confirmed'").fetch_one(&state.pool).await.unwrap()
}

#[actix_web::test]
async fn a_shipment_is_confirmed_with_its_lots_and_cartons_and_retried_until_received() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (url, bodies) = flaky_receiver(2);
    call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(json!({ "name": "ERP", "url": url, "events": ["shipment.confirmed"] })), &admin, StatusCode::OK).await;
    let (_, large) = carton_types(&state, &app, &admin).await;
    // A ships whole (60); only 20 of B's 30 go on this load.
    let (load, orders) = picked(&state, &app, &admin, &[("SH-A", 60, 60), ("SH-B", 30, 20)]).await;
    let (a, b) = (orders[0], orders[1]);
    let carton = call(&app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": a, "cartonTypeId": large })), &admin, StatusCode::OK).await;
    let id = carton["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/items")).set_json(json!({ "scan": STRAWBERRIES, "qty": 60 })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/close")).set_json(json!({ "weight": 61 })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/shipment-notice")), &admin, StatusCode::CONFLICT).await;

    // An open carton holds the load back.
    let open = call(&app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": b })), &admin, StatusCode::OK).await;
    let open_id = open["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{open_id}/items")).set_json(json!({ "scan": STRAWBERRIES, "qty": 1 })), &admin, StatusCode::OK).await;
    let ship = || test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "COMPLETED" }));
    let held = call(&app, ship(), &admin, StatusCode::CONFLICT).await;
    assert!(held["message"].as_str().unwrap().contains("still open"), "{held}");
    call(&app, test::TestRequest::delete().uri(&format!("/api/cartons/{open_id}")), &admin, StatusCode::OK).await;
    call(&app, ship(), &admin, StatusCode::OK).await;

    let notice = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/shipment-notice")), &admin, StatusCode::OK).await;
    assert_eq!((notice["schemaVersion"].as_i64(), notice["referenceNumber"].as_str()), (Some(1), Some("DEMO-SHIP-1")));
    let shipped: Vec<(&str, &str, i64, i64)> = notice["orders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (o["orderNumber"].as_str().unwrap(), o["status"].as_str().unwrap(), o["lines"][0]["qtyShipped"].as_i64().unwrap(), o["lines"][0]["qtyOrdered"].as_i64().unwrap()))
        .collect();
    assert_eq!(shipped, vec![("SH-A", "SHIPPED", 60, 60), ("SH-B", "PARTIALLY_SHIPPED", 20, 30)]);
    let lots = notice["orders"][0]["lines"][0]["lots"].as_array().unwrap();
    assert_eq!((lots.len(), lots[0]["qty"].as_i64(), lots[0]["bestBy"].is_string()), (1, Some(60), true));
    assert_eq!(notice["orders"][1]["lines"][0]["lots"].as_array().unwrap().len(), 1);
    let cartons = notice["orders"][0]["cartons"].as_array().unwrap();
    assert_eq!((cartons.len(), cartons[0]["sscc"].as_str(), cartons[0]["weight"].as_f64()), (1, carton["scanCode"].as_str(), Some(61.0)));
    assert!(notice["orders"][1]["cartons"].as_array().unwrap().is_empty(), "the cancelled carton isn't listed");
    let loaded = call(&app, test::TestRequest::get().uri(&format!("/api/cartons/{id}")), &admin, StatusCode::OK).await;
    assert_eq!(loaded["status"], "LOADED");

    // The webhook failed once at once; the retries are due when their time comes.
    for _ in 0..100 {
        if outbox(&state).await.1 >= 1 {
            break;
        }
        actix_rt::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(outbox(&state).await, ("PENDING".to_string(), 1));
    assert_eq!(crate::integrations::deliver_due(&state).await, 0, "not due for 30 s");
    for expected in [("PENDING", 2), ("SENT", 3)] {
        sqlx::query("UPDATE integration_outbox SET next_attempt_at = datetime('now', '-1 second')").execute(&state.pool).await.unwrap();
        assert_eq!(crate::integrations::deliver_due(&state).await, 1);
        assert_eq!(outbox(&state).await, (expected.0.to_string(), expected.1));
    }
    let bodies = bodies.lock().unwrap().clone();
    assert_eq!(bodies.len(), 3);
    assert!(bodies.iter().all(|b| b == &bodies[0]), "the same signed body every time");
    let sent: Value = serde_json::from_str(&bodies[0]).unwrap();
    assert_eq!((sent["event"].as_str(), &sent["data"]), (Some("shipment.confirmed"), &notice));
}

#[actix_web::test]
async fn a_delivery_that_keeps_failing_is_dead_until_retried() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let (url, bodies) = flaky_receiver(3);
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({ "name": "webhook_max_attempts", "value": "2" })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(json!({ "name": "ERP", "url": url, "events": ["order.created"] })), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri("/api/orders").set_json(json!({ "warehouseId": 1, "orderNumber": "DL-1", "lines": [{ "sku": STRAWBERRIES, "qty": 1 }] })), &admin, StatusCode::OK).await;
    let attempts = || async { sqlx::query_scalar::<_, i64>("SELECT COALESCE(MAX(attempts), 0) FROM integration_outbox").fetch_one(&state.pool).await.unwrap() };
    for _ in 0..100 {
        if attempts().await >= 1 {
            break;
        }
        actix_rt::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    sqlx::query("UPDATE integration_outbox SET next_attempt_at = datetime('now', '-1 second')").execute(&state.pool).await.unwrap();
    crate::integrations::deliver_due(&state).await;

    call(&app, test::TestRequest::get().uri("/api/integrations/outbox"), &picker, StatusCode::FORBIDDEN).await;
    let dead = call(&app, test::TestRequest::get().uri("/api/integrations/outbox"), &admin, StatusCode::OK).await;
    assert_eq!((dead[0]["event"].as_str(), dead[0]["attempts"].as_i64(), dead[0]["webhookName"].as_str()), (Some("order.created"), Some(2), Some("ERP")));
    assert!(dead[0]["lastError"].as_str().unwrap().contains("500"), "{dead}");
    // Retried by hand: the third try fails again (still pending, a fresh count), the fourth works.
    let id = dead[0]["id"].as_i64().unwrap();
    let retried = call(&app, test::TestRequest::put().uri(&format!("/api/integrations/outbox/{id}/retry")), &admin, StatusCode::OK).await;
    assert_eq!((retried["status"].as_str(), retried["attempts"].as_i64()), (Some("PENDING"), Some(1)));
    let retried = call(&app, test::TestRequest::put().uri(&format!("/api/integrations/outbox/{id}/retry")), &admin, StatusCode::OK).await;
    assert_eq!(retried["status"], "SENT");
    call(&app, test::TestRequest::put().uri(&format!("/api/integrations/outbox/{id}/retry")), &admin, StatusCode::CONFLICT).await;
    assert_eq!(bodies.lock().unwrap().len(), 4);
    assert_eq!(crate::integrations::retry_delay_secs(1), 30);
    assert_eq!(crate::integrations::retry_delay_secs(3), 480);
    assert_eq!(crate::integrations::retry_delay_secs(20), 6 * 3600);
}
