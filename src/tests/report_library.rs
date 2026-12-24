//! Group H step H2: the report library, saved views and scheduled reports (agent_docs/design.md §22.2).

use actix_web::http::StatusCode;
use actix_web::test;
use chrono::{TimeZone, Utc};
use serde_json::{json, Value};

use super::harness::*;
use super::receipts::{fake_smtp, state_with_smtp};
use crate::common::AppState;

async fn exec(state: &AppState, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

async fn text(state: &AppState, sql: &str) -> String {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

#[actix_web::test]
async fn every_registered_report_runs_and_exports() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let get = |token: &str, uri: &str| test::TestRequest::get().uri(uri).insert_header(bearer(token)).to_request();

    let all = expect_status(test::call_service(&app, get(&admin, "/api/reports")).await, StatusCode::OK).await;
    let ids: Vec<&str> = all.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), crate::reports::registry::REPORTS.len());
    let mine = expect_status(test::call_service(&app, get(&user, "/api/reports")).await, StatusCode::OK).await;
    let mine: Vec<&str> = mine.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert!(mine.contains(&"vendor_accuracy") && !mine.contains(&"inventory_valuation"), "{mine:?}");

    // Each report runs with its defaults, and its rows carry only its columns
    for id in &ids {
        let r = expect_status(test::call_service(&app, get(&admin, &format!("/api/reports/{id}/run"))).await, StatusCode::OK).await;
        let keys: Vec<&str> = r["columns"].as_array().unwrap().iter().map(|c| c["key"].as_str().unwrap()).collect();
        for row in r["rows"].as_array().unwrap() {
            assert_eq!(row.as_object().unwrap().keys().count(), keys.len(), "{id}: {row}");
        }
        assert_eq!(r["total"].as_u64().unwrap() as usize, r["rows"].as_array().unwrap().len());
    }

    // Columns, sorting and the exports
    let r = expect_status(test::call_service(&app, get(&admin, "/api/reports/inventory_valuation/run?columns=sku,qty&sort=qty&desc=true")).await, StatusCode::OK).await;
    let rows = r["rows"].as_array().unwrap();
    assert!(rows.len() > 1, "the demo stock: {r}");
    assert_eq!(rows[0].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["qty", "sku"]);
    assert!(rows.windows(2).all(|w| w[0]["qty"].as_i64() >= w[1]["qty"].as_i64()), "sorted by qty, most first");
    let csv = test::call_service(&app, get(&admin, "/api/reports/inventory_valuation/run?columns=sku,qty&format=csv")).await;
    assert_eq!(csv.status(), StatusCode::OK);
    let body = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(body.starts_with("SKU,Quantity\r\n"), "{body}");
    let xlsx = test::call_service(&app, get(&admin, "/api/reports/cost_of_goods_shipped/run?format=xlsx&from=2026-01-01&to=today")).await;
    assert_eq!(xlsx.status(), StatusCode::OK);
    assert!(xlsx.headers().get("content-disposition").unwrap().to_str().unwrap().contains("cost-of-goods-shipped-2026-01-01-to-"));
    assert_eq!(&test::read_body(xlsx).await[..2], b"PK", "an XLSX is a zip");
    let k = expect_status(test::call_service(&app, get(&admin, "/api/reports/kpis/run?from=today-1&to=today")).await, StatusCode::OK).await;
    assert_eq!(k["rows"].as_array().unwrap().len(), 13 * 2, "13 KPIs × 2 days");

    // Refusals
    expect_status(test::call_service(&app, get(&user, "/api/reports/inventory_valuation/run")).await, StatusCode::FORBIDDEN).await;
    expect_status(test::call_service(&app, get(&admin, "/api/reports/nope/run")).await, StatusCode::NOT_FOUND).await;
    expect_status(test::call_service(&app, get(&admin, "/api/reports/adjustments/run?colour=red")).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, get(&admin, "/api/reports/adjustments/run?columns=nope")).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, get(&admin, "/api/reports/adjustments/run?from=next+week")).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, get(&admin, "/api/reports/returns/run?groupBy=colour")).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, get(&admin, "/api/reports/adjustments/run?format=pdf")).await, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn views_are_private_or_shared_and_schedules_send_only_to_allowed_recipients() {
    let (url, mail) = fake_smtp().await;
    let state = state_with_smtp(&url).await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    exec(&state, "UPDATE users SET email_address = 'admin@example.test' WHERE id = 1").await;
    exec(&state, "UPDATE users SET email_address = 'user@example.test' WHERE id = 2").await;
    let req = |method: &str, token: &str, uri: &str, body: Option<Value>| {
        let r = match method {
            "post" => test::TestRequest::post(),
            "put" => test::TestRequest::put(),
            "delete" => test::TestRequest::delete(),
            _ => test::TestRequest::get(),
        }
        .uri(uri)
        .insert_header(bearer(token));
        match body {
            Some(b) => r.set_json(b).to_request(),
            None => r.to_request(),
        }
    };

    // Views: the admin's private and shared ones; the user sees only shared views of reports they may run
    let view = |report: &str, name: &str, shared: bool| json!({"reportId": report, "name": name, "params": {"from": "today-6"}, "columns": [], "shared": shared});
    let valuation = json!({"reportId": "inventory_valuation", "name": "Stock value", "params": {}, "columns": ["sku", "value"], "sortColumn": "value", "sortDesc": true, "shared": true});
    let v1 = expect_status(test::call_service(&app, req("post", &admin, "/api/report-views", Some(valuation))).await, StatusCode::CREATED).await["id"].as_i64().unwrap();
    let v2 = expect_status(test::call_service(&app, req("post", &admin, "/api/report-views", Some(view("vendor_accuracy", "Vendors", true)))).await, StatusCode::CREATED).await["id"].as_i64().unwrap();
    expect_status(test::call_service(&app, req("post", &admin, "/api/report-views", Some(view("vendor_accuracy", "Mine only", false)))).await, StatusCode::CREATED).await;
    expect_status(test::call_service(&app, req("post", &user, "/api/report-views", Some(view("inventory_valuation", "Not mine", false)))).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, req("post", &admin, "/api/report-views", Some(json!({"reportId": "adjustments", "name": "Bad", "columns": ["nope"]})))).await, StatusCode::BAD_REQUEST).await;
    let seen = expect_status(test::call_service(&app, req("get", &user, "/api/report-views", None)).await, StatusCode::OK).await;
    let names: Vec<&str> = seen.as_array().unwrap().iter().map(|v| v["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["Vendors"]);
    assert_eq!(seen[0]["mine"], false);
    expect_status(test::call_service(&app, req("get", &user, &format!("/api/report-views/{v1}"), None)).await, StatusCode::NOT_FOUND).await;
    expect_status(test::call_service(&app, req("put", &user, &format!("/api/report-views/{v2}"), Some(view("vendor_accuracy", "Taken", true)))).await, StatusCode::BAD_REQUEST).await;
    let ran = expect_status(test::call_service(&app, req("get", &admin, &format!("/api/report-views/{v1}/run"), None)).await, StatusCode::OK).await;
    assert_eq!(ran["columns"].as_array().unwrap().len(), 2);
    let values: Vec<f64> = ran["rows"].as_array().unwrap().iter().filter_map(|r| r["value"].as_f64()).collect();
    assert!(values.windows(2).all(|w| w[0] >= w[1]), "the view's sort: {values:?}");

    // Who it can go to: names, no email addresses; the user may not see the valuation
    let who = expect_status(test::call_service(&app, req("get", &user, "/api/report-schedules/recipients?reportId=inventory_valuation", None)).await, StatusCode::OK).await;
    let jb = who.as_array().unwrap().iter().find(|r| r["id"] == 2).unwrap();
    assert_eq!((jb["allowed"].as_bool(), jb["hasEmail"].as_bool()), (Some(false), Some(true)));
    assert!(!who.to_string().contains("example.test"), "no email addresses: {who}");

    // A weekly schedule of the valuation view to both: the user may not see it, so is skipped
    let schedule = json!({"viewId": v1, "format": "XLSX", "frequency": "WEEKLY", "weekday": 1, "runTime": "07:00", "recipients": [1, 2]});
    expect_status(test::call_service(&app, req("post", &admin, "/api/report-schedules", Some(json!({"viewId": v1, "frequency": "HOURLY", "recipients": [1]})))).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, req("post", &admin, "/api/report-schedules", Some(json!({"viewId": v1, "frequency": "DAILY", "recipients": [999]})))).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, req("post", &admin, "/api/report-schedules", Some(json!({"viewId": v1, "frequency": "DAILY", "runTime": "7am", "recipients": [1]})))).await, StatusCode::BAD_REQUEST).await;
    let s = expect_status(test::call_service(&app, req("post", &admin, "/api/report-schedules", Some(schedule))).await, StatusCode::CREATED).await["id"].as_i64().unwrap();
    let listed = expect_status(test::call_service(&app, req("get", &admin, "/api/report-schedules", None)).await, StatusCode::OK).await;
    let next = listed[0]["nextRunAt"].as_str().unwrap().to_string();
    assert!(next > Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(), "{next}");
    assert_eq!(listed[0]["timeZone"], "America/Los_Angeles");
    expect_status(test::call_service(&app, req("get", &user, &format!("/api/report-schedules/{s}/runs"), None)).await, StatusCode::NOT_FOUND).await;
    expect_status(test::call_service(&app, req("get", &user, "/api/report-schedules?all=true", None)).await, StatusCode::FORBIDDEN).await;

    let run = expect_status(test::call_service(&app, req("post", &admin, &format!("/api/report-schedules/{s}/send"), None)).await, StatusCode::OK).await;
    assert_eq!((run["status"].as_str(), run["sentTo"].as_str(), run["skipped"].as_str()), (Some("PARTIAL"), Some("[1]"), Some("[2]")), "{run}");
    {
        let got = mail.lock().unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, vec!["admin@example.test".to_string()]);
        assert!(got[0].1.contains("Subject: Report: Stock value") && got[0].1.contains("inventory-valuation.xlsx"), "{}", got[0].1);
    }

    // Too big to attach: a one-time download for the recipients who got it
    exec(&state, "UPDATE settings SET value = '0' WHERE warehouse_id = 0 AND name = 'report_attachment_max_mb'").await;
    state.reload_settings().await.unwrap();
    expect_status(test::call_service(&app, req("post", &admin, &format!("/api/report-schedules/{s}/send"), None)).await, StatusCode::OK).await;
    let token = text(&state, "SELECT token FROM report_downloads").await;
    let body = mail.lock().unwrap()[1].1.replace("=\n", "");
    assert!(body.contains(&format!("/reports/downloads/{token}")), "{body}");
    expect_status(test::call_service(&app, req("get", &user, &format!("/api/report-downloads/{token}"), None)).await, StatusCode::NOT_FOUND).await;
    let file = test::call_service(&app, req("get", &admin, &format!("/api/report-downloads/{token}"), None)).await;
    assert_eq!(file.status(), StatusCode::OK);
    assert_eq!(&test::read_body(file).await[..2], b"PK");
    expect_status(test::call_service(&app, req("get", &admin, &format!("/api/report-downloads/{token}"), None)).await, StatusCode::CONFLICT).await;

    // Due: run once by the loop, and moved on to the next Monday
    exec(&state, &format!("UPDATE report_schedules SET next_run_at = '2020-01-01 00:00:00' WHERE id = {s}")).await;
    assert_eq!(crate::reports::schedules::run_due(&state).await.unwrap(), 1);
    assert_eq!(crate::reports::schedules::run_due(&state).await.unwrap(), 0, "claimed: not sent twice");
    let runs = expect_status(test::call_service(&app, req("get", &admin, &format!("/api/report-schedules/{s}/runs"), None)).await, StatusCode::OK).await;
    assert_eq!(runs.as_array().unwrap().len(), 3);
    // A failed run is retried once
    exec(&state, "UPDATE users SET active = false WHERE id = 1").await;
    assert_eq!(crate::reports::schedules::run_schedule(&state, s, 1).await.unwrap().status, "FAILED");
    assert!(!text(&state, &format!("SELECT COALESCE(retry_at, '') FROM report_schedules WHERE id = {s}")).await.is_empty());
    exec(&state, &format!("UPDATE report_schedules SET retry_at = '2020-01-01 00:00:00' WHERE id = {s}")).await;
    assert_eq!(crate::reports::schedules::run_due(&state).await.unwrap(), 1);
    assert_eq!(text(&state, &format!("SELECT COALESCE(retry_at, 'none') FROM report_schedules WHERE id = {s}")).await, "none", "the second failure isn't retried");
    exec(&state, "UPDATE users SET active = true WHERE id = 1").await;

    // Deleting the view stops its schedule
    expect_status(test::call_service(&app, req("delete", &user, &format!("/api/report-views/{v1}"), None)).await, StatusCode::BAD_REQUEST).await;
    let r = test::call_service(&app, req("delete", &admin, &format!("/api/report-views/{v1}"), None)).await;
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    assert_eq!(text(&state, &format!("SELECT CAST(active AS TEXT) FROM report_schedules WHERE id = {s}")).await, "0");
}

#[actix_web::test]
async fn schedules_fall_on_the_warehouse_wall_clock() {
    let state = test_state().await;
    let next = |freq: &str, wd: Option<i64>, md: Option<i64>, after| crate::reports::schedules::next_run(&state, 0, freq, wd, md, "07:00", after).unwrap();
    // Thursday 24 December 2026, 16:00 UTC = 08:00 in Los Angeles
    let now = Utc.with_ymd_and_hms(2026, 12, 24, 16, 0, 0).unwrap();
    assert_eq!(next("DAILY", None, None, now), Utc.with_ymd_and_hms(2026, 12, 25, 15, 0, 0).unwrap());
    assert_eq!(next("WEEKLY", Some(1), None, now), Utc.with_ymd_and_hms(2026, 12, 28, 15, 0, 0).unwrap());
    assert_eq!(next("MONTHLY", None, Some(1), now), Utc.with_ymd_and_hms(2027, 1, 1, 15, 0, 0).unwrap());
    // Summer time: 07:00 is 14:00 UTC
    assert_eq!(next("MONTHLY", None, Some(1), Utc.with_ymd_and_hms(2027, 6, 15, 0, 0, 0).unwrap()), Utc.with_ymd_and_hms(2027, 7, 1, 14, 0, 0).unwrap());
}
