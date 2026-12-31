//! Cleanup and consistency (Phase 6): one error format (T35), plural routes with deprecated
//! singular aliases (T36), a complete OpenAPI document (T34), and badge registration on a
//! device (needed by T38).

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;

fn assert_error(body: &Value, status: &str, code: &str) {
    assert_eq!(body["status"], status, "{body}");
    assert_eq!(body["code"], code, "{body}");
    assert!(body["message"].as_str().is_some_and(|m| !m.is_empty()), "{body}");
    assert_eq!(body.as_object().map(|o| o.len()), Some(3), "only status, message and code: {body}");
}

// ---------------------------------------------------------------- T35: one error format

#[actix_web::test]
async fn every_error_uses_status_message_and_code() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    // 401 from the auth extractor.
    let resp = test::call_service(&app, test::TestRequest::get().uri("/api/loads").to_request()).await;
    assert_error(&expect_status(resp, StatusCode::UNAUTHORIZED).await, "fail", "UNAUTHORIZED");

    // 403 from the role checks.
    let req = test::TestRequest::post().uri("/api/settings/reload").insert_header(bearer(&user)).to_request();
    assert_error(&expect_status(test::call_service(&app, req).await, StatusCode::FORBIDDEN).await, "fail", "FORBIDDEN");

    // 404 for an unknown API path, instead of an empty body.
    let req = test::TestRequest::get().uri("/api/no-such-endpoint").insert_header(bearer(&admin)).to_request();
    assert_error(&expect_status(test::call_service(&app, req).await, StatusCode::NOT_FOUND).await, "fail", "NOT_FOUND");

    // 400 from a handler.
    let req = test::TestRequest::get().uri("/api/exceptions?pageSize=x").insert_header(bearer(&admin)).to_request();
    assert_error(&expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await, "fail", "BAD_REQUEST");

    // 409 from registration.
    let req = test::TestRequest::post()
        .uri("/api/register")
        .insert_header(bearer(&admin))
        .set_json(json!({ "username": USER_USERNAME, "email": "x@example.com", "firstName": "J", "lastName": "B", "password": "whatever-123" }))
        .to_request();
    assert_error(&expect_status(test::call_service(&app, req).await, StatusCode::CONFLICT).await, "fail", "CONFLICT");
}

#[actix_web::test]
async fn resolving_an_exception_answers_with_json_not_a_bare_string() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let req = test::TestRequest::put()
        .uri("/api/exceptions/1")
        .insert_header(bearer(&admin))
        .set_json(json!({ "actionId": 0, "refId": 0, "note": "done" }))
        .to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(body["id"], 1, "{body}");
    assert!(body["message"].is_string(), "{body}");
}

// ---------------------------------------------------------------- T36: plural routes

#[actix_web::test]
async fn singular_routes_still_work_but_are_marked_deprecated() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let req = test::TestRequest::get().uri("/api/load/1/pallets").insert_header(bearer(&admin)).to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers().get("deprecation").unwrap(), "true");
    assert_eq!(resp.headers().get("link").unwrap(), "</api/loads/1/pallets>; rel=\"successor-version\"");
    let old = test::read_body(resp).await;

    let req = test::TestRequest::get().uri("/api/loads/1/pallets").insert_header(bearer(&admin)).to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(resp.headers().get("deprecation").is_none());
    assert_eq!(test::read_body(resp).await, old, "the alias serves the same handler");

    // Query strings survive the rewrite.
    let req = test::TestRequest::get().uri("/api/warehouse/1?embed=address").insert_header(bearer(&admin)).to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert!(body["address"].is_object(), "{body}");

    // The old bulk item path had a trailing slash.
    let req = test::TestRequest::patch().uri("/api/items/").insert_header(bearer(&admin)).set_json(json!([])).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
}

#[actix_web::test]
async fn warehouse_summary_is_not_mistaken_for_a_warehouse_id() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    for uri in ["/api/warehouses/summary", "/api/warehouses/1", "/api/warehouses/1/workers"] {
        let req = test::TestRequest::get().uri(uri).insert_header(bearer(&admin)).to_request();
        expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    }
}

// ---------------------------------------------------------------- T34: OpenAPI document

#[actix_web::test]
async fn the_openapi_document_lists_every_route() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let doc = expect_status(
        test::call_service(&app, test::TestRequest::get().uri("/api-docs/openapi.json").to_request()).await,
        StatusCode::OK,
    )
    .await;

    // Every route registered in configure_app.
    let expected = [
        ("get", "/healthcheck"),
        ("post", "/api/register"), ("post", "/api/login"), ("post", "/api/pin/login"), ("get", "/api/logout"), ("get", "/api/users"),
        ("get", "/api/companies"),
        ("get", "/api/exceptions"), ("get", "/api/exceptions/{id}/actions"), ("put", "/api/exceptions/{id}"),
        ("get", "/api/inventory"), ("get", "/api/inventory/{id}/lots"), ("get", "/api/inventory/transactions"), ("get", "/api/inventory/{sku}/ledger"), ("get", "/api/items"), ("get", "/api/items/{sku}/uoms"), ("put", "/api/items/{sku}/uoms"), ("get", "/api/gtin/{code}"), ("get", "/api/orders"), ("post", "/api/orders"), ("post", "/api/orders/import"), ("post", "/api/orders/plan"), ("get", "/api/orders/{id}"), ("put", "/api/orders/{id}"), ("put", "/api/orders/{id}/status"), ("post", "/api/loads/{id}/orders"), ("delete", "/api/loads/{id}/orders/{order_id}"), ("get", "/api/carton-types"), ("post", "/api/carton-types"), ("put", "/api/carton-types/{id}"), ("delete", "/api/carton-types/{id}"), ("get", "/api/packing/find"), ("get", "/api/packing/{order_id}"), ("get", "/api/cartons"), ("post", "/api/cartons"), ("get", "/api/cartons/{id}"), ("delete", "/api/cartons/{id}"), ("put", "/api/cartons/{id}/items"), ("delete", "/api/cartons/{id}/items/{content_id}"), ("put", "/api/cartons/{id}/close"), ("get", "/api/cartons/{id}/label"), ("get", "/api/loads/{id}/shipment-notice"), ("get", "/api/integrations/outbox"), ("put", "/api/integrations/outbox/{id}/retry"), ("get", "/api/tasks"), ("get", "/api/tasks/picks"), ("get", "/api/tasks/moves"), ("post", "/api/tasks/moves"), ("get", "/api/tasks/workers"), ("put", "/api/tasks/workers/{id}"), ("put", "/api/tasks/bulk"), ("get", "/api/tasks/{id}"), ("put", "/api/tasks/{id}/assign"), ("put", "/api/tasks/{id}/priority"), ("put", "/api/tasks/{id}/hold"), ("put", "/api/tasks/{id}/release"), ("put", "/api/tasks/{id}/cancel"), ("put", "/api/tasks/{id}/start"), ("put", "/api/tasks/{id}/pause"), ("put", "/api/tasks/{id}/skip"), ("put", "/api/tasks/{id}/confirm"), ("put", "/api/tasks/{id}/short"), ("get", "/api/version"), ("get", "/api/labor/live"), ("get", "/api/labor/performance"), ("get", "/api/labor/standards"), ("put", "/api/labor/standards"), ("post", "/api/labor/indirect"), ("put", "/api/labor/indirect/{id}/end"), ("get", "/api/labor/me"), ("get", "/api/labor/plan"),
        ("get", "/api/docks/availability"), ("get", "/api/dock-appointments/unbooked-loads"), ("get", "/api/dock-appointments"), ("get", "/api/dock-appointments/{id}"),
        ("post", "/api/dock-appointments"), ("put", "/api/dock-appointments/{id}"), ("put", "/api/dock-appointments/{id}/cancel"),
        ("get", "/api/warehouses/{id}/dock-settings"), ("put", "/api/docks/{id}/settings"), ("post", "/api/warehouses/{id}/dock-closures"),
        ("delete", "/api/dock-closures/{id}"), ("get", "/api/reports/appointments"), ("get", "/api/reports/dock-utilization"),
        ("get", "/api/carrier/loads"), ("get", "/api/carrier/availability"), ("get", "/api/carrier/appointments"), ("post", "/api/carrier/appointments"),
        ("put", "/api/carrier/appointments/{id}"), ("put", "/api/carrier/appointments/{id}/cancel"),
        ("get", "/api/companies/{id}/users"), ("post", "/api/companies/{id}/users"), ("post", "/api/companies/{id}/users/{user_id}/invite"),
        ("post", "/api/invitations/accept"), ("get", "/api/wave-templates"), ("post", "/api/wave-templates"), ("put", "/api/wave-templates/{id}"), ("delete", "/api/wave-templates/{id}"), ("post", "/api/waves/preview"), ("post", "/api/waves"), ("get", "/api/waves"), ("get", "/api/waves/{id}"), ("put", "/api/waves/{id}/release"), ("put", "/api/waves/{id}/cancel"), ("post", "/api/tasks/cluster"), ("get", "/api/items/{sku}/freight"), ("put", "/api/items/{sku}/freight"), ("get", "/api/loads/{id}/bol"), ("get", "/api/orders/{id}/packing-list"), ("put", "/api/pallets/{id}/cross-dock"), ("post", "/api/cartons/{id}/rates"), ("post", "/api/cartons/{id}/shipping-label"), ("get", "/api/cartons/{id}/shipping-label"), ("delete", "/api/cartons/{id}/shipping-label"), ("get", "/api/parcel/shipments"), ("post", "/api/parcel/manifest"), ("post", "/api/parcel/tracking-webhook"), ("get", "/api/adjustment-reasons"), ("put", "/api/adjustment-reasons/{code}"), ("get", "/api/inventory/adjustments"), ("get", "/api/inventory/adjustments/{id}"), ("post", "/api/inventory/adjustments"), ("put", "/api/inventory/adjustments/{id}/approve"), ("put", "/api/inventory/adjustments/{id}/reject"), ("put", "/api/inventory/adjustments/{id}/photo"), ("get", "/api/inventory/adjustments/{id}/photo"), ("get", "/api/reports/adjustments"), ("get", "/api/inventory/holds"), ("get", "/api/inventory/holds/{id}"), ("post", "/api/inventory/holds"), ("put", "/api/inventory/holds/{id}/release"), ("get", "/api/qc-rules"), ("post", "/api/qc-rules"), ("put", "/api/qc-rules/{id}"), ("get", "/api/qc/pending"), ("get", "/api/qc/inspections"), ("post", "/api/qc/inspections"), ("put", "/api/qc/inspections/{id}/photo"), ("get", "/api/qc/inspections/{id}/photo"), ("post", "/api/inventory/moves"), ("get", "/api/transfers"), ("get", "/api/transfers/{id}"), ("post", "/api/transfers"), ("put", "/api/transfers/{id}/status"), ("get", "/api/pick-faces"), ("post", "/api/pick-faces"), ("put", "/api/pick-faces/{id}"), ("delete", "/api/pick-faces/{id}"), ("post", "/api/replenishment/run"), ("get", "/api/containers/{lpn}"), ("post", "/api/containers"), ("put", "/api/containers/{id}/nest"), ("put", "/api/containers/{id}/unnest"), ("get", "/api/serials/{sku}/{serial}"), ("get", "/api/serials"), ("post", "/api/serials"), ("post", "/api/serials/count"), ("put", "/api/items/{sku}/serial-tracking"), ("get", "/api/kits/{sku}/bom"), ("get", "/api/reports/cost-of-goods-shipped"), ("put", "/api/kits/{sku}/bom"), ("get", "/api/kit-work-orders"), ("get", "/api/kit-work-orders/{id}"), ("post", "/api/kit-work-orders"), ("put", "/api/kit-work-orders/{id}/status"), ("post", "/api/items"), ("patch", "/api/items"),
        ("get", "/api/loads"), ("post", "/api/loads"), ("put", "/api/loads/{id}/scan/{scan_code}"),
        ("put", "/api/loads/{load_id}/receive/{pallet_id}"), ("get", "/api/loads/{load_id}/pallets"),
        ("get", "/api/loads/{id}"), ("put", "/api/loads/{id}/status"),
        ("get", "/api/loads/{id}/lines"), ("get", "/api/loads/{id}/picks"), ("post", "/api/loads/{id}/picks"),
        ("put", "/api/loads/{id}/picks/{pick_id}"), ("put", "/api/loads/{id}/picks/{pick_id}/unpick"), ("delete", "/api/loads/{id}/picks/{pick_id}"),
        ("get", "/api/pallets/scan/{scan_code}"), ("get", "/api/pallets/{id}/putaway"), ("put", "/api/pallets/{id}/putaway"),
        ("get", "/api/warehouses/{id}/docks"), ("post", "/api/warehouses/{id}/docks"),
        ("put", "/api/warehouses/{warehouse_id}/docks/{dock_id}"), ("delete", "/api/warehouses/{warehouse_id}/docks/{dock_id}"),
        ("get", "/api/warehouses/{id}/layout"), ("put", "/api/warehouses/{id}/layout"),
        ("get", "/api/schedules/loads"), ("post", "/api/schedules/loads"),
        ("put", "/api/schedules/assignments"), ("post", "/api/schedules/copy"),
        ("get", "/api/maintenance"), ("post", "/api/maintenance"),
        ("put", "/api/maintenance/{id}/assign"), ("put", "/api/maintenance/{id}/resolve"),
        ("get", "/api/maintenance/{id}/photo"), ("put", "/api/maintenance/{id}/photo"),
        ("get", "/api/mobile/worker"), ("get", "/api/mobile/worker/shifts"),
        ("get", "/api/mobile/worker/timecard"), ("put", "/api/mobile/worker/timecard/{in_out}"),
        ("get", "/api/settings"), ("get", "/api/settings/warehouse"), ("post", "/api/settings/reload"), ("post", "/api/rules/run"),
        ("put", "/api/settings"), ("delete", "/api/settings/{warehouse_id}/{name}"),
        ("get", "/api/warehouses/{id}/storage"), ("post", "/api/warehouses/{id}/storage"),
        ("get", "/api/warehouses/{warehouse_id}/storage/{storage_id}"), ("put", "/api/warehouses/{warehouse_id}/storage/{storage_id}"),
        ("get", "/api/warehouses"), ("post", "/api/warehouses"), ("get", "/api/warehouses/summary"),
        ("get", "/api/warehouses/{warehouse_id}"), ("get", "/api/warehouses/{warehouse_id}/workers"),
        ("post", "/api/workers"), ("put", "/api/workers/{id}"), ("patch", "/api/workers/{id}/pin"), ("get", "/api/workers/timeclocks"),
        ("get", "/api/schedules"),
        ("get", "/api/exceptions/codes"),
        ("post", "/api/platform/login"), ("post", "/api/platform/logout"), ("get", "/api/platform/tenants"), ("post", "/api/platform/tenants"),
        ("put", "/api/platform/tenants/{code}/suspend"), ("put", "/api/platform/tenants/{code}/resume"),
        ("put", "/api/me/device"), ("delete", "/api/me/device"), ("get", "/api/me/push-preferences"), ("put", "/api/me/push-preferences"),
        ("get", "/api/notifications"), ("put", "/api/notifications/{id}/read"), ("put", "/api/notifications/read-all"),
        ("get", "/api/notifications/subscriptions"), ("post", "/api/notifications/subscriptions"),
        ("delete", "/api/notifications/subscriptions/{id}"), ("post", "/api/notifications/subscriptions/{id}/test"),
        ("get", "/api/cycle-counts"), ("post", "/api/cycle-counts"), ("get", "/api/cycle-counts/{id}"),
        ("put", "/api/cycle-counts/{id}"), ("delete", "/api/cycle-counts/{id}"),
        ("get", "/api/dashboard"),
        ("get", "/api/reports/inventory-valuation"), ("get", "/api/reports/timesheets"), ("get", "/api/loads/{id}/manifest"),
        ("get", "/api/history/{entity}/{id}"),
        ("get", "/api/me"), ("put", "/api/me"), ("put", "/api/me/password"), ("get", "/api/roles"), ("put", "/api/users/{id}/role"),
        ("get", "/api/api-keys"), ("post", "/api/api-keys"), ("delete", "/api/api-keys/{id}"),
        ("get", "/api/sso/config"), ("get", "/api/sso/login"), ("get", "/api/sso/callback"),
        ("get", "/api/integrations/events"), ("get", "/api/integrations/webhooks"), ("post", "/api/integrations/webhooks"),
        ("delete", "/api/integrations/webhooks/{id}"), ("get", "/api/integrations/webhooks/{id}/deliveries"),
        ("post", "/api/integrations/webhooks/{id}/test"),
        ("post", "/api/loads/asn"), ("get", "/api/carriers"), ("put", "/api/loads/{id}/carrier"),
        ("get", "/api/gate/visits"), ("post", "/api/gate/check-in"), ("put", "/api/gate/visits/{id}/check-out"),
        ("get", "/api/mobile/tasks/next"),
        ("post", "/api/users"), ("put", "/api/users/{id}"), ("put", "/api/users/{id}/active"),
        ("put", "/api/users/{id}/password"), ("post", "/api/users/{id}/unlock"),
        ("post", "/api/auth/refresh"), ("post", "/api/users/{id}/logout-everywhere"),
        ("get", "/api/warehouses/{id}/layouts"), ("get", "/api/layouts/{id}"), ("post", "/api/warehouses/{id}/layouts/draft"),
        ("put", "/api/layouts/{id}/objects"), ("post", "/api/layouts/{id}/check"), ("post", "/api/layouts/{id}/publish"),
        ("delete", "/api/layouts/{id}"), ("get", "/api/layouts/{id}/export"), ("post", "/api/warehouses/{id}/layouts/import"),
        ("get", "/api/warehouses/{id}/layout-templates"), ("post", "/api/warehouses/{id}/layout-templates"),
        ("delete", "/api/layout-templates/{id}"),
        ("get", "/api/warehouses/{id}/layout/overlay"), ("post", "/api/warehouses/{id}/layout/route"),
        ("post", "/api/loads/{id}/extras"), ("put", "/api/loads/{load_id}/receive/{pallet_id}/photo"),
        ("get", "/api/loads/{load_id}/receive/{pallet_id}/photo"), ("get", "/api/loads/{id}/receipt-report"),
        ("put", "/api/loads/{id}/receipt-report"), ("post", "/api/loads/{id}/receipt-report/send"), ("get", "/api/receipt-reports"),
        ("get", "/api/receipt-reports/vendor-accuracy"), ("put", "/api/loads/{id}/vendor"), ("put", "/api/companies/{id}/receiving-report-email"),
        ("get", "/api/yard"), ("get", "/api/warehouses/{id}/yard-spots"), ("post", "/api/warehouses/{id}/yard-spots"),
        ("put", "/api/warehouses/{id}/yard-spots/{spotId}"), ("delete", "/api/warehouses/{id}/yard-spots/{spotId}"),
        ("get", "/api/yard/trailers/{id}"), ("put", "/api/yard/trailers/{id}"), ("post", "/api/yard/moves"), ("put", "/api/yard/moves/{id}/confirm"),
        ("get", "/api/mobile/yard-moves/next"), ("put", "/api/companies/{id}/detention-free-hours"), ("get", "/api/reports/yard-dwell"),
        ("post", "/api/loads/{id}/pallets/{palletId}/label"), ("get", "/api/pallets/{id}/label"), ("get", "/api/mobile/receiving/open-pallets"),
        ("post", "/api/velocity/run"), ("get", "/api/velocity"), ("put", "/api/velocity/{warehouseId}/{sku}/class"), ("get", "/api/velocity/report"),
        ("get", "/api/velocity/face-suggestions"),
        ("get", "/api/space/utilization"), ("get", "/api/space/history"), ("post", "/api/space/snapshot"),
        ("get", "/api/slotting/coverage"), ("post", "/api/slotting/runs"), ("get", "/api/slotting/runs"), ("get", "/api/slotting/runs/{id}"),
        ("put", "/api/slotting/runs/{id}/apply"), ("put", "/api/slotting/runs/{id}/discard"), ("post", "/api/slotting/location-attributes"),
        ("get", "/api/return-reasons"), ("put", "/api/return-reasons/{code}"), ("get", "/api/rmas/lookup"), ("get", "/api/rmas"), ("get", "/api/rmas/{id}"), ("post", "/api/rmas"), ("put", "/api/rmas/{id}/status"), ("put", "/api/rmas/{id}/load"), ("post", "/api/rmas/{id}/receipts"), ("get", "/api/orders/{id}/returnable"), ("get", "/api/returns/arrivals"), ("post", "/api/returns/arrivals"), ("get", "/api/returns/pending"), ("post", "/api/returns/dispositions"), ("get", "/api/returns/dispositions"), ("put", "/api/returns/refurbish/{lotId}/complete"), ("put", "/api/returns/photos/{kind}/{id}"), ("get", "/api/returns/photos/{kind}/{id}"), ("get", "/api/vendor-returns/candidates"), ("get", "/api/vendor-returns"), ("get", "/api/vendor-returns/{id}"), ("get", "/api/vendor-returns/{id}/packing-list"), ("post", "/api/vendor-returns"), ("put", "/api/vendor-returns/{id}/status"), ("post", "/api/recalls/preview"), ("get", "/api/recalls"), ("get", "/api/recalls/{id}"), ("get", "/api/lots/{id}/recalls"), ("post", "/api/recalls"), ("put", "/api/recalls/{id}"), ("put", "/api/recalls/{id}/status"), ("get", "/api/recalls/{id}/trace"), ("put", "/api/recalls/{id}/customers/{lineId}"), ("get", "/api/reports/returns"), ("get", "/api/reports/vendor-returns"), ("get", "/api/kpis"), ("get", "/api/kpis/definitions"), ("get", "/api/kpis/{kpi}/definition"), ("get", "/api/kpis/{kpi}/records"), ("get", "/api/kpis/targets"), ("put", "/api/kpis/targets"), ("get", "/api/reporting/$metadata"), ("get", "/api/reporting/kpis"), ("get", "/api/reporting/{view}"), ("get", "/api/reports"), ("get", "/api/reports/{id}/run"), ("get", "/api/report-views"), ("get", "/api/report-views/{id}"), ("get", "/api/report-views/{id}/run"), ("post", "/api/report-views"), ("put", "/api/report-views/{id}"), ("delete", "/api/report-views/{id}"), ("get", "/api/report-schedules"), ("get", "/api/report-schedules/recipients"), ("post", "/api/report-schedules"), ("put", "/api/report-schedules/{id}"), ("delete", "/api/report-schedules/{id}"), ("get", "/api/report-schedules/{id}/runs"), ("post", "/api/report-schedules/{id}/send"), ("get", "/api/report-downloads/{token}"),
    ];
    let paths = doc["paths"].as_object().unwrap();
    let mut missing = vec![];
    for (method, path) in expected {
        if paths.get(path).and_then(|p| p.get(method)).is_none() {
            missing.push(format!("{} {path}", method.to_uppercase()));
        }
    }
    assert!(missing.is_empty(), "missing from the OpenAPI document: {missing:?}");

    let documented: usize = paths.values().map(|p| p.as_object().unwrap().len()).sum();
    assert_eq!(documented, expected.len(), "documented operations: {:?}", paths.keys().collect::<Vec<_>>());
}

// ---------------------------------------------------------------- Badge registration (T12, for T38)

async fn register_badge<S, B>(app: &S, admin: &str, worker_id: i64, body: Value) -> (StatusCode, Value)
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::patch()
        .uri(&format!("/api/workers/{worker_id}/pin"))
        .insert_header(bearer(admin))
        .set_json(body)
        .to_request();
    let resp = test::call_service(app, req).await;
    let status = resp.status();
    let bytes = test::read_body(resp).await;
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn badge_login<S, B>(app: &S, badge: &str, pin: &str, device: &str) -> StatusCode
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::post()
        .uri("/api/pin/login")
        .set_json(json!({ "badgeCode": badge, "badgePin": pin, "deviceId": device }))
        .to_request();
    test::call_service(app, req).await.status()
}

#[actix_web::test]
async fn a_badge_registered_on_a_device_logs_in_only_from_that_device() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    // Worker 2 (jblack) already has the demo badge on the demo device.
    let (status, body) = register_badge(&app, &admin, 2, json!({ "badgePin": "8642", "deviceId": "  phone-a  " })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let badge = body["badgeCode"].as_str().unwrap().to_string();
    assert_eq!(badge, "00000000-0000-4000-8000-000000000002", "the worker keeps their badge");
    assert_eq!(body["deviceId"], "phone-a");

    assert_eq!(badge_login(&app, &badge, "8642", "phone-a").await, StatusCode::OK);
    assert_eq!(badge_login(&app, &badge, "8642", "1111-2222-3333-4444").await, StatusCode::BAD_REQUEST, "moved off the old device");
    assert_eq!(badge_login(&app, &badge, "1234", "phone-a").await, StatusCode::BAD_REQUEST, "the old PIN no longer works");

    // Moving the badge to another phone.
    let (status, _) = register_badge(&app, &admin, 2, json!({ "badgeCode": badge, "badgePin": "8642", "deviceId": "phone-b" })).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(badge_login(&app, &badge, "8642", "phone-b").await, StatusCode::OK);
    assert_eq!(badge_login(&app, &badge, "8642", "phone-a").await, StatusCode::BAD_REQUEST);

    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_devices WHERE user_id = 2 AND active")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(rows, 1, "one badge per worker");
}

#[actix_web::test]
async fn a_worker_without_a_badge_gets_a_new_one() {
    let state = test_state().await;
    // User 6 (hware) has no worker record and no badge.
    let worker_id: i64 = sqlx::query_scalar("INSERT INTO workers (user_id, default_warehouse_id) VALUES (6, 1) RETURNING id")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let (status, body) = register_badge(&app, &admin, worker_id, json!({ "badgePin": "13579", "deviceId": "phone-c" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let badge = body["badgeCode"].as_str().unwrap();
    assert_eq!(badge.len(), 32, "a new random badge code: {badge}");
    assert_eq!(badge_login(&app, badge, "13579", "phone-c").await, StatusCode::OK);
}

#[actix_web::test]
async fn a_worker_can_be_changed() {
    let state = test_state().await;
    let worker_id: i64 = sqlx::query_scalar("INSERT INTO workers (user_id, default_warehouse_id, default_shift_number, skills) VALUES (6, 1, 1, '') RETURNING id")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let put = |id: i64, body: Value| test::TestRequest::put().uri(&format!("/api/workers/{id}")).insert_header(bearer(&admin)).set_json(body).to_request();

    // KI-123: the worker's own details change; the list shows them
    let body = json!({ "phoneNumber": " 555-0100 ", "defaultWarehouseId": 2, "defaultShiftNumber": 3, "skills": "Forklift, , Pallet jack" });
    expect_status(test::call_service(&app, put(worker_id, body)).await, StatusCode::OK).await;
    let (phone, warehouse, shift, skills, by): (Option<String>, i64, i64, String, i64) =
        sqlx::query_as("SELECT phone_number, default_warehouse_id, default_shift_number, skills, updated_by FROM workers WHERE id = ?")
            .bind(worker_id)
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!((phone.as_deref(), warehouse, shift, skills.as_str(), by), (Some("555-0100"), 2, 3, "Forklift,Pallet jack", 1));

    // Refused: a shift other than 1 to 3, an unknown warehouse, no such worker, or not a manager
    for body in [json!({ "defaultWarehouseId": 2, "defaultShiftNumber": 4 }), json!({ "defaultWarehouseId": 999, "defaultShiftNumber": 1 })] {
        expect_status(test::call_service(&app, put(worker_id, body)).await, StatusCode::BAD_REQUEST).await;
    }
    expect_status(test::call_service(&app, put(999_999, json!({ "defaultWarehouseId": 1, "defaultShiftNumber": 1 }))).await, StatusCode::NOT_FOUND).await;
    let user = login_user(&app).await;
    let req = test::TestRequest::put().uri(&format!("/api/workers/{worker_id}")).insert_header(bearer(&user)).set_json(json!({ "defaultWarehouseId": 1, "defaultShiftNumber": 1 }));
    assert_eq!(test::call_service(&app, req.to_request()).await.status(), StatusCode::FORBIDDEN);
}

#[actix_web::test]
async fn bad_badge_registrations_are_rejected() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    for body in [
        json!({ "badgePin": "12", "deviceId": "phone-a" }),
        json!({ "badgePin": "12ab", "deviceId": "phone-a" }),
        json!({ "badgePin": "1234", "deviceId": " " }),
        json!({ "badgeCode": "someone-elses-badge", "badgePin": "1234", "deviceId": "phone-a" }),
    ] {
        let (status, response) = register_badge(&app, &admin, 2, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}: {response}");
        assert_eq!(response["code"], "BAD_REQUEST");
    }

    let (status, response) = register_badge(&app, &admin, 999, json!({ "badgePin": "1234", "deviceId": "phone-a" })).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{response}");

    let (status, _) = register_badge(&app, &user, 2, json!({ "badgePin": "1234", "deviceId": "phone-a" })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

/// KI-115: write transactions take the lock up front. A deferred `pool.begin()` that reads and
/// then writes fails with "database is locked" when another write lands in between.
#[::core::prelude::v1::test]
fn transactions_start_with_begin_write() {
    fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if !path.ends_with("tests") { walk(&path, found); }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for (n, line) in text.lines().enumerate() {
                    let code = line.split("//").next().unwrap_or("");
                    if code.contains("pool.begin()") {
                        found.push(format!("{}:{}", path.display(), n + 1));
                    }
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    assert!(found.is_empty(), "use crate::db::begin_write(&pool) instead of pool.begin(): {found:?}");
}
