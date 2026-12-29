//! Short-lived access tokens with rotating refresh tokens (design.md §24.1, KI-55).

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::auth::dto::TokenClaims;

async fn mobile_login<S, B>(app: &S, username: &str) -> Value
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::post()
        .uri("/api/login")
        .insert_header(("X-Device-Id", "dev-1"))
        .set_json(json!({ "username": username, "password": TEST_PASSWORD }))
        .to_request();
    expect_status(test::call_service(app, req).await, StatusCode::OK).await
}

async fn refresh<S, B>(app: &S, token: &str) -> (StatusCode, Value)
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::post().uri("/api/auth/refresh").set_json(json!({ "refreshToken": token })).to_request();
    let resp = test::call_service(app, req).await;
    let status = resp.status();
    let body = test::read_body(resp).await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn sign(claims: &TokenClaims) -> String {
    jsonwebtoken::encode(&jsonwebtoken::Header::default(), claims, &jsonwebtoken::EncodingKey::from_secret(TEST_JWT_SECRET.as_bytes()).unwrap()).unwrap()
}

#[actix_web::test]
async fn refresh_rotates_and_a_reused_token_ends_the_sign_in() {
    let state = test_state().await;
    let app = test_app(&state).await;

    let login = mobile_login(&app, USER_USERNAME).await;
    let first = login["refreshToken"].as_str().expect("a handheld gets its refresh token in the body").to_string();
    assert!(first.starts_with("default~"));
    assert_eq!(login["expiresIn"], 300);

    // Rotation: a new pair, and the old refresh token is spent.
    let (status, body) = refresh(&app, &first).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let second = body["refreshToken"].as_str().unwrap().to_string();
    assert_ne!(second, first);
    let access = body["token"].as_str().unwrap().to_string();
    let req = test::TestRequest::get().uri("/api/me").insert_header(bearer(&access)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;

    // Within the grace period (two tabs racing) the old token is just refused.
    assert_eq!(refresh(&app, &first).await.0, StatusCode::UNAUTHORIZED);
    let (status, body) = refresh(&app, &second).await;
    assert_eq!(status, StatusCode::OK, "the race left the sign-in alive: {body}");
    let third = body["refreshToken"].as_str().unwrap().to_string();

    // Later, the old token is a copy: the whole sign-in ends.
    sqlx::query("UPDATE refresh_tokens SET revoked_at = datetime(revoked_at, '-5 minutes') WHERE revoked_reason = 'ROTATED'")
        .execute(&state.pool)
        .await
        .unwrap();
    assert_eq!(refresh(&app, &first).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(refresh(&app, &third).await.0, StatusCode::UNAUTHORIZED, "the newest token of the family is revoked too");
    let reused: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM refresh_tokens WHERE revoked_reason = 'REUSED'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(reused, 1);

    // Unknown, empty and other tenants' tokens are refused.
    assert_eq!(refresh(&app, "default~nope").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(refresh(&app, "").await.0, StatusCode::UNAUTHORIZED);
    let other = format!("acme~{}", third.split_once('~').unwrap().1);
    assert_eq!(refresh(&app, &other).await.0, StatusCode::UNAUTHORIZED);
}

#[actix_web::test]
async fn the_web_app_refreshes_with_its_cookie() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let req = test::TestRequest::post().uri("/api/login").set_json(json!({ "username": ADMIN_USERNAME, "password": TEST_PASSWORD })).to_request();
    let resp = test::call_service(&app, req).await;
    let cookie = resp.response().cookies().find(|c| c.name() == "refresh_token").unwrap().into_owned();
    let body: Value = test::read_body_json(resp).await;
    assert!(body.get("refreshToken").is_none(), "the web app's refresh token stays out of JavaScript's reach");

    let req = test::TestRequest::post().uri("/api/auth/refresh").cookie(cookie.clone()).to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let next = resp.response().cookies().find(|c| c.name() == "refresh_token").unwrap().into_owned();
    assert_ne!(next.value(), cookie.value());
    let access = resp.response().cookies().find(|c| c.name() == "token").unwrap().into_owned();

    // Logging out ends the sign-in: its refresh token no longer works.
    let req = test::TestRequest::get().uri("/api/logout").cookie(access).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let req = test::TestRequest::post().uri("/api/auth/refresh").cookie(next).to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::UNAUTHORIZED);
}

#[actix_web::test]
async fn expired_and_old_tokens_are_refused() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let now = chrono::Utc::now().timestamp() as usize;
    let claims = |typ: &str, iat: usize, exp: usize| TokenClaims {
        sub: "1".into(), iat, exp, role: "admin".into(), tenant_id: "default".into(), typ: typ.into(), sid: "x".into(),
    };
    for (what, token) in [
        ("expired", sign(&claims("access", now - 600, now - 300))),
        ("long-lived token from before refresh tokens", sign(&claims("", now, now + 3600))),
    ] {
        let req = test::TestRequest::get().uri("/api/me").insert_header(bearer(&token)).to_request();
        assert_eq!(test::call_service(&app, req).await.status(), StatusCode::UNAUTHORIZED, "{what}");
    }
    let req = test::TestRequest::get().uri("/api/me").insert_header(bearer(&sign(&claims("access", now, now + 300)))).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
}

#[actix_web::test]
async fn access_changes_end_sessions() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let live = |n: &str| sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM refresh_tokens WHERE user_id = 2 AND revoked_at IS NULL AND {n}")));

    // A role change
    let token = mobile_login(&app, USER_USERNAME).await["refreshToken"].as_str().unwrap().to_string();
    let req = test::TestRequest::put().uri("/api/users/2/role").insert_header(bearer(&admin)).set_json(json!({"role": "picker"})).to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert!(body["message"].as_str().unwrap().contains("within 5 minutes"), "{body}");
    assert_eq!(refresh(&app, &token).await.0, StatusCode::UNAUTHORIZED);

    // An admin setting a new password
    let token = mobile_login(&app, USER_USERNAME).await["refreshToken"].as_str().unwrap().to_string();
    let req = test::TestRequest::put().uri("/api/users/2/password").insert_header(bearer(&admin)).set_json(json!({"password": TEST_PASSWORD})).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(refresh(&app, &token).await.0, StatusCode::UNAUTHORIZED);

    // Log out everywhere: the user may do it for themselves, but not for someone else.
    let login = mobile_login(&app, USER_USERNAME).await;
    let (own, token) = (login["token"].as_str().unwrap().to_string(), login["refreshToken"].as_str().unwrap().to_string());
    let req = test::TestRequest::post().uri("/api/users/1/logout-everywhere").insert_header(bearer(&own)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::FORBIDDEN).await;
    let req = test::TestRequest::post().uri("/api/users/2/logout-everywhere").insert_header(bearer(&own)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(live("1 = 1").fetch_one(&state.pool).await.unwrap(), 0);
    assert_eq!(refresh(&app, &token).await.0, StatusCode::UNAUTHORIZED);

    // Deactivation
    let token = mobile_login(&app, USER_USERNAME).await["refreshToken"].as_str().unwrap().to_string();
    let req = test::TestRequest::put().uri("/api/users/2/active").insert_header(bearer(&admin)).set_json(json!({"active": false})).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(refresh(&app, &token).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(live("revoked_reason IS NULL").fetch_one(&state.pool).await.unwrap(), 0);
}
