//! User administration (Admin → Users): adding users, editing them, disabling and enabling,
//! setting a new password and lifting a lockout.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;

async fn call<S, B>(app: &S, req: test::TestRequest, token: &str, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    expect_status(test::call_service(app, req.insert_header(bearer(token)).to_request()).await, expected).await
}

async fn password_login<S, B>(app: &S, username: &str, password: &str) -> StatusCode
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let req = test::TestRequest::post().uri("/api/login").set_json(json!({"username": username, "password": password})).to_request();
    test::call_service(app, req).await.status()
}

fn new_user(username: &str, email: &str) -> Value {
    json!({"username": username, "firstName": "Pat", "lastName": "Lee", "emailAddress": email, "role": "Picker", "password": "first-password"})
}

#[actix_web::test]
async fn admins_add_users_who_can_then_log_in() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let created = call(&app, test::TestRequest::post().uri("/api/users").set_json(new_user("plee", "pat.lee@example.com")), &admin, StatusCode::OK).await;
    let id = created["id"].as_i64().unwrap();
    assert_eq!(password_login(&app, "plee", "first-password").await, StatusCode::OK);

    let users = call(&app, test::TestRequest::get().uri("/api/users"), &admin, StatusCode::OK).await;
    let pat = users.as_array().unwrap().iter().find(|u| u["id"] == id).unwrap();
    assert_eq!(pat["role"], "picker");
    assert_eq!(pat["active"], true);
    assert_eq!(pat["locked"], false);
    assert!(pat["lastLoginAt"].is_string(), "{pat}");
    assert!(pat.get("password").is_none());

    // Taken username (any case) or email, a short password, an unknown role.
    call(&app, test::TestRequest::post().uri("/api/users").set_json(new_user("PLEE", "other@example.com")), &admin, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::post().uri("/api/users").set_json(new_user("pat2", "PAT.LEE@example.com")), &admin, StatusCode::CONFLICT).await;
    let mut short = new_user("pat3", "pat3@example.com");
    short["password"] = json!("short");
    call(&app, test::TestRequest::post().uri("/api/users").set_json(short), &admin, StatusCode::BAD_REQUEST).await;
    let mut root = new_user("pat4", "pat4@example.com");
    root["role"] = json!("root");
    call(&app, test::TestRequest::post().uri("/api/users").set_json(root), &admin, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn admins_edit_a_users_name_and_email() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let body = json!({"firstName": "Jack", "lastName": "Blacker", "emailAddress": "jb@example.com"});
    call(&app, test::TestRequest::put().uri("/api/users/2").set_json(body), &admin, StatusCode::OK).await;
    let (last, email): (String, String) =
        sqlx::query_as("SELECT last_name, email_address FROM users WHERE id = 2").fetch_one(&state.pool).await.unwrap();
    assert_eq!((last.as_str(), email.as_str()), ("Blacker", "jb@example.com"));

    let bad = json!({"firstName": "Jack", "lastName": "", "emailAddress": "jb@example.com"});
    call(&app, test::TestRequest::put().uri("/api/users/2").set_json(bad), &admin, StatusCode::BAD_REQUEST).await;
    let none = json!({"firstName": "A", "lastName": "B", "emailAddress": "ab@example.com"});
    call(&app, test::TestRequest::put().uri("/api/users/999").set_json(none), &admin, StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn a_disabled_user_is_shut_out_until_enabled() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    call(&app, test::TestRequest::get().uri("/api/me"), &user, StatusCode::OK).await;

    call(&app, test::TestRequest::put().uri("/api/users/2/active").set_json(json!({"active": false})), &admin, StatusCode::OK).await;
    // The token they hold stops working, and they can't log in again (the same answer as a wrong password).
    call(&app, test::TestRequest::get().uri("/api/me"), &user, StatusCode::UNAUTHORIZED).await;
    assert_eq!(password_login(&app, USER_USERNAME, TEST_PASSWORD).await, StatusCode::BAD_REQUEST);
    let users = call(&app, test::TestRequest::get().uri("/api/users"), &admin, StatusCode::OK).await;
    assert_eq!(users.as_array().unwrap().iter().find(|u| u["id"] == 2).unwrap()["active"], false);

    call(&app, test::TestRequest::put().uri("/api/users/2/active").set_json(json!({"active": true})), &admin, StatusCode::OK).await;
    assert_eq!(password_login(&app, USER_USERNAME, TEST_PASSWORD).await, StatusCode::OK);
}

#[actix_web::test]
async fn api_keys_stop_working_when_their_creator_is_disabled() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    // A second admin creates a key, then is disabled.
    let mut second = new_user("admin2", "admin2@example.com");
    second["password"] = json!(TEST_PASSWORD);
    let created = call(&app, test::TestRequest::post().uri("/api/users").set_json(second), &admin, StatusCode::OK).await;
    let id = created["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/users/{id}/role")).set_json(json!({"role": "admin"})), &admin, StatusCode::OK).await;
    let admin2 = login(&app, "admin2").await;
    let key = call(&app, test::TestRequest::post().uri("/api/api-keys").set_json(json!({"name": "ERP", "role": "supervisor"})), &admin2, StatusCode::OK).await;
    let key = key["key"].as_str().unwrap().to_string();
    let with_key = || test::TestRequest::get().uri("/api/me").insert_header(("X-Api-Key", key.clone())).to_request();
    expect_status(test::call_service(&app, with_key()).await, StatusCode::OK).await;

    call(&app, test::TestRequest::put().uri(&format!("/api/users/{id}/active")).set_json(json!({"active": false})), &admin, StatusCode::OK).await;
    expect_status(test::call_service(&app, with_key()).await, StatusCode::UNAUTHORIZED).await;
}

#[actix_web::test]
async fn nobody_disables_their_own_account() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, test::TestRequest::put().uri("/api/users/1/active").set_json(json!({"active": false})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/users/999/active").set_json(json!({"active": false})), &admin, StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn admins_set_a_new_password() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, test::TestRequest::put().uri("/api/users/2/password").set_json(json!({"password": "short"})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/users/2/password").set_json(json!({"password": "reset-password"})), &admin, StatusCode::OK).await;
    assert_eq!(password_login(&app, USER_USERNAME, TEST_PASSWORD).await, StatusCode::BAD_REQUEST);
    assert_eq!(password_login(&app, USER_USERNAME, "reset-password").await, StatusCode::OK);
    let resets: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_events WHERE user_id = 2 AND type = 'PASSWORD_RESET'")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(resets, 1);
}

#[actix_web::test]
async fn admins_lift_a_lockout() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    for _ in 0..5 {
        password_login(&app, USER_USERNAME, "wrong").await;
    }
    assert_eq!(password_login(&app, USER_USERNAME, TEST_PASSWORD).await, StatusCode::TOO_MANY_REQUESTS);
    let users = call(&app, test::TestRequest::get().uri("/api/users"), &admin, StatusCode::OK).await;
    assert_eq!(users.as_array().unwrap().iter().find(|u| u["id"] == 2).unwrap()["locked"], true);

    call(&app, test::TestRequest::post().uri("/api/users/2/unlock"), &admin, StatusCode::OK).await;
    let users = call(&app, test::TestRequest::get().uri("/api/users"), &admin, StatusCode::OK).await;
    assert_eq!(users.as_array().unwrap().iter().find(|u| u["id"] == 2).unwrap()["locked"], false);
    // A fresh set of attempts: one wrong password doesn't lock them again.
    assert_eq!(password_login(&app, USER_USERNAME, "wrong").await, StatusCode::BAD_REQUEST);
    assert_eq!(password_login(&app, USER_USERNAME, TEST_PASSWORD).await, StatusCode::OK);
}

#[actix_web::test]
async fn only_user_managers_administer_users() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    call(&app, test::TestRequest::post().uri("/api/users").set_json(new_user("x", "x@example.com")), &user, StatusCode::FORBIDDEN).await;
    call(&app, test::TestRequest::put().uri("/api/users/1/active").set_json(json!({"active": false})), &user, StatusCode::FORBIDDEN).await;
    call(&app, test::TestRequest::put().uri("/api/users/1/password").set_json(json!({"password": "taken-over"})), &user, StatusCode::FORBIDDEN).await;
    call(&app, test::TestRequest::post().uri("/api/users/1/unlock"), &user, StatusCode::FORBIDDEN).await;
}
