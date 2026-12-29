//! Single sign-on with OpenID Connect for office users (agent_docs/design.md §15.3). Floor
//! workers keep badge + PIN.
//!
//! The authorization code flow with PKCE:
//! 1. `GET /api/sso/login?tenant=` saves a random state, nonce and PKCE verifier in a short-lived
//!    signed cookie and redirects to the provider.
//! 2. The provider sends the browser to `GET /api/sso/callback?code&state`. The state must match
//!    the cookie; the code is exchanged at the token endpoint (with the client secret and the
//!    verifier). The ID token's signature is checked against the provider's keys (`jwks_uri`,
//!    RS256 or ES256; design.md §24.2), then its issuer, audience, expiry and nonce.
//!    `OIDC_SKIP_SIGNATURE_CHECK` turns the signature check off for a provider whose keys can't be
//!    read. The discovery document and the keys are cached.
//! 3. The user is found by their provider subject, else by verified email (and linked), else
//!    created with the `user` role if `OIDC_AUTO_CREATE` is on. The usual login cookie is set and
//!    the browser goes to `/login?sso=1`, where the web app reads `/api/me`.

use std::collections::HashMap;
use std::time::Duration;

use actix_web::cookie::{time::Duration as CookieDuration, Cookie, SameSite};
use actix_web::{get, http::header, web, Error, HttpRequest, HttpResponse};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

use crate::auth::domain::User;
use crate::common::{AppState, ServiceError};
use crate::config::OidcConfig;
use crate::tenancy::{self, TenantRegistry};

const STATE_COOKIE: &str = "sso_state";
const STATE_LIFETIME_MIN: i64 = 10;

/// Whether single sign-on is on, for the login page.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SsoConfig {
    pub enabled: bool,
    pub label: Option<String>,
}

/// What the state cookie holds between the redirect and the callback (signed with JWT_SECRET).
#[derive(Debug, Serialize, Deserialize)]
struct PendingLogin {
    state: String,
    nonce: String,
    verifier: String,
    tenant: String,
    exp: usize,
}

#[derive(Debug, Clone, Deserialize)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: Option<String>,
    jwks_uri: Option<String>,
}

/// What a sign-in that fails the signature check is told.
const UNVERIFIED: &str = "The sign-in couldn't be verified";

/// Discovery documents by issuer, with when they were fetched.
static DISCOVERY: std::sync::LazyLock<std::sync::Mutex<HashMap<String, (Discovery, std::time::Instant)>>> = std::sync::LazyLock::new(Default::default);

/// The provider's keys by `jwks_uri`: the set, and when a token last made us fetch it again for a
/// key id it didn't have.
static KEYS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, (jsonwebtoken::jwk::JwkSet, Option<std::time::Instant>)>>> =
    std::sync::LazyLock::new(Default::default);

/// Keys are fetched again for an unknown key id at most this often.
const KEY_REFETCH_SECS: u64 = 60;

async fn fetch_keys(uri: &str) -> Result<jsonwebtoken::jwk::JwkSet, String> {
    let response = http_client()?.get(uri).send().await.map_err(|e| format!("Couldn't reach the identity provider's keys: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("The identity provider's keys answered {}", response.status()));
    }
    response.json().await.map_err(|e| format!("The identity provider's keys are invalid: {e}"))
}

/// The key that signed a token: from the cache, or fetched when the token names a key id the
/// cache doesn't have (the provider rotated its keys).
async fn signing_key(uri: &str, kid: Option<&str>) -> Result<jsonwebtoken::jwk::Jwk, String> {
    let find = |set: &jsonwebtoken::jwk::JwkSet| match kid {
        Some(kid) => set.find(kid).cloned(),
        None if set.keys.len() == 1 => set.keys.first().cloned(),
        None => None,
    };
    let cached = KEYS.lock().unwrap_or_else(|p| p.into_inner()).get(uri).cloned();
    let refetch = match &cached {
        Some((set, _)) if find(set).is_some() => return Ok(find(set).expect("just found")),
        Some((_, Some(at))) => at.elapsed().as_secs() >= KEY_REFETCH_SECS,
        _ => true,
    };
    if !refetch {
        return Err(format!("{UNVERIFIED}: the token names a key the provider doesn't publish"));
    }
    let set = fetch_keys(uri).await?;
    let found = find(&set);
    let refetched = cached.is_some().then(std::time::Instant::now);
    KEYS.lock().unwrap_or_else(|p| p.into_inner()).insert(uri.to_string(), (set, refetched));
    found.ok_or_else(|| format!("{UNVERIFIED}: the token names a key the provider doesn't publish"))
}

/// Checks an ID token's signature against the provider's published keys. Only RS256 and ES256 are
/// accepted: an unsigned (`alg: none`) or HMAC-signed token is refused.
async fn verify_signature(id_token: &str, jwks_uri: Option<&str>) -> Result<(), String> {
    use jsonwebtoken::Algorithm;
    let header = jsonwebtoken::decode_header(id_token).map_err(|_| format!("{UNVERIFIED}: the token isn't signed"))?;
    if !matches!(header.alg, Algorithm::RS256 | Algorithm::ES256) {
        return Err(format!("{UNVERIFIED}: tokens signed with {:?} aren't accepted", header.alg));
    }
    let uri = jwks_uri.ok_or_else(|| format!("{UNVERIFIED}: the identity provider publishes no keys (jwks_uri)"))?;
    let jwk = signing_key(uri, header.kid.as_deref()).await?;
    let key = DecodingKey::from_jwk(&jwk).map_err(|e| format!("{UNVERIFIED}: {e}"))?;
    let mut validation = Validation::new(header.alg);
    // The claims are checked by check_id_token.
    validation.validate_exp = false;
    validation.validate_aud = false;
    validation.required_spec_claims.clear();
    decode::<serde_json::Value>(id_token, &key, &validation).map_err(|_| format!("{UNVERIFIED}: the signature doesn't match"))?;
    Ok(())
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    id_token: Option<String>,
    access_token: Option<String>,
}

/// The ID token claims we use.
#[derive(Debug, Deserialize)]
pub struct IdClaims {
    pub iss: String,
    pub sub: String,
    #[serde(deserialize_with = "audience")]
    pub aud: Vec<String>,
    pub exp: i64,
    pub nonce: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
    pub given_name: Option<String>,
    pub family_name: Option<String>,
    pub preferred_username: Option<String>,
}

fn audience<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Aud {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Aud::deserialize(d)? {
        Aud::One(a) => vec![a],
        Aud::Many(a) => a,
    })
}

fn random_token() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

/// The PKCE S256 challenge for a verifier.
pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Reads an ID token's claims and checks issuer, audience, expiry and nonce.
pub fn check_id_token(id_token: &str, oidc: &OidcConfig, issuer: &str, nonce: &str) -> Result<IdClaims, String> {
    let payload = id_token.split('.').nth(1).ok_or("The ID token is malformed")?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).map_err(|_| "The ID token is malformed")?;
    let claims: IdClaims = serde_json::from_slice(&bytes).map_err(|e| format!("The ID token is malformed: {e}"))?;
    if claims.iss.trim_end_matches('/') != issuer.trim_end_matches('/') {
        return Err(format!("The ID token is from {}, not {issuer}", claims.iss));
    }
    if !claims.aud.iter().any(|a| *a == oidc.client_id) {
        return Err("The ID token is for another client".to_string());
    }
    if claims.exp < chrono::Utc::now().timestamp() {
        return Err("The ID token has expired".to_string());
    }
    if claims.nonce.as_deref() != Some(nonce) {
        return Err("The ID token's nonce doesn't match".to_string());
    }
    Ok(claims)
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())
}

/// The provider's discovery document, cached for `oidc_discovery_cache_minutes` (60).
async fn discover(oidc: &OidcConfig, app_state: &AppState) -> Result<Discovery, String> {
    let minutes = app_state.get_setting_as_i64_or_default(0, "oidc_discovery_cache_minutes", 60).max(0) as u64;
    if let Some((doc, at)) = DISCOVERY.lock().unwrap_or_else(|p| p.into_inner()).get(&oidc.issuer) {
        if at.elapsed().as_secs() < minutes * 60 {
            return Ok(doc.clone());
        }
    }
    let doc = fetch_discovery(oidc).await?;
    DISCOVERY.lock().unwrap_or_else(|p| p.into_inner()).insert(oidc.issuer.clone(), (doc.clone(), std::time::Instant::now()));
    Ok(doc)
}

async fn fetch_discovery(oidc: &OidcConfig) -> Result<Discovery, String> {
    let url = format!("{}/.well-known/openid-configuration", oidc.issuer);
    let response = http_client()?.get(&url).send().await.map_err(|e| format!("Couldn't reach the identity provider: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("The identity provider's discovery document answered {}", response.status()));
    }
    response.json().await.map_err(|e| format!("The identity provider's discovery document is invalid: {e}"))
}

fn state_cookie<'a>(value: String, max_age: CookieDuration, app_state: &AppState) -> Cookie<'a> {
    Cookie::build(STATE_COOKIE, value)
        .path("/api/sso")
        .max_age(max_age)
        .http_only(true)
        .secure(app_state.config.cookie_secure)
        // The provider redirects back with a top-level GET, which Lax allows.
        .same_site(SameSite::Lax)
        .finish()
}

fn redirect(location: &str) -> HttpResponse {
    HttpResponse::Found().insert_header((header::LOCATION, location.to_string())).finish()
}

/// Back to the login page with an error for it to show.
fn fail(message: &str) -> HttpResponse {
    warn!("Single sign-on failed: {message}");
    let mut url = url::Url::parse("http://x/login").expect("static URL");
    url.query_pairs_mut().append_pair("sso_error", message);
    redirect(&format!("/login?{}", url.query().unwrap_or_default()))
}

/// Single sign-on settings for the login page
#[utoipa::path(get, tag = "Authentication", path = "/api/sso/config", responses((status = 200, body = SsoConfig)))]
#[get("/sso/config")]
pub async fn get_sso_config(app_state: web::Data<AppState>) -> HttpResponse {
    let oidc = app_state.config.oidc.as_ref();
    HttpResponse::Ok().json(SsoConfig { enabled: oidc.is_some(), label: oidc.map(|o| o.label.clone()) })
}

/// Start single sign-on: redirects to the identity provider
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/sso/login",
    params(("tenant" = Option<String>, Query, description = "The tenant to sign in to (default: the default tenant)")),
    responses((status = 302, description = "To the identity provider"), (status = 404, description = "Single sign-on is off")),
)]
#[get("/sso/login")]
pub async fn get_sso_login(
    web::Query(query): web::Query<HashMap<String, String>>,
    app_state: web::Data<AppState>,
    registry: Option<web::Data<TenantRegistry>>,
) -> Result<HttpResponse, Error> {
    let oidc = app_state.config.oidc.clone().ok_or_else(|| ServiceError::NotFound("Single sign-on".to_string()))?;
    let tenant = tenancy::normalize(query.get("tenant").map(String::as_str).unwrap_or("")).to_string();
    if tenant != tenancy::DEFAULT_TENANT && registry.as_ref().and_then(|r| r.get(&tenant)).is_none() {
        return Err(ServiceError::BadRequest(format!("Unknown tenant {tenant}")).into());
    }
    let discovery = match discover(&oidc, &app_state).await {
        Ok(d) => d,
        Err(e) => return Ok(fail(&e)),
    };
    let pending = PendingLogin {
        state: random_token(),
        nonce: random_token(),
        verifier: random_token(),
        tenant,
        exp: (chrono::Utc::now() + chrono::Duration::minutes(STATE_LIFETIME_MIN)).timestamp() as usize,
    };
    let mut url = url::Url::parse(&discovery.authorization_endpoint)
        .map_err(|_| ServiceError::InternalServerError("The identity provider's authorization endpoint is invalid".to_string()))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &oidc.client_id)
        .append_pair("redirect_uri", &oidc.redirect_url)
        .append_pair("scope", "openid email profile")
        .append_pair("state", &pending.state)
        .append_pair("nonce", &pending.nonce)
        .append_pair("code_challenge", &pkce_challenge(&pending.verifier))
        .append_pair("code_challenge_method", "S256");
    let key = EncodingKey::from_secret(app_state.config.jwt_secret.as_ref()).map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    let cookie_value = encode(&Header::default(), &pending, &key).map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    Ok(HttpResponse::Found()
        .cookie(state_cookie(cookie_value, CookieDuration::minutes(STATE_LIFETIME_MIN), &app_state))
        .insert_header((header::LOCATION, url.to_string()))
        .finish())
}

async fn exchange_code(oidc: &OidcConfig, discovery: &Discovery, code: &str, pending: &PendingLogin) -> Result<IdClaims, String> {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("code", code)
        .append_pair("redirect_uri", &oidc.redirect_url)
        .append_pair("client_id", &oidc.client_id)
        .append_pair("client_secret", &oidc.client_secret)
        .append_pair("code_verifier", &pending.verifier)
        .finish();
    let client = http_client()?;
    let response = client
        .post(&discovery.token_endpoint)
        .header(header::CONTENT_TYPE.as_str(), "application/x-www-form-urlencoded")
        .header(header::ACCEPT.as_str(), "application/json")
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Couldn't reach the identity provider: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("The identity provider refused the sign-in ({})", response.status()));
    }
    let tokens: TokenResponse = response.json().await.map_err(|e| format!("The identity provider's answer is invalid: {e}"))?;
    let id_token = tokens.id_token.ok_or("The identity provider sent no ID token")?;
    if !oidc.skip_signature_check {
        verify_signature(&id_token, discovery.jwks_uri.as_deref()).await?;
    }
    let mut claims = check_id_token(&id_token, oidc, &discovery.issuer, &pending.nonce)?;

    // Some providers put the email only in userinfo.
    if claims.email.is_none() {
        if let (Some(endpoint), Some(access)) = (&discovery.userinfo_endpoint, &tokens.access_token) {
            #[derive(Deserialize)]
            struct UserInfo {
                sub: String,
                email: Option<String>,
                email_verified: Option<bool>,
            }
            if let Ok(resp) = client.get(endpoint).bearer_auth(access).send().await {
                if let Ok(info) = resp.json::<UserInfo>().await {
                    if info.sub == claims.sub {
                        claims.email = info.email;
                        claims.email_verified = info.email_verified;
                    }
                }
            }
        }
    }
    Ok(claims)
}

const USER_COLUMNS: &str = "id, username, password, email_address, role, first_name, last_name, created_at, updated_at, created_by, updated_by, active";

/// The account for a provider identity: linked before, else by verified email, else new.
pub async fn find_or_link_user(claims: &IdClaims, auto_create: bool, pool: &sqlx::SqlitePool) -> Result<User, String> {
    let subject = format!("{}|{}", claims.iss.trim_end_matches('/'), claims.sub);
    let db = |e: sqlx::Error| e.to_string();
    let linked: Option<User> = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {USER_COLUMNS} FROM users WHERE sso_subject = ? AND active AND role <> 'carrier'")))
        .bind(&subject)
        .fetch_optional(pool)
        .await
        .map_err(db)?;
    if let Some(user) = linked {
        return Ok(user);
    }
    let email = claims.email.as_deref().filter(|_| claims.email_verified != Some(false)).ok_or("Your account at the identity provider has no verified email address")?;
    let by_email: Option<User> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {USER_COLUMNS} FROM users WHERE lower(email_address) = lower(?) AND active AND sso_subject IS NULL AND role <> 'carrier'")))
            .bind(email)
            .fetch_optional(pool)
            .await
            .map_err(db)?;
    if let Some(user) = by_email {
        sqlx::query("UPDATE users SET sso_subject = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(&subject).bind(user.id).execute(pool).await.map_err(db)?;
        info!("Linked user {} to {subject}", user.id);
        return Ok(user);
    }
    if !auto_create {
        return Err(format!("No OpenWMS account uses {email}; ask an admin to create one"));
    }
    let base = claims.preferred_username.clone().unwrap_or_else(|| email.split('@').next().unwrap_or(email).to_string());
    let username = format!("{}-{}", base.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').take(48).collect::<String>(), &uuid::Uuid::new_v4().simple().to_string()[..6]);
    // A random password nobody knows: the account signs in through the provider.
    let password = crate::auth::service::hash_secret(&random_token());
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO users (username, email_address, first_name, last_name, password, role, sso_subject) VALUES (?, ?, ?, ?, ?, 'user', ?) RETURNING id")
        .bind(&username)
        .bind(email)
        .bind(claims.given_name.clone().unwrap_or_default())
        .bind(claims.family_name.clone().unwrap_or_default())
        .bind(password)
        .bind(&subject)
        .fetch_one(pool)
        .await
        .map_err(db)?
        ;
    info!("Created user {id} ({username}) from single sign-on");
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {USER_COLUMNS} FROM users WHERE id = ?"))).bind(id).fetch_one(pool).await.map_err(db)
}

/// The identity provider's redirect back
#[utoipa::path(
    get,
    tag = "Authentication",
    path = "/api/sso/callback",
    params(("code" = String, Query, description = "From the provider"), ("state" = String, Query, description = "From the provider")),
    responses((status = 302, description = "To `/login?sso=1` with the login cookie set, or `/login?sso_error=...`")),
)]
#[get("/sso/callback")]
pub async fn get_sso_callback(
    req: HttpRequest,
    web::Query(query): web::Query<HashMap<String, String>>,
    app_state: web::Data<AppState>,
    registry: Option<web::Data<TenantRegistry>>,
) -> Result<HttpResponse, Error> {
    let Some(oidc) = app_state.config.oidc.clone() else { return Err(ServiceError::NotFound("Single sign-on".to_string()).into()) };
    if let Some(error) = query.get("error") {
        return Ok(fail(&format!("The identity provider said: {}", query.get("error_description").unwrap_or(error))));
    }
    let Some(cookie) = req.cookie(STATE_COOKIE) else { return Ok(fail("The sign-in took too long or was started elsewhere; try again")) };
    let key = DecodingKey::from_secret(app_state.config.jwt_secret.as_ref()).map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    let Ok(pending) = decode::<PendingLogin>(cookie.value(), &key, &Validation::default()).map(|d| d.claims) else {
        return Ok(fail("The sign-in took too long; try again"));
    };
    if query.get("state") != Some(&pending.state) {
        return Ok(fail("The sign-in response doesn't match this browser; try again"));
    }
    let Some(code) = query.get("code") else { return Ok(fail("The identity provider sent no code")) };

    // The tenant chosen when sign-in started.
    let state = if pending.tenant == app_state.tenant {
        app_state.clone()
    } else {
        match registry.as_ref().and_then(|r| r.get(&pending.tenant)) {
            Some(s) => s.clone(),
            None => return Ok(fail("Unknown tenant")),
        }
    };

    let discovery = match discover(&oidc, &app_state).await {
        Ok(d) => d,
        Err(e) => return Ok(fail(&e)),
    };
    let claims = match exchange_code(&oidc, &discovery, code, &pending).await {
        Ok(c) => c,
        Err(e) => return Ok(fail(&e)),
    };
    let user = match find_or_link_user(&claims, oidc.auto_create, &state.pool).await {
        Ok(u) => u,
        Err(e) => return Ok(fail(&e)),
    };
    crate::auth::events::record(&state, Some(user.id), crate::auth::events::LOGIN, false, None)
        .await
        .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;

    // The usual login cookie, then back to the web app.
    let login = crate::auth::login_response(user, &state, crate::auth::sessions::WEB, None).await?;
    let mut response = redirect("/login?sso=1");
    for cookie in login.cookies() {
        response.add_cookie(&cookie.into_owned()).map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    }
    response.add_removal_cookie(&state_cookie(String::new(), CookieDuration::ZERO, &state)).map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    Ok(response)
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_sso_config).service(get_sso_login).service(get_sso_callback);
}
