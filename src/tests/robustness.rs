//! Robustness (Phase 5): bad input is a 400 (T29), settings reload (T31) and the web app's
//! client-side routes survive a page refresh (T32). T30 is unit-tested in `config.rs`.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::json;

use super::harness::*;

// ---------------------------------------------------------------- T29: bad input is a 400

#[actix_web::test]
async fn bad_query_parameters_are_a_400_with_the_error_body() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let worker = login_user(&app).await;

    let cases = [
        ("/api/exceptions?warehouseId=abc", &admin),
        ("/api/exceptions?pageSize=lots", &admin),
        ("/api/exceptions?pageNumber=1.5", &admin),
        ("/api/inventory?warehouseId=abc", &admin),
        ("/api/maintenance?warehouseId=abc", &admin),
        ("/api/schedules?startDate=yesterday", &admin),
        ("/api/schedules?warehouseId=x", &admin),
        ("/api/workers/timeclocks?startWeek=2024-13-01", &admin),
        ("/api/mobile/worker/timecard?startDate=05/02/2024", &worker),
        ("/api/mobile/worker/timecard?startDate=2024-02-11&endDate=2024-02-05", &worker),
        ("/api/mobile/worker/shifts?daysMax=abc", &worker),
        ("/api/mobile/worker/shifts?daysMax=100000", &worker),
    ];
    for (uri, token) in cases {
        let req = test::TestRequest::get().uri(uri).insert_header(bearer(token)).to_request();
        let body = expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await;
        assert_eq!(body["code"], "BAD_REQUEST", "{uri}: {body}");
    }
}

#[actix_web::test]
async fn bad_path_segments_and_json_bodies_are_a_400_with_a_json_error() {
    // The messages quote the bad input, so they must be JSON-escaped.
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let req = test::TestRequest::get().uri("/api/loads/not-a-number/pallets").insert_header(bearer(&admin)).to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await;
    assert_eq!(body["code"], "BAD_REQUEST", "{body}");

    let req = test::TestRequest::post()
        .uri("/api/login")
        .insert_header(("content-type", "application/json"))
        .set_payload("{\"username\": ")
        .to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await;
    assert_eq!(body["code"], "BAD_REQUEST", "{body}");

    let req = test::TestRequest::post().uri("/api/login").set_json(json!({ "username": 42 })).to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await;
    assert_eq!(body["code"], "BAD_REQUEST", "{body}");
}

#[actix_web::test]
async fn valid_query_parameters_still_work() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    for uri in [
        "/api/exceptions?warehouseId=1&pageSize=10&pageNumber=0",
        "/api/inventory?warehouseId=1",
        "/api/maintenance?warehouseId=1",
        "/api/schedules?warehouseId=1&startDate=2024-02-05&endDate=2024-02-11",
        "/api/workers/timeclocks?startWeek=2024-02-05",
    ] {
        let req = test::TestRequest::get().uri(uri).insert_header(bearer(&admin)).to_request();
        expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    }
}

// ---------------------------------------------------------------- T31: settings reload

#[actix_web::test]
async fn an_admin_can_reload_settings_without_a_restart() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let worker = login_user(&app).await;
    let early_min = || async {
        let req = test::TestRequest::get().uri("/api/mobile/worker").insert_header(bearer(&worker)).to_request();
        expect_status(test::call_service(&app, req).await, StatusCode::OK).await["allowedEarlyClockInMin"].clone()
    };
    assert_eq!(early_min().await, json!(10));

    sqlx::query("UPDATE settings SET value = '25' WHERE warehouse_id = 0 AND name = 'max_early_clock_in_min'")
        .execute(&state.pool)
        .await
        .unwrap();
    assert_eq!(early_min().await, json!(10), "cached until reloaded");

    let req = test::TestRequest::post().uri("/api/settings/reload").insert_header(bearer(&worker)).to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::FORBIDDEN);

    let req = test::TestRequest::post().uri("/api/settings/reload").insert_header(bearer(&admin)).to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert!(body["settings"].as_i64().unwrap() > 0, "{body}");
    assert_eq!(early_min().await, json!(25));
}

#[actix_web::test]
async fn every_clone_of_the_state_sees_reloaded_settings() {
    let state = test_state().await;
    let rules_engine_copy = state.clone();
    sqlx::query("UPDATE settings SET value = '3' WHERE warehouse_id = 0 AND name = 'best_by_date_warning_days'")
        .execute(&state.pool)
        .await
        .unwrap();

    rules_engine_copy.reload_settings().await.unwrap();

    assert_eq!(state.get_setting_as_i64_or_default(1, "best_by_date_warning_days", 7), 3);
}

// ---------------------------------------------------------------- T32: client-side routes

#[actix_web::test]
async fn client_routes_serve_index_html_and_everything_else_is_a_404() {
    let mut state = test_state().await;
    let dir = std::env::temp_dir().join(format!("open-wms-client-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("index.html"), "<html>open-wms</html>").unwrap();
    std::fs::write(dir.join("assets/app.js"), "console.log('app')").unwrap();
    state.config.client_path = dir.to_string_lossy().to_string();
    let app = test_app(&state).await;

    let get = |uri: &'static str| {
        let app = &app;
        async move {
            let resp = test::call_service(app, test::TestRequest::get().uri(uri).to_request()).await;
            let status = resp.status();
            (status, String::from_utf8_lossy(&test::read_body(resp).await).to_string())
        }
    };

    for uri in ["/", "/inventory", "/warehouses/1/storage", "/login"] {
        assert_eq!(get(uri).await, (StatusCode::OK, "<html>open-wms</html>".to_string()), "{uri}");
    }
    assert_eq!(get("/assets/app.js").await, (StatusCode::OK, "console.log('app')".to_string()));
    assert_eq!(get("/assets/missing.js").await.0, StatusCode::NOT_FOUND);
    assert_eq!(get("/api/no-such-endpoint").await.0, StatusCode::NOT_FOUND);
    assert_eq!(get("/assets/../../secret").await.0, StatusCode::NOT_FOUND);

    std::fs::remove_dir_all(dir).ok();
}
