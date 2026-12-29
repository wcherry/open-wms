//! Phase 3 platform and integration (agent_docs/design.md §15): roles and permissions, API keys,
//! one database per tenant, single sign-on against a mock identity provider, integration webhooks
//! (against a mock receiver), ASN import, carriers, the item sync, gate check-in, the mobile work
//! queue, offline replay and time zones.

use std::sync::{Arc, Mutex};

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::{test, web, App, HttpRequest, HttpResponse, HttpServer};
use base64::Engine;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;
use crate::config::OidcConfig;
use crate::tenancy::TenantRegistry;

async fn call<S, B>(app: &S, req: test::TestRequest, token: &str, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    expect_status(test::call_service(app, req.insert_header(bearer(token)).to_request()).await, expected).await
}

async fn set_role(state: &AppState, user_id: i64, role: &str) {
    sqlx::query("UPDATE users SET role = ? WHERE id = ?").bind(role).bind(user_id).execute(&state.pool).await.unwrap();
}

async fn add_carrier(state: &AppState, name: &str) -> i64 {
    sqlx::query("INSERT INTO companies (name, company_type, is_carrier) VALUES (?, 'Carrier', true)")
        .bind(name)
        .execute(&state.pool)
        .await
        .unwrap()
        .last_insert_rowid()
}

/// A local HTTP server for the duration of a test; returns its base URL.
pub(super) fn serve<F>(routes: F) -> String
where
    F: Fn(&mut web::ServiceConfig) + Send + Clone + 'static,
{
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = HttpServer::new(move || App::new().configure(routes.clone())).workers(1).listen(listener).unwrap().run();
    actix_rt::spawn(server);
    format!("http://127.0.0.1:{port}")
}

// ------------------------------------------------------------------------------ roles

#[actix_web::test]
async fn roles_grant_permissions_and_workers_keep_floor_work() {
    let state = test_state().await;
    let app = test_app(&state).await;

    // A supervisor resolves exceptions and creates loads, but can't change settings or users.
    set_role(&state, 6, "supervisor").await;
    let sup = login(&app, "hware").await;
    let me = call(&app, test::TestRequest::get().uri("/api/me"), &sup, StatusCode::OK).await;
    assert_eq!(me["user"]["role"], "supervisor");
    assert!(me["permissions"].as_array().unwrap().contains(&json!("RESOLVE_EXCEPTIONS")));
    assert_eq!(me["tenant"], "default");
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({"warehouseId": 0, "name": "x_min", "value": "1"})), &sup, StatusCode::FORBIDDEN).await;
    let body = call(&app, test::TestRequest::get().uri("/api/users"), &sup, StatusCode::FORBIDDEN).await;
    assert!(body["message"].as_str().unwrap().contains("supervisor"), "{body}");

    // HR manages workers, nothing else.
    set_role(&state, 7, "hr").await;
    let hr = login(&app, "thuman").await;
    call(&app, test::TestRequest::get().uri("/api/reports/timesheets?startDate=2026-01-01&endDate=2026-01-07"), &hr, StatusCode::OK).await;
    call(&app, test::TestRequest::get().uri("/api/reports/inventory-valuation"), &hr, StatusCode::FORBIDDEN).await;

    // jblack is a plain user with a worker record: floor work, no management.
    let user = login_user(&app).await;
    let me = call(&app, test::TestRequest::get().uri("/api/me"), &user, StatusCode::OK).await;
    assert_eq!(me["permissions"], json!(["FLOOR_WORK"]));
    assert_eq!(me["isWorker"], true);

    let roles = call(&app, test::TestRequest::get().uri("/api/roles"), &user, StatusCode::OK).await;
    let names: Vec<&str> = roles.as_array().unwrap().iter().map(|r| r["role"].as_str().unwrap()).collect();
    assert_eq!(names, ["admin", "supervisor", "receiver", "picker", "maintenance", "hr", "user", "carrier", "reporting"]);
}

#[actix_web::test]
async fn admins_change_roles_but_not_their_own() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, test::TestRequest::put().uri("/api/users/3/role").set_json(json!({"role": "Picker"})), &admin, StatusCode::OK).await;
    let role: String = sqlx::query_scalar("SELECT role FROM users WHERE id = 3").fetch_one(&state.pool).await.unwrap();
    assert_eq!(role, "picker");
    call(&app, test::TestRequest::put().uri("/api/users/3/role").set_json(json!({"role": "root"})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/users/1/role").set_json(json!({"role": "user"})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/users/999/role").set_json(json!({"role": "user"})), &admin, StatusCode::NOT_FOUND).await;
    let user = login_user(&app).await;
    call(&app, test::TestRequest::put().uri("/api/users/3/role").set_json(json!({"role": "admin"})), &user, StatusCode::FORBIDDEN).await;
}

// ------------------------------------------------------------------------------ own account

#[actix_web::test]
async fn users_change_their_own_name_and_email() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let body = json!({"firstName": " Jo ", "lastName": "Black", "emailAddress": "jo.black@example.com"});
    let me = call(&app, test::TestRequest::put().uri("/api/me").set_json(body), &user, StatusCode::OK).await;
    assert_eq!(me["user"]["firstName"], "Jo");
    assert_eq!(me["user"]["emailAddress"], "jo.black@example.com");
    assert!(me["user"]["password"].is_null());

    let blank = json!({"firstName": "", "lastName": "Black", "emailAddress": "jo@example.com"});
    call(&app, test::TestRequest::put().uri("/api/me").set_json(blank), &user, StatusCode::BAD_REQUEST).await;
    let bad_email = json!({"firstName": "Jo", "lastName": "Black", "emailAddress": "not-an-email"});
    call(&app, test::TestRequest::put().uri("/api/me").set_json(bad_email), &user, StatusCode::BAD_REQUEST).await;

    let admin_email: String = sqlx::query_scalar("SELECT email_address FROM users WHERE id = 1").fetch_one(&state.pool).await.unwrap();
    let taken = json!({"firstName": "Jo", "lastName": "Black", "emailAddress": admin_email.to_uppercase()});
    call(&app, test::TestRequest::put().uri("/api/me").set_json(taken), &user, StatusCode::CONFLICT).await;
}

#[actix_web::test]
async fn users_change_their_own_password() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let change = |current: &str, new: &str| {
        test::TestRequest::put().uri("/api/me/password").set_json(json!({"currentPassword": current, "newPassword": new}))
    };
    call(&app, change("wrong-password", "a-new-password"), &user, StatusCode::BAD_REQUEST).await;
    call(&app, change(TEST_PASSWORD, "short"), &user, StatusCode::BAD_REQUEST).await;
    call(&app, change(TEST_PASSWORD, TEST_PASSWORD), &user, StatusCode::BAD_REQUEST).await;
    call(&app, change(TEST_PASSWORD, "a-new-password"), &user, StatusCode::OK).await;

    let login = |password: &str| {
        test::TestRequest::post().uri("/api/login").set_json(json!({"username": USER_USERNAME, "password": password})).to_request()
    };
    expect_status(test::call_service(&app, login(TEST_PASSWORD)).await, StatusCode::BAD_REQUEST).await;
    expect_status(test::call_service(&app, login("a-new-password")).await, StatusCode::OK).await;
    let changes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_events WHERE user_id = 2 AND type = 'PASSWORD_CHANGE'")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(changes, 1);
}

#[actix_web::test]
async fn api_keys_cant_change_an_account() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let created = call(&app, test::TestRequest::post().uri("/api/api-keys").set_json(json!({"name": "ERP", "role": "supervisor"})), &admin, StatusCode::OK).await;
    let key = created["key"].as_str().unwrap().to_string();
    let req = test::TestRequest::put()
        .uri("/api/me/password")
        .insert_header(("X-Api-Key", key))
        .set_json(json!({"currentPassword": TEST_PASSWORD, "newPassword": "a-new-password"}))
        .to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::FORBIDDEN).await;
}

// ------------------------------------------------------------------------------ API keys

#[actix_web::test]
async fn api_keys_act_with_their_role_until_revoked() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    call(&app, test::TestRequest::post().uri("/api/api-keys").set_json(json!({"name": "root", "role": "admin"})), &admin, StatusCode::BAD_REQUEST).await;
    let created = call(&app, test::TestRequest::post().uri("/api/api-keys").set_json(json!({"name": "ERP", "role": "supervisor"})), &admin, StatusCode::OK).await;
    let key = created["key"].as_str().unwrap().to_string();
    assert!(key.starts_with("owms_") && key.len() == 69, "{key}");

    // Only the hash is stored, and the list doesn't show the key.
    let stored: String = sqlx::query_scalar("SELECT key_hash FROM api_keys").fetch_one(&state.pool).await.unwrap();
    assert_ne!(stored, key);
    let list = call(&app, test::TestRequest::get().uri("/api/api-keys"), &admin, StatusCode::OK).await;
    assert!(!list.to_string().contains(&key));

    let with_key = |req: test::TestRequest| req.insert_header(("X-Api-Key", key.clone())).to_request();
    let resp = test::call_service(&app, with_key(test::TestRequest::patch().uri("/api/items").set_json(json!([{"sku": "API-1", "name": "From the ERP"}])))).await;
    expect_status(resp, StatusCode::OK).await;
    let resp = test::call_service(&app, with_key(test::TestRequest::get().uri("/api/users"))).await;
    expect_status(resp, StatusCode::FORBIDDEN).await;
    let resp = test::call_service(&app, test::TestRequest::get().uri("/api/me").insert_header(("X-Api-Key", "owms_wrong")).to_request()).await;
    expect_status(resp, StatusCode::UNAUTHORIZED).await;

    let id = created["id"].as_i64().unwrap();
    call(&app, test::TestRequest::delete().uri(&format!("/api/api-keys/{id}")), &admin, StatusCode::OK).await;
    let resp = test::call_service(&app, with_key(test::TestRequest::get().uri("/api/me"))).await;
    expect_status(resp, StatusCode::UNAUTHORIZED).await;
}

// ------------------------------------------------------------------------------ tenancy

#[actix_web::test]
async fn each_tenant_has_its_own_database() {
    let default = test_state().await;
    let acme = test_state().await.for_tenant("acme");
    let registry = TenantRegistry::new([default.clone(), acme.clone()]);
    let app = test::init_service(
        App::new().app_data(web::Data::new(default.clone())).app_data(web::Data::new(registry)).configure(crate::configure_app),
    )
    .await;

    // Log in to acme with the X-Tenant header; the token then carries the tenant.
    let req = test::TestRequest::post()
        .uri("/api/login")
        .insert_header(("X-Tenant", "acme"))
        .set_json(json!({"username": ADMIN_USERNAME, "password": TEST_PASSWORD}))
        .to_request();
    let body = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(body["tenant"], "acme");
    let acme_token = body["token"].as_str().unwrap().to_string();
    let default_token = login_admin(&app).await;

    call(&app, test::TestRequest::patch().uri("/api/items").set_json(json!([{"sku": "ACME-ONLY", "name": "Acme widget"}])), &acme_token, StatusCode::OK).await;
    let in_acme: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM items WHERE sku = 'ACME-ONLY'").fetch_one(&acme.pool).await.unwrap();
    let in_default: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM items WHERE sku = 'ACME-ONLY'").fetch_one(&default.pool).await.unwrap();
    assert_eq!((in_acme, in_default), (1, 0));

    // The token decides the tenant: a header can't move it to another one.
    let me = call(&app, test::TestRequest::get().uri("/api/me").insert_header(("X-Tenant", "acme")), &default_token, StatusCode::OK).await;
    assert_eq!(me["tenant"], "default");

    let req = test::TestRequest::post()
        .uri("/api/login")
        .insert_header(("X-Tenant", "nope"))
        .set_json(json!({"username": ADMIN_USERNAME, "password": TEST_PASSWORD}))
        .to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn a_token_from_another_tenant_is_refused() {
    // Without the registry (one tenant), a token naming another tenant isn't valid here.
    let state = test_state().await;
    let acme = test_state().await.for_tenant("acme");
    let acme_app = test_app(&acme).await;
    let acme_token = login_admin(&acme_app).await;
    let app = test_app(&state).await;
    call(&app, test::TestRequest::get().uri("/api/me"), &acme_token, StatusCode::UNAUTHORIZED).await;
}

// ------------------------------------------------------------------------------ SSO

fn b64(v: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(v)
}

fn unsigned_jwt(claims: &Value) -> String {
    format!("{}.{}.", b64(br#"{"alg":"none"}"#), b64(claims.to_string().as_bytes()))
}

/// An ES256 signing key made for the test run (no key is kept in the repository), and its public
/// JWK.
#[derive(Clone)]
struct IdpKey {
    kid: String,
    pkcs8: Vec<u8>,
    jwk: Value,
}

fn es256_key(kid: &str) -> IdpKey {
    use aws_lc_rs::rand::SystemRandom;
    use aws_lc_rs::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref()).unwrap();
    let point = pair.public_key().as_ref().to_vec(); // 0x04 || x || y
    let jwk = json!({"kty": "EC", "crv": "P-256", "kid": kid, "alg": "ES256", "use": "sig", "x": b64(&point[1..33]), "y": b64(&point[33..65])});
    IdpKey { kid: kid.to_string(), pkcs8: pkcs8.as_ref().to_vec(), jwk }
}

fn signed_jwt(claims: &Value, key: &IdpKey) -> String {
    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::ES256);
    header.kid = Some(key.kid.clone());
    jsonwebtoken::encode(&header, claims, &jsonwebtoken::EncodingKey::from_ec_der(&key.pkcs8)).unwrap()
}

/// How the mock provider makes its ID tokens.
#[derive(Clone)]
enum IdToken {
    /// Signed with the key it publishes.
    Signed,
    /// Unsigned (`alg: none`).
    Unsigned,
    /// Signed with a key it doesn't publish, under the published key's id.
    WrongKey,
    /// Signed, then the email changed.
    Tampered,
}

struct Idp {
    base: String,
    /// Published keys; the last one signs.
    keys: Vec<IdpKey>,
    mode: IdToken,
    discovery_hits: usize,
}

/// A mock identity provider. The test passes the nonce as the code, so the token endpoint can
/// put it in the ID token; the email comes from `email`.
fn mock_idp(email: &'static str) -> String {
    mock_idp_with(email).0
}

fn mock_idp_with(email: &'static str) -> (String, Arc<Mutex<Idp>>) {
    let idp = Arc::new(Mutex::new(Idp { base: String::new(), keys: vec![es256_key("k1")], mode: IdToken::Signed, discovery_hits: 0 }));
    let (a, b, c) = (idp.clone(), idp.clone(), idp.clone());
    let url = serve(move |cfg| {
        let (a, b, c) = (a.clone(), b.clone(), c.clone());
        cfg.route(
            "/.well-known/openid-configuration",
            web::get().to(move || {
                let mut idp = a.lock().unwrap();
                idp.discovery_hits += 1;
                let base = idp.base.clone();
                async move {
                    HttpResponse::Ok().json(json!({
                        "issuer": base, "authorization_endpoint": format!("{base}/authorize"), "token_endpoint": format!("{base}/token"),
                        "jwks_uri": format!("{base}/jwks"),
                    }))
                }
            }),
        )
        .route(
            "/jwks",
            web::get().to(move || {
                let keys: Vec<Value> = b.lock().unwrap().keys.iter().map(|k| k.jwk.clone()).collect();
                async move { HttpResponse::Ok().json(json!({ "keys": keys })) }
            }),
        )
        .route(
            "/token",
            web::post().to(move |form: web::Form<std::collections::HashMap<String, String>>| {
                let (base, key, mode) = {
                    let idp = c.lock().unwrap();
                    (idp.base.clone(), idp.keys.last().unwrap().clone(), idp.mode.clone())
                };
                async move {
                    if form.get("client_secret").map(String::as_str) != Some("s3cret") || form.get("code_verifier").is_none_or(|v| v.len() < 43) {
                        return HttpResponse::BadRequest().finish();
                    }
                    let claims = json!({
                        "iss": base, "sub": "idp-42", "aud": "owms", "exp": chrono::Utc::now().timestamp() + 300,
                        "nonce": form["code"], "email": email, "email_verified": true, "given_name": "Sso", "family_name": "User",
                    });
                    let id_token = match mode {
                        IdToken::Signed => signed_jwt(&claims, &key),
                        IdToken::Unsigned => unsigned_jwt(&claims),
                        IdToken::WrongKey => signed_jwt(&claims, &IdpKey { kid: key.kid.clone(), ..es256_key("other") }),
                        IdToken::Tampered => {
                            let token = signed_jwt(&claims, &key);
                            let mut parts: Vec<String> = token.split('.').map(str::to_string).collect();
                            let mut forged = claims.clone();
                            forged["email"] = json!("admin@dev.null");
                            parts[1] = b64(forged.to_string().as_bytes());
                            parts.join(".")
                        }
                    };
                    HttpResponse::Ok().json(json!({ "id_token": id_token, "access_token": "at" }))
                }
            }),
        );
    });
    idp.lock().unwrap().base = url.clone();
    (url, idp)
}

fn with_sso(mut state: AppState, issuer: &str, auto_create: bool) -> AppState {
    state.config.oidc = Some(OidcConfig {
        issuer: issuer.to_string(),
        client_id: "owms".to_string(),
        client_secret: "s3cret".to_string(),
        redirect_url: "http://127.0.0.1/api/sso/callback".to_string(),
        label: "Sign in with Test IdP".to_string(),
        auto_create,
        skip_signature_check: false,
    });
    state
}

fn query_param(url: &str, name: &str) -> String {
    url::Url::parse(url).unwrap().query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.to_string()).unwrap()
}

/// Runs the browser side of a sign-in; returns the callback's redirect and the login cookie.
async fn sso_sign_in<S, B>(app: &S, tamper_state: bool) -> (String, Option<String>)
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let resp = test::call_service(app, test::TestRequest::get().uri("/api/sso/login").to_request()).await;
    assert_eq!(resp.status(), StatusCode::FOUND);
    let location = resp.headers().get("location").unwrap().to_str().unwrap().to_string();
    assert_eq!(query_param(&location, "code_challenge_method"), "S256");
    let state_cookie = resp.response().cookies().find(|c| c.name() == "sso_state").unwrap().into_owned();
    let state = if tamper_state { "forged".to_string() } else { query_param(&location, "state") };
    let nonce = query_param(&location, "nonce");

    let resp = test::call_service(
        app,
        test::TestRequest::get().uri(&format!("/api/sso/callback?code={nonce}&state={state}")).cookie(state_cookie).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::FOUND);
    let to = resp.headers().get("location").unwrap().to_str().unwrap().to_string();
    let token = resp.response().cookies().find(|c| c.name() == "token" && !c.value().is_empty()).map(|c| c.value().to_string());
    (to, token)
}

#[actix_web::test]
async fn single_sign_on_logs_in_the_user_with_that_email() {
    let issuer = mock_idp("admin@dev.null");
    let state = with_sso(test_state().await, &issuer, false);
    let app = test_app(&state).await;

    let config = expect_status(test::call_service(&app, test::TestRequest::get().uri("/api/sso/config").to_request()).await, StatusCode::OK).await;
    assert_eq!(config, json!({"enabled": true, "label": "Sign in with Test IdP"}));

    let (to, token) = sso_sign_in(&app, false).await;
    assert_eq!(to, "/login?sso=1");
    let me = call(&app, test::TestRequest::get().uri("/api/me"), &token.unwrap(), StatusCode::OK).await;
    assert_eq!(me["user"]["username"], "admin");
    let subject: Option<String> = sqlx::query_scalar("SELECT sso_subject FROM users WHERE id = 1").fetch_one(&state.pool).await.unwrap();
    assert_eq!(subject, Some(format!("{issuer}|idp-42")));

    // A forged state is refused.
    let (to, token) = sso_sign_in(&app, true).await;
    assert!(to.starts_with("/login?sso_error="), "{to}");
    assert!(token.is_none());
}

#[actix_web::test]
async fn single_sign_on_creates_accounts_only_when_allowed() {
    let issuer = mock_idp("new.person@dev.null");
    let state = with_sso(test_state().await, &issuer, false);
    let app = test_app(&state).await;
    let (to, token) = sso_sign_in(&app, false).await;
    assert!(to.contains("sso_error=No+OpenWMS+account"), "{to}");
    assert!(token.is_none());

    let state = with_sso(test_state().await, &issuer, true);
    let app = test_app(&state).await;
    let (_, token) = sso_sign_in(&app, false).await;
    let me = call(&app, test::TestRequest::get().uri("/api/me"), &token.unwrap(), StatusCode::OK).await;
    assert_eq!(me["user"]["role"], "user");
    assert_eq!(me["user"]["emailAddress"], "new.person@dev.null");
}

#[actix_web::test]
async fn single_sign_on_checks_the_id_token_signature() {
    let (issuer, idp) = mock_idp_with("someone@dev.null");
    let state = with_sso(test_state().await, &issuer, true);
    let app = test_app(&state).await;

    let (to, token) = sso_sign_in(&app, false).await;
    assert_eq!(to, "/login?sso=1", "a token signed by the provider's key signs in");
    assert!(token.is_some());

    for (mode, why) in [(IdToken::Unsigned, "isn't signed"), (IdToken::WrongKey, "doesn't match"), (IdToken::Tampered, "doesn't match")] {
        idp.lock().unwrap().mode = mode;
        let (to, token) = sso_sign_in(&app, false).await;
        let error = query_param(&format!("http://x{to}"), "sso_error");
        assert!(error.starts_with("The sign-in couldn't be verified") && error.contains(why), "{error}");
        assert!(token.is_none());
    }

    // The provider rotates its key: the new key id is fetched once.
    {
        let mut idp = idp.lock().unwrap();
        idp.mode = IdToken::Signed;
        idp.keys.push(es256_key("k2"));
    }
    let (to, _) = sso_sign_in(&app, false).await;
    assert_eq!(to, "/login?sso=1", "a rotated key is fetched");
    // The discovery document was cached: fetched once for all six sign-ins.
    assert_eq!(idp.lock().unwrap().discovery_hits, 1);

    // OIDC_SKIP_SIGNATURE_CHECK lets an unsigned token through.
    idp.lock().unwrap().mode = IdToken::Unsigned;
    let mut state = state.clone();
    state.config.oidc.as_mut().unwrap().skip_signature_check = true;
    let app = test_app(&state).await;
    let (to, _) = sso_sign_in(&app, false).await;
    assert_eq!(to, "/login?sso=1");
}

#[actix_web::test]
async fn single_sign_on_is_off_without_configuration() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let config = expect_status(test::call_service(&app, test::TestRequest::get().uri("/api/sso/config").to_request()).await, StatusCode::OK).await;
    assert_eq!(config["enabled"], false);
    let resp = test::call_service(&app, test::TestRequest::get().uri("/api/sso/login").to_request()).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

// ------------------------------------------------------------------------------ integrations

pub(super) type Received = Arc<Mutex<Vec<(String, String, String)>>>;

/// A webhook receiver recording (event header, signature header, body).
pub(super) fn mock_receiver() -> (String, Received) {
    let received: Received = Arc::new(Mutex::new(vec![]));
    let r = received.clone();
    let url = serve(move |cfg| {
        let r = r.clone();
        cfg.route(
            "/hook",
            web::post().to(move |req: HttpRequest, body: web::Bytes| {
                let r = r.clone();
                async move {
                    let header = |n: &str| req.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                    r.lock().unwrap().push((header("x-openwms-event"), header("x-openwms-signature"), String::from_utf8_lossy(&body).to_string()));
                    HttpResponse::Ok().finish()
                }
            }),
        );
    });
    (format!("{url}/hook"), received)
}

#[actix_web::test]
async fn webhooks_to_internal_addresses_are_refused() {
    let mut state = test_state().await;
    state.config.allow_private_webhooks = false;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (hook_url, received) = mock_receiver();

    // On save: loopback, private, metadata, and names that resolve inside.
    for url in [hook_url.as_str(), "http://10.0.0.5/hook", "http://169.254.169.254/latest/meta-data", "http://localhost:9/hook", "http://[::1]/hook"] {
        let body = call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(json!({"name": "ERP", "url": url, "events": ["load.created"]})), &admin, StatusCode::BAD_REQUEST).await;
        assert!(body["message"].as_str().unwrap().contains("internal address"), "{url}: {body}");
    }
    let body = call(&app, test::TestRequest::post().uri("/api/notifications/subscriptions").set_json(json!({"channel": "WEBHOOK", "target": hook_url, "maxLevel": 0})), &admin, StatusCode::BAD_REQUEST).await;
    assert!(body["message"].as_str().unwrap().contains("internal address"), "{body}");

    // At delivery: a webhook saved before the check (or re-pointed since) is refused too.
    let id = sqlx::query("INSERT INTO integration_webhooks (name, url, events, secret) VALUES ('Old', ?, '*', 's')").bind(&hook_url).execute(&state.pool).await.unwrap().last_insert_rowid();
    let body = call(&app, test::TestRequest::post().uri(&format!("/api/integrations/webhooks/{id}/test")), &admin, StatusCode::BAD_REQUEST).await;
    assert!(body["message"].as_str().unwrap().contains("internal address"), "{body}");
    assert!(received.lock().unwrap().is_empty(), "nothing reached the internal receiver");

    // ALLOW_PRIVATE_WEBHOOKS lets an on-site integration through.
    let mut allowed = state.clone();
    allowed.config.allow_private_webhooks = true;
    let app = test_app(&allowed).await;
    call(&app, test::TestRequest::post().uri(&format!("/api/integrations/webhooks/{id}/test")), &admin, StatusCode::OK).await;
    wait_for(&received, "test").await;
}

pub(super) async fn wait_for(received: &Received, event: &str) -> (String, String) {
    for _ in 0..100 {
        if let Some((_, sig, body)) = received.lock().unwrap().iter().find(|(e, _, _)| e == event) {
            return (sig.clone(), body.clone());
        }
        actix_rt::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("no {event} event arrived; got {:?}", received.lock().unwrap());
}

fn asn(number: &str, carrier: Option<i64>) -> Value {
    json!({
        "asnNumber": number, "warehouseId": 1, "expectedDelivery": "2030-01-02T10:00:00Z", "carrierCompanyId": carrier,
        "pallets": [
            {"sscc": format!("{number}-P1"), "lines": [{"sku": "1000-1000-01", "qty": 20, "lot": "B-1"}, {"sku": "1000-1002-01", "qty": 5}]},
            {"sscc": format!("{number}-P2"), "lines": [{"sku": "1000-1000-02", "qty": 8, "bestBy": "2030-02-01T00:00:00Z"}]},
        ],
    })
}

#[actix_web::test]
async fn asns_become_receiving_loads_and_events_are_signed() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let (hook_url, received) = mock_receiver();

    call(&app, test::TestRequest::post().uri("/api/integrations/webhooks").set_json(json!({"name": "ERP", "url": hook_url, "events": ["bogus"]})), &admin, StatusCode::BAD_REQUEST).await;
    let hook = call(
        &app,
        test::TestRequest::post().uri("/api/integrations/webhooks").set_json(json!({"name": "ERP", "url": hook_url, "events": ["load.created", "load.status_changed"]})),
        &admin,
        StatusCode::OK,
    )
    .await;
    let secret = hook["secret"].as_str().unwrap().to_string();

    let carrier = add_carrier(&state, "Fast Freight").await;
    let created = call(&app, test::TestRequest::post().uri("/api/loads/asn").set_json(asn("ASN-1", Some(carrier))), &admin, StatusCode::OK).await;
    let load_id = created["id"].as_i64().unwrap();
    let load = call(&app, test::TestRequest::get().uri(&format!("/api/loads/{load_id}")), &admin, StatusCode::OK).await;
    assert_eq!((load["type"].as_str(), load["referenceNumber"].as_str(), load["numberOfPallets"].as_i64()), (Some("RECEIVING"), Some("ASN-1"), Some(2)));
    assert_eq!(load["carrierName"], "Fast Freight");

    // The same ASN again is a conflict, not a second load.
    call(&app, test::TestRequest::post().uri("/api/loads/asn").set_json(asn("ASN-1", None)), &admin, StatusCode::CONFLICT).await;
    // A company that isn't a carrier is refused.
    call(&app, test::TestRequest::post().uri("/api/loads/asn").set_json(asn("ASN-2", Some(999))), &admin, StatusCode::BAD_REQUEST).await;

    let (signature, body) = wait_for(&received, "load.created").await;
    assert_eq!(signature, crate::integrations::sign(&secret, body.as_bytes()));
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!((body["data"]["loadId"].as_i64(), body["tenant"].as_str()), (Some(load_id), Some("default")));

    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load_id}/status")).set_json(json!({"status": "IN_TRANSIT"})), &admin, StatusCode::OK).await;
    let (_, body) = wait_for(&received, "load.status_changed").await;
    assert!(body.contains("IN_TRANSIT"));

    let hook_id = hook["id"].as_i64().unwrap();
    call(&app, test::TestRequest::post().uri(&format!("/api/integrations/webhooks/{hook_id}/test")), &admin, StatusCode::OK).await;
    let deliveries = call(&app, test::TestRequest::get().uri(&format!("/api/integrations/webhooks/{hook_id}/deliveries")), &admin, StatusCode::OK).await;
    assert!(deliveries.as_array().unwrap().iter().all(|d| d["status"] == "SENT"), "{deliveries}");

    // Floor workers can't add webhooks.
    let user = login_user(&app).await;
    call(&app, test::TestRequest::get().uri("/api/integrations/webhooks"), &user, StatusCode::FORBIDDEN).await;
}

#[actix_web::test]
async fn item_sync_keeps_fields_the_erp_leaves_out() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, test::TestRequest::patch().uri("/api/items").set_json(json!([{"sku": "SYNC-1", "name": "First", "defaultUom": "Case", "defaultUomWeight": 12.5, "unitCost": 3.0}])), &admin, StatusCode::OK).await;
    let body = call(&app, test::TestRequest::patch().uri("/api/items").set_json(json!([{"sku": "SYNC-1", "name": "Renamed", "unitCost": 4.0}])), &admin, StatusCode::OK).await;
    assert_eq!(body["message"], "Created 0 items and updated 1 items");
    let (name, uom, weight, cost): (String, Option<String>, Option<f64>, Option<f64>) =
        sqlx::query_as("SELECT name, default_uom, CAST(default_uom_weight AS REAL), CAST(unit_cost AS REAL) FROM items WHERE sku = 'SYNC-1'")
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!((name.as_str(), uom.as_deref(), weight, cost), ("Renamed", Some("Case"), Some(12.5), Some(4.0)));
}

#[actix_web::test]
async fn carriers_are_listed_and_set_on_loads() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let carrier = add_carrier(&state, "Blue Line").await;
    let carriers = call(&app, test::TestRequest::get().uri("/api/carriers"), &admin, StatusCode::OK).await;
    assert_eq!(carriers[0]["name"], "Blue Line");
    call(&app, test::TestRequest::put().uri("/api/loads/1/carrier").set_json(json!({"carrierCompanyId": carrier})), &admin, StatusCode::OK).await;
    let load = call(&app, test::TestRequest::get().uri("/api/loads/1"), &admin, StatusCode::OK).await;
    assert_eq!(load["carrierCompanyId"], carrier);
    call(&app, test::TestRequest::put().uri("/api/loads/1/carrier").set_json(json!({"carrierCompanyId": 999})), &admin, StatusCode::BAD_REQUEST).await;
}

// ------------------------------------------------------------------------------ gate

#[actix_web::test]
async fn trucks_check_in_at_the_gate_and_out_again() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await; // a worker
    let admin = login_admin(&app).await;
    call(&app, test::TestRequest::post().uri("/api/loads/asn").set_json(asn("GATE-1", None)), &admin, StatusCode::OK).await;
    let carrier = add_carrier(&state, "Road Kings").await;

    let check_in = json!({
        "warehouseId": 1, "plateNumber": "7ABC123", "trailerNumber": "TR-9", "driverName": "Dana Driver",
        "driverLicense": "D1234567", "driverLicenseState": "ca", "carrierCompanyId": carrier, "referenceNumbers": ["GATE-1"],
    });
    let resp = call(&app, test::TestRequest::post().uri("/api/gate/check-in").set_json(&check_in), &user, StatusCode::OK).await;
    let visit_id = resp["id"].as_i64().unwrap();
    assert_eq!(resp["loadIds"].as_array().unwrap().len(), 1);
    // The gate filled in the load's carrier.
    let load_id = resp["loadIds"][0].as_i64().unwrap();
    let carrier_on_load: Option<i64> = sqlx::query_scalar("SELECT carrier_company_id FROM loads WHERE id = ?").bind(load_id).fetch_one(&state.pool).await.unwrap();
    assert_eq!(carrier_on_load, Some(carrier));

    // The same plate can't be checked in twice; a missing driver or unknown load is refused.
    call(&app, test::TestRequest::post().uri("/api/gate/check-in").set_json(&check_in), &user, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::post().uri("/api/gate/check-in").set_json(json!({"warehouseId": 1, "plateNumber": "X1", "driverName": " "})), &user, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::post().uri("/api/gate/check-in").set_json(json!({"warehouseId": 1, "plateNumber": "X1", "driverName": "D", "referenceNumbers": ["NOPE"]})), &user, StatusCode::BAD_REQUEST).await;

    let visits = call(&app, test::TestRequest::get().uri("/api/gate/visits?warehouseId=1"), &user, StatusCode::OK).await;
    assert_eq!(visits.as_array().unwrap().len(), 1);
    assert_eq!((visits[0]["carrierName"].as_str(), visits[0]["driverLicenseState"].as_str()), (Some("Road Kings"), Some("CA")));
    assert_eq!(visits[0]["loadIds"], json!([load_id]));

    let out = call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{visit_id}/check-out")), &user, StatusCode::OK).await;
    assert_eq!(out["status"], "CHECKED_OUT");
    call(&app, test::TestRequest::put().uri(&format!("/api/gate/visits/{visit_id}/check-out")), &user, StatusCode::CONFLICT).await;
    let visits = call(&app, test::TestRequest::get().uri("/api/gate/visits?warehouseId=1"), &user, StatusCode::OK).await;
    assert!(visits.as_array().unwrap().is_empty());
    let visits = call(&app, test::TestRequest::get().uri("/api/gate/visits?warehouseId=1&all=true"), &user, StatusCode::OK).await;
    assert_eq!(visits.as_array().unwrap().len(), 1);

    // Not for users without floor work.
    let office = login(&app, "hware").await;
    call(&app, test::TestRequest::get().uri("/api/gate/visits?warehouseId=1"), &office, StatusCode::FORBIDDEN).await;
}

// ------------------------------------------------------------------------------ mobile

#[actix_web::test]
async fn the_work_queue_hands_out_the_next_task() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    // The demo data has a pending count in warehouse 1 (seed 9003).
    let task = call(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1&kinds=COUNT"), &user, StatusCode::OK).await;
    assert_eq!(task["kind"], "COUNT");
    let key = task["key"].as_str().unwrap();
    let resp = test::call_service(
        &app,
        test::TestRequest::get().uri(&format!("/api/mobile/tasks/next?warehouseId=1&kinds=COUNT&skip={key}")).insert_header(bearer(&user)).to_request(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    // A received pallet is a putaway task.
    let admin = login_admin(&app).await;
    let created = call(&app, test::TestRequest::post().uri("/api/loads/asn").set_json(asn("WQ-1", None)), &admin, StatusCode::OK).await;
    let load_id = created["id"].as_i64().unwrap();
    let pallet_id: i64 = sqlx::query_scalar("SELECT id FROM pallets WHERE scan_code = 'WQ-1-P1'").fetch_one(&state.pool).await.unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load_id}/receive/{pallet_id}")), &user, StatusCode::OK).await;
    let task = call(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1&kinds=PUTAWAY"), &user, StatusCode::OK).await;
    assert_eq!((task["kind"].as_str(), task["palletId"].as_i64()), (Some("PUTAWAY"), Some(pallet_id)));
    // The load is UNLOADING, so its other pallet is a receive task.
    let task = call(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1&kinds=RECEIVE"), &user, StatusCode::OK).await;
    assert_eq!(task["scanCode"], "WQ-1-P2");

    let office = login(&app, "hware").await;
    call(&app, test::TestRequest::get().uri("/api/mobile/tasks/next?warehouseId=1"), &office, StatusCode::FORBIDDEN).await;
}

#[actix_web::test]
async fn a_replayed_offline_request_is_applied_once() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let body = json!({"warehouseId": 1, "plateNumber": "OFF-1", "driverName": "Offline Driver"});
    let send = || {
        test::TestRequest::post()
            .uri("/api/gate/check-in")
            .insert_header(bearer(&user))
            .insert_header(("X-Device-Id", "scanner-7"))
            .insert_header(("X-Client-Request-Id", "6f1c9a52-1"))
            .set_json(&body)
            .to_request()
    };
    let first = test::call_service(&app, send()).await;
    assert!(first.headers().get("x-replayed").is_none());
    let first = expect_status(first, StatusCode::OK).await;
    let second = test::call_service(&app, send()).await;
    assert_eq!(second.headers().get("x-replayed").unwrap(), "true");
    assert_eq!(expect_status(second, StatusCode::OK).await, first);
    let visits: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM container_details WHERE plate_number = 'OFF-1'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(visits, 1);

    // Without the request id the same request is a new one (and a conflict here).
    let resp = test::call_service(&app, test::TestRequest::post().uri("/api/gate/check-in").insert_header(bearer(&user)).set_json(&body).to_request()).await;
    assert_eq!(resp.status(), StatusCode::CONFLICT);
}

// ------------------------------------------------------------------------------ time zones

#[actix_web::test]
async fn shifts_follow_the_warehouse_time_zone() {
    let state = test_state().await;
    // The bootstrap's "PST" was migrated to an IANA name.
    let tz: String = sqlx::query_scalar("SELECT value FROM settings WHERE warehouse_id = 0 AND name = 'time_zone'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(tz, "America/Los_Angeles");

    sqlx::query("INSERT INTO settings (warehouse_id, name, value) VALUES (2, 'time_zone', 'America/New_York')").execute(&state.pool).await.unwrap();
    state.reload_settings().await.unwrap();
    // 2026-07-01 12:30 UTC is 08:30 in New York (EDT): shift 1, which began at 12:00 UTC.
    let now = chrono::DateTime::parse_from_rfc3339("2026-07-01T12:30:00Z").unwrap().with_timezone(&chrono::Utc);
    let ((start, end), _) = crate::common::current_and_prior_shift(&state, 2, now).unwrap();
    assert_eq!((start.to_rfc3339(), end.to_rfc3339()), ("2026-07-01T12:00:00+00:00".to_string(), "2026-07-01T20:00:00+00:00".to_string()));

    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({"warehouseId": 1, "name": "time_zone", "value": "Mars/Base"})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({"warehouseId": 1, "name": "time_zone", "value": "Europe/Berlin"})), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({"warehouseId": 1, "name": "country_code", "value": "english"})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/settings").set_json(json!({"warehouseId": 1, "name": "country_code", "value": "de-DE"})), &admin, StatusCode::OK).await;
}
