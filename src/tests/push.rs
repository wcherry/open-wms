//! Mobile push (design.md §24.5): a fake FCM receives the right messages, invalid tokens are
//! removed, nothing is sent without credentials, and signing out clears the token.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use actix_web::http::StatusCode;
use actix_web::{test, web, HttpRequest, HttpResponse};
use base64::Engine;
use serde_json::{json, Value};

use super::harness::*;
use super::platform::serve;
use crate::common::AppState;

/// What the fake FCM saw.
#[derive(Default)]
struct Fcm {
    token_requests: usize,
    /// (bearer, message) per send
    sent: Vec<(String, Value)>,
}

/// A service account key made for this run (never a real one).
fn test_key_pem() -> String {
    use aws_lc_rs::encoding::AsDer;
    let key = aws_lc_rs::rsa::KeyPair::generate(aws_lc_rs::rsa::KeySize::Rsa2048).unwrap();
    let der: aws_lc_rs::encoding::Pkcs8V1Der = key.as_der().unwrap();
    let b64 = base64::engine::general_purpose::STANDARD.encode(der.as_ref());
    let lines: Vec<String> = b64.as_bytes().chunks(64).map(|c| String::from_utf8(c.to_vec()).unwrap()).collect();
    format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", lines.join("\n"))
}

/// A fake FCM: `/token` grants an access token, `messages:send` accepts any token but
/// `gone-token` (404 UNREGISTERED) and `flaky-token` (503).
fn fake_fcm() -> (String, Arc<Mutex<Fcm>>) {
    let seen = Arc::new(Mutex::new(Fcm::default()));
    let s = seen.clone();
    let base = serve(move |cfg: &mut web::ServiceConfig| {
        let s1 = s.clone();
        let s2 = s.clone();
        cfg.route("/token", web::post().to(move |body: String| {
            let s = s1.clone();
            async move {
                assert!(body.contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer"), "token request: {body}");
                assert!(body.contains("&assertion=ey"), "a signed JWT assertion: {body}");
                s.lock().unwrap().token_requests += 1;
                HttpResponse::Ok().json(json!({ "access_token": "fcm-access", "expires_in": 3600, "token_type": "Bearer" }))
            }
        }));
        cfg.route("/v1/projects/demo-project/messages:send", web::post().to(move |req: HttpRequest, body: web::Json<Value>| {
            let s = s2.clone();
            async move {
                let bearer = req.headers().get("Authorization").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                let token = body["message"]["token"].as_str().unwrap_or_default().to_string();
                s.lock().unwrap().sent.push((bearer, body.into_inner()));
                match token.as_str() {
                    "gone-token" => HttpResponse::NotFound().json(json!({ "error": { "code": 404, "status": "NOT_FOUND", "details": [{ "errorCode": "UNREGISTERED" }] } })),
                    "flaky-token" => HttpResponse::ServiceUnavailable().finish(),
                    _ => HttpResponse::Ok().json(json!({ "name": "projects/demo-project/messages/1" })),
                }
            }
        }));
    });
    (base, seen)
}

fn with_push(state: &mut AppState, base: &str) {
    let account = json!({
        "type": "service_account", "project_id": "demo-project", "client_email": "push@demo-project.iam.gserviceaccount.com",
        "private_key": test_key_pem(), "token_uri": format!("{base}/token"),
    });
    let config = crate::push::PushConfig::from_service_account(&account.to_string(), base).expect("a usable service account");
    state.config.push = Some(config);
}

async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

/// Waits (up to 5 s) for the background sends to settle.
async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..100 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("timed out waiting for {what}");
}

async fn register<S, B>(app: &S, token: &str, device: &str, push_token: &str)
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::put()
        .uri("/api/me/device")
        .insert_header(bearer(token))
        .insert_header(("X-Device-Id", device))
        .set_json(json!({ "pushToken": push_token, "platform": "android" }))
        .to_request();
    expect_status(test::call_service(app, req).await, StatusCode::NO_CONTENT).await;
}

#[actix_web::test]
async fn errors_and_assigned_tasks_are_pushed_through_fcm() {
    let (base, fcm) = fake_fcm();
    let mut state = test_state().await;
    with_push(&mut state, &base);
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let picker = login_user(&app).await; // jblack, user 2

    // Settings say push is on, everything wanted by default.
    let req = test::TestRequest::get().uri("/api/me/push-preferences").insert_header(bearer(&picker)).to_request();
    let settings = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(settings, json!({ "enabled": true, "preferences": { "exceptions": true, "tasks": true, "printJobs": true } }));

    // A token needs the device's id, and a known platform.
    let req = test::TestRequest::put().uri("/api/me/device").insert_header(bearer(&picker)).set_json(json!({ "pushToken": "t", "platform": "ANDROID" })).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await;
    let req = test::TestRequest::put()
        .uri("/api/me/device")
        .insert_header(bearer(&picker))
        .insert_header(("X-Device-Id", "phone-1"))
        .set_json(json!({ "pushToken": "t", "platform": "WINDOWS" }))
        .to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await;
    register(&app, &picker, "phone-1", "good-token").await;

    // An error the picker subscribes to reaches their phone: the kind of problem and a link only.
    sqlx::query("INSERT INTO notification_subscriptions (user_id, channel, warehouse_id, max_level) VALUES (2, 'IN_APP', 0, 1)").execute(&state.pool).await.unwrap();
    let ex = crate::exceptions::ExceptionDto::new("Lot 9 at 50° in Freezer 3".into(), 1, crate::exceptions::ExceptionLevel::Error, crate::exceptions::ExceptionCode::LotExpiry, 9);
    crate::exceptions::add_unique_exception(ex, &state).await.unwrap();
    until("the exception push", || fcm.lock().unwrap().sent.len() == 1).await;
    {
        let seen = fcm.lock().unwrap();
        let (auth, message) = &seen.sent[0];
        assert_eq!(auth, "Bearer fcm-access");
        assert_eq!(message["message"]["token"], "good-token");
        assert_eq!(message["message"]["notification"]["title"], "OpenWMS: new error");
        let text = message.to_string();
        assert!(!text.contains("Freezer") && !text.contains("50°"), "no warehouse data in a push: {text}");
        assert!(message["message"]["data"]["link"].as_str().unwrap().starts_with("/exceptions?id="));
    }
    // A warning isn't pushed (it is still in the feed).
    let warning = crate::exceptions::ExceptionDto::new("Late".into(), 1, crate::exceptions::ExceptionLevel::Warning, crate::exceptions::ExceptionCode::LotExpiry, 10);
    crate::exceptions::add_unique_exception(warning, &state).await.unwrap();

    // A supervisor gives them a task: pushed. Taking one yourself isn't.
    let task: i64 = sqlx::query_scalar("INSERT INTO work_tasks (warehouse_id, kind, status) VALUES (1, 'PICK', 'OPEN') RETURNING id").fetch_one(&state.pool).await.unwrap();
    let req = test::TestRequest::put().uri(&format!("/api/tasks/{task}/assign")).insert_header(bearer(&admin)).set_json(json!({ "userId": 2 })).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    until("the task push", || fcm.lock().unwrap().sent.len() == 2).await;
    assert_eq!(fcm.lock().unwrap().sent[1].1["message"]["data"]["link"], format!("/tasks/{task}"));
    let req = test::TestRequest::put().uri(&format!("/api/tasks/{task}/assign")).insert_header(bearer(&admin)).set_json(json!({ "userId": 1 })).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;

    // Turning tasks off stops task pushes.
    let req = test::TestRequest::put()
        .uri("/api/me/push-preferences")
        .insert_header(bearer(&picker))
        .set_json(json!({ "exceptions": true, "tasks": false, "printJobs": true }))
        .to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let req = test::TestRequest::put().uri(&format!("/api/tasks/{task}/assign")).insert_header(bearer(&admin)).set_json(json!({ "userId": 2 })).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(fcm.lock().unwrap().sent.len(), 2, "no warning, self-assigned or unwanted pushes");
    assert_eq!(fcm.lock().unwrap().token_requests, 1, "the access token is reused");
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_outbox WHERE status = 'SENT'").await, 2);
}

#[actix_web::test]
async fn invalid_tokens_are_removed_and_failures_retried() {
    let (base, fcm) = fake_fcm();
    let mut state = test_state().await;
    with_push(&mut state, &base);
    let app = test_app(&state).await;
    let picker = login_user(&app).await;
    register(&app, &picker, "old-phone", "gone-token").await;
    register(&app, &picker, "new-phone", "flaky-token").await;

    crate::push::notify(&state, 2, crate::push::kind::TASK, "OpenWMS: new task", "A supervisor assigned you a task", "/tasks/1");
    until("both attempts", || fcm.lock().unwrap().sent.len() == 2).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    // FCM no longer knows the old phone: its token is gone and the push is dead.
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_devices WHERE device_id = 'old-phone' AND push_token IS NULL").await, 1);
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_outbox o JOIN push_devices d ON d.id = o.device_id WHERE d.device_id = 'old-phone' AND o.status = 'DEAD'").await, 1);
    // The other failed for now: it waits for a retry.
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_outbox o JOIN push_devices d ON d.id = o.device_id WHERE d.device_id = 'new-phone' AND o.status = 'PENDING' AND o.attempts = 1").await, 1);
    assert_eq!(crate::push::deliver_due(&state).await, 0, "not due yet");
    sqlx::query("UPDATE push_outbox SET next_attempt_at = '2000-01-01 00:00:00' WHERE status = 'PENDING'").execute(&state.pool).await.unwrap();
    assert_eq!(crate::push::deliver_due(&state).await, 1);
    assert_eq!(scalar(&state, "SELECT attempts FROM push_outbox WHERE status = 'PENDING'").await, 2);

    // A token another user registers on a shared handheld moves to them.
    let admin = login_admin(&app).await;
    register(&app, &admin, "new-phone", "flaky-token").await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_devices WHERE push_token = 'flaky-token'").await, 1);
    assert_eq!(scalar(&state, "SELECT user_id FROM push_devices WHERE push_token = 'flaky-token'").await, 1);
}

#[actix_web::test]
async fn nothing_is_pushed_without_credentials_and_signing_out_clears_the_token() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let req = test::TestRequest::post()
        .uri("/api/login")
        .insert_header(("X-Device-Id", "phone-9"))
        .set_json(json!({ "username": "jblack", "password": TEST_PASSWORD }))
        .to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let token = body["token"].as_str().unwrap().to_string();
    register(&app, &token, "phone-9", "good-token").await;

    // Off: settings say so and nothing is queued.
    let req = test::TestRequest::get().uri("/api/me/push-preferences").insert_header(bearer(&token)).to_request();
    assert_eq!(expect_status(test::call_service(&app, req).await, StatusCode::OK).await["enabled"], false);
    crate::push::notify(&state, 2, crate::push::kind::TASK, "t", "b", "/tasks/1");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_outbox").await, 0);
    assert_eq!(crate::push::deliver_due(&state).await, 0);

    // Signing out on the phone forgets its token.
    let req = test::TestRequest::get().uri("/api/logout").insert_header(bearer(&token)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_devices WHERE device_id = 'phone-9' AND push_token IS NULL").await, 1);

    // Revoking all of a user's sessions forgets every token they had.
    let admin = login_admin(&app).await;
    register(&app, &admin, "desk-tablet", "admin-token").await;
    let req = test::TestRequest::post().uri("/api/users/1/logout-everywhere").insert_header(bearer(&admin)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM push_devices WHERE push_token IS NOT NULL").await, 0);
}
