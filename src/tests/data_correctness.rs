//! Data correctness (Phase 4): pallet counts (T22), item sync (T23), storage updates (T24),
//! dock assignment (T25), companies (T26), the exception list (T27), and the scheduling and
//! putaway guards (T28).

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

async fn send<S, B>(app: &S, req: test::TestRequest, token: &str) -> ServiceResponse<B>
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    test::call_service(app, req.insert_header(bearer(token)).to_request()).await
}

// ---------------------------------------------------------------- T22 + T25: loads and docks

/// Creates a load in warehouse 2 (docks 5, 6 and 7, no seeded loads) and returns its dock.
async fn create_load<S, B>(app: &S, admin: &str, reference: &str, expected: &str, pallets: usize) -> Option<i64>
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let pallets: Vec<Value> = (0..pallets)
        .map(|i| json!({ "scanCode": format!("{reference}-P{i}"), "lots": [] }))
        .collect();
    let body = json!({
        "load": { "type": "RECEIVING", "status": "TRANSIT", "warehouseId": 2, "referenceNumber": reference, "expectedDelivery": expected },
        "pallets": pallets,
    });
    let resp = send(app, test::TestRequest::post().uri("/api/loads").set_json(body), admin).await;
    let created = expect_status(resp, StatusCode::OK).await;
    created["dockId"].as_i64()
}

#[actix_web::test]
async fn loads_report_their_real_pallet_counts() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    create_load(&app, &admin, "COUNT", "2031-03-03T08:00:00Z", 3).await;
    let loads = expect_status(send(&app, test::TestRequest::get().uri("/api/loads"), &admin).await, StatusCode::OK).await;
    let count = |reference: &str| {
        loads.as_array().unwrap().iter().find(|l| l["referenceNumber"] == reference).map(|l| l["numberOfPallets"].clone())
    };

    // Seed: all five pallets are on load 1 ('BIGLOAD#1').
    assert_eq!(count("BIGLOAD#1"), Some(json!(5)));
    assert_eq!(count("BIGLOAD#2"), Some(json!(0)));
    assert_eq!(count("COUNT"), Some(json!(3)));
}

#[actix_web::test]
async fn docks_are_assigned_by_symmetric_overlap() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    // 6 pallets x 10 minutes = a one-hour dock window.
    let a = create_load(&app, &admin, "A", "2031-01-06T08:00:00Z", 6).await; // 08:00-09:00
    let b = create_load(&app, &admin, "B", "2031-01-06T09:00:00Z", 6).await; // adjacent to A
    let c = create_load(&app, &admin, "C", "2031-01-06T08:30:00Z", 6).await; // overlaps A and B
    let d = create_load(&app, &admin, "D", "2031-01-06T07:30:00Z", 6).await; // overlaps A from before; ends as C starts
    let e = create_load(&app, &admin, "E", "2031-01-06T08:15:00Z", 6).await; // overlaps A, C and D

    assert_eq!(a, Some(5));
    assert_eq!(b, Some(5), "a load may start exactly when the previous one ends");
    assert_eq!(c, Some(6));
    assert_eq!(d, Some(6), "the earlier load's own window must count, not only the later one's");
    assert_eq!(e, Some(7));
}

#[actix_web::test]
async fn a_load_with_no_free_dock_is_saved_and_raises_a_no_dock_exception() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    for reference in ["X1", "X2", "X3"] {
        assert!(create_load(&app, &admin, reference, "2031-02-02T10:00:00Z", 6).await.is_some());
    }
    let dock = create_load(&app, &admin, "X4", "2031-02-02T10:30:00Z", 6).await;
    assert_eq!(dock, None);

    let (load_id, saved_dock): (i64, Option<i64>) =
        sqlx::query_as("SELECT id, dock_id FROM loads WHERE reference_number = 'X4'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(saved_dock, None);
    let pallets: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pallets WHERE load_id = ?").bind(load_id).fetch_one(&state.pool).await.unwrap();
    assert_eq!(pallets, 6, "the load is still saved with its pallets");

    let exceptions: Vec<(i32, i32, i64, i64)> =
        sqlx::query_as("SELECT code, level, warehouse_id, created_by FROM exceptions WHERE ref_id = ?")
            .bind(load_id)
            .fetch_all(&state.pool)
            .await
            .unwrap();
    assert_eq!(exceptions, vec![(3, 0, 2, 1)], "one no-dock exception (code 3), raised by the admin (user 1)");
}

// ---------------------------------------------------------------- T23: item sync

#[actix_web::test]
async fn syncing_items_creates_new_skus_and_updates_existing_ones_without_duplicates() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let item = |id: Option<i64>, sku: &str, name: &str| json!({ "id": id, "sku": sku, "name": name });
    let body = json!([
        item(None, "1000-1000-01", "Strawberries 10lb (renamed)"), // exists
        item(Some(1), "NEW-1", "First draft"),                     // new; the id must not overwrite item 1
        item(None, "NEW-2", "Second"),                             // new
        item(None, "NEW-1", "First"),                              // same SKU again: last one wins
        item(None, "1000-1002-01", "Blueberries (renamed)"),       // exists
    ]);
    let resp = send(&app, test::TestRequest::patch().uri("/api/items").set_json(body), &admin).await;
    let result = expect_status(resp, StatusCode::OK).await;
    assert_eq!(result["message"], "Created 2 items and updated 2 items");

    let items: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT id, sku, name FROM items ORDER BY id").fetch_all(&state.pool).await.unwrap();
    let name = |sku: &str| items.iter().filter(|(_, s, _)| s == sku).map(|(_, _, n)| n.as_str()).collect::<Vec<_>>();
    assert_eq!(items.len(), 14, "5 seeded (9000 + 9002) + 6 (9011) + 1 graded (9012) + 2 new: {items:?}");
    assert_eq!(name("1000-1000-01"), ["Strawberries 10lb (renamed)"]);
    assert_eq!(name("1000-1002-01"), ["Blueberries (renamed)"]);
    assert_eq!(name("NEW-1"), ["First"]);
    assert_eq!(name("NEW-2"), ["Second"]);
    assert_eq!(items[0], (1, "1000-1000-01".to_string(), "Strawberries 10lb (renamed)".to_string()));
}

#[actix_web::test]
async fn syncing_an_empty_list_changes_nothing() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let resp = send(&app, test::TestRequest::patch().uri("/api/items").set_json(json!([])), &admin).await;
    let result = expect_status(resp, StatusCode::OK).await;
    assert_eq!(result["message"], "Created 0 items and updated 0 items");
}

// ---------------------------------------------------------------- T24: storage

#[actix_web::test]
async fn storage_region_is_saved_on_create_and_update_and_update_returns_the_id() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let shelf = |region: &str| json!({ "name": "Shelf Z", "storageRegion": region, "spaceType": "SHELF", "scanCode": "Z-1", "warehouseId": 1,
        "shelfWidth": 40.0, "shelfHeight": 60.0, "shelfDepth": 48.0, "temperture": 34.0 });

    let resp = send(&app, test::TestRequest::post().uri("/api/warehouses/1/storage").set_json(shelf("B2")), &admin).await;
    let id = expect_status(resp, StatusCode::OK).await["id"].as_i64().unwrap();
    let pool = state.pool.clone();
    let region = |id: i64| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, Option<String>>("SELECT storage_region FROM storage_space WHERE id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(region(id).await.as_deref(), Some("B2"));

    let uri = format!("/api/warehouses/1/storage/{id}");
    let resp = send(&app, test::TestRequest::put().uri(&uri).set_json(shelf("C3")), &admin).await;
    let updated = expect_status(resp, StatusCode::OK).await;
    assert_eq!(updated["id"].as_i64(), Some(id));
    assert_eq!(region(id).await.as_deref(), Some("C3"));
}

#[actix_web::test]
async fn updating_a_missing_storage_space_is_not_found() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let body = json!({ "name": "Ghost", "spaceType": "SHELF", "scanCode": "G-1", "warehouseId": 1,
        "shelfWidth": 40.0, "shelfHeight": 60.0, "shelfDepth": 48.0, "temperture": 34.0 });
    let resp = send(&app, test::TestRequest::put().uri("/api/warehouses/1/storage/99999").set_json(body), &admin).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------- T26: companies

#[actix_web::test]
async fn companies_without_addresses_and_empty_lists_do_not_crash() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    // No companies at all (the Phase 3 seed adds a demo carrier): the address lookup gets an
    // empty id list.
    sqlx::query("UPDATE loads SET carrier_company_id = NULL, vendor_company_id = NULL").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE receipt_reports SET vendor_company_id = NULL").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE orders SET customer_company_id = NULL, carrier_company_id = NULL").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE users SET company_id = NULL").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE dock_appointments SET carrier_company_id = NULL").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE yard_trailers SET carrier_company_id = NULL").execute(&state.pool).await.unwrap();
    sqlx::query("DELETE FROM companies").execute(&state.pool).await.unwrap();
    let companies = expect_status(send(&app, test::TestRequest::get().uri("/api/companies?type=ALL"), &admin).await, StatusCode::OK).await;
    assert_eq!(companies, json!([]));

    sqlx::query(
        "INSERT INTO companies (name, company_type, address_id, is_carrier) VALUES
            ('No Address Co', 'Carrier', NULL, 1),
            ('Addressed Co', 'Carrier', 1, 1)",
    )
    .execute(&state.pool)
    .await
    .unwrap();

    let companies = expect_status(send(&app, test::TestRequest::get().uri("/api/companies?type=CARRIER"), &admin).await, StatusCode::OK).await;
    let address = |name: &str| companies.as_array().unwrap().iter().find(|c| c["name"] == name).unwrap()["address"].clone();
    assert!(address("No Address Co").is_null());
    assert!(address("Addressed Co").is_object());
}

// ---------------------------------------------------------------- T27: exceptions

#[actix_web::test]
async fn the_exception_list_reports_the_total_not_the_page_length() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    // The seed has 5 NEW exceptions, 2 of them in warehouse 1.
    let resp = send(&app, test::TestRequest::get().uri("/api/exceptions?pageSize=2&pageNumber=0"), &admin).await;
    assert_eq!(resp.headers().get("x-total_count").unwrap(), "5");
    assert_eq!(expect_status(resp, StatusCode::OK).await.as_array().map(Vec::len), Some(2));

    let resp = send(&app, test::TestRequest::get().uri("/api/exceptions?pageSize=2&pageNumber=2"), &admin).await;
    assert_eq!(resp.headers().get("x-total_count").unwrap(), "5");
    assert_eq!(expect_status(resp, StatusCode::OK).await.as_array().map(Vec::len), Some(1));

    let resp = send(&app, test::TestRequest::get().uri("/api/exceptions?warehouseId=1"), &admin).await;
    assert_eq!(resp.headers().get("x-total_count").unwrap(), "2");
}

#[actix_web::test]
async fn the_timeframe_filter_selects_by_creation_time() {
    let state = test_state().await;
    let now = chrono::Utc::now();
    let ((current_start, _), (prior_start, _)) = crate::common::current_and_prior_shift(&state, 0, now).unwrap();
    let at = |t: chrono::DateTime<chrono::Utc>| t.format("%Y-%m-%d %H:%M:%S").to_string();
    sqlx::query("UPDATE exceptions SET created_at = ?").bind(at(now - chrono::Duration::days(3))).execute(&state.pool).await.unwrap();
    for (message, created) in [
        ("now", at(now)),
        ("prior shift", at(prior_start + chrono::Duration::minutes(1))),
        ("before the prior shift", at(prior_start - chrono::Duration::minutes(1))),
    ] {
        sqlx::query("INSERT INTO exceptions (status, warehouse_id, level, code, message, created_at) VALUES ('NEW', 1, 1, 2, ?, ?)")
            .bind(message)
            .bind(created)
            .execute(&state.pool)
            .await
            .unwrap();
    }
    assert!(current_start > prior_start);
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let messages = |timeframe: i64| {
        let app = &app;
        let admin = admin.clone();
        async move {
            let uri = format!("/api/exceptions?timeframeId={timeframe}");
            let list = expect_status(send(app, test::TestRequest::get().uri(&uri), &admin).await, StatusCode::OK).await;
            let mut messages: Vec<String> = list.as_array().unwrap().iter().map(|e| e["message"].as_str().unwrap().to_string()).collect();
            messages.sort();
            messages
        }
    };
    assert_eq!(messages(0).await.len(), 8);
    assert_eq!(messages(1).await, ["before the prior shift", "now", "prior shift"]);
    assert_eq!(messages(2).await, ["now"]);
    assert_eq!(messages(3).await, ["prior shift"]);

    let resp = send(&app, test::TestRequest::get().uri("/api/exceptions?timeframeId=9"), &admin).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[actix_web::test]
async fn duplicate_new_exceptions_are_not_added() {
    use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
    let state = test_state().await;
    let ex = || ExceptionDto::new("Load 42 is late".to_string(), 1, ExceptionLevel::Error, ExceptionCode::LoadOverdue, 42).created_by(7);

    assert!(add_unique_exception(ex(), &state).await.unwrap());
    assert!(!add_unique_exception(ex(), &state).await.unwrap());

    let rows: Vec<(i32, i64)> = sqlx::query_as("SELECT code, created_by FROM exceptions WHERE ref_id = 42").fetch_all(&state.pool).await.unwrap();
    assert_eq!(rows, vec![(2, 7)]);

    // Once resolved, the same problem may be raised again.
    sqlx::query("UPDATE exceptions SET status = 'RESOLVED' WHERE ref_id = 42").execute(&state.pool).await.unwrap();
    assert!(add_unique_exception(ex(), &state).await.unwrap());
}

// ---------------------------------------------------------------- T28: scheduling and putaway guards

async fn shift_code_today(state: &AppState) -> String {
    sqlx::query_scalar("SELECT date('now') || '-1'").fetch_one(&state.pool).await.unwrap()
}

#[actix_web::test]
async fn load_schedules_use_shift_assignments() {
    let state = test_state().await;
    let shift = shift_code_today(&state).await;
    // One 3-pallet load during today's seeded shift 1 (08:00-16:00) in warehouse 1.
    sqlx::query("UPDATE pallets SET load_id = NULL").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE loads SET expected_delivery = '2000-01-01 00:00:00'").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE loads SET expected_delivery = datetime(date('now'), '+9 hours') WHERE id = 1").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE pallets SET load_id = 1 WHERE id IN (1, 2, 3)").execute(&state.pool).await.unwrap();

    let schedule = crate::schedules::build_schedule_for_loads(1, &shift, 1, &state).await.unwrap();

    // Each pallet goes to the worker free first: the first three of the shift's five workers,
    // all starting when the load arrives, 10 minutes a pallet (Phase 1, design.md §13).
    let assignments: Vec<i64> = sqlx::query_scalar(
        "SELECT sw.id FROM shift_workers sw JOIN shifts s ON s.id = sw.shift_id WHERE s.shift_id = ? AND s.warehouse_id = 1 ORDER BY sw.worker_id",
    )
    .bind(&shift)
    .fetch_all(&state.pool)
    .await
    .unwrap();
    assert_eq!(assignments.len(), 5);
    assert_eq!(schedule.iter().map(|s| s.shift_worker_id).collect::<Vec<_>>(), assignments[..3].to_vec());
    assert_eq!(schedule.iter().map(|s| s.pallet_id).collect::<Vec<_>>(), vec![Some(1), Some(2), Some(3)]);
    assert!(schedule.iter().all(|s| s.load_id == 1 && s.end_time - s.start_time == chrono::Duration::minutes(10)));
    assert!(schedule.iter().all(|s| s.start_time == schedule[0].start_time));

    // The schedule is saved, and building it again replaces it.
    crate::schedules::build_schedule_for_loads(1, &shift, 1, &state).await.unwrap();
    let saved: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM schedule_pallets").fetch_one(&state.pool).await.unwrap();
    assert_eq!(saved, 3);
}

#[actix_web::test]
async fn scheduling_a_shift_without_workers_fails_instead_of_dividing_by_zero() {
    use crate::common::FlowError;
    let state = test_state().await;
    let shift = shift_code_today(&state).await;
    sqlx::query("UPDATE shift_workers SET active = false").execute(&state.pool).await.unwrap();

    match crate::schedules::build_schedule_for_loads(1, &shift, 1, &state).await {
        Err(FlowError::Invalid(message)) => assert!(message.contains("No workers"), "{message}"),
        other => panic!("expected no workers, got {:?}", other.map(|w| w.len())),
    }
    match crate::schedules::build_schedule_for_loads(1, "1999-01-01-1", 1, &state).await {
        Err(FlowError::NotFound(message)) => assert!(message.contains("Shift 1999-01-01-1"), "{message}"),
        other => panic!("expected no shift, got {:?}", other.map(|w| w.len())),
    }
}

/// Found by the end-to-end smoke suite (Group K): an item whose lots all have no best-by date
/// (non-perishables, like the Bakersfield dry goods in seed 9011) broke the stock summary with a
/// 500, because the soonest best-by date was required.
#[actix_web::test]
async fn stock_summary_lists_items_without_best_by_dates() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    for warehouse in [0, 2] {
        let req = test::TestRequest::get().uri(&format!("/api/inventory?warehouseId={warehouse}")).insert_header(bearer(&admin)).to_request();
        let body: Value = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
        let dry = body.as_array().unwrap().iter().find(|i| i["sku"] == "DRY-0001").unwrap_or_else(|| panic!("DRY-0001 in {body}"));
        assert!(dry["bestByDate"].is_null(), "{dry}");
    }
}
