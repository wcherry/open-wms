//! Group H step H1: standard KPIs (agent_docs/design.md §22.1).

use actix_web::http::StatusCode;
use actix_web::test;
use chrono::NaiveDate;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

async fn exec(state: &AppState, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

fn kpi<'a>(r: &'a Value, id: &str) -> &'a Value {
    r["kpis"].as_array().unwrap().iter().find(|k| k["kpi"] == id).unwrap_or_else(|| panic!("{id} in {r}"))
}

fn point<'a>(k: &'a Value, day: &str) -> &'a Value {
    k["points"].as_array().unwrap().iter().find(|p| p["bucket"] == day).unwrap_or_else(|| panic!("{day} in {k}"))
}

/// Warehouse 88, with two days of records (2 and 3 March 2026, UTC).
async fn seed(state: &AppState) {
    for sql in [
        "INSERT INTO warehouses (id, name) VALUES (88, 'KPI test')",
        "INSERT OR REPLACE INTO settings (warehouse_id, name, value) VALUES (0, 'kpi_cache_seconds', '0')",
        "INSERT INTO settings (warehouse_id, name, value) VALUES (88, 'time_zone', 'UTC')",
        // Dock-to-stock: a load arriving at 08:00; pallets put away at 10:00 and 14:00 (and once more later)
        "INSERT INTO loads (id, load_type, status, warehouse_id, reference_number, actual_delivery) VALUES (8801, 'RECEIVING', 'COMPLETED', 88, 'IN-1', '2026-03-02 08:00:00')",
        "INSERT INTO pallets (id, scan_code, warehouse_id, load_id) VALUES (8811, 'K-1', 88, 8801), (8812, 'K-2', 88, 8801)",
        "INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, ref_type, ref_id, created_at) VALUES
            (88, 'PUTAWAY', 'K', 1, 1, 0, 'PALLET', 8811, '2026-03-02 10:00:00'),
            (88, 'PUTAWAY', 'K', 1, 1, 0, 'PALLET', 8812, '2026-03-02 14:00:00'),
            (88, 'PUTAWAY', 'K', 1, 1, 0, 'PALLET', 8812, '2026-03-02 20:00:00')",
        // Receipt accuracy: 3 of 4 lines on the 2nd at 15:00, 2 of 2 on the 3rd at 03:00 UTC
        "INSERT INTO loads (id, load_type, status, warehouse_id, reference_number) VALUES (8802, 'RECEIVING', 'COMPLETED', 88, 'IN-2')",
        "INSERT INTO receipt_reports (load_id, warehouse_id, lines, lines_as_expected, created_at) VALUES (8801, 88, 4, 3, '2026-03-02 15:00:00'), (8802, 88, 2, 2, '2026-03-03 03:00:00')",
        // Orders: O1 (lines 10 and 5) ships 10 + 3 on the 2nd, the last 2 on the 3rd, a day late;
        // O2 (4) ships complete on the 2nd, on time, but comes back as the wrong item
        "INSERT INTO orders (id, warehouse_id, order_number, status, requested_ship_date, created_at) VALUES
            (8821, 88, 'O1', 'SHIPPED', '2026-03-02', '2026-03-01 12:00:00'), (8822, 88, 'O2', 'SHIPPED', '2026-03-05', '2026-03-02 06:00:00')",
        "INSERT INTO order_lines (id, order_id, line_number, sku, qty_ordered) VALUES (8831, 8821, 1, 'A', 10), (8832, 8821, 2, 'B', 5), (8833, 8822, 1, 'C', 4)",
        "INSERT INTO loads (id, load_type, status, warehouse_id, reference_number, completed_at) VALUES
            (8841, 'SHIPPING', 'COMPLETED', 88, 'OUT-1', '2026-03-02 12:00:00'), (8842, 'SHIPPING', 'COMPLETED', 88, 'OUT-2', '2026-03-03 10:00:00')",
        "INSERT INTO picks (load_id, load_line_id, lot_id, qty, status, order_line_id) VALUES
            (8841, 1, 1, 10, 'PICKED', 8831), (8841, 1, 1, 3, 'PICKED', 8832), (8842, 1, 1, 2, 'PICKED', 8832), (8841, 1, 1, 4, 'PICKED', 8833)",
        "INSERT INTO rmas (id, warehouse_id, rma_number, order_id, status) VALUES (8851, 88, 'R-K', 8822, 'OPEN')",
        "INSERT INTO rma_lines (rma_id, line_number, sku, qty_authorized, return_reason) VALUES (8851, 1, 'C', 1, 'WRONG_ITEM')",
        // Pick rate: 3 lines, 30 units in half an hour
        "INSERT INTO work_tasks (warehouse_id, kind, status, finished_at, lines, units, actual_seconds) VALUES (88, 'PICK', 'DONE', '2026-03-02 10:00:00', 3, 30, 1800)",
        // Inventory accuracy: one count exact (10), one 8 of 10
        "INSERT INTO cycle_counts (id, warehouse_id, storage_id, scheduled_for, status, counted_at) VALUES
            (8861, 88, 1, '2026-03-02', 'COUNTED', '2026-03-02 09:00:00'), (8862, 88, 1, '2026-03-02', 'COUNTED', '2026-03-02 09:30:00')",
        "INSERT INTO cycle_count_lines (cycle_count_id, lot_id, sku, expected_qty, counted_qty) VALUES (8861, 1, 'K', 10, 10), (8862, 1, 'K', 10, 8)",
        // Appointments: one 5 minutes late (on time), one 40
        "INSERT INTO dock_appointments (warehouse_id, dock_id, direction, starts_at, ends_at, booked_by, status, arrived_at, arrival_minutes) VALUES
            (88, 1, 'INBOUND', '2026-03-02 08:00:00', '2026-03-02 09:00:00', 1, 'ARRIVED', '2026-03-02 08:05:00', 5),
            (88, 1, 'INBOUND', '2026-03-02 10:00:00', '2026-03-02 11:00:00', 1, 'ARRIVED', '2026-03-02 10:40:00', 40)",
        "INSERT INTO space_snapshots (snapshot_on, warehouse_id, storage_region, positions_capacity, positions_used) VALUES ('2026-03-02', 88, 'A', 60, 20), ('2026-03-02', 88, 'B', 40, 10)",
    ] {
        exec(state, sql).await;
    }
    state.reload_settings().await.unwrap();
}

#[actix_web::test]
async fn kpis_are_computed_from_their_records_by_day_and_week() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    seed(&state).await;
    let get = |uri: &str| test::TestRequest::get().uri(uri).insert_header(bearer(&user)).to_request();

    let r = expect_status(test::call_service(&app, get("/api/kpis?warehouseId=88&from=2026-03-02&to=2026-03-03")).await, StatusCode::OK).await;
    assert_eq!((r["grain"].as_str(), r["timeZone"].as_str(), r["kpis"].as_array().unwrap().len()), (Some("day"), Some("UTC"), 13));
    let v = |id: &str| kpi(&r, id)["total"]["value"].as_f64();
    assert_eq!(v("dock_to_stock"), Some(4.0), "median of 2 and 6 hours, by each pallet's first putaway");
    assert_eq!(v("receipt_accuracy"), Some(83.33));
    assert_eq!(v("order_cycle_time"), Some(26.0), "median of 46 and 6 hours");
    assert_eq!(v("on_time_shipment"), Some(50.0));
    assert_eq!(v("fill_rate_line"), Some(66.67), "B shipped short on its first shipment");
    assert_eq!(v("fill_rate_unit"), Some(89.47), "17 of 19 on the first shipments");
    assert_eq!(v("order_accuracy"), Some(50.0), "O2 came back as the wrong item");
    assert_eq!((v("pick_rate_lines"), v("pick_rate_units")), (Some(6.0), Some(60.0)));
    assert_eq!((v("inventory_accuracy_locations"), v("inventory_accuracy_units")), (Some(50.0), Some(88.89)));
    assert_eq!(v("appointment_on_time"), Some(50.0));
    assert_eq!(v("space_utilization"), Some(30.0));
    let on_time = kpi(&r, "on_time_shipment");
    assert_eq!((point(on_time, "2026-03-02")["value"].as_f64(), point(on_time, "2026-03-03")["value"].as_f64()), (Some(100.0), Some(0.0)));
    assert!(point(kpi(&r, "space_utilization"), "2026-03-03")["value"].is_null(), "no records: no value, not zero");
    assert!(on_time["target"].is_null() && on_time["status"].is_null());

    // A week is computed from its records
    let w = expect_status(test::call_service(&app, get("/api/kpis?warehouseId=88&from=2026-03-02&to=2026-03-03&grain=week")).await, StatusCode::OK).await;
    let points = kpi(&w, "receipt_accuracy")["points"].as_array().unwrap().clone();
    assert_eq!((points.len(), points[0]["bucket"].as_str(), points[0]["value"].as_f64(), points[0]["count"].as_i64()), (1, Some("2026-03-02"), Some(83.33), Some(2)));
    let only = expect_status(test::call_service(&app, get("/api/kpis?warehouseId=88&from=2026-03-02&to=2026-03-03&kpi=dock_to_stock")).await, StatusCode::OK).await;
    assert_eq!(only["kpis"].as_array().unwrap().len(), 1);

    // The drill-down lists the records of a day
    let d = expect_status(test::call_service(&app, get("/api/kpis/fill_rate_line/records?warehouseId=88&day=2026-03-02")).await, StatusCode::OK).await;
    let labels: Vec<&str> = d["records"].as_array().unwrap().iter().map(|r| r["label"].as_str().unwrap()).collect();
    assert_eq!(labels.len(), 3, "{d}");
    assert!(labels.contains(&"O1 line 2") && d["records"].as_array().unwrap().iter().all(|r| r["refType"] == "ORDER_LINE"));
    assert_eq!(d["kpi"]["unit"], "percent");
    let def = expect_status(test::call_service(&app, get("/api/kpis/dock_to_stock/definition")).await, StatusCode::OK).await;
    assert_eq!((def["aggregate"].as_str(), def["higherIsBetter"].as_bool()), (Some("median"), Some(false)));
    let defs = expect_status(test::call_service(&app, get("/api/kpis/definitions")).await, StatusCode::OK).await;
    assert_eq!(defs.as_array().unwrap().len(), 13);

    // Refusals
    expect_status(test::call_service(&app, get("/api/kpis/nope/definition")).await, StatusCode::NOT_FOUND).await;
    expect_status(test::call_service(&app, get("/api/kpis?from=2025-01-01&to=2026-03-01")).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, get("/api/kpis?from=2026-03-03&to=2026-03-02")).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, get("/api/kpis?grain=year")).await, StatusCode::BAD_REQUEST).await;

    // In New York, 03:00 UTC on the 3rd is still the 2nd
    exec(&state, "UPDATE settings SET value = 'America/New_York' WHERE warehouse_id = 88 AND name = 'time_zone'").await;
    state.reload_settings().await.unwrap();
    let ny = expect_status(test::call_service(&app, get("/api/kpis?warehouseId=88&from=2026-03-02&to=2026-03-02&kpi=receipt_accuracy")).await, StatusCode::OK).await;
    assert_eq!((ny["timeZone"].as_str(), kpi(&ny, "receipt_accuracy")["total"]["count"].as_i64()), (Some("America/New_York"), Some(2)));
}

#[actix_web::test]
async fn targets_override_by_warehouse_and_a_bad_day_raises_one_exception() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    seed(&state).await;
    let put = |token: &str, body: Value| test::TestRequest::put().uri("/api/kpis/targets").insert_header(bearer(token)).set_json(body).to_request();

    expect_status(test::call_service(&app, put(&user, json!({"kpi": "on_time_shipment", "target": 95}))).await, StatusCode::FORBIDDEN).await;
    expect_status(test::call_service(&app, put(&admin, json!({"kpi": "nope", "target": 95}))).await, StatusCode::NOT_FOUND).await;
    expect_status(test::call_service(&app, put(&admin, json!({"kpi": "on_time_shipment", "warning": 90}))).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, put(&admin, json!({"kpi": "on_time_shipment", "target": 95, "warning": 90}))).await, StatusCode::OK).await;
    expect_status(test::call_service(&app, put(&admin, json!({"kpi": "dock_to_stock", "target": 8}))).await, StatusCode::OK).await;
    // Warehouse 88's own on-time target wins over the default
    let t = expect_status(test::call_service(&app, put(&admin, json!({"warehouseId": 88, "kpi": "on_time_shipment", "target": 40}))).await, StatusCode::OK).await;
    let ot = t.as_array().unwrap().iter().find(|t| t["kpi"] == "on_time_shipment").unwrap();
    assert_eq!((ot["target"].as_f64(), ot["setFor"].as_i64(), ot["warning"].as_f64()), (Some(40.0), Some(88), None));
    let r = expect_status(
        test::call_service(&app, test::TestRequest::get().uri("/api/kpis?warehouseId=88&from=2026-03-02&to=2026-03-03").insert_header(bearer(&user)).to_request()).await,
        StatusCode::OK,
    )
    .await;
    assert_eq!(kpi(&r, "on_time_shipment")["status"], "good", "50 % against 40");
    assert_eq!(kpi(&r, "dock_to_stock")["status"], "good", "4 hours against 8, lower is better");
    // Back to the default (95, warning 90): the 3rd (0 %) is bad, once
    expect_status(test::call_service(&app, put(&admin, json!({"warehouseId": 88, "kpi": "on_time_shipment"}))).await, StatusCode::OK).await;
    let day = NaiveDate::from_ymd_opt(2026, 3, 3).unwrap();
    assert_eq!(crate::kpis::service::check_day(&state, 88, day).await.unwrap(), 1);
    assert_eq!(crate::kpis::service::check_day(&state, 88, day).await.unwrap(), 0, "one exception per KPI and day");
    let (code, ref_id, message): (i64, i64, String) =
        sqlx::query_as("SELECT code, ref_id, message FROM exceptions WHERE warehouse_id = 88 AND code = 34").fetch_one(&state.pool).await.unwrap();
    assert_eq!((code, ref_id), (34, 2026030304));
    assert!(message.starts_with("On-time shipment was 0%"), "{message}");
    // The 2nd was on time (100 %) and its pallets were put away within 8 hours
    assert_eq!(crate::kpis::service::check_day(&state, 88, NaiveDate::from_ymd_opt(2026, 3, 2).unwrap()).await.unwrap(), 0);
}
