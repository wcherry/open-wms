//! Tenant admin (design.md §24.6): platform admins create, suspend and resume tenants without a
//! restart; platform and tenant sign-ins can't be swapped; idle pools close and reopen.

use std::time::Duration;

use actix_web::http::StatusCode;
use actix_web::{test, web, App};
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;
use crate::platform::{totp, Control};
use crate::tenancy::TenantRegistry;

const PLATFORM_PASSWORD: &str = "platform-pass-123";

struct Platform {
    state: AppState,
    control: Control,
    registry: TenantRegistry,
    secret: String,
}

async fn platform() -> Platform {
    let state = test_state().await;
    let mut control = Control::open_url("sqlite::memory:").await.unwrap();
    control.run_background = false;
    let secret = control.create_admin("ops", PLATFORM_PASSWORD).await.unwrap();
    let registry = TenantRegistry::new([state.clone()]);
    Platform { state, control, registry, secret }
}

macro_rules! app {
    ($p:expr) => {
        test::init_service(
            App::new()
                .app_data(web::Data::new($p.state.clone()))
                .app_data(web::Data::new($p.registry.clone()))
                .app_data(web::Data::new($p.control.clone()))
                .configure(crate::configure_app),
        )
        .await
    };
}

/// The code for the current step; `ahead` uses a later step, as the next sign-in would.
fn code(secret: &str, ahead: i64) -> String {
    totp::code_at(secret, totp::step_of(chrono::Utc::now().timestamp()) + ahead).unwrap()
}

async fn send<S, B>(app: &S, req: test::TestRequest, expected: StatusCode) -> Value
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    expect_status(test::call_service(app, req.to_request()).await, expected).await
}

async fn platform_login<S, B>(app: &S, secret: &str, ahead: i64) -> String
where
    S: actix_web::dev::Service<actix_http::Request, Response = actix_web::dev::ServiceResponse<B>, Error = actix_web::Error>,
    B: actix_web::body::MessageBody,
{
    let req = test::TestRequest::post().uri("/api/platform/login").set_json(json!({ "username": "ops", "password": PLATFORM_PASSWORD, "code": code(secret, ahead) }));
    send(app, req, StatusCode::OK).await["token"].as_str().unwrap().to_string()
}

#[actix_web::test]
async fn tenants_are_created_suspended_and_resumed_without_a_restart() {
    let p = platform().await;
    let app = app!(p);
    let ops = platform_login(&app, &p.secret, 0).await;

    // Create: a new database with the migrations, and an invitation for its first admin.
    let req = test::TestRequest::post()
        .uri("/api/platform/tenants")
        .insert_header(bearer(&ops))
        .set_json(json!({ "code": "acme", "name": "Acme Foods", "adminEmail": "Boss@Acme.example" }));
    let created = send(&app, req, StatusCode::CREATED).await;
    assert_eq!(created["tenant"]["code"], "acme");
    assert_eq!(created["tenant"]["status"], "ACTIVE");
    assert_eq!(created["tenant"]["users"], 1);
    assert_eq!(created["emailed"], false, "no SMTP in the tests");
    let invite = created["invitePath"].as_str().unwrap().to_string();
    assert!(invite.ends_with("?tenant=acme"), "{invite}");
    let token = invite.trim_start_matches("/invite/").split('?').next().unwrap().to_string();
    assert!(p.state.config.tenant_data_dir.join("acme.db").exists());

    // The same code again is a conflict; a bad code or email is refused.
    let again = json!({ "code": "acme", "name": "Again", "adminEmail": "x@acme.example" });
    send(&app, test::TestRequest::post().uri("/api/platform/tenants").insert_header(bearer(&ops)).set_json(again), StatusCode::CONFLICT).await;
    for bad in [json!({ "code": "Bad Code", "name": "X", "adminEmail": "x@y.example" }), json!({ "code": "beta", "name": "Beta", "adminEmail": "nope" }), json!({ "code": "default", "name": "X", "adminEmail": "x@y.example" })] {
        send(&app, test::TestRequest::post().uri("/api/platform/tenants").insert_header(bearer(&ops)).set_json(bad), StatusCode::BAD_REQUEST).await;
    }

    // The first admin sets a password from the invitation (in their tenant) and signs in.
    let accept = test::TestRequest::post().uri("/api/invitations/accept").insert_header(("X-Tenant", "acme")).set_json(json!({ "token": token, "password": "acme-admin-pass" }));
    assert_eq!(send(&app, accept, StatusCode::OK).await["username"], "boss@acme.example");
    let login = || test::TestRequest::post().uri("/api/login").insert_header(("X-Tenant", "acme")).set_json(json!({ "username": "boss@acme.example", "password": "acme-admin-pass" }));
    let body = send(&app, login(), StatusCode::OK).await;
    assert_eq!(body["tenant"], "acme");
    let boss = body["token"].as_str().unwrap().to_string();
    send(&app, test::TestRequest::get().uri("/api/loads").insert_header(bearer(&boss)), StatusCode::OK).await;

    // The list shows it with counts.
    let list = send(&app, test::TestRequest::get().uri("/api/platform/tenants").insert_header(bearer(&ops)), StatusCode::OK).await;
    let codes: Vec<&str> = list.as_array().unwrap().iter().map(|t| t["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["default", "acme"]);
    let acme = &list[1];
    assert!(acme["databaseBytes"].as_i64().unwrap() > 0);
    assert!(acme["lastActivity"].is_string(), "the sign-in counts as activity: {acme}");

    // Suspend: its requests, even with a valid token, get 503; its background work stops.
    let suspended = send(&app, test::TestRequest::put().uri("/api/platform/tenants/acme/suspend").insert_header(bearer(&ops)), StatusCode::OK).await;
    assert_eq!(suspended["status"], "SUSPENDED");
    let refused = send(&app, test::TestRequest::get().uri("/api/loads").insert_header(bearer(&boss)), StatusCode::SERVICE_UNAVAILABLE).await;
    assert_eq!(refused["message"], "This organization is suspended");
    assert_eq!(refused["code"], "SUSPENDED");
    send(&app, login(), StatusCode::SERVICE_UNAVAILABLE).await;
    assert!(!p.registry.runs("acme"), "its rules engine and outboxes pause");
    assert!(p.registry.runs("default"));
    // The default tenant can't be suspended; an unknown one isn't there.
    send(&app, test::TestRequest::put().uri("/api/platform/tenants/default/suspend").insert_header(bearer(&ops)), StatusCode::BAD_REQUEST).await;
    send(&app, test::TestRequest::put().uri("/api/platform/tenants/nope/suspend").insert_header(bearer(&ops)), StatusCode::NOT_FOUND).await;

    // Resume: back as before, same token.
    let resumed = send(&app, test::TestRequest::put().uri("/api/platform/tenants/acme/resume").insert_header(bearer(&ops)), StatusCode::OK).await;
    assert_eq!(resumed["status"], "ACTIVE");
    send(&app, test::TestRequest::get().uri("/api/loads").insert_header(bearer(&boss)), StatusCode::OK).await;
    assert!(p.registry.runs("acme"));

    // What was done is in the audit log.
    let actions: Vec<String> = sqlx::query_scalar("SELECT action FROM platform_audit ORDER BY id").fetch_all(&p.control.pool).await.unwrap();
    assert_eq!(actions, ["LOGIN", "CREATE", "SUSPEND", "RESUME"]);
}

#[actix_web::test]
async fn platform_and_tenant_sign_ins_are_kept_apart() {
    let p = platform().await;
    let app = app!(p);

    // A platform sign-in needs the password and a fresh code.
    let attempt = |password: &str, code: String| test::TestRequest::post().uri("/api/platform/login").set_json(json!({ "username": "ops", "password": password, "code": code }));
    send(&app, attempt("wrong-password", code(&p.secret, 0)), StatusCode::UNAUTHORIZED).await;
    send(&app, attempt(PLATFORM_PASSWORD, "000000".to_string()), StatusCode::UNAUTHORIZED).await;
    let ops = platform_login(&app, &p.secret, 0).await;
    // The same code can't be used twice.
    send(&app, attempt(PLATFORM_PASSWORD, code(&p.secret, 0)), StatusCode::UNAUTHORIZED).await;

    // A platform token can't call tenant APIs, and a tenant admin can't call platform ones.
    send(&app, test::TestRequest::get().uri("/api/loads").insert_header(bearer(&ops)), StatusCode::UNAUTHORIZED).await;
    send(&app, test::TestRequest::get().uri("/api/me").insert_header(bearer(&ops)), StatusCode::UNAUTHORIZED).await;
    let tenant_admin = login_admin(&app).await;
    send(&app, test::TestRequest::get().uri("/api/platform/tenants").insert_header(bearer(&tenant_admin)), StatusCode::UNAUTHORIZED).await;
    send(&app, test::TestRequest::get().uri("/api/platform/tenants"), StatusCode::UNAUTHORIZED).await;
    send(&app, test::TestRequest::get().uri("/api/platform/tenants").insert_header(bearer(&ops)), StatusCode::OK).await;

    // Five failures in a row lock the account for a while, even with the right details.
    sqlx::query("UPDATE platform_admins SET failed_attempts = 0").execute(&p.control.pool).await.unwrap();
    for _ in 0..5 {
        send(&app, attempt("wrong-password", code(&p.secret, 1)), StatusCode::UNAUTHORIZED).await;
    }
    send(&app, attempt(PLATFORM_PASSWORD, code(&p.secret, 1)), StatusCode::TOO_MANY_REQUESTS).await;

    // The cookie is only sent to the platform API.
    sqlx::query("UPDATE platform_admins SET locked_until = NULL").execute(&p.control.pool).await.unwrap();
    let resp = test::call_service(&app, attempt(PLATFORM_PASSWORD, code(&p.secret, 1)).to_request()).await;
    let set_cookie = resp.headers().get("set-cookie").unwrap().to_str().unwrap().to_string();
    assert!(set_cookie.contains("platform_token=") && set_cookie.contains("Path=/api/platform") && set_cookie.contains("HttpOnly") && set_cookie.contains("SameSite=Strict"), "{set_cookie}");
}

#[actix_web::test]
async fn idle_tenant_pools_close_and_reopen() {
    let mut p = platform().await;
    p.state.config.tenant_idle = Duration::from_secs(1);
    let app = app!(p);
    let ops = platform_login(&app, &p.secret, 0).await;
    let req = test::TestRequest::post().uri("/api/platform/tenants").insert_header(bearer(&ops)).set_json(json!({ "code": "tiny", "name": "Tiny", "adminEmail": "a@tiny.example" }));
    send(&app, req, StatusCode::CREATED).await;
    let pool = p.registry.get("tiny").unwrap().pool.clone();
    assert!(pool.size() > 0);

    // Nothing happens for a while: its connections close.
    let mut closed = false;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if pool.size() == 0 {
            closed = true;
            break;
        }
    }
    assert!(closed, "idle connections close (size {})", pool.size());

    // The next request opens one again.
    let req = test::TestRequest::get().uri("/api/sso/config").insert_header(("X-Tenant", "tiny"));
    send(&app, req, StatusCode::OK).await;
    let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(&pool).await.unwrap();
    assert_eq!(users, 1);
    assert!(pool.size() > 0);
}
