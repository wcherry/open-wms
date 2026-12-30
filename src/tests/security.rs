//! Security hardening: CORS (T17), login cookie and token (T18), login errors (T19),
//! role checks (T20) and badge-PIN protection (T21).

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::{header, StatusCode};
use actix_web::{test, web, App};
use serde_json::{json, Value};
use sqlx::SqlitePool;

use super::harness::*;
use crate::auth::dto::TokenClaims;

const WORKER_BADGE: &str = "00000000-0000-4000-8000-000000000002";
const DEMO_PIN: &str = "1234";
const DEMO_DEVICE: &str = "1111-2222-3333-4444";
/// User 6 (hware) has the role `user` but no worker record.
const NON_WORKER: &str = "hware";

async fn post_json<S, B>(app: &S, uri: &str, body: Value) -> ServiceResponse<B>
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    test::call_service(app, test::TestRequest::post().uri(uri).set_json(body).to_request()).await
}

async fn pin_login<S, B>(app: &S, pin: &str, device: &str) -> ServiceResponse<B>
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    post_json(app, "/api/pin/login", json!({ "badgeCode": WORKER_BADGE, "badgePin": pin, "deviceId": device })).await
}

async fn password_login<S, B>(app: &S, username: &str, password: &str) -> ServiceResponse<B>
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    post_json(app, "/api/login", json!({ "username": username, "password": password })).await
}

async fn event_types(pool: &SqlitePool, user_id: i64) -> Vec<String> {
    sqlx::query_scalar("SELECT type FROM auth_events WHERE user_id = ? ORDER BY id")
        .bind(user_id)
        .fetch_all(pool)
        .await
        .unwrap()
}

// ---------------------------------------------------------------- T17: CORS

macro_rules! cors_app {
    ($state:expr) => {
        test::init_service(
            App::new()
                .app_data(web::Data::new($state.clone()))
                .wrap(crate::build_cors(&$state.config.allowed_origins))
                .configure(crate::configure_app),
        )
        .await
    };
}

#[actix_web::test]
async fn cors_allows_a_listed_origin() {
    let state = test_state().await;
    let app = cors_app!(state);

    let req = test::TestRequest::get()
        .uri("/api/warehouses")
        .insert_header((header::ORIGIN, "https://allowed.example"))
        .to_request();
    let resp = test::call_service(&app, req).await;

    // 401 because there's no token, but the browser may read the response.
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(resp.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).unwrap(), "https://allowed.example");
    assert_eq!(resp.headers().get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS).unwrap(), "true");
}

#[actix_web::test]
async fn cors_rejects_an_unlisted_origin() {
    let state = test_state().await;
    let app = cors_app!(state);

    let req = test::TestRequest::post()
        .uri("/api/login")
        .insert_header((header::ORIGIN, "https://evil.example"))
        .set_json(json!({ "username": ADMIN_USERNAME, "password": TEST_PASSWORD }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(resp.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    assert!(resp.headers().get(header::SET_COOKIE).is_none(), "an unlisted origin must not get a session");
}

#[actix_web::test]
async fn cors_rejects_a_preflight_from_an_unlisted_origin() {
    let state = test_state().await;
    let app = cors_app!(state);

    let req = test::TestRequest::default()
        .method(actix_web::http::Method::OPTIONS)
        .uri("/api/warehouses")
        .insert_header((header::ORIGIN, "https://evil.example"))
        .insert_header((header::ACCESS_CONTROL_REQUEST_METHOD, "GET"))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert!(resp.status().is_client_error(), "status {}", resp.status());
    assert!(resp.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
}

#[actix_web::test]
async fn cors_allows_the_apps_own_origin() {
    let state = test_state().await;
    let app = cors_app!(state);

    // Browsers send Origin on same-origin POSTs, such as the web app's own login.
    let req = test::TestRequest::post()
        .uri("/api/login")
        .insert_header((header::HOST, "wms.internal:8080"))
        .insert_header((header::ORIGIN, "http://wms.internal:8080"))
        .set_json(json!({ "username": ADMIN_USERNAME, "password": TEST_PASSWORD }))
        .to_request();
    let resp = test::call_service(&app, req).await;

    assert_eq!(resp.status(), StatusCode::OK);
}

// ---------------------------------------------------------------- T18: cookie and token

#[actix_web::test]
async fn login_cookie_is_http_only_secure_and_same_site() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let resp = password_login(&app, ADMIN_USERNAME, TEST_PASSWORD).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let cookie = resp.response().cookies().find(|c| c.name() == "token").expect("token cookie");

    assert_eq!(cookie.http_only(), Some(true));
    assert_eq!(cookie.secure(), Some(true));
    assert_eq!(cookie.same_site(), Some(actix_web::cookie::SameSite::Lax));
    assert_eq!(cookie.path(), Some("/"));
    // The access cookie lasts as long as a web session (refresh_web_hours, 12), so an expired
    // token still names the tenant when the app refreshes.
    assert_eq!(cookie.max_age(), Some(actix_web::cookie::time::Duration::hours(12)));
    // The refresh token is an HttpOnly cookie sent only to /api/auth, and not in the body.
    let refresh = resp.response().cookies().find(|c| c.name() == "refresh_token").expect("refresh cookie");
    assert_eq!((refresh.http_only(), refresh.secure(), refresh.path()), (Some(true), Some(true), Some("/api/auth")));
}

#[actix_web::test]
async fn login_token_expires_after_access_token_minutes() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let token = login_admin(&app).await;
    let mut validation = jsonwebtoken::Validation::default();
    validation.validate_exp = false;
    let claims = jsonwebtoken::decode::<TokenClaims>(
        &token,
        &jsonwebtoken::DecodingKey::from_secret(TEST_JWT_SECRET.as_bytes()).unwrap(),
        &validation,
    )
    .unwrap()
    .claims;

    // access_token_minutes defaults to 5.
    assert_eq!(claims.exp - claims.iat, 5 * 60);
    assert_eq!(claims.typ, "access");
}

#[actix_web::test]
async fn logout_clears_the_cookie_with_the_same_attributes() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let token = login_admin(&app).await;

    let req = test::TestRequest::get().uri("/api/logout").insert_header(bearer(&token)).to_request();
    let resp = test::call_service(&app, req).await;

    let cookie = resp.response().cookies().find(|c| c.name() == "token").expect("token cookie");
    assert_eq!(cookie.value(), "");
    assert_eq!(cookie.max_age(), Some(actix_web::cookie::time::Duration::ZERO));
    assert_eq!(cookie.http_only(), Some(true));
}

#[actix_web::test]
async fn malformed_authorization_headers_are_rejected_without_crashing() {
    let state = test_state().await;
    let app = test_app(&state).await;

    for value in ["", "Bear", "Bearer", "Bearer ", "Basic dXNlcjpwYXNz", "Bearer not-a-jwt"] {
        let req = test::TestRequest::get()
            .uri("/api/warehouses")
            .insert_header((header::AUTHORIZATION, value))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "header {value:?}");
    }

    let req = test::TestRequest::get()
        .uri("/api/warehouses")
        .insert_header((header::AUTHORIZATION, header::HeaderValue::from_bytes(b"Bearer \xff\xfe").unwrap()))
        .to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::UNAUTHORIZED);
}

#[actix_web::test]
async fn bearer_scheme_is_case_insensitive() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let token = login_admin(&app).await;

    let req = test::TestRequest::get()
        .uri("/api/warehouses")
        .insert_header((header::AUTHORIZATION, format!("bearer {token}")))
        .to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::OK);
}

// ---------------------------------------------------------------- T19: login errors

#[actix_web::test]
async fn unknown_user_and_wrong_password_get_the_same_answer() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let unknown = expect_status(password_login(&app, "nobody", "whatever").await, StatusCode::BAD_REQUEST).await;
    let wrong = expect_status(password_login(&app, ADMIN_USERNAME, "wrong").await, StatusCode::BAD_REQUEST).await;

    assert_eq!(unknown, wrong);
    assert_eq!(wrong, json!({ "status": "fail", "message": "Invalid username or password", "code": "BAD_REQUEST" }));
}

#[actix_web::test]
async fn users_without_a_usable_password_are_rejected_without_crashing() {
    let state = test_state().await;
    // users.password is NOT NULL, so test an empty value and one that isn't an Argon2 hash.
    sqlx::query("UPDATE users SET password = '' WHERE username = 'jblack'").execute(&state.pool).await.unwrap();
    sqlx::query("UPDATE users SET password = 'not-a-hash' WHERE username = 'tjones'").execute(&state.pool).await.unwrap();
    let app = test_app(&state).await;

    for username in ["jblack", "tjones"] {
        let body = expect_status(password_login(&app, username, TEST_PASSWORD).await, StatusCode::BAD_REQUEST).await;
        assert_eq!(body["message"], "Invalid username or password", "{username}");
    }
    // The server is still up.
    login_admin(&app).await;
}

// ---------------------------------------------------------------- T20: role checks

#[actix_web::test]
async fn register_requires_an_admin() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let new_user = json!({ "username": "newbie", "email": "newbie@dev.null", "firstName": "New", "lastName": "Bie", "password": "secret-pass" });

    let user = login_user(&app).await;
    let req = test::TestRequest::post().uri("/api/register").insert_header(bearer(&user)).set_json(&new_user).to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::FORBIDDEN);

    let admin = login_admin(&app).await;
    let req = test::TestRequest::post().uri("/api/register").insert_header(bearer(&admin)).set_json(&new_user).to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::OK);
}

#[actix_web::test]
async fn admin_only_endpoints_return_403_not_401_for_other_users() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::get().uri("/api/users").insert_header(bearer(&user)).to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::FORBIDDEN);
}

#[actix_web::test]
async fn floor_work_is_forbidden_for_users_who_are_not_workers() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let office = login(&app, NON_WORKER).await;

    let requests = [
        test::TestRequest::put().uri("/api/loads/1/receive/1"),
        test::TestRequest::put().uri("/api/loads/1/scan/ANY-CODE"),
        test::TestRequest::post().uri("/api/maintenance").set_json(json!({
            "warehouseId": 1, "issueType": "EQUIPMENT", "description": "x", "status": "OPEN", "priority": "LOW"
        })),
    ];
    for req in requests {
        let req = req.insert_header(bearer(&office)).to_request();
        let path = req.path().to_string();
        assert_eq!(test::call_service(&app, req).await.status(), StatusCode::FORBIDDEN, "{path}");
    }
}

#[actix_web::test]
async fn workers_pass_the_floor_work_role_check() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let worker = login_user(&app).await;

    // Scanning an unknown code fails, but not with 403.
    let req = test::TestRequest::put().uri("/api/loads/1/scan/NO-SUCH-CODE").insert_header(bearer(&worker)).to_request();
    let status = test::call_service(&app, req).await.status();
    assert_ne!(status, StatusCode::FORBIDDEN);
    assert_ne!(status, StatusCode::UNAUTHORIZED);
}

#[actix_web::test]
async fn assigning_and_resolving_maintenance_issues_require_an_admin() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let worker = login_user(&app).await;

    let requests = [
        test::TestRequest::put().uri("/api/maintenance/1/assign").set_json(json!({ "assignee": 2 })),
        test::TestRequest::put().uri("/api/maintenance/1/resolve").set_json(json!({ "resolver": 2, "note": "done" })),
    ];
    for req in requests {
        let req = req.insert_header(bearer(&worker)).to_request();
        let path = req.path().to_string();
        assert_eq!(test::call_service(&app, req).await.status(), StatusCode::FORBIDDEN, "{path}");
    }
}

// ---------------------------------------------------------------- T21: badge PIN protection

#[actix_web::test]
async fn badge_pins_are_stored_hashed_and_not_exposed() {
    let state = test_state().await;
    let pins: Vec<String> = sqlx::query_scalar("SELECT badge_pin FROM user_devices").fetch_all(&state.pool).await.unwrap();
    assert!(!pins.is_empty());
    assert!(pins.iter().all(|p| p.starts_with("$argon2")), "{pins:?}");

    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let req = test::TestRequest::get().uri("/api/warehouses/1/workers").insert_header(bearer(&admin)).to_request();
    let workers = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert!(workers[0].get("badgePin").is_none(), "{}", workers[0]);
}

#[actix_web::test]
async fn badge_logins_are_recorded_in_auth_events() {
    let state = test_state().await;
    let app = test_app(&state).await;

    expect_status(pin_login(&app, "0000", DEMO_DEVICE).await, StatusCode::BAD_REQUEST).await;
    expect_status(pin_login(&app, DEMO_PIN, DEMO_DEVICE).await, StatusCode::OK).await;

    let rows: Vec<(String, bool, Option<String>)> =
        sqlx::query_as("SELECT type, mobile_sign_in, device_id FROM auth_events WHERE user_id = 2 ORDER BY id")
            .fetch_all(&state.pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            ("FAILED".to_string(), true, Some(DEMO_DEVICE.to_string())),
            ("LOGIN".to_string(), true, Some(DEMO_DEVICE.to_string())),
        ]
    );
}

#[actix_web::test]
async fn repeated_wrong_pins_lock_the_user_out() {
    let state = test_state().await;
    let app = test_app(&state).await;

    for _ in 0..5 {
        expect_status(pin_login(&app, "0000", DEMO_DEVICE).await, StatusCode::BAD_REQUEST).await;
    }
    // Even the right PIN is refused while locked out.
    expect_status(pin_login(&app, DEMO_PIN, DEMO_DEVICE).await, StatusCode::TOO_MANY_REQUESTS).await;
    // So is the user's password login.
    expect_status(password_login(&app, USER_USERNAME, TEST_PASSWORD).await, StatusCode::TOO_MANY_REQUESTS).await;

    let events = event_types(&state.pool, 2).await;
    assert_eq!(events, ["FAILED", "FAILED", "FAILED", "FAILED", "FAILED", "ACCOUNT_LOCKED"]);
}

#[actix_web::test]
async fn the_lockout_ends_after_login_lockout_min() {
    let state = test_state().await;
    let app = test_app(&state).await;
    for _ in 0..5 {
        pin_login(&app, "0000", DEMO_DEVICE).await;
    }
    // Pretend the lockout and failures happened 20 minutes ago.
    sqlx::query("UPDATE auth_events SET created_at = datetime('now', '-20 minutes')").execute(&state.pool).await.unwrap();

    expect_status(pin_login(&app, DEMO_PIN, DEMO_DEVICE).await, StatusCode::OK).await;
}

#[actix_web::test]
async fn a_successful_login_resets_the_failure_count() {
    let state = test_state().await;
    let app = test_app(&state).await;

    for _ in 0..4 {
        pin_login(&app, "0000", DEMO_DEVICE).await;
    }
    expect_status(pin_login(&app, DEMO_PIN, DEMO_DEVICE).await, StatusCode::OK).await;
    for _ in 0..4 {
        pin_login(&app, "0000", DEMO_DEVICE).await;
    }
    expect_status(pin_login(&app, DEMO_PIN, DEMO_DEVICE).await, StatusCode::OK).await;
}

#[actix_web::test]
async fn repeated_wrong_passwords_lock_the_user_out() {
    let state = test_state().await;
    let app = test_app(&state).await;

    for _ in 0..5 {
        expect_status(password_login(&app, ADMIN_USERNAME, "wrong").await, StatusCode::BAD_REQUEST).await;
    }
    expect_status(password_login(&app, ADMIN_USERNAME, TEST_PASSWORD).await, StatusCode::TOO_MANY_REQUESTS).await;
    assert_eq!(event_types(&state.pool, 1).await.last().map(String::as_str), Some("ACCOUNT_LOCKED"));
}

#[actix_web::test]
async fn a_device_with_many_failed_badge_logins_is_rate_limited() {
    let state = test_state().await;
    let app = test_app(&state).await;

    // Unknown badges: no user to lock, but the device is counted.
    for i in 0..10 {
        let body = json!({ "badgeCode": format!("unknown-badge-{i}"), "badgePin": "0000", "deviceId": "suspicious-device" });
        expect_status(post_json(&app, "/api/pin/login", body).await, StatusCode::BAD_REQUEST).await;
    }
    expect_status(pin_login(&app, DEMO_PIN, "suspicious-device").await, StatusCode::TOO_MANY_REQUESTS).await;
    // Other devices are unaffected.
    expect_status(pin_login(&app, DEMO_PIN, DEMO_DEVICE).await, StatusCode::OK).await;
}
