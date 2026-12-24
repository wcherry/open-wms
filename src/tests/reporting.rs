//! Group H step H3: the reporting API for BI tools (agent_docs/design.md §22.3, agent_docs/reporting-views.md).

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::json;

use super::harness::*;

#[actix_web::test]
async fn a_reporting_key_reads_the_views_and_nothing_else() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let new_key = |role: &str| test::TestRequest::post().uri("/api/api-keys").insert_header(bearer(&admin)).set_json(json!({"name": format!("BI {role}"), "role": role})).to_request();
    let key = expect_status(test::call_service(&app, new_key("reporting")).await, StatusCode::OK).await["key"].as_str().unwrap().to_string();
    let other = expect_status(test::call_service(&app, new_key("supervisor")).await, StatusCode::OK).await["key"].as_str().unwrap().to_string();
    let with_key = |k: &str, uri: &str| test::TestRequest::get().uri(uri).insert_header(("X-API-Key", k.to_string())).to_request();

    let meta = expect_status(test::call_service(&app, with_key(&key, "/api/reporting/$metadata")).await, StatusCode::OK).await;
    assert_eq!((meta["views"].as_array().unwrap().len(), meta["pageSize"].as_i64(), meta["kpis"].as_array().unwrap().len()), (9, Some(10_000), 13));
    let inv = expect_status(test::call_service(&app, with_key(&key, "/api/reporting/rpt_inventory?warehouseId=1")).await, StatusCode::OK).await;
    let rows = inv["rows"].as_array().unwrap();
    assert!(!rows.is_empty() && rows.iter().all(|r| r["warehouse_id"] == 1), "the demo stock in warehouse 1");
    assert!(rows.windows(2).all(|w| w[0]["lot_id"].as_i64() < w[1]["lot_id"].as_i64()), "in key order");
    assert!(inv["nextPage"].is_null());
    let later = expect_status(test::call_service(&app, with_key(&key, "/api/reporting/rpt_inventory?since=2999-01-01")).await, StatusCode::OK).await;
    assert!(later["rows"].as_array().unwrap().is_empty());
    let csv = test::call_service(&app, with_key(&key, "/api/reporting/rpt_items?format=csv")).await;
    assert_eq!(csv.status(), StatusCode::OK);
    let body = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(body.starts_with("item_id,sku,name,"), "{body}");
    for view in ["rpt_ledger", "rpt_orders", "rpt_order_lines", "rpt_shipments", "rpt_receipts", "rpt_tasks", "rpt_locations"] {
        expect_status(test::call_service(&app, with_key(&key, &format!("/api/reporting/{view}"))).await, StatusCode::OK).await;
    }
    let kpis = expect_status(test::call_service(&app, with_key(&key, "/api/reporting/kpis?grain=week")).await, StatusCode::OK).await;
    assert_eq!(kpis["grain"], "week");

    // Nothing else
    expect_status(test::call_service(&app, with_key(&key, "/api/items")).await, StatusCode::FORBIDDEN).await;
    expect_status(test::call_service(&app, with_key(&key, "/api/kpis")).await, StatusCode::FORBIDDEN).await;
    expect_status(test::call_service(&app, with_key(&key, "/api/reporting/users")).await, StatusCode::NOT_FOUND).await;
    expect_status(test::call_service(&app, with_key(&key, "/api/reporting/rpt_inventory?since=soon")).await, StatusCode::BAD_REQUEST).await;
    // Other keys may not read it; a signed-in user needs MANAGE_INTEGRATIONS
    expect_status(test::call_service(&app, with_key(&other, "/api/reporting/$metadata")).await, StatusCode::FORBIDDEN).await;
    let as_user = |t: &str| test::TestRequest::get().uri("/api/reporting/rpt_items").insert_header(bearer(t)).to_request();
    expect_status(test::call_service(&app, as_user(&user)).await, StatusCode::FORBIDDEN).await;
    expect_status(test::call_service(&app, as_user(&admin)).await, StatusCode::OK).await;
    // The role is for keys only
    let role = test::TestRequest::put().uri("/api/users/2/role").insert_header(bearer(&admin)).set_json(json!({"role": "reporting"})).to_request();
    expect_status(test::call_service(&app, role).await, StatusCode::BAD_REQUEST).await;

    // The rate limit, per key and minute
    sqlx::query("UPDATE settings SET value = '2' WHERE warehouse_id = 0 AND name = 'reporting_requests_per_minute'").execute(&state.pool).await.unwrap();
    state.reload_settings().await.unwrap();
    let fresh = expect_status(test::call_service(&app, new_key("reporting")).await, StatusCode::OK).await["key"].as_str().unwrap().to_string();
    for _ in 0..2 {
        expect_status(test::call_service(&app, with_key(&fresh, "/api/reporting/rpt_items")).await, StatusCode::OK).await;
    }
    expect_status(test::call_service(&app, with_key(&fresh, "/api/reporting/rpt_items")).await, StatusCode::TOO_MANY_REQUESTS).await;
}

/// agent_docs/reporting-views.md lists every view's columns in order, so the documented contract
/// and the views can't drift apart.
#[actix_web::test]
async fn the_reporting_views_match_their_documentation() {
    let state = test_state().await;
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/agent_docs/reporting-views.md")).unwrap();
    for view in &crate::reporting::VIEWS {
        let section = doc.split(&format!("## {}\n", view.name)).nth(1).unwrap_or_else(|| panic!("{} isn't documented", view.name));
        let section = section.split("\n## ").next().unwrap();
        let documented: Vec<&str> = section.lines().filter_map(|l| l.strip_prefix("| `")).filter_map(|l| l.split('`').next()).collect();
        let actual: Vec<String> = crate::reporting::columns(&state.pool, view.name).await.unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(documented, actual, "{}: agent_docs/reporting-views.md against the view", view.name);
        assert!(actual.iter().any(|c| c == view.key) && actual.iter().any(|c| c == view.since), "{}", view.name);
        assert_eq!(actual.iter().any(|c| c == "warehouse_id"), view.by_warehouse, "{}", view.name);
    }
}
