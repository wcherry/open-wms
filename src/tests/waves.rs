//! Group A step A4: waves with discrete, batch, cluster and zone picking (agent_docs/design.md §17.6).
//!
//! Demo data: DEMO-SHIP-1 (warehouse 1) ships strawberries; Fresh Veggies holds 60 in a lot
//! expiring sooner (pallet DEMO-S-0002) and 50 later (DEMO-S-0001). Each test retires the load's
//! demo lines and plans its own orders onto it. jblack (user 2) is a worker.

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

async fn text(state: &AppState, sql: &str) -> String {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

struct Setup {
    load: i64,
    orders: Vec<i64>,
    /// The scan code of Fresh Veggies
    location: String,
}

/// Orders of strawberries (number, qty) planned onto DEMO-SHIP-1, not allocated. The lots get
/// scan codes LOT-SOON and LOT-LATER.
async fn planned<S, B>(state: &AppState, app: &S, admin: &str, orders: &[(&str, i64)]) -> Setup
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    for (pallet, code) in [("DEMO-S-0002", "LOT-SOON"), ("DEMO-S-0001", "LOT-LATER")] {
        sqlx::query("UPDATE lots SET scan_code = ? WHERE pallet_id = (SELECT id FROM pallets WHERE scan_code = ?)")
            .bind(code)
            .bind(pallet)
            .execute(&state.pool)
            .await
            .unwrap();
    }
    let load = scalar(state, "SELECT id FROM loads WHERE reference_number = 'DEMO-SHIP-1'").await;
    sqlx::query("UPDATE load_lines SET active = false WHERE load_id = ?").bind(load).execute(&state.pool).await.unwrap();
    let mut ids = vec![];
    for (number, qty) in orders {
        let order = json!({ "warehouseId": 1, "orderNumber": number, "shipToName": "Fresh Mart", "shipToCity": "Springfield", "lines": [{ "sku": STRAWBERRIES, "qty": qty }] });
        let id = call(app, test::TestRequest::post().uri("/api/orders").set_json(order), admin, StatusCode::OK).await["id"].as_i64().unwrap();
        let line = scalar(state, &format!("SELECT id FROM order_lines WHERE order_id = {id}")).await;
        call(app, test::TestRequest::post().uri(&format!("/api/loads/{load}/orders")).set_json(json!({ "lines": [{ "orderLineId": line, "qty": qty }] })), admin, StatusCode::OK).await;
        ids.push(id);
    }
    let location = text(state, "SELECT scan_code FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").await;
    Setup { load, orders: ids, location }
}

/// Plans and releases a wave of exactly these orders.
async fn released<S, B>(app: &S, admin: &str, strategy: &str, orders: &[i64]) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let body = json!({ "name": format!("{strategy} wave"), "strategy": strategy, "clusterSize": 2, "rules": { "warehouseId": 1, "orderIds": orders } });
    let wave = call(app, test::TestRequest::post().uri("/api/waves").set_json(body), admin, StatusCode::OK).await;
    let id = wave["wave"]["id"].as_i64().unwrap();
    call(app, test::TestRequest::put().uri(&format!("/api/waves/{id}/release")), admin, StatusCode::OK).await
}

fn next(extra: &str) -> test::TestRequest {
    test::TestRequest::get().uri(&format!("/api/mobile/tasks/next?warehouseId=1&kinds=PICK{extra}"))
}

fn confirm(task: i64, location: &str, item: &str, to: &str, qty: Option<i64>) -> test::TestRequest {
    test::TestRequest::put()
        .uri(&format!("/api/tasks/{task}/confirm"))
        .set_json(json!({ "locationScan": location, "itemScan": item, "toScanCode": to, "qty": qty }))
}

async fn nothing_next<S, B>(app: &S, token: &str, extra: &str)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let resp = test::call_service(app, next(extra).insert_header(bearer(token)).to_request()).await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
}

#[actix_web::test]
async fn templates_are_managed_by_supervisors() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let worker = login_user(&app).await;
    let template = json!({ "warehouseId": 1, "name": "Afternoon LTL", "strategy": "batch", "shipMethod": "LTL", "maxOrders": 20, "cutoffTime": "15:00" });
    call(&app, test::TestRequest::post().uri("/api/wave-templates").set_json(template.clone()), &worker, StatusCode::FORBIDDEN).await;
    let saved = call(&app, test::TestRequest::post().uri("/api/wave-templates").set_json(template.clone()), &admin, StatusCode::OK).await;
    assert_eq!((saved["strategy"].as_str(), saved["cutoffTime"].as_str()), (Some("BATCH"), Some("15:00")));
    let id = saved["id"].as_i64().unwrap();
    call(&app, test::TestRequest::post().uri("/api/wave-templates").set_json(template), &admin, StatusCode::CONFLICT).await;
    for bad in [json!({ "strategy": "SPRAY" }), json!({ "cutoffTime": "25:00" }), json!({ "shipMethod": "BOAT" }), json!({ "maxPriority": 9 })] {
        let mut body = json!({ "warehouseId": 1, "name": "Bad" });
        body.as_object_mut().unwrap().extend(bad.as_object().unwrap().clone());
        call(&app, test::TestRequest::post().uri("/api/wave-templates").set_json(body), &admin, StatusCode::BAD_REQUEST).await;
    }
    let listed = call(&app, test::TestRequest::get().uri("/api/wave-templates?warehouseId=1"), &worker, StatusCode::OK).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    call(&app, test::TestRequest::delete().uri(&format!("/api/wave-templates/{id}")), &admin, StatusCode::NO_CONTENT).await;
    call(&app, test::TestRequest::delete().uri(&format!("/api/wave-templates/{id}")), &admin, StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn a_wave_allocates_only_its_orders_and_cancelling_frees_them() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let s = planned(&state, &app, &admin, &[("W-1", 30), ("W-2", 20), ("W-3", 10)]).await;
    let (a, b, c) = (s.orders[0], s.orders[1], s.orders[2]);

    // The preview takes orders by rule; maxOrders stops after the first two.
    let rules = json!({ "rules": { "warehouseId": 1, "orderIds": s.orders, "maxOrders": 2 } });
    let preview = call(&app, test::TestRequest::post().uri("/api/waves/preview").set_json(rules), &admin, StatusCode::OK).await;
    let chosen: Vec<i64> = preview["orders"].as_array().unwrap().iter().map(|o| o["orderId"].as_i64().unwrap()).collect();
    assert_eq!((chosen, preview["qty"].as_i64()), (vec![a, b], Some(50)));

    let none = json!({ "rules": { "warehouseId": 1, "orderIds": [999999] } });
    call(&app, test::TestRequest::post().uri("/api/waves").set_json(none), &admin, StatusCode::BAD_REQUEST).await;
    let body = json!({ "name": "Morning", "rules": { "warehouseId": 1, "orderIds": [a, b] } });
    let wave = call(&app, test::TestRequest::post().uri("/api/waves").set_json(body.clone()), &admin, StatusCode::OK).await;
    let id = wave["wave"]["id"].as_i64().unwrap();
    assert_eq!((wave["wave"]["status"].as_str(), wave["wave"]["orders"].as_i64()), (Some("PLANNED"), Some(2)));
    // An order is in one open wave at a time.
    call(&app, test::TestRequest::post().uri("/api/waves").set_json(body), &admin, StatusCode::BAD_REQUEST).await;

    // Releasing allocates W-1 and W-2, not W-3 on the same load; the tasks are the wave's.
    let released = call(&app, test::TestRequest::put().uri(&format!("/api/waves/{id}/release")), &admin, StatusCode::OK).await;
    assert_eq!(released["wave"]["wave"]["status"], "RELEASED");
    call(&app, test::TestRequest::put().uri(&format!("/api/waves/{id}/release")), &admin, StatusCode::CONFLICT).await;
    let per_order = |o: i64| format!("SELECT COALESCE(SUM(p.qty), 0) FROM picks p JOIN order_lines ol ON ol.id = p.order_line_id WHERE ol.order_id = {o} AND p.status = 'PENDING'");
    assert_eq!((scalar(&state, &per_order(a)).await, scalar(&state, &per_order(b)).await, scalar(&state, &per_order(c)).await), (30, 20, 0));
    let tasks = call(&app, test::TestRequest::get().uri(&format!("/api/tasks/picks?waveId={id}")), &admin, StatusCode::OK).await;
    assert!(tasks.as_array().unwrap().iter().all(|t| t["waveName"] == "Morning" && t["groupId"].is_null()), "{tasks}");
    assert_eq!(tasks.as_array().unwrap().len(), 2);

    // Picking one task moves the wave to PICKING; the detail shows progress.
    let task = call(&app, next(""), &admin, StatusCode::OK).await;
    let t = task["taskId"].as_i64().unwrap();
    call(&app, confirm(t, &s.location, "LOT-SOON", "OUT-1", None), &admin, StatusCode::OK).await;
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/waves/{id}")), &admin, StatusCode::OK).await;
    assert_eq!((detail["wave"]["status"].as_str(), detail["wave"]["tasksDone"].as_i64(), detail["wave"]["tasksLeft"].as_i64()), (Some("PICKING"), Some(1), Some(1)));
    assert_eq!(detail["byPicker"].as_array().unwrap().iter().find(|p| p["key"] == "Admin Warehose").unwrap()["done"], 1);

    // Cancelling cancels what is left to pick; the picked stays picked.
    let cancelled = call(&app, test::TestRequest::put().uri(&format!("/api/waves/{id}/cancel")), &admin, StatusCode::OK).await;
    assert_eq!((cancelled["wave"]["status"].as_str(), cancelled["wave"]["tasksLeft"].as_i64()), (Some("CANCELLED"), Some(0)));
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM picks WHERE load_id = {} AND status = 'PENDING'", s.load)).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM picks WHERE load_id = {} AND status = 'PICKED'", s.load)).await, 1);
    call(&app, test::TestRequest::put().uri(&format!("/api/waves/{id}/cancel")), &admin, StatusCode::CONFLICT).await;
    let waves = call(&app, test::TestRequest::get().uri("/api/waves?warehouseId=1&status=CANCELLED"), &admin, StatusCode::OK).await;
    assert_eq!(waves.as_array().unwrap().len(), 1);
    call(&app, test::TestRequest::get().uri("/api/waves?status=LOST"), &admin, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn a_batch_wave_picks_one_total_for_several_orders() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = planned(&state, &app, &admin, &[("B-1", 10), ("B-2", 15)]).await;
    let wave = released(&app, &admin, "BATCH", &s.orders).await;
    let id = wave["wave"]["wave"]["id"].as_i64().unwrap();

    // Both orders take from the lot expiring sooner: one group of 25 for 2 orders.
    let task = call(&app, next(""), &picker, StatusCode::OK).await;
    assert!(task["title"].as_str().unwrap().starts_with("Pick 25 x"), "{task}");
    assert!(task["detail"].as_str().unwrap().contains("batch for 2 orders"), "{task}");
    let lead = task["taskId"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE group_id = {lead} AND assigned_to = 2")).await, 2);
    // Nothing is left for anyone else.
    nothing_next(&app, &admin, "").await;

    call(&app, confirm(lead, &s.location, "LOT-SOON", "OUT-1", Some(10)), &picker, StatusCode::BAD_REQUEST).await;
    let done = call(&app, confirm(lead, &s.location, "LOT-SOON", "OUT-1", Some(25)), &picker, StatusCode::OK).await;
    let picks: Vec<i64> = done["picks"].as_array().unwrap().iter().map(|p| p["qty"].as_i64().unwrap()).collect();
    assert_eq!(picks, vec![10, 15]);
    assert_eq!(text(&state, &format!("SELECT status FROM waves WHERE id = {id}")).await, "DONE");
}

#[actix_web::test]
async fn a_short_pick_breaks_a_batch_apart() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = planned(&state, &app, &admin, &[("B-1", 10), ("B-2", 15)]).await;
    released(&app, &admin, "BATCH", &s.orders).await;
    let lead = call(&app, next(""), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    let short = json!({ "locationScan": s.location, "itemScan": "LOT-SOON", "qty": 4, "reason": "Damaged", "toScanCode": "OUT-1" });
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{lead}/short")).set_json(short), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE group_id IS NOT NULL AND wave_id IS NOT NULL")).await, 0);
    // The other order's task is still the picker's, on its own.
    let other = call(&app, next(""), &picker, StatusCode::OK).await;
    assert_ne!(other["taskId"].as_i64(), Some(lead));
    assert!(other["title"].as_str().unwrap().starts_with("Pick 15"), "{other}");
}

#[actix_web::test]
async fn a_cluster_picker_takes_orders_into_totes() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = planned(&state, &app, &admin, &[("C-1", 10), ("C-2", 15), ("C-3", 5)]).await;
    released(&app, &admin, "CLUSTER", &s.orders).await;

    // Cluster tasks aren't handed out one at a time.
    nothing_next(&app, &picker, "").await;
    let cluster = |totes: Value| test::TestRequest::post().uri("/api/tasks/cluster").set_json(json!({ "warehouseId": 1, "totes": totes }));
    call(&app, cluster(json!(["T-1", "t-1"])), &picker, StatusCode::BAD_REQUEST).await;
    // The cluster size is 2, so the third tote stays empty.
    let started = call(&app, cluster(json!(["T-1", "T-2", "T-3"])), &picker, StatusCode::OK).await;
    let totes: Vec<(&str, &str)> = started["totes"].as_array().unwrap().iter().map(|t| (t["toteScanCode"].as_str().unwrap(), t["orderNumber"].as_str().unwrap())).collect();
    assert_eq!(totes, vec![("T-1", "C-1"), ("T-2", "C-2")]);
    call(&app, cluster(json!(["T-1"])), &admin, StatusCode::CONFLICT).await;

    let task = call(&app, next(""), &picker, StatusCode::OK).await;
    let (t, tote) = (task["taskId"].as_i64().unwrap(), task["toteScanCode"].as_str().unwrap().to_string());
    assert!(task["detail"].as_str().unwrap().contains(&format!("put it in tote {tote}")), "{task}");
    let wrong = if tote == "T-1" { "T-2" } else { "T-1" };
    call(&app, confirm(t, &s.location, "LOT-SOON", wrong, None), &picker, StatusCode::BAD_REQUEST).await;
    call(&app, confirm(t, &s.location, "LOT-SOON", &tote, None), &picker, StatusCode::OK).await;

    // Another picker's cart gets the last order.
    let rest = call(&app, cluster(json!(["T-9"])), &admin, StatusCode::OK).await;
    assert_eq!(rest["totes"][0]["orderNumber"], "C-3");
}

#[actix_web::test]
async fn a_cluster_tote_must_be_empty_and_can_be_used_again() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = planned(&state, &app, &admin, &[("C-1", 10), ("C-2", 15), ("C-3", 5)]).await;
    let cluster = |totes: Value| test::TestRequest::post().uri("/api/tasks/cluster").set_json(json!({ "warehouseId": 1, "totes": totes }));
    released(&app, &admin, "CLUSTER", &s.orders[..1]).await;

    // Stored stock in it: the code is a pallet's, or a tote's put away with leftovers.
    let refused = call(&app, cluster(json!(["DEMO-S-0001"])), &picker, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("isn't empty: it holds 50 1000-1000-01"), "{refused}");

    // Picked, its tasks done: the order's stock is still in the tote until it is packed.
    call(&app, cluster(json!(["T-1"])), &picker, StatusCode::OK).await;
    let t = call(&app, next(""), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    call(&app, confirm(t, &s.location, "LOT-SOON", "T-1", None), &picker, StatusCode::OK).await;
    released(&app, &admin, "CLUSTER", &s.orders[1..2]).await;
    for code in ["T-1", "t-1"] {
        let refused = call(&app, cluster(json!([code])), &picker, StatusCode::CONFLICT).await;
        assert!(refused["message"].as_str().unwrap().contains("10 1000-1000-01 for order C-1"), "{refused}");
    }

    // Packed into a carton, the tote is empty.
    let order = s.orders[0];
    let carton = call(&app, test::TestRequest::post().uri("/api/cartons").set_json(json!({ "orderId": order })), &picker, StatusCode::OK).await["id"].as_i64().unwrap();
    let pack = |qty: i64| test::TestRequest::put().uri(&format!("/api/cartons/{carton}/items")).set_json(json!({ "scan": STRAWBERRIES, "qty": qty }));
    call(&app, pack(4), &picker, StatusCode::OK).await;
    let refused = call(&app, cluster(json!(["T-1"])), &picker, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("holds 6 1000-1000-01"), "{refused}");
    call(&app, pack(6), &picker, StatusCode::OK).await;

    // It goes round again, for another load: its first trip's record stays with the first load.
    let second = scalar(&state, "INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery)
         SELECT load_type, status, warehouse_id, 'SECOND', expected_delivery FROM loads WHERE reference_number = 'DEMO-SHIP-1' RETURNING id").await;
    sqlx::query("UPDATE load_lines SET load_id = ?1 WHERE order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?2)").bind(second).bind(s.orders[1]).execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE work_tasks SET load_id = ?1 WHERE order_id = ?2").bind(second).bind(s.orders[1]).execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE picks SET load_id = ?1 WHERE order_line_id IN (SELECT id FROM order_lines WHERE order_id = ?2)").bind(second).bind(s.orders[1]).execute(&state.pool).await.unwrap();
    call(&app, cluster(json!(["T-1"])), &picker, StatusCode::OK).await;
    let t = call(&app, next(""), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    call(&app, confirm(t, &s.location, "LOT-SOON", "T-1", None), &picker, StatusCode::OK).await;
    let uses: Vec<i64> = sqlx::query_scalar("SELECT load_id FROM pallets WHERE scan_code = 'T-1' ORDER BY id").fetch_all(&state.pool).await.unwrap();
    assert_eq!(uses, vec![s.load, second]);
    // At the packing station its scan finds what is in it now.
    let found = call(&app, test::TestRequest::get().uri("/api/packing/find?scan=T-1"), &picker, StatusCode::OK).await;
    let found: Vec<&str> = found.as_array().unwrap().iter().map(|o| o["orderNumber"].as_str().unwrap()).collect();
    assert_eq!(found, vec!["C-2"]);

    // A new tote registered in Containers is taken as it is.
    let made = call(&app, test::TestRequest::post().uri("/api/containers").set_json(json!({ "warehouseId": 1, "containerType": "TOTE" })), &picker, StatusCode::OK).await;
    let (id, lpn) = (made[0]["id"].as_i64().unwrap(), made[0]["lpn"].as_str().unwrap().to_string());
    released(&app, &admin, "CLUSTER", &s.orders[2..]).await;
    call(&app, cluster(json!([lpn])), &picker, StatusCode::OK).await;
    let t = call(&app, next(""), &picker, StatusCode::OK).await["taskId"].as_i64().unwrap();
    // A short pick's found stock goes into the order's tote too, not another.
    let short = |to: &str| test::TestRequest::put().uri(&format!("/api/tasks/{t}/short")).set_json(json!({ "qty": 3, "reason": "Damaged", "locationScan": s.location, "toScanCode": to }));
    let refused = call(&app, short("T-1"), &picker, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("Wrong tote"), "{refused}");
    call(&app, short(&lpn), &picker, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT load_id FROM pallets WHERE id = {id}")).await, s.load);
}

#[actix_web::test]
async fn a_zone_picker_only_claims_tasks_in_their_zone() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await;
    let s = planned(&state, &app, &admin, &[("Z-1", 10)]).await;
    sqlx::query("UPDATE storage_space SET storage_region = 'CHILL' WHERE scan_code = ?").bind(&s.location).execute(&state.pool).await.unwrap();
    let wave = released(&app, &admin, "ZONE", &s.orders).await;
    let id = wave["wave"]["wave"]["id"].as_i64().unwrap();

    nothing_next(&app, &picker, "&zone=DRY").await;
    let task = call(&app, next("&zone=CHILL"), &picker, StatusCode::OK).await;
    assert!(task["taskId"].is_i64());
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/waves/{id}")), &admin, StatusCode::OK).await;
    let zones: Vec<(&str, i64)> = detail["byZone"].as_array().unwrap().iter().map(|z| (z["key"].as_str().unwrap(), z["left"].as_i64().unwrap())).collect();
    assert_eq!(zones, vec![("CHILL", 1)]);
}

#[actix_web::test]
async fn a_wave_near_its_cutoff_is_at_risk_and_can_be_rushed() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let s = planned(&state, &app, &admin, &[("R-1", 10)]).await;
    let body = json!({ "name": "Rush", "cutoffAt": (chrono::Utc::now() + chrono::Duration::minutes(30)).to_rfc3339(), "rules": { "warehouseId": 1, "orderIds": s.orders } });
    let id = call(&app, test::TestRequest::post().uri("/api/waves").set_json(body), &admin, StatusCode::OK).await["wave"]["id"].as_i64().unwrap();
    // Only released waves are watched.
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 15 AND ref_id = {id}")).await, 0);
    call(&app, test::TestRequest::put().uri(&format!("/api/waves/{id}/release")), &admin, StatusCode::OK).await;
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();

    // 30 minutes out is inside the 60-minute margin.
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 15 AND ref_id = {id} AND status = 'NEW'")).await;
    let offered = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let actions: Vec<i64> = offered.as_array().unwrap().iter().map(|a| a["actionId"].as_i64().unwrap()).collect();
    assert_eq!(actions, [150, 0]);
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(json!({ "actionId": 150, "refId": id })), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT MAX(priority) FROM work_tasks WHERE wave_id = {id}")).await, 1);
}
