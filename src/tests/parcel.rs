//! Group A step A9: parcel shipping (agent_docs/design.md §17.9), against a mock EasyPost.
//! No test calls the real provider.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::{test, web, HttpRequest, HttpResponse};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

use super::harness::*;
use super::packing::{call, carton_types, flaky_receiver, picked, scalar, STRAWBERRIES};
use super::platform::serve;
use crate::common::AppState;
use crate::config::ParcelConfig;

const WEBHOOK_SECRET: &str = "tracking-test-secret";

/// What the mock provider was sent: (path, body).
type Calls = Arc<Mutex<Vec<(String, Value)>>>;

/// A mock EasyPost v2 API. Rates: USPS GroundAdvantage 5.00 (5 days), UPS Ground 6.00 (3
/// days), USPS Priority 8.00 (2 days), USPS Express 30.00 (1 day). An address on "Nowhere Rd"
/// can't be verified; any other gets the ZIP+4 added. With `slow`, rating takes 3 seconds.
fn mock_easypost(slow: bool) -> (String, Calls) {
    let calls: Calls = Arc::new(Mutex::new(vec![]));
    let c = calls.clone();
    let url = serve(move |cfg| {
        let c = c.clone();
        let record = move |path: String, body: &web::Bytes| {
            let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
            c.lock().unwrap().push((path, value.clone()));
            value
        };
        let r1 = record.clone();
        cfg.route(
            "/v2/addresses/create_and_verify",
            web::post().to(move |body: web::Bytes| {
                let v = r1("verify".to_string(), &body);
                async move {
                    let mut a = v["address"].clone();
                    if a["street1"].as_str().unwrap_or("").contains("Nowhere") {
                        return HttpResponse::UnprocessableEntity().json(json!({"error": {"code": "ADDRESS.VERIFY.FAILURE", "message": "Unable to verify address.", "errors": [{"message": "Address not found"}]}}));
                    }
                    a["zip"] = json!(format!("{}-1234", a["zip"].as_str().unwrap_or("")));
                    HttpResponse::Ok().json(json!({ "address": a }))
                }
            }),
        );
        let r2 = record.clone();
        cfg.route(
            "/v2/shipments",
            web::post().to(move |body: web::Bytes| {
                r2("rate".to_string(), &body);
                async move {
                    if slow {
                        actix_rt::time::sleep(Duration::from_secs(3)).await;
                    }
                    let rate = |id: &str, carrier: &str, service: &str, price: &str, days: i64| json!({"id": id, "carrier": carrier, "service": service, "rate": price, "currency": "USD", "delivery_days": days, "delivery_date": null});
                    HttpResponse::Ok().json(json!({ "id": "shp_1", "rates": [
                        rate("rate_ground", "USPS", "GroundAdvantage", "5.00", 5),
                        rate("rate_ups", "UPS", "Ground", "6.00", 3),
                        rate("rate_priority", "USPS", "Priority", "8.00", 2),
                        rate("rate_express", "USPS", "Express", "30.00", 1),
                    ]}))
                }
            }),
        );
        let r3 = record.clone();
        cfg.route(
            "/v2/shipments/{id}/buy",
            web::post().to(move |req: HttpRequest, body: web::Bytes| {
                let v = r3(format!("buy {}", req.match_info().get("id").unwrap_or("")), &body);
                async move {
                    let rate = v["rate"]["id"].as_str().unwrap_or("").to_string();
                    let host = req.connection_info().host().to_string();
                    let carrier = if rate == "rate_ups" { "UPS" } else { "USPS" };
                    HttpResponse::Ok().json(json!({
                        "id": "shp_1", "tracking_code": format!("TRK-{rate}"),
                        "selected_rate": {"id": rate, "carrier": carrier, "service": "Ground", "rate": "6.00", "currency": "USD"},
                        "postage_label": {"label_pdf_url": format!("http://{host}/v2/labels/1.pdf"), "label_url": "https://example.test/1.png"},
                    }))
                }
            }),
        );
        cfg.route("/v2/labels/1.pdf", web::get().to(|| async { HttpResponse::Ok().content_type("application/pdf").body("%PDF-1.4 label") }));
        let r4 = record.clone();
        cfg.route(
            "/v2/shipments/{id}/refund",
            web::post().to(move |req: HttpRequest, body: web::Bytes| {
                r4(format!("refund {}", req.match_info().get("id").unwrap_or("")), &body);
                async { HttpResponse::Ok().json(json!({"id": "shp_1", "refund_status": "submitted"})) }
            }),
        );
        let r5 = record.clone();
        cfg.route(
            "/v2/scan_forms",
            web::post().to(move |body: web::Bytes| {
                r5("manifest".to_string(), &body);
                async { HttpResponse::Ok().json(json!({"id": "sf_1", "form_url": "https://example.test/sf_1.pdf"})) }
            }),
        );
    });
    (format!("{url}/v2"), calls)
}

/// The app's state with parcel shipping pointed at the mock.
async fn parcel_state(api_url: &str, timeout_secs: u64) -> AppState {
    let mut state = test_state().await;
    state.config.parcel = Some(ParcelConfig {
        api_key: "EZTK-test".to_string(),
        api_url: api_url.to_string(),
        webhook_secret: Some(WEBHOOK_SECRET.to_string()),
        timeout: Duration::from_secs(timeout_secs),
    });
    state
}

/// A parcel order picked, packed into one carton of 60 strawberries and closed at 61 (pounds).
/// Returns the load, the order and the carton.
async fn closed_carton<S, B>(state: &AppState, app: &S, admin: &str, street: &str) -> (i64, i64, i64)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let (_, large) = carton_types(state, app, admin).await;
    let (load, orders) = picked(state, app, admin, &[("PC-1", 60, 60)]).await;
    let order = orders[0];
    sqlx::query(
        "UPDATE orders SET ship_method = 'PARCEL', ship_to_address1 = ?, ship_to_state = 'IL', ship_to_postal_code = '62701', ship_to_country = 'USA',
            requested_delivery_date = datetime('now', '+3 days') WHERE id = ?",
    )
    .bind(street)
    .bind(order)
    .execute(&state.pool)
    .await
    .unwrap();
    let carton = call(app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": order, "cartonTypeId": large })), admin, StatusCode::OK).await;
    let id = carton["id"].as_i64().unwrap();
    call(app, test::TestRequest::put().uri(&format!("/api/cartons/{id}/items")).set_json(json!({ "scan": STRAWBERRIES, "qty": 60 })), admin, StatusCode::OK).await;
    (load, order, id)
}

fn signed(body: &Value, secret: &str) -> test::TestRequest {
    let bytes = serde_json::to_vec(body).unwrap();
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(&bytes);
    test::TestRequest::post()
        .uri("/api/parcel/tracking-webhook")
        .insert_header(("Content-Type", "application/json"))
        .insert_header(("X-Hmac-Signature", format!("hmac-sha256-hex={}", hex::encode(mac.finalize().into_bytes()))))
        .set_payload(bytes)
}

async fn status_of(state: &AppState, carton: i64) -> Vec<String> {
    sqlx::query_scalar("SELECT status FROM parcel_shipments WHERE carton_id = ? AND active AND status <> 'RATED' ORDER BY id").bind(carton).fetch_all(&state.pool).await.unwrap()
}

#[actix_web::test]
async fn a_packer_rates_labels_voids_and_ships_a_parcel() {
    let (api, calls) = mock_easypost(false);
    let state = parcel_state(&api, 5).await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let packer = login_user(&app).await;
    let (url, bodies) = flaky_receiver(0);
    call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(json!({ "name": "ERP", "url": url, "events": ["parcel.delivered"] })), &admin, StatusCode::OK).await;
    let (load, order, carton) = closed_carton(&state, &app, &admin, "1 Main St").await;
    let rates = || test::TestRequest::post().uri(&format!("/api/cartons/{carton}/rates"));

    // Only a closed carton is rated.
    call(&app, rates(), &packer, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{carton}/close")).set_json(json!({ "weight": 61 })), &packer, StatusCode::OK).await;

    // Due in 3 days: UPS Ground (6.00, 3 days) is the cheapest on time; USPS Ground is late.
    let quote = call(&app, rates(), &packer, StatusCode::OK).await;
    assert_eq!(quote["recommendedRateId"], "rate_ups");
    assert!(quote["note"].is_null());
    assert_eq!(quote["rates"][0]["id"], "rate_ground", "cheapest first");
    assert_eq!(quote["rates"][0]["meetsDate"], false);
    assert_eq!((quote["address"]["verified"].as_bool(), quote["address"]["suggested"]["zip"].as_str()), (Some(true), Some("62701-1234")));
    {
        let calls = calls.lock().unwrap();
        let rated = &calls.iter().find(|c| c.0 == "rate").unwrap().1["shipment"];
        assert_eq!(rated["parcel"]["weight"].as_f64(), Some(976.0), "61 lb in ounces");
        assert_eq!(rated["parcel"]["length"].as_f64(), Some(50.0));
        assert_eq!(rated["to_address"]["zip"], "62701-1234", "the corrected address is rated");
        assert_eq!((rated["from_address"]["street1"].as_str(), rated["from_address"]["country"].as_str()), (Some("123 Main St"), Some("US")));
    }

    // A label only at a quoted rate.
    let buy = |rate: &str| test::TestRequest::post().uri(&format!("/api/cartons/{carton}/shipping-label")).set_json(json!({ "rateId": rate }));
    call(&app, buy("rate_made_up"), &packer, StatusCode::BAD_REQUEST).await;
    let labeled = call(&app, buy("rate_ups"), &packer, StatusCode::OK).await;
    assert_eq!((labeled["status"].as_str(), labeled["carrier"].as_str(), labeled["trackingNumber"].as_str(), labeled["hasLabel"].as_bool()), (Some("LABELED"), Some("UPS"), Some("TRK-rate_ups"), Some(true)));
    let file = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/cartons/{carton}/shipping-label")).insert_header(bearer(&packer)).to_request()).await;
    assert_eq!(file.status(), StatusCode::OK);
    assert_eq!(file.headers().get("content-type").unwrap(), "application/pdf");
    assert_eq!(test::read_body(file).await, "%PDF-1.4 label");
    let c = call(&app, test::TestRequest::get().uri(&format!("/api/cartons/{carton}")), &packer, StatusCode::OK).await;
    assert_eq!(c["trackingNumber"], "TRK-rate_ups");
    call(&app, rates(), &packer, StatusCode::CONFLICT).await;
    call(&app, buy("rate_ups"), &packer, StatusCode::CONFLICT).await;

    // Void it: the postage is refunded and the carton loses its tracking number; then relabel.
    let voided = call(&app, test::TestRequest::delete().uri(&format!("/api/cartons/{carton}/shipping-label")), &packer, StatusCode::OK).await;
    assert_eq!(voided["status"], "VOIDED");
    assert!(calls.lock().unwrap().iter().any(|c| c.0 == "refund shp_1"));
    let c = call(&app, test::TestRequest::get().uri(&format!("/api/cartons/{carton}")), &packer, StatusCode::OK).await;
    assert!(c["trackingNumber"].is_null());
    call(&app, buy("rate_ups"), &packer, StatusCode::BAD_REQUEST).await; // the quote was used
    call(&app, rates(), &packer, StatusCode::OK).await;
    call(&app, buy("rate_ups"), &packer, StatusCode::OK).await;
    assert_eq!(status_of(&state, carton).await, ["VOIDED", "LABELED"]);

    // The ERP gets the tracking number and carrier with the ship confirmation.
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": "COMPLETED" })), &admin, StatusCode::OK).await;
    let notice = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load}/shipment-notice")), &admin, StatusCode::OK).await;
    let shipped = &notice["orders"][0]["cartons"][0];
    assert_eq!((shipped["trackingNumber"].as_str(), shipped["parcelCarrier"].as_str()), (Some("TRK-rate_ups"), Some("UPS")));

    // End of day: UPS's labels go on one manifest; then they can't be voided.
    let manifest = |carrier: &str| test::TestRequest::post().uri("/api/parcel/manifest").set_json(json!({ "warehouseId": 1, "carrier": carrier }));
    call(&app, manifest("USPS"), &packer, StatusCode::BAD_REQUEST).await;
    let m = call(&app, manifest("ups"), &packer, StatusCode::OK).await;
    assert_eq!((m["count"].as_i64(), m["manifestUrl"].as_str(), m["trackingNumbers"].clone()), (Some(1), Some("https://example.test/sf_1.pdf"), json!(["TRK-rate_ups"])));
    assert_eq!(calls.lock().unwrap().iter().find(|c| c.0 == "manifest").unwrap().1, json!({"shipments": [{"id": "shp_1"}]}));
    call(&app, manifest("UPS"), &packer, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::delete().uri(&format!("/api/cartons/{carton}/shipping-label")), &packer, StatusCode::CONFLICT).await;
    let listed = call(&app, test::TestRequest::get().uri(&format!("/api/parcel/shipments?orderId={order}&status=MANIFESTED")), &packer, StatusCode::OK).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);

    // Tracking: only signed updates count; delivered sends parcel.delivered.
    let update = |status: &str| json!({"description": "tracker.updated", "result": {"object": "Tracker", "tracking_code": "TRK-rate_ups", "status": status}});
    expect_status(test::call_service(&app, signed(&update("delivered"), "wrong-secret").to_request()).await, StatusCode::UNAUTHORIZED).await;
    expect_status(test::call_service(&app, test::TestRequest::post().uri("/api/parcel/tracking-webhook").set_json(update("delivered")).to_request()).await, StatusCode::UNAUTHORIZED).await;
    assert_eq!(status_of(&state, carton).await, ["VOIDED", "MANIFESTED"]);
    expect_status(test::call_service(&app, signed(&update("in_transit"), WEBHOOK_SECRET).to_request()).await, StatusCode::OK).await;
    assert_eq!(status_of(&state, carton).await, ["VOIDED", "MANIFESTED"]);
    expect_status(test::call_service(&app, signed(&update("delivered"), WEBHOOK_SECRET).to_request()).await, StatusCode::OK).await;
    assert_eq!(status_of(&state, carton).await, ["VOIDED", "DELIVERED"]);
    let unknown = json!({"result": {"tracking_code": "NOPE", "status": "delivered"}});
    expect_status(test::call_service(&app, signed(&unknown, WEBHOOK_SECRET).to_request()).await, StatusCode::OK).await;
    for _ in 0..100 {
        if !bodies.lock().unwrap().is_empty() {
            break;
        }
        actix_rt::time::sleep(Duration::from_millis(20)).await;
    }
    let sent: Value = serde_json::from_str(&bodies.lock().unwrap()[0]).unwrap();
    assert_eq!((sent["event"].as_str(), sent["data"]["trackingNumber"].as_str(), sent["data"]["orderId"].as_i64()), (Some("parcel.delivered"), Some("TRK-rate_ups"), Some(order)));
}

#[actix_web::test]
async fn rates_follow_the_service_level_and_problems_are_clear() {
    let (api, _) = mock_easypost(false);
    let state = parcel_state(&api, 5).await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (_, order, carton) = closed_carton(&state, &app, &admin, "1 Nowhere Rd").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/cartons/{carton}/close")).set_json(json!({ "weight": 61 })), &admin, StatusCode::OK).await;

    // An address the carrier can't verify is reported, and the rates still come.
    let quote = call(&app, test::TestRequest::post().uri(&format!("/api/cartons/{carton}/rates")), &admin, StatusCode::OK).await;
    assert_eq!(quote["address"]["verified"], false);
    assert!(quote["address"]["messages"][0].as_str().unwrap().contains("Address not found"), "{quote}");
    assert!(quote["address"]["suggested"].is_null());

    // A named service level is the only choice, even when dearer.
    sqlx::query("UPDATE orders SET service_level = 'usps express', requested_delivery_date = NULL WHERE id = ?").bind(order).execute(&state.pool).await.unwrap();
    let quote = call(&app, test::TestRequest::post().uri(&format!("/api/cartons/{carton}/rates")), &admin, StatusCode::OK).await;
    assert_eq!(quote["recommendedRateId"], "rate_express");
    let quotes = scalar(&state, &format!("SELECT COUNT(*) FROM parcel_shipments WHERE carton_id = {carton} AND active")).await;
    assert_eq!(quotes, 1, "a new quote replaces the old");

    // Settings are checked.
    let unit = |v: &str| test::TestRequest::put().uri("/api/settings").set_json(json!({ "name": "parcel_weight_unit", "value": v }));
    call(&app, unit("stone"), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, unit("KG"), &admin, StatusCode::OK).await;

    // Without PARCEL_API_KEY parcel shipping is off; a slow provider is a 502.
    let off = test_state().await;
    let off_app = test_app(&off).await;
    let token = login_admin(&off_app).await;
    let body = call(&off_app, test::TestRequest::post().uri("/api/cartons/1/rates"), &token, StatusCode::BAD_REQUEST).await;
    assert!(body["message"].as_str().unwrap().contains("PARCEL_API_KEY"), "{body}");
    expect_status(test::call_service(&off_app, signed(&json!({}), WEBHOOK_SECRET).to_request()).await, StatusCode::UNAUTHORIZED).await;

    let (slow_api, _) = mock_easypost(true);
    let slow = parcel_state(&slow_api, 1).await;
    let slow_app = test_app(&slow).await;
    let token = login_admin(&slow_app).await;
    let (_, _, carton) = closed_carton(&slow, &slow_app, &token, "1 Main St").await;
    call(&slow_app, test::TestRequest::put().uri(&format!("/api/cartons/{carton}/close")).set_json(json!({ "weight": 61 })), &token, StatusCode::OK).await;
    let body = call(&slow_app, test::TestRequest::post().uri(&format!("/api/cartons/{carton}/rates")), &token, StatusCode::BAD_GATEWAY).await;
    assert_eq!(body["code"], "BAD_GATEWAY");
    assert!(body["message"].as_str().unwrap().contains("didn't answer in time"), "{body}");
}

#[actix_web::test]
async fn parcel_orders_are_planned_onto_the_days_parcel_load() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    // The demo order SO-1003 ships by parcel two days from now (seed 9005).
    let day = (chrono::Utc::now() + chrono::Duration::days(2)).date_naive().to_string();
    let order = |number: &str, method: &str| json!({ "warehouseId": 1, "orderNumber": number, "shipMethod": method, "requestedShipDate": format!("{day}T15:00:00Z"), "lines": [{ "sku": STRAWBERRIES, "qty": 5 }] });
    for (n, m) in [("P-1", "PARCEL"), ("P-2", "PARCEL"), ("T-1", "LTL")] {
        call(&app, test::TestRequest::post().uri("/api/orders").set_json(order(n, m)), &admin, StatusCode::OK).await;
    }
    let plan = || test::TestRequest::post().uri("/api/orders/plan").set_json(json!({ "warehouseId": 1, "date": day, "groupBy": "customer" }));
    let planned = call(&app, plan(), &admin, StatusCode::OK).await;
    let parcel = planned.as_array().unwrap().iter().find(|p| p["group"] == "PARCEL").expect("a parcel group");
    // Demo order SO-1003 ships by parcel too; the LTL order doesn't join.
    assert_eq!(parcel["orderNumbers"], json!(["SO-1003", "P-1", "P-2"]));
    let load = parcel["loadId"].as_i64().unwrap();
    let lines = scalar(&state, &format!("SELECT COUNT(*) FROM load_lines WHERE load_id = {load} AND active")).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM loads WHERE id = {load} AND reference_number = 'PARCEL {day}'")).await, 1);

    // A later parcel order joins the same load.
    call(&app, test::TestRequest::post().uri("/api/orders").set_json(order("P-3", "PARCEL")), &admin, StatusCode::OK).await;
    let planned = call(&app, plan(), &admin, StatusCode::OK).await;
    let again = planned.as_array().unwrap().iter().find(|p| p["group"] == "PARCEL").unwrap();
    assert_eq!((again["orderNumbers"].clone(), again["loadId"].as_i64()), (json!(["P-3"]), Some(load)));
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM load_lines WHERE load_id = {load} AND active")).await, lines + 1);
}
