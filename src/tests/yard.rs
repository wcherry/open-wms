//! Group D step D3: yard management (agent_docs/design.md §19.3).
//!
//! Warehouse 3 (docks 8, 9 and 10) is set to UTC with its demo loads turned off; each test adds
//! the yard spots it needs.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use chrono::{Duration, Utc};
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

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

async fn setup(state: &AppState) {
    exec(state, "UPDATE loads SET active = false WHERE warehouse_id = 3").await;
    for (k, v) in [("time_zone", "UTC"), ("appointment_slot_min", "30"), ("pallet_unload_time_min", "15"), ("pallet_load_time_min", "15")] {
        exec(state, &format!("INSERT INTO settings (warehouse_id, name, value) VALUES (3, '{k}', '{v}')")).await;
    }
    state.reload_settings().await.unwrap();
}

/// A load in warehouse 3 with one pallet of 10 units.
async fn load(state: &AppState, kind: &str, reference: &str, carrier: Option<i64>) -> i64 {
    let id = exec(
        state,
        &format!(
            "INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery, carrier_company_id, created_by, updated_by)
             VALUES ('{kind}', 'SCHEDULED', 3, '{reference}', datetime('now', '+3 days'), {}, 1, 1)",
            carrier.map(|c| c.to_string()).unwrap_or("NULL".to_string())
        ),
    )
    .await;
    let pallet = exec(state, &format!("INSERT INTO pallets (warehouse_id, load_id, scan_code) VALUES (3, {id}, 'YP-{reference}')")).await;
    if kind == "RECEIVING" {
        exec(state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, pallet_id) VALUES ('INCOMING', 3, '1000-1000-01', 10, {pallet})")).await;
    }
    id
}

async fn spot<S, B>(app: &S, admin: &str, name: &str, kind: &str) -> i64
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let r = call(app, test::TestRequest::post().uri("/api/warehouses/3/yard-spots").set_json(json!({"name": name, "spotType": kind})), admin, StatusCode::OK).await;
    r["id"].as_i64().unwrap()
}

async fn check_in<S, B>(app: &S, admin: &str, body: Value, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let mut body = body;
    body["warehouseId"] = json!(3);
    if body.get("driverName").is_none() {
        body["driverName"] = json!("Dee");
    }
    call(app, test::TestRequest::post().uri("/api/gate/check-in").set_json(body), admin, expected).await
}

fn trailer<'a>(yard: &'a Value, number: &str) -> Option<&'a Value> {
    yard["trailers"].as_array().unwrap().iter().find(|t| t["trailerNumber"] == number)
}

#[actix_web::test]
async fn check_in_places_trailers_and_drivers_drop_and_hook_them() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let carrier = scalar(&state, "SELECT id FROM companies WHERE name = 'Demo Freight Lines'").await;
    let parking = spot(&app, &admin, "P1", "PARKING").await;
    let staging = spot(&app, &admin, "S1", "STAGING").await;
    // Spots are checked: names, types and map positions
    let r = call(&app, test::TestRequest::post().uri("/api/warehouses/3/yard-spots").set_json(json!({"name": "s1"})), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("S1") || r["message"].as_str().unwrap().contains("s1"), "{r}");
    call(&app, test::TestRequest::post().uri("/api/warehouses/3/yard-spots").set_json(json!({"name": "X", "spotType": "PARK"})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::post().uri("/api/warehouses/3/yard-spots").set_json(json!({"name": "X", "mapX": 1})), &admin, StatusCode::BAD_REQUEST).await;

    // With an appointment at dock 8: the trailer backs into the dock, loaded
    let inbound = load(&state, "RECEIVING", "IN-1", Some(carrier)).await;
    let start = (Utc::now() - Duration::minutes(10)).format("%Y-%m-%dT%H:%M:00Z").to_string();
    call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(json!({"loadIds": [inbound], "startsAt": start, "dockId": 8})), &admin, StatusCode::CREATED).await;
    let v1 = check_in(&app, &admin, json!({"plateNumber": "A 1", "trailerNumber": "T1", "carrierCompanyId": carrier, "loadIds": [inbound]}), StatusCode::OK).await;
    assert_eq!(v1["trailer"]["dockId"], 8, "{v1}");
    assert_eq!(v1["trailer"]["state"], "LOADED");
    assert!(v1["message"].as_str().unwrap().contains("trailer T1: Dock"), "{v1}");
    // At the dock from the gate: the load is there and AT_DOCK, as after a yard move (KI-61, KI-107)
    assert_eq!(text(&state, &format!("SELECT status || ' ' || dock_id FROM loads WHERE id = {inbound}")).await, "AT_DOCK 8");
    // Without one: the staging spot first, then parking, then nowhere
    let v2 = check_in(&app, &admin, json!({"plateNumber": "A 2", "trailerNumber": "T2"}), StatusCode::OK).await;
    assert_eq!((v2["trailer"]["yardSpotId"].as_i64(), v2["trailer"]["state"].as_str()), (Some(staging), Some("EMPTY")), "{v2}");
    let v3 = check_in(&app, &admin, json!({"plateNumber": "A 3", "trailerNumber": "T3"}), StatusCode::OK).await;
    assert_eq!(v3["trailer"]["yardSpotId"].as_i64(), Some(parking));
    let v4 = check_in(&app, &admin, json!({"plateNumber": "A 4", "trailerNumber": "T4"}), StatusCode::OK).await;
    assert!(v4["trailer"]["yardSpotId"].is_null() && v4["trailer"]["dockId"].is_null(), "{v4}");
    assert!(v4["trailer"]["location"].as_str().unwrap().contains("no spot free"));
    // A trailer can be in the yard only once; a truck without one brings none
    let r = check_in(&app, &admin, json!({"plateNumber": "A 5", "trailerNumber": "t1"}), StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("already in the yard"), "{r}");
    let bobtail = check_in(&app, &admin, json!({"plateNumber": "A 6"}), StatusCode::OK).await;
    assert!(bobtail["trailer"].is_null());

    let yard = call(&app, test::TestRequest::get().uri("/api/yard?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!(yard["trailers"].as_array().unwrap().len(), 4);
    let t1 = trailer(&yard, "T1").unwrap();
    assert_eq!(t1["loads"][0]["id"], inbound);
    assert_eq!(t1["carrierName"], "Demo Freight Lines");
    assert_eq!(t1["freeHours"], 2);
    assert_eq!(t1["detentionMinutes"], 0);
    assert!(yard["docks"].as_array().unwrap().iter().any(|d| d["id"] == 8 && d["trailerNumber"] == "T1"), "{yard}");
    assert!(yard["spots"].as_array().unwrap().iter().any(|s| s["id"] == staging && s["trailerNumber"] == "T2"));
    // A spot with a trailer on it can't be removed
    call(&app, test::TestRequest::delete().uri(&format!("/api/warehouses/3/yard-spots/{staging}")), &admin, StatusCode::CONFLICT).await;

    // A drop: the driver leaves without T2; with nothing to drop it's refused
    let id = |v: &Value| v["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{}/check-out", id(&bobtail))).set_json(json!({"dropTrailer": true})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{}/check-out", id(&v2))).set_json(json!({"dropTrailer": true})), &admin, StatusCode::OK).await;
    // Without a body the trailer leaves with the truck (as before)
    call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{}/check-out", id(&v3))), &admin, StatusCode::OK).await;
    let yard = call(&app, test::TestRequest::get().uri("/api/yard?warehouseId=3"), &admin, StatusCode::OK).await;
    assert!(trailer(&yard, "T2").is_some(), "dropped T2 stays");
    assert!(trailer(&yard, "T3").is_none(), "T3 left");
    assert!(yard["spots"].as_array().unwrap().iter().any(|s| s["id"] == parking && s["trailerId"].is_null()));
    let t3 = scalar(&state, "SELECT id FROM yard_trailers WHERE trailer_number = 'T3'").await;
    let gone = call(&app, test::TestRequest::get().uri(&format!("/api/yard/trailers/{t3}")), &admin, StatusCode::OK).await;
    assert!(gone["departedAt"].is_string() && gone["departedVisitId"] == v3["id"], "{gone}");

    // A hook: another truck comes for T2, which leaves at its check-out
    call(&app, test::TestRequest::put().uri("/api/yard/trailers/0").set_json(json!({})), &admin, StatusCode::NOT_FOUND).await;
    check_in(&app, &admin, json!({"plateNumber": "B 0", "hookTrailerNumber": "NOPE"}), StatusCode::BAD_REQUEST).await;
    let v5 = check_in(&app, &admin, json!({"plateNumber": "B 1", "hookTrailerNumber": "T2"}), StatusCode::OK).await;
    assert!(v5["hookedTrailerId"].is_i64(), "{v5}");
    assert!(v5["message"].as_str().unwrap().contains("collect trailer T2"));
    check_in(&app, &admin, json!({"plateNumber": "B 2", "hookTrailerNumber": "T2"}), StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{}/check-out", id(&v5))), &admin, StatusCode::OK).await;
    let yard = call(&app, test::TestRequest::get().uri("/api/yard?warehouseId=3"), &admin, StatusCode::OK).await;
    assert!(trailer(&yard, "T2").is_none());
    // A swap: drop T7 with a receiving load and hook T4 for a shipping load
    let out = load(&state, "SHIPPING", "OUT-1", None).await;
    let back = load(&state, "RECEIVING", "IN-2", None).await;
    let v6 = check_in(&app, &admin, json!({"plateNumber": "C 1", "trailerNumber": "T7", "hookTrailerNumber": "T4", "loadIds": [out, back]}), StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM yard_trailer_loads tl JOIN yard_trailers t ON t.id = tl.trailer_id WHERE t.trailer_number = 'T7' AND tl.load_id = {back}")).await, 1);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM yard_trailer_loads tl JOIN yard_trailers t ON t.id = tl.trailer_id WHERE t.trailer_number = 'T4' AND tl.load_id = {out}")).await, 1);
    call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{}/check-out", id(&v6))).set_json(json!({"dropTrailer": true})), &admin, StatusCode::OK).await;
    let yard = call(&app, test::TestRequest::get().uri("/api/yard?warehouseId=3"), &admin, StatusCode::OK).await;
    assert!(trailer(&yard, "T7").is_some() && trailer(&yard, "T4").is_none(), "{yard}");
}

#[actix_web::test]
async fn yard_moves_refuse_taken_docks_and_bring_loads_to_the_dock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let carrier = scalar(&state, "SELECT id FROM companies WHERE name = 'Demo Freight Lines'").await;
    let s1 = spot(&app, &admin, "S1", "STAGING").await;
    let p1 = spot(&app, &admin, "P1", "PARKING").await;
    let dock9 = text(&state, "SELECT name FROM docks WHERE id = 9").await;

    let first = load(&state, "RECEIVING", "M-1", Some(carrier)).await;
    let start = (Utc::now() - Duration::minutes(10)).format("%Y-%m-%dT%H:%M:00Z").to_string();
    call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(json!({"loadIds": [first], "startsAt": start, "dockId": 8})), &admin, StatusCode::CREATED).await;
    let v1 = check_in(&app, &admin, json!({"plateNumber": "M 1", "trailerNumber": "M1", "loadIds": [first]}), StatusCode::OK).await;
    assert_eq!(v1["trailer"]["dockId"], 8);
    let second = load(&state, "RECEIVING", "M-2", Some(carrier)).await;
    let start2 = (Utc::now() + Duration::minutes(50)).format("%Y-%m-%dT%H:%M:00Z").to_string();
    let a2 = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(json!({"loadIds": [second], "startsAt": start2, "dockId": 10})), &admin, StatusCode::CREATED).await;
    // Parking is taken, so a trailer without a free dock goes to staging
    exec(&state, &format!("INSERT INTO yard_trailers (warehouse_id, trailer_number, state, yard_spot_id) VALUES (3, 'BLOCK', 'EMPTY', {p1})")).await;
    let v2 = check_in(&app, &admin, json!({"plateNumber": "M 2", "trailerNumber": "M2", "loadIds": [second]}), StatusCode::OK).await;
    let m2 = v2["trailer"]["trailerId"].as_i64().unwrap();
    assert!(v2["trailer"]["dockId"] == 10 || v2["trailer"]["yardSpotId"] == s1, "{v2}");
    if v2["trailer"]["dockId"] == 10 {
        // Put it in the yard for this test
        exec(&state, &format!("UPDATE yard_trailers SET dock_id = NULL, yard_spot_id = {s1} WHERE id = {m2}")).await;
    }

    // To a dock with a trailer at it: refused. One destination only.
    let r = call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m2, "toDockId": 8})), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("isn't free: trailer M1 is at it"), "{r}");
    call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m2, "toDockId": 9, "toSpotId": p1})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m2, "toSpotId": p1})), &admin, StatusCode::CONFLICT).await;
    let mv = call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m2, "toDockId": 9})), &admin, StatusCode::OK).await;
    let task = mv["id"].as_i64().unwrap();
    assert_eq!(mv["message"], format!("Move trailer M2 to dock {dock9}"));
    call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m2, "toDockId": 10})), &admin, StatusCode::CONFLICT).await;
    // Another trailer can't be sent to a dock someone is moving to
    let m1 = v1["trailer"]["trailerId"].as_i64().unwrap();
    let r = call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m1, "toDockId": 9})), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("being moved to it"), "{r}");
    let yard = call(&app, test::TestRequest::get().uri("/api/yard?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!(trailer(&yard, "M2").unwrap()["moveTo"], format!("Dock {dock9}"));

    // The general queue doesn't hand out yard moves; the jockey asks for them
    let next = test::call_service(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=3").insert_header(bearer(&admin)).to_request()).await;
    if next.status() == StatusCode::OK {
        let body: Value = test::read_body_json(next).await;
        assert_ne!(body["kind"], "YARD_MOVE", "{body}");
    }
    let work = call(&app, test::TestRequest::get().uri("/api/mobile/yard-moves/next?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!((work["kind"].as_str(), work["taskId"].as_i64()), (Some("YARD_MOVE"), Some(task)), "{work}");
    assert_eq!(work["scanCode"], dock9);
    assert!(work["detail"].as_str().unwrap().contains("from Spot S1"), "{work}");
    // A wrong scan is refused and recorded
    let r = call(&app, test::TestRequest::put().uri(&format!("/api/yard/moves/{task}/confirm")).set_json(json!({"scanCode": "P1"})), &admin, StatusCode::BAD_REQUEST).await;
    assert!(r["message"].as_str().unwrap().contains(&format!("scan {dock9}")), "{r}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_task_events WHERE task_id = {task} AND event = 'REFUSED'")).await, 1);
    let done = call(&app, test::TestRequest::put().uri(&format!("/api/yard/moves/{task}/confirm")).set_json(json!({"scanCode": dock9.to_lowercase()})), &admin, StatusCode::OK).await;
    assert_eq!(done["message"], format!("Trailer M2 is at dock {dock9}"));
    // At the dock: the load is there, AT_DOCK, and its appointment with it
    assert_eq!(text(&state, &format!("SELECT status FROM loads WHERE id = {second}")).await, "AT_DOCK");
    assert_eq!(scalar(&state, &format!("SELECT dock_id FROM loads WHERE id = {second}")).await, 9);
    assert_eq!(text(&state, &format!("SELECT status FROM dock_appointments WHERE id = {}", a2["id"])).await, "AT_DOCK");
    assert_eq!(text(&state, &format!("SELECT status FROM work_tasks WHERE id = {task}")).await, "DONE");
    call(&app, test::TestRequest::put().uri(&format!("/api/yard/moves/{task}/confirm")).set_json(json!({"scanCode": dock9})), &admin, StatusCode::CONFLICT).await;
    let none = test::call_service(&app, test::TestRequest::get().uri("/api/mobile/yard-moves/next?warehouseId=3").insert_header(bearer(&admin)).to_request()).await;
    assert_eq!(none.status(), StatusCode::NO_CONTENT);

    // Unloading: the trailer is PARTIAL and can't leave the dock, by a move or at the gate
    let pallet = scalar(&state, &format!("SELECT id FROM pallets WHERE load_id = {first}")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{first}/receive/{pallet}")), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT state FROM yard_trailers WHERE id = {m1}")).await, "PARTIAL", "unloading");
    exec(&state, &format!("UPDATE loads SET status = 'UNLOADING' WHERE id = {first}")).await;
    let r = call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m1, "toSpotId": p1})), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("can't leave dock"), "{r}");
    let r = call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{}/check-out", v1["id"])), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("is UNLOADING"), "{r}");
    // Completed: EMPTY, and it can go
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{first}/status")).set_json(json!({"status": "COMPLETED"})), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT state FROM yard_trailers WHERE id = {m1}")).await, "EMPTY");
    let mv = call(&app, test::TestRequest::post().uri("/api/yard/moves").set_json(json!({"trailerId": m1, "toSpotId": s1, "priority": 2})), &admin, StatusCode::OK).await;
    // A move can be cancelled from the task board
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{}/cancel", mv["id"])), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{}/check-out", v1["id"])), &admin, StatusCode::OK).await;

    // Staff set a trailer's state and seal
    let t = call(&app, test::TestRequest::put().uri(&format!("/api/yard/trailers/{m2}")).set_json(json!({"state": "PARTIAL", "sealNumber": "S-9"})), &admin, StatusCode::OK).await;
    assert_eq!((t["state"].as_str(), t["sealNumber"].as_str()), (Some("PARTIAL"), Some("S-9")));
    call(&app, test::TestRequest::put().uri(&format!("/api/yard/trailers/{m2}")).set_json(json!({"state": "FULL"})), &admin, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn detention_counts_from_the_carriers_free_time_and_a_move_to_a_dock_resolves_it() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let carrier = scalar(&state, "SELECT id FROM companies WHERE name = 'Demo Freight Lines'").await;
    let customer = scalar(&state, "SELECT id FROM companies WHERE NOT is_carrier LIMIT 1").await;
    spot(&app, &admin, "S1", "STAGING").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/companies/{carrier}/detention-free-hours")).set_json(json!({"detentionFreeHours": 73})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/companies/{customer}/detention-free-hours")).set_json(json!({"detentionFreeHours": 1})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/companies/{carrier}/detention-free-hours")).set_json(json!({"detentionFreeHours": 1})), &admin, StatusCode::OK).await;
    exec(&state, "UPDATE docks SET direction = 'OUTBOUND' WHERE id = 8").await;

    let late = load(&state, "RECEIVING", "D-1", Some(carrier)).await;
    let v = check_in(&app, &admin, json!({"plateNumber": "D 1", "trailerNumber": "D1", "carrierCompanyId": carrier, "loadIds": [late]}), StatusCode::OK).await;
    let id = v["trailer"]["trailerId"].as_i64().unwrap();
    // Within its free hour: nothing. Three hours on: two hours of detention
    crate::rules::loading_rules::loading_rules(&state).await.unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 29 AND ref_id = {id}")).await, 0);
    exec(&state, &format!("UPDATE yard_trailers SET arrived_at = datetime('now', '-3 hours') WHERE id = {id}")).await;
    let t = call(&app, test::TestRequest::get().uri(&format!("/api/yard/trailers/{id}")), &admin, StatusCode::OK).await;
    assert_eq!(t["freeHours"], 1);
    assert!((t["dwellMinutes"].as_i64().unwrap() - 180).abs() <= 1, "{t}");
    assert!((t["detentionMinutes"].as_i64().unwrap() - 120).abs() <= 1, "{t}");
    crate::rules::loading_rules::loading_rules(&state).await.unwrap();
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 29 AND ref_id = {id} AND status = 'NEW'")).await;
    assert!(text(&state, &format!("SELECT message FROM exceptions WHERE id = {ex}")).await.contains("past its 1 free hours"));
    let codes = call(&app, test::TestRequest::get().uri("/api/exceptions/codes"), &admin, StatusCode::OK).await;
    assert!(codes.as_array().unwrap().iter().any(|c| c["code"] == 29 && c["refKind"] == "TRAILER"));

    // Action 290: a priority-1 move to the first free inbound dock (8 is outbound only)
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let action = actions.as_array().unwrap().iter().find(|a| a["actionId"] == 290).cloned().unwrap_or_else(|| panic!("{actions}"));
    assert_eq!(action["refId"], 9, "{action}");
    let r = call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(action), &admin, StatusCode::OK).await;
    assert!(r["message"].as_str().unwrap().contains("priority 1"), "{r}");
    let (priority, to): (i64, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT priority, to_dock_id FROM work_tasks WHERE trailer_id = {id} AND kind = 'YARD_MOVE'")))
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!((priority, to), (1, 9));
    // With a move under way, 290 isn't offered again; finishing the loads closes a new one
    exec(&state, &format!("UPDATE exceptions SET status = 'RESOLVED' WHERE code = 29 AND ref_id = {id}")).await;
    crate::rules::loading_rules::loading_rules(&state).await.unwrap();
    let again = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 29 AND ref_id = {id} AND status = 'NEW'")).await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{again}/actions")), &admin, StatusCode::OK).await;
    assert!(!actions.as_array().unwrap().iter().any(|a| a["actionId"] == 290), "{actions}");
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{late}/status")).set_json(json!({"status": "CANCELLED"})), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT status FROM exceptions WHERE id = {again}")).await, "RESOLVED");

    // The dwell report: the carrier this month, one trailer detained for about two hours
    let today = Utc::now().date_naive();
    let rows = call(&app, test::TestRequest::get().uri(&format!("/api/reports/yard-dwell?warehouseId=3&from={}&to={today}", today - Duration::days(1))), &admin, StatusCode::OK).await;
    let row = rows.as_array().unwrap().iter().find(|r| r["carrierName"] == "Demo Freight Lines").cloned().unwrap_or_else(|| panic!("{rows}"));
    assert_eq!((row["trailers"].as_i64(), row["onSite"].as_i64(), row["detained"].as_i64()), (Some(1), Some(1), Some(1)), "{row}");
    assert!((row["detentionHours"].as_f64().unwrap() - 2.0).abs() < 0.1, "{row}");
    let csv = test::call_service(&app, test::TestRequest::get().uri(&format!("/api/reports/yard-dwell?warehouseId=3&format=csv&to={today}")).insert_header(bearer(&admin)).to_request()).await;
    assert_eq!(csv.status(), StatusCode::OK);
    let body = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(body.starts_with("carrier,month,trailers") && body.contains("Demo Freight Lines"), "{body}");
}

#[actix_web::test]
async fn the_dwell_report_counts_months_on_the_warehouse_clock() {
    // KI-108: in at 03:00 UTC on 1 January is 19:00 on 31 December in California
    let state = test_state().await;
    exec(&state, "INSERT INTO yard_trailers (warehouse_id, trailer_number, arrived_at, departed_at) VALUES (3, 'TZ-1', '2026-01-01 03:00:00', '2026-01-01 04:00:00')").await;
    let mut conn = state.pool.acquire().await.unwrap();
    let day = |d: u32, m: u32, y: i32| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap();
    let mine = |rows: Vec<crate::yard::service::DwellRow>| rows.into_iter().map(|r| (r.month, r.trailers, r.max_dwell_hours)).collect::<Vec<_>>();
    let la = crate::yard::service::dwell_report(&mut conn, 3, day(1, 12, 2025), day(31, 12, 2025), chrono_tz::America::Los_Angeles).await.unwrap();
    assert_eq!(mine(la), vec![("2025-12".to_string(), 1, 1.0)]);
    let utc = crate::yard::service::dwell_report(&mut conn, 3, day(1, 12, 2025), day(31, 12, 2025), chrono_tz::UTC).await.unwrap();
    assert!(utc.is_empty());
}
