//! Item search for the web app's pickers (Group M, M5): `GET /api/items`.

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::Value;

use super::harness::*;

async fn search<S, B>(app: &S, token: &str, query: &str) -> Vec<Value>
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::get().uri(&format!("/api/items{query}")).insert_header(bearer(token)).to_request();
    expect_status(test::call_service(app, req).await, StatusCode::OK).await.as_array().expect("array").clone()
}

#[actix_web::test]
async fn items_are_found_by_sku_or_name_in_any_case() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let by_name = search(&app, &admin, "?search=STRAWBERR").await;
    let skus: Vec<&str> = by_name.iter().map(|i| i["sku"].as_str().unwrap()).collect();
    // With the graded return item of seed 9012.
    assert_eq!(skus, ["1000-1000-01", "1000-1000-01-B", "1000-1000-02", "1000-1000-03"]);
    assert_eq!(by_name[0]["name"], "Strawberries 10lb");
    assert!(by_name[0]["onHand"].as_i64().unwrap() > 0, "{:?}", by_name[0]);

    let by_sku = search(&app, &admin, "?search=1002").await;
    assert_eq!(by_sku.len(), 1);
    assert_eq!(by_sku[0]["name"], "Blueberries");

    // A wildcard typed by the user is a character, not a pattern.
    assert!(search(&app, &admin, "?search=%25").await.is_empty());
    assert_eq!(search(&app, &admin, "?limit=2").await.len(), 2);
}

#[actix_web::test]
async fn item_search_needs_a_login() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let req = test::TestRequest::get().uri("/api/items?search=straw").to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::UNAUTHORIZED);
}
