//! Group D step D1: dock appointments and carrier accounts (agent_docs/design.md §19.1).
//!
//! Warehouse 3 (docks 8, 9 and 10) is set to UTC, 30-minute slots and 15 minutes a pallet; each
//! test turns off its demo loads first, so a two-pallet load holds a dock for one slot.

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

async fn setting(state: &AppState, name: &str, value: &str) {
    exec(state, &format!("DELETE FROM settings WHERE warehouse_id = 3 AND name = '{name}'")).await;
    exec(state, &format!("INSERT INTO settings (warehouse_id, name, value) VALUES (3, '{name}', '{value}')")).await;
    state.reload_settings().await.unwrap();
}

/// A two-pallet load in warehouse 3, with no dock.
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
    for _ in 0..2 {
        exec(state, &format!("INSERT INTO pallets (warehouse_id, load_id) VALUES (3, {id})")).await;
    }
    id
}

/// `day` (a date three days ahead) at HH:MM UTC, RFC 3339.
fn at(day: &str, hhmm: &str) -> String {
    format!("{day}T{hhmm}:00Z")
}

fn slots(a: &Value, dock: i64) -> Vec<String> {
    a["docks"].as_array().unwrap().iter().find(|d| d["dockId"] == dock).map(|d| d["slots"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()[11..16].to_string()).collect()).unwrap_or_default()
}

#[actix_web::test]
async fn availability_and_booking_respect_hours_closures_direction_and_other_work() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let day = (Utc::now() + Duration::days(3)).date_naive().to_string();
    let hours: Vec<Value> = (0..7).map(|d| json!({"weekday": d, "opens": "08:00", "closes": "12:00"})).collect();
    call(&app, test::TestRequest::put().uri("/api/docks/8/settings").set_json(json!({"direction": "INBOUND", "hours": hours})), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri("/api/docks/9/settings").set_json(json!({"direction": "OUTBOUND", "hours": []})), &admin, StatusCode::OK).await;
    let settings = call(
        &app,
        test::TestRequest::post().uri("/api/warehouses/3/dock-closures").set_json(json!({"dockId": 10, "startsAt": at(&day, "08:00"), "endsAt": at(&day, "10:00"), "reason": "Repair"})),
        &admin,
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(settings["closures"].as_array().unwrap().len(), 1);
    assert_eq!(settings["docks"][0]["hours"].as_array().unwrap().len(), 7);
    call(&app, test::TestRequest::put().uri("/api/docks/9/settings").set_json(json!({"direction": "SIDEWAYS", "hours": []})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/docks/9/settings").set_json(json!({"direction": "BOTH", "hours": [{"weekday": 0, "opens": "8am", "closes": "12:00"}]})), &admin, StatusCode::BAD_REQUEST).await;

    let avail = call(&app, test::TestRequest::get().uri(&format!("/api/docks/availability?warehouseId=3&date={day}&direction=INBOUND&minutes=30")), &admin, StatusCode::OK).await;
    assert_eq!(slots(&avail, 8), ["08:00", "08:30", "09:00", "09:30", "10:00", "10:30", "11:00", "11:30"]);
    assert!(avail["docks"].as_array().unwrap().iter().all(|d| d["dockId"] != 9), "an outbound dock: {avail}");
    let ten = slots(&avail, 10);
    assert_eq!(ten.len(), 44, "closed 08:00 to 10:00: {ten:?}");
    assert!(!ten.contains(&"09:30".to_string()) && ten.contains(&"10:00".to_string()));

    // Booking points the load at the dock and time
    let l1 = load(&state, "RECEIVING", "PO-1", None).await;
    let a1 = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(json!({"loadIds": [l1], "startsAt": at(&day, "08:00"), "dockId": 8})), &admin, StatusCode::CREATED).await;
    assert_eq!(a1["status"], "BOOKED");
    assert_eq!(a1["direction"], "INBOUND");
    assert_eq!(a1["endsAt"].as_str().unwrap(), at(&day, "08:30"));
    assert_eq!(a1["reference"], "PO-1");
    assert_eq!(scalar(&state, &format!("SELECT dock_id FROM loads WHERE id = {l1}")).await, 8);
    assert_eq!(text(&state, &format!("SELECT expected_delivery FROM loads WHERE id = {l1}")).await, format!("{day} 08:00:00"));
    let avail = call(&app, test::TestRequest::get().uri(&format!("/api/docks/availability?warehouseId=3&date={day}")), &admin, StatusCode::OK).await;
    assert_eq!(slots(&avail, 8)[0], "08:30");

    // What doesn't fit is a 409 with the reason
    let l2 = load(&state, "RECEIVING", "PO-2", None).await;
    let book = |start: String, dock: Option<i64>| json!({"loadIds": [l2], "startsAt": start, "dockId": dock});
    for (start, dock, reason) in [
        (at(&day, "08:00"), Some(8), "booked then"),
        (at(&day, "07:00"), Some(8), "open 08:00 to 12:00"),
        (at(&day, "09:00"), Some(10), "closed then (Repair)"),
        (at(&day, "09:00"), Some(9), "outbound work only"),
        (at(&day, "08:00"), None, "No inbound dock is free"),
    ] {
        let r = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(book(start, dock)), &admin, StatusCode::CONFLICT).await;
        assert!(r["message"].as_str().unwrap().contains(reason), "{reason}: {r}");
    }
    // A load can't be in two appointments
    let r = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(json!({"loadIds": [l1], "startsAt": at(&day, "10:00")})), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("already has appointment"), "{r}");

    // A load on a dock without an appointment holds it for its dock time
    let l3 = load(&state, "RECEIVING", "PO-3", None).await;
    exec(&state, &format!("UPDATE loads SET dock_id = 10, expected_delivery = '{day} 13:00:00' WHERE id = {l3}")).await;
    let avail = call(&app, test::TestRequest::get().uri(&format!("/api/docks/availability?warehouseId=3&date={day}")), &admin, StatusCode::OK).await;
    let ten = slots(&avail, 10);
    assert!(ten.contains(&"12:30".to_string()) && !ten.contains(&"13:00".to_string()) && ten.contains(&"13:30".to_string()), "{ten:?}");

    // The warehouse's cap on inbound appointments starting together
    setting(&state, "max_inbound_appointments_per_slot", "1").await;
    call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(book(at(&day, "10:00"), Some(10))), &admin, StatusCode::CREATED).await;
    let l4 = load(&state, "RECEIVING", "PO-4", None).await;
    let r = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(json!({"loadIds": [l4], "startsAt": at(&day, "10:00"), "dockId": 8})), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("inbound appointments at a time"), "{r}");
    setting(&state, "max_inbound_appointments_per_slot", "0").await;

    // Automatic assignment respects direction and booked time
    let created = call(&app, test::TestRequest::post().uri("/api/loads").set_json(json!({
        "load": { "type": "SHIPPING", "warehouseId": 3, "referenceNumber": "OUT-1", "expectedDelivery": at(&day, "08:00") },
        "lines": [{ "sku": "1000-1000-01", "qty": 1 }],
    })), &admin, StatusCode::OK).await;
    assert_eq!(created["dockId"], 9, "the only outbound dock: {created}");
    let created = call(&app, test::TestRequest::post().uri("/api/loads").set_json(json!({
        "load": { "type": "RECEIVING", "warehouseId": 3, "referenceNumber": "IN-9", "expectedDelivery": at(&day, "08:00") },
    })), &admin, StatusCode::OK).await;
    // Without pallets it holds a dock for the 4-hour maximum: dock 8 is booked at 08:00, dock 9
    // is outbound only, and dock 10 is booked at 10:00, so there is none
    assert_eq!(created["dockId"], Value::Null, "{created}");

    // Moving it moves the load; cancelling keeps the load where it is
    let id = a1["id"].as_i64().unwrap();
    let moved = call(&app, test::TestRequest::put().uri(&format!("/api/dock-appointments/{id}")).set_json(json!({"startsAt": at(&day, "11:00")})), &admin, StatusCode::OK).await;
    assert_eq!(moved["startsAt"].as_str().unwrap(), at(&day, "11:00"));
    assert_eq!(text(&state, &format!("SELECT expected_delivery FROM loads WHERE id = {l1}")).await, format!("{day} 11:00:00"));
    let listed = call(&app, test::TestRequest::get().uri(&format!("/api/dock-appointments?warehouseId=3&date={day}")), &admin, StatusCode::OK).await;
    assert_eq!(listed.as_array().unwrap().len(), 2);
    assert_eq!(listed[1]["loads"][0]["id"], l1);
    let cancelled = call(&app, test::TestRequest::put().uri(&format!("/api/dock-appointments/{id}/cancel")), &admin, StatusCode::OK).await;
    assert_eq!(cancelled["status"], "CANCELLED");
    call(&app, test::TestRequest::put().uri(&format!("/api/dock-appointments/{id}")).set_json(json!({"startsAt": at(&day, "11:30")})), &admin, StatusCode::CONFLICT).await;
    let unbooked = call(&app, test::TestRequest::get().uri("/api/dock-appointments/unbooked-loads?warehouseId=3"), &admin, StatusCode::OK).await;
    assert!(unbooked.as_array().unwrap().iter().any(|l| l["id"] == l1));

    // A worker can't book
    let user = login_user(&app).await;
    call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(book(at(&day, "11:30"), Some(8))), &user, StatusCode::FORBIDDEN).await;
}

/// Invites a carrier user for the company and signs them in.
async fn carrier_user<S, B>(app: &S, state: &AppState, admin: &str, company: i64, email: &str) -> (i64, String)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let invite = call(
        app,
        test::TestRequest::post().uri(&format!("/api/companies/{company}/users")).set_json(json!({"emailAddress": email, "firstName": "Dee", "lastName": "Spatch"})),
        admin,
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(invite["emailed"], false);
    let token = invite["invitePath"].as_str().unwrap().trim_start_matches("/invite/").to_string();
    let req = test::TestRequest::post().uri("/api/invitations/accept").set_json(json!({"token": token, "password": TEST_PASSWORD}));
    let accepted = expect_status(test::call_service(app, req.to_request()).await, StatusCode::OK).await;
    assert_eq!(accepted["username"], email);
    // The link works once
    let req = test::TestRequest::post().uri("/api/invitations/accept").set_json(json!({"token": token, "password": TEST_PASSWORD}));
    expect_status(test::call_service(app, req.to_request()).await, StatusCode::BAD_REQUEST).await;
    let _ = state;
    (invite["userId"].as_i64().unwrap(), login(app, email).await)
}

#[actix_web::test]
async fn a_carrier_books_only_their_own_loads_inside_the_window() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let ours = scalar(&state, "SELECT id FROM companies WHERE name = 'Demo Freight Lines'").await;
    let theirs = exec(&state, "INSERT INTO companies (name, company_type, is_carrier) VALUES ('Other Haulage', 'Carrier', true)").await;
    // Not a carrier company: no invitations
    let vendor = exec(&state, "INSERT INTO companies (name, company_type, is_vendor) VALUES ('A Vendor', 'Vendor', true)").await;
    call(
        &app,
        test::TestRequest::post().uri(&format!("/api/companies/{vendor}/users")).set_json(json!({"emailAddress": "v@example.com", "firstName": "V", "lastName": "V"})),
        &admin,
        StatusCode::BAD_REQUEST,
    )
    .await;
    let (user_id, carrier) = carrier_user(&app, &state, &admin, ours, "dispatch@demo-freight.example").await;
    let users = call(&app, test::TestRequest::get().uri(&format!("/api/companies/{ours}/users")), &admin, StatusCode::OK).await;
    let invited = users.as_array().unwrap().iter().find(|u| u["id"] == user_id).unwrap();
    assert_eq!(invited["accepted"], true);

    let mine = load(&state, "RECEIVING", "MINE-1", Some(ours)).await;
    let other = load(&state, "RECEIVING", "OTHER-1", Some(theirs)).await;
    let me = call(&app, test::TestRequest::get().uri("/api/me"), &carrier, StatusCode::OK).await;
    assert_eq!(me["permissions"], json!(["BOOK_APPOINTMENTS"]));
    let loads = call(&app, test::TestRequest::get().uri("/api/carrier/loads"), &carrier, StatusCode::OK).await;
    let ids: Vec<i64> = loads.as_array().unwrap().iter().map(|l| l["id"].as_i64().unwrap()).collect();
    assert!(ids.contains(&mine) && !ids.contains(&other), "{loads}");
    call(&app, test::TestRequest::get().uri(&format!("/api/carrier/availability?loadIds={other}")), &carrier, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::get().uri("/api/loads"), &carrier, StatusCode::FORBIDDEN).await;

    let day = (Utc::now() + Duration::days(3)).date_naive().to_string();
    let avail = call(&app, test::TestRequest::get().uri(&format!("/api/carrier/availability?loadIds={mine}&date={day}")), &carrier, StatusCode::OK).await;
    assert_eq!(avail["minutes"], 30);
    assert!(slots(&avail, 8).contains(&"09:00".to_string()));
    let book = |load: i64, start: String| json!({"loadIds": [load], "startsAt": start});
    call(&app, test::TestRequest::post().uri("/api/carrier/appointments").set_json(book(other, at(&day, "09:00"))), &carrier, StatusCode::NOT_FOUND).await;
    let soon = (Utc::now() + Duration::minutes(60)).format("%Y-%m-%dT%H:%M:00Z").to_string();
    let r = call(&app, test::TestRequest::post().uri("/api/carrier/appointments").set_json(book(mine, soon)), &carrier, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("at least 2 hours ahead"), "{r}");
    let far = (Utc::now() + Duration::days(20)).format("%Y-%m-%dT10:00:00Z").to_string();
    call(&app, test::TestRequest::post().uri("/api/carrier/appointments").set_json(book(mine, far)), &carrier, StatusCode::BAD_REQUEST).await;
    let a = call(&app, test::TestRequest::post().uri("/api/carrier/appointments").set_json(book(mine, at(&day, "09:00"))), &carrier, StatusCode::CREATED).await;
    assert_eq!(a["bookedByCarrier"], true);
    assert_eq!(a["carrierCompanyId"], ours);
    let id = a["id"].as_i64().unwrap();
    let listed = call(&app, test::TestRequest::get().uri("/api/carrier/appointments"), &carrier, StatusCode::OK).await;
    // Theirs (the demo data has a week of the company's past appointments too)
    assert!(listed.as_array().unwrap().iter().any(|x| x["id"] == id));
    assert!(listed.as_array().unwrap().iter().all(|x| x["carrierCompanyId"] == ours));
    let moved = call(&app, test::TestRequest::put().uri(&format!("/api/carrier/appointments/{id}")).set_json(json!({"startsAt": at(&day, "10:30")})), &carrier, StatusCode::OK).await;
    assert_eq!(moved["startsAt"].as_str().unwrap(), at(&day, "10:30"));
    // Another carrier's appointment is not theirs
    let o = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(book(other, at(&day, "12:00"))), &admin, StatusCode::CREATED).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/carrier/appointments/{}/cancel", o["id"])), &carrier, StatusCode::NOT_FOUND).await;
    // Inside the notice period the booking is fixed
    exec(&state, &format!("UPDATE dock_appointments SET starts_at = datetime('now', '+1 hour'), ends_at = datetime('now', '+90 minutes') WHERE id = {id}")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/carrier/appointments/{id}/cancel")), &carrier, StatusCode::CONFLICT).await;
    // Staff see the portal as the carrier with companyId
    let seen = call(&app, test::TestRequest::get().uri(&format!("/api/carrier/loads?companyId={ours}")), &admin, StatusCode::OK).await;
    assert!(seen.as_array().unwrap().iter().any(|l| l["id"] == mine && l["appointmentId"] == id));
    call(&app, test::TestRequest::get().uri("/api/carrier/loads"), &admin, StatusCode::BAD_REQUEST).await;

    // Carrier users are only made by invitation
    call(
        &app,
        test::TestRequest::post().uri("/api/users").set_json(json!({"username": "c2", "emailAddress": "c2@example.com", "firstName": "C", "lastName": "Two", "role": "carrier", "password": "long-enough-password"})),
        &admin,
        StatusCode::BAD_REQUEST,
    )
    .await;
    call(&app, test::TestRequest::put().uri("/api/users/2/role").set_json(json!({"role": "carrier"})), &admin, StatusCode::BAD_REQUEST).await;

    // Deactivating the company, or the user, ends access at once
    exec(&state, &format!("UPDATE companies SET active = false WHERE id = {ours}")).await;
    call(&app, test::TestRequest::get().uri("/api/carrier/loads"), &carrier, StatusCode::UNAUTHORIZED).await;
    exec(&state, &format!("UPDATE companies SET active = true WHERE id = {ours}")).await;
    call(&app, test::TestRequest::get().uri("/api/carrier/loads"), &carrier, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/users/{user_id}/active")).set_json(json!({"active": false})), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::get().uri("/api/carrier/loads"), &carrier, StatusCode::UNAUTHORIZED).await;
}

#[actix_web::test]
async fn a_carrier_user_is_refused_every_staff_route() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let ours = scalar(&state, "SELECT id FROM companies WHERE name = 'Demo Freight Lines'").await;
    let (_, carrier) = carrier_user(&app, &state, &admin, ours, "gate@demo-freight.example").await;
    let doc = expect_status(test::call_service(&app, test::TestRequest::get().uri("/api-docs/openapi.json").to_request()).await, StatusCode::OK).await;
    let mut checked = 0;
    for (path, ops) in doc["paths"].as_object().unwrap() {
        if crate::auth::jwt_auth::carrier_may_call(path) {
            continue;
        }
        // The platform console has its own sign-in, which refuses every tenant token (tests::tenants).
        if path.starts_with("/api/platform/") {
            continue;
        }
        let uri = path.split('/').map(|p| if p.starts_with('{') { "1" } else { p }).collect::<Vec<_>>().join("/");
        for method in ops.as_object().unwrap().keys() {
            let req = match method.as_str() {
                "get" => test::TestRequest::get(),
                "post" => test::TestRequest::post(),
                "put" => test::TestRequest::put(),
                "patch" => test::TestRequest::patch(),
                "delete" => test::TestRequest::delete(),
                other => panic!("{other}"),
            };
            let anonymous = test::call_service(&app, req.uri(&uri).to_request()).await.status();
            let req = match method.as_str() {
                "get" => test::TestRequest::get(),
                "post" => test::TestRequest::post(),
                "put" => test::TestRequest::put(),
                "patch" => test::TestRequest::patch(),
                _ => test::TestRequest::delete(),
            };
            let status = test::call_service(&app, req.uri(&uri).insert_header(bearer(&carrier)).set_json(json!({})).to_request()).await.status();
            // Public routes (sign-in, SSO, the version, accepting an invitation) are open to anyone
            if anonymous.is_success() || crate::auth::jwt_auth::carrier_may_call(&uri) {
                continue;
            }
            // Nothing else succeeds; anything that needs a sign-in refuses the carrier outright
            assert!(!status.is_success(), "{method} {uri} gave a carrier {status}");
            if anonymous == StatusCode::UNAUTHORIZED && (method == "get" || method == "delete") {
                assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
            }
            checked += 1;
        }
    }
    assert!(checked > 200, "{checked}");
}

#[actix_web::test]
async fn the_gate_matches_appointments_and_no_shows_replace_overdue() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let carrier = scalar(&state, "SELECT id FROM companies WHERE name = 'Demo Freight Lines'").await;
    let fmt = |t: chrono::DateTime<Utc>| t.format("%Y-%m-%dT%H:%M:00Z").to_string();
    let now = Utc::now();
    let book = |load: i64, start: String, dock: i64| json!({"loadIds": [load], "startsAt": start, "dockId": dock});

    // Half an hour late, found by the paperwork's reference
    let late = load(&state, "RECEIVING", "LATE-1", Some(carrier)).await;
    let a_late = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(book(late, fmt(now - Duration::minutes(30)), 8)), &admin, StatusCode::CREATED).await;
    let visit = call(&app, test::TestRequest::post().uri("/api/gate/check-in").set_json(json!({
        "warehouseId": 3, "plateNumber": "LATE 1", "driverName": "Lee", "referenceNumbers": ["LATE-1"],
    })), &admin, StatusCode::OK).await;
    assert_eq!(visit["appointment"]["appointmentId"], a_late["id"]);
    assert_eq!(visit["appointment"]["arrival"], "LATE");
    assert!(visit["message"].as_str().unwrap().contains("min late"), "{visit}");

    // An hour early, found by the carrier; its load comes with it
    let early = load(&state, "RECEIVING", "EARLY-1", Some(carrier)).await;
    let a_early = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(book(early, fmt(now + Duration::minutes(60)), 9)), &admin, StatusCode::CREATED).await;
    let visit = call(&app, test::TestRequest::post().uri("/api/gate/check-in").set_json(json!({
        "warehouseId": 3, "plateNumber": "EARLY 1", "driverName": "Kim", "carrierCompanyId": carrier,
    })), &admin, StatusCode::OK).await;
    assert_eq!(visit["appointment"]["appointmentId"], a_early["id"]);
    assert_eq!(visit["appointment"]["arrival"], "EARLY");
    assert_eq!(visit["loadIds"], json!([early]));
    // No appointment
    let visit = call(&app, test::TestRequest::post().uri("/api/gate/check-in").set_json(json!({"warehouseId": 3, "plateNumber": "WALK 1", "driverName": "Sam"})), &admin, StatusCode::OK).await;
    assert_eq!(visit["appointment"]["arrival"], "UNSCHEDULED");

    // The load's progress moves its appointment on
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{late}/status")).set_json(json!({"status": "AT_DOCK"})), &admin, StatusCode::OK).await;
    let a = call(&app, test::TestRequest::get().uri(&format!("/api/dock-appointments/{}", a_late["id"])), &admin, StatusCode::OK).await;
    assert_eq!(a["status"], "AT_DOCK");

    // Three hours past its start with no truck: a no-show, and no LOAD_OVERDUE while booked
    let gone = load(&state, "RECEIVING", "GONE-1", Some(carrier)).await;
    let a_gone = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(book(gone, fmt(now - Duration::hours(3)), 10)), &admin, StatusCode::CREATED).await;
    let gone_id = a_gone["id"].as_i64().unwrap();
    crate::rules::loading_rules::loading_rules(&state).await.unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 2 AND ref_id = {gone} AND status = 'NEW'")).await, 0);
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 26 AND ref_id = {gone_id} AND status = 'NEW'")).await;
    // The carrier has a user, so rebooking by email is offered; without SMTP it can't be sent
    carrier_user(&app, &state, &admin, carrier, "night@demo-freight.example").await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let find = |id: i64| actions.as_array().unwrap().iter().find(|a| a["actionId"] == id).cloned().unwrap_or_else(|| panic!("{id}: {actions}"));
    let r = call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(find(261)), &admin, StatusCode::BAD_REQUEST).await;
    assert!(r["message"].as_str().unwrap().contains("SMTP_URL"), "{r}");
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(find(260)), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT status FROM dock_appointments WHERE id = {gone_id}")).await, "NO_SHOW");
    // Without a live booking the load is simply overdue again
    crate::rules::loading_rules::loading_rules(&state).await.unwrap();
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM exceptions WHERE code = 2 AND ref_id = {gone} AND status = 'NEW'")).await, 1);

    // On time by carrier: one late, one early, one no-show
    let today = now.date_naive();
    let report = call(&app, test::TestRequest::get().uri(&format!("/api/reports/appointments?warehouseId=3&from={}&to={}", today - Duration::days(1), today + Duration::days(1))), &admin, StatusCode::OK).await;
    let t = &report["total"];
    assert_eq!((t["appointments"].as_i64(), t["early"].as_i64(), t["late"].as_i64(), t["noShow"].as_i64()), (Some(3), Some(1), Some(1), Some(1)), "{report}");
    assert_eq!(t["onTimePct"], 33.3);
    assert_eq!(report["rows"][0]["label"], "Demo Freight Lines");
    let req = test::TestRequest::get().uri(&format!("/api/reports/appointments?warehouseId=3&from={today}&to={today}&format=csv")).insert_header(bearer(&admin));
    let body = test::read_body(test::call_service(&app, req.to_request()).await).await;
    assert!(String::from_utf8_lossy(&body).starts_with("Group,Appointments,Early"));
    let used = call(&app, test::TestRequest::get().uri(&format!("/api/reports/dock-utilization?warehouseId=3&from={today}&to={today}")), &admin, StatusCode::OK).await;
    assert_eq!(used.as_array().unwrap().len(), 3);

    // Finishing its loads finishes the appointment
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{late}/status")).set_json(json!({"status": "CANCELLED"})), &admin, StatusCode::OK).await;
    assert_eq!(text(&state, &format!("SELECT status FROM dock_appointments WHERE id = {}", a_late["id"])).await, "CANCELLED");
}

#[actix_web::test]
async fn an_invitation_ends_earlier_sign_ins_and_bad_links_are_limited_per_address() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let company = scalar(&state, "SELECT id FROM companies WHERE name = 'Demo Freight Lines'").await;
    let (user_id, _) = carrier_user(&app, &state, &admin, company, "limits@example.com").await;
    let live = format!("SELECT COUNT(*) FROM refresh_tokens WHERE user_id = {user_id} AND revoked_at IS NULL");
    assert!(scalar(&state, &live).await > 0, "signed in");

    let reinvite = || test::TestRequest::post().uri(&format!("/api/companies/{company}/users/{user_id}/invite"));
    let token_of = |v: &Value| v["invitePath"].as_str().unwrap().trim_start_matches("/invite/").to_string();
    let accept = |token: &str, from: &str| {
        test::TestRequest::post().uri("/api/invitations/accept").peer_addr(from.parse().unwrap()).set_json(json!({"token": token, "password": TEST_PASSWORD})).to_request()
    };

    // A new link replaces the password and ends every earlier sign-in
    let token = token_of(&call(&app, reinvite(), &admin, StatusCode::OK).await);
    expect_status(test::call_service(&app, accept(&token, "203.0.113.7:5000")).await, StatusCode::OK).await;
    assert_eq!(scalar(&state, &live).await, 0);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM auth_events WHERE user_id = {user_id} AND type = 'PASSWORD_RESET'")).await, 2, "one per accepted link");

    // Ten bad links from one address, then it is refused, even with a good link
    for _ in 0..crate::appointments::accounts::ACCEPT_MAX_FAILURES {
        expect_status(test::call_service(&app, accept("not-a-token", "203.0.113.8:5000")).await, StatusCode::BAD_REQUEST).await;
    }
    let token = token_of(&call(&app, reinvite(), &admin, StatusCode::OK).await);
    expect_status(test::call_service(&app, accept(&token, "203.0.113.8:5001")).await, StatusCode::TOO_MANY_REQUESTS).await;
    // Another address isn't held up
    expect_status(test::call_service(&app, accept(&token, "203.0.113.9:5000")).await, StatusCode::OK).await;
}

#[actix_web::test]
async fn a_night_shift_runs_into_a_closed_morning_and_closures_come_off_open_hours() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    setup(&state).await;
    let night = (Utc::now() + Duration::days(3)).date_naive();
    let (day, morning) = (night.to_string(), (night + Duration::days(1)).to_string());
    // Dock 8 works one night a week, 22:00 to 06:00; the next day has no hours of its own
    let weekday = chrono::Datelike::weekday(&night).num_days_from_monday();
    let hours = json!([{"weekday": weekday, "opens": "22:00", "closes": "06:00"}]);
    call(&app, test::TestRequest::put().uri("/api/docks/8/settings").set_json(json!({"direction": "INBOUND", "hours": hours})), &admin, StatusCode::OK).await;

    // The small hours of the closed day are the end of the night shift (KI-102)
    let avail = call(&app, test::TestRequest::get().uri(&format!("/api/docks/availability?warehouseId=3&date={morning}&direction=INBOUND&minutes=30")), &admin, StatusCode::OK).await;
    assert_eq!(slots(&avail, 8), ["00:00", "00:30", "01:00", "01:30", "02:00", "02:30", "03:00", "03:30", "04:00", "04:30", "05:00", "05:30"]);
    let l = load(&state, "RECEIVING", "PO-N", None).await;
    let across = json!({"loadIds": [l], "startsAt": at(&day, "23:30"), "dockId": 8, "minutes": 60});
    let a = call(&app, test::TestRequest::post().uri("/api/dock-appointments").set_json(across), &admin, StatusCode::CREATED).await;
    assert_eq!(a["endsAt"].as_str().unwrap(), at(&morning, "00:30"), "across midnight");
    let late = json!({"loadIds": [l], "startsAt": at(&morning, "06:00")});
    let r = call(&app, test::TestRequest::put().uri(&format!("/api/dock-appointments/{}", a["id"])).set_json(late), &admin, StatusCode::CONFLICT).await;
    assert!(r["message"].as_str().unwrap().contains("closed that day"), "{r}");

    // An hour's closure comes off the night's 8 open hours
    call(
        &app,
        test::TestRequest::post().uri("/api/warehouses/3/dock-closures").set_json(json!({"dockId": 8, "startsAt": at(&day, "22:00"), "endsAt": at(&day, "23:00"), "reason": "Cleaning"})),
        &admin,
        StatusCode::CREATED,
    )
    .await;
    let used = call(&app, test::TestRequest::get().uri(&format!("/api/reports/dock-utilization?warehouseId=3&from={day}&to={day}")), &admin, StatusCode::OK).await;
    let d8 = used.as_array().unwrap().iter().find(|d| d["dockId"] == 8).unwrap();
    assert_eq!((d8["openHours"].as_f64(), d8["bookedHours"].as_f64()), (Some(7.0), Some(1.0)), "{d8}");
}
