//! Sign-in, users, roles and sessions.
//!
//! - Passwords: Argon2id. Sessions: random 256-bit tokens in an HttpOnly, SameSite=Lax cookie;
//!   only a SHA-256 of the token is stored, so a copied database cannot be used to sign in.
//! - Every /api call except health, status, setup and login needs a session. State-changing
//!   calls also need the `x-ferro-csrf` header, which a cross-site form or image cannot send.
//! - Roles: owner > admin > editor > viewer. Public webhooks (/webhook/...) stay open.

use crate::api::{ApiErr, AppState, R};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{ConnectInfo, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Extension, Json, Router,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

pub const COOKIE: &str = "ferro_session";
const SESSION_DAYS: i64 = 14;
const MIN_PASSWORD: usize = 10;
pub const ROLES: [&str; 4] = ["owner", "admin", "editor", "viewer"];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
    pub disabled: bool,
    pub created_at: String,
    pub last_login_at: Option<String>,
}

fn bad(msg: &str) -> ApiErr {
    ApiErr(StatusCode::BAD_REQUEST, msg.to_string())
}

pub fn hash_password(pw: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| anyhow::anyhow!("password hashing failed: {e}"))
}

fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash).map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok()).unwrap_or(false)
}

fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn check_password(pw: &str) -> R<()> {
    if pw.chars().count() < MIN_PASSWORD {
        return Err(bad(&format!("Use at least {MIN_PASSWORD} characters for the password.")));
    }
    Ok(())
}

fn check_email(email: &str) -> R<String> {
    let e = email.trim().to_lowercase();
    if e.len() < 3 || !e.contains('@') || e.contains(' ') {
        return Err(bad("Enter a valid email address."));
    }
    Ok(e)
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|c| {
        let (k, v) = c.trim().split_once('=')?;
        (k == COOKIE && !v.is_empty()).then(|| v.to_string())
    })
}

fn secure_cookies() -> bool {
    std::env::var("FERRO_SECURE_COOKIE").map(|v| v == "1" || v == "true").unwrap_or(false)
}

fn session_cookie(token: &str, max_age: i64) -> HeaderValue {
    let secure = if secure_cookies() { "; Secure" } else { "" };
    HeaderValue::from_str(&format!("{COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}")).unwrap()
}

fn new_session(st: &AppState, user: &User) -> R<HeaderValue> {
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let token = hex(&raw);
    let expires = (chrono::Utc::now() + chrono::Duration::days(SESSION_DAYS)).to_rfc3339();
    st.db.create_session(&token_hash(&token), &user.id, &expires)?;
    st.db.touch_login(&user.id)?;
    Ok(session_cookie(&token, SESSION_DAYS * 86400))
}

fn client_ip(req_headers: &HeaderMap, peer: Option<SocketAddr>) -> Option<String> {
    // Only trust X-Forwarded-For when explicitly configured to sit behind a proxy.
    if std::env::var("FERRO_TRUST_PROXY").map(|v| v == "1").unwrap_or(false) {
        if let Some(f) = req_headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            return f.split(',').next().map(|s| s.trim().to_string());
        }
    }
    peer.map(|p| p.ip().to_string())
}

// ---------- login throttling: 8 failures per email per 15 minutes

static FAILS: Mutex<Option<HashMap<String, (u32, Instant)>>> = Mutex::new(None);
const MAX_FAILS: u32 = 8;
const WINDOW: Duration = Duration::from_secs(15 * 60);

fn throttled(key: &str) -> bool {
    let mut g = FAILS.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    match m.get(key) {
        Some((n, t)) if t.elapsed() < WINDOW => *n >= MAX_FAILS,
        _ => false,
    }
}
fn record_fail(key: &str) {
    let mut g = FAILS.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    let e = m.entry(key.to_string()).or_insert((0, Instant::now()));
    if e.1.elapsed() >= WINDOW { *e = (0, Instant::now()); }
    e.0 += 1;
}
fn clear_fails(key: &str) {
    if let Some(m) = FAILS.lock().unwrap().as_mut() { m.remove(key); }
}

// ---------- middleware

fn is_public(path: &str) -> bool {
    matches!(path, "/api/health" | "/api/auth/status" | "/api/auth/setup" | "/api/auth/login")
        || path.starts_with("/webhook/")
        || (!path.starts_with("/api/") && !path.starts_with("/webhook-test/"))
}

/// What each role may do. Fine-grained checks (e.g. only an owner can make owners) live in the handlers.
pub fn allowed(role: &str, method: &Method, path: &str) -> bool {
    let read = method == Method::GET || method == Method::HEAD;
    let self_service = path == "/api/auth/logout" || path == "/api/auth/password";
    match role {
        "owner" | "admin" => true,
        "editor" => {
            !(path.starts_with("/api/users") || path.starts_with("/api/audit")
                || (path == "/api/ai" && !read))
        }
        "viewer" => (read && !path.starts_with("/api/users") && !path.starts_with("/api/audit")) || self_service,
        _ => false,
    }
}

/// Audit action name for a successful state-changing API call.
fn action_for(method: &Method, path: &str) -> Option<(&'static str, Option<String>)> {
    let seg: Vec<&str> = path.trim_start_matches("/api/").split('/').collect();
    let id = seg.get(1).map(|s| s.to_string());
    Some(match (method.as_str(), seg.as_slice()) {
        ("POST", ["workflows"]) => ("workflow.create", None),
        ("PUT", ["workflows", _]) => ("workflow.update", id),
        ("DELETE", ["workflows", _]) => ("workflow.delete", id),
        ("POST", ["workflows", _, "run"]) => ("workflow.run", id),
        ("POST", ["run"]) => ("workflow.test", None),
        ("POST", ["credentials"]) => ("credential.create", None),
        ("PUT", ["credentials", _]) => ("credential.update", id),
        ("DELETE", ["credentials", _]) => ("credential.delete", id),
        ("PUT", ["ai"]) => ("ai.settings.update", None),
        ("DELETE", ["ai"]) => ("ai.settings.remove", None),
        ("POST", ["ai", "build"]) => ("ai.build", None),
        ("POST", ["import", "n8n"]) => ("workflow.import", None),
        ("POST", ["users"]) => ("user.create", None),
        ("PUT", ["users", _]) => ("user.update", id),
        ("DELETE", ["users", _]) => ("user.delete", id),
        ("POST", ["users", _, "password"]) => ("user.password_reset", id),
        ("POST", ["marketplace", _, "install"]) => ("marketplace.install", id),
        _ => return None,
    })
}

pub async fn guard(State(st): State<AppState>, mut req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0);
    let ip = client_ip(req.headers(), peer);
    req.extensions_mut().insert(ClientIp(ip.clone()));

    let mutating = !(method == Method::GET || method == Method::HEAD || method == Method::OPTIONS);
    if path.starts_with("/api/") && mutating && req.headers().get("x-ferro-csrf").is_none() {
        return ApiErr(StatusCode::FORBIDDEN, "missing x-ferro-csrf header".into()).into_response();
    }
    if is_public(&path) {
        return next.run(req).await;
    }
    let user = match cookie_token(req.headers()).map(|t| st.db.session_user(&token_hash(&t))) {
        Some(Ok(Some(u))) => u,
        Some(Err(e)) => return ApiErr::from(e).into_response(),
        _ => return ApiErr(StatusCode::UNAUTHORIZED, "Sign in to continue.".into()).into_response(),
    };
    if !allowed(&user.role, &method, &path) {
        return ApiErr(StatusCode::FORBIDDEN, format!("Your role ({}) cannot do this.", user.role)).into_response();
    }
    req.extensions_mut().insert(user.clone());
    let res = next.run(req).await;
    if mutating && res.status().is_success() {
        if let Some((action, target)) = action_for(&method, &path) {
            crate::pro::audit(&st.db, Some(&user), action, target.as_deref(), None, ip.as_deref());
        }
    }
    res
}

#[derive(Clone)]
pub struct ClientIp(pub Option<String>);

// ---------- handlers

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/auth/status", get(status))
        .route("/api/auth/setup", post(setup))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/password", post(change_password))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/users/:id", put(update_user).delete(delete_user))
        .route("/api/users/:id/password", post(reset_password))
}

async fn status(State(st): State<AppState>, headers: HeaderMap) -> R<Json<Value>> {
    let setup_required = st.db.count_users()? == 0;
    let user = cookie_token(&headers).and_then(|t| st.db.session_user(&token_hash(&t)).ok().flatten());
    Ok(Json(json!({ "setupRequired": setup_required, "user": user, "edition": crate::pro::EDITION })))
}

#[derive(Deserialize)]
struct SetupReq { name: String, email: String, password: String }

/// First start only: create the owner account. Refused once any user exists.
async fn setup(State(st): State<AppState>, Extension(ip): Extension<ClientIp>, Json(r): Json<SetupReq>) -> R<Response> {
    if st.db.count_users()? > 0 {
        return Err(ApiErr(StatusCode::CONFLICT, "Setup is already complete. Sign in instead.".into()));
    }
    let email = check_email(&r.email)?;
    check_password(&r.password)?;
    let name = if r.name.trim().is_empty() { email.split('@').next().unwrap_or("Owner").to_string() } else { r.name.trim().to_string() };
    let user = User { id: uuid::Uuid::new_v4().to_string(), email, name, role: "owner".into(), disabled: false, created_at: chrono::Utc::now().to_rfc3339(), last_login_at: None };
    st.db.create_user(&user, &hash_password(&r.password)?)?;
    let cookie = new_session(&st, &user)?;
    crate::pro::audit(&st.db, Some(&user), "auth.setup", None, None, ip.0.as_deref());
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "user": user }))).into_response())
}

#[derive(Deserialize)]
struct LoginReq { email: String, password: String }

async fn login(State(st): State<AppState>, Extension(ip): Extension<ClientIp>, Json(r): Json<LoginReq>) -> R<Response> {
    let email = r.email.trim().to_lowercase();
    if throttled(&email) {
        return Err(ApiErr(StatusCode::TOO_MANY_REQUESTS, "Too many failed attempts. Try again in 15 minutes.".into()));
    }
    let found = st.db.user_for_login(&email)?;
    // Verify against a dummy hash for unknown emails so timing does not reveal which accounts exist.
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let dummy = DUMMY.get_or_init(|| {
        let mut raw = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut raw);
        hash_password(&hex(&raw)).unwrap_or_default()
    });
    let ok = match &found {
        Some((u, h)) => verify_password(&r.password, h) && !u.disabled,
        None => { let _ = verify_password(&r.password, dummy); false }
    };
    if !ok {
        record_fail(&email);
        crate::pro::audit(&st.db, None, "auth.login_failed", None, Some(&email), ip.0.as_deref());
        return Err(ApiErr(StatusCode::UNAUTHORIZED, "Email or password is incorrect.".into()));
    }
    clear_fails(&email);
    let user = found.unwrap().0;
    let cookie = new_session(&st, &user)?;
    crate::pro::audit(&st.db, Some(&user), "auth.login", None, None, ip.0.as_deref());
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "user": user }))).into_response())
}

async fn logout(State(st): State<AppState>, Extension(user): Extension<User>, Extension(ip): Extension<ClientIp>, headers: HeaderMap) -> R<Response> {
    if let Some(t) = cookie_token(&headers) { st.db.delete_session(&token_hash(&t))?; }
    crate::pro::audit(&st.db, Some(&user), "auth.logout", None, None, ip.0.as_deref());
    Ok(([(header::SET_COOKIE, session_cookie("", 0))], Json(json!({ "ok": true }))).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PasswordReq { current_password: String, new_password: String }

async fn change_password(State(st): State<AppState>, Extension(user): Extension<User>, Extension(ip): Extension<ClientIp>, headers: HeaderMap, Json(r): Json<PasswordReq>) -> R<Json<Value>> {
    let hash = st.db.password_hash(&user.id)?.unwrap_or_default();
    if !verify_password(&r.current_password, &hash) {
        return Err(bad("The current password is incorrect."));
    }
    check_password(&r.new_password)?;
    st.db.set_password(&user.id, &hash_password(&r.new_password)?)?;
    // Sign out every other device.
    let keep = cookie_token(&headers).map(|t| token_hash(&t));
    st.db.delete_user_sessions(&user.id, keep.as_deref())?;
    crate::pro::audit(&st.db, Some(&user), "auth.password_change", None, None, ip.0.as_deref());
    Ok(Json(json!({ "ok": true })))
}

async fn list_users(State(st): State<AppState>) -> R<Json<Vec<User>>> {
    Ok(Json(st.db.list_users()?))
}

#[derive(Deserialize)]
struct CreateUserReq { name: String, email: String, role: String, password: String }

async fn create_user(State(st): State<AppState>, Extension(me): Extension<User>, Json(r): Json<CreateUserReq>) -> R<Json<User>> {
    let email = check_email(&r.email)?;
    check_password(&r.password)?;
    if !ROLES.contains(&r.role.as_str()) { return Err(bad("Unknown role.")); }
    if r.role == "owner" && me.role != "owner" { return Err(ApiErr(StatusCode::FORBIDDEN, "Only an owner can add owners.".into())); }
    if st.db.user_for_login(&email)?.is_some() { return Err(ApiErr(StatusCode::CONFLICT, "A user with this email already exists.".into())); }
    let user = User {
        id: uuid::Uuid::new_v4().to_string(), email: email.clone(),
        name: if r.name.trim().is_empty() { email.split('@').next().unwrap_or("User").into() } else { r.name.trim().into() },
        role: r.role, disabled: false, created_at: chrono::Utc::now().to_rfc3339(), last_login_at: None,
    };
    st.db.create_user(&user, &hash_password(&r.password)?)?;
    Ok(Json(user))
}

#[derive(Deserialize)]
struct UpdateUserReq { name: String, role: String, disabled: bool }

fn owners_left(st: &AppState, excluding: &str) -> R<usize> {
    Ok(st.db.list_users()?.iter().filter(|u| u.role == "owner" && !u.disabled && u.id != excluding).count())
}

async fn update_user(State(st): State<AppState>, Extension(me): Extension<User>, Path(id): Path<String>, Json(r): Json<UpdateUserReq>) -> R<Json<User>> {
    let target = st.db.get_user(&id)?.ok_or_else(|| ApiErr(StatusCode::NOT_FOUND, "user not found".into()))?;
    if !ROLES.contains(&r.role.as_str()) { return Err(bad("Unknown role.")); }
    if (target.role == "owner" || r.role == "owner") && me.role != "owner" {
        return Err(ApiErr(StatusCode::FORBIDDEN, "Only an owner can change owners.".into()));
    }
    if target.role == "owner" && (r.role != "owner" || r.disabled) && owners_left(&st, &id)? == 0 {
        return Err(bad("Keep at least one active owner."));
    }
    st.db.update_user(&id, r.name.trim(), &r.role, r.disabled)?;
    if r.disabled { st.db.delete_user_sessions(&id, None)?; }
    Ok(Json(st.db.get_user(&id)?.unwrap()))
}

async fn delete_user(State(st): State<AppState>, Extension(me): Extension<User>, Path(id): Path<String>) -> R<Json<Value>> {
    let target = st.db.get_user(&id)?.ok_or_else(|| ApiErr(StatusCode::NOT_FOUND, "user not found".into()))?;
    if id == me.id { return Err(bad("You cannot delete your own account.")); }
    if target.role == "owner" && (me.role != "owner" || owners_left(&st, &id)? == 0) {
        return Err(bad("Only an owner can delete an owner, and one owner must remain."));
    }
    st.db.delete_user(&id)?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
struct ResetReq { password: String }

async fn reset_password(State(st): State<AppState>, Extension(me): Extension<User>, Path(id): Path<String>, Json(r): Json<ResetReq>) -> R<Json<Value>> {
    let target = st.db.get_user(&id)?.ok_or_else(|| ApiErr(StatusCode::NOT_FOUND, "user not found".into()))?;
    if target.role == "owner" && me.role != "owner" { return Err(ApiErr(StatusCode::FORBIDDEN, "Only an owner can reset an owner's password.".into())); }
    check_password(&r.password)?;
    st.db.set_password(&id, &hash_password(&r.password)?)?;
    st.db.delete_user_sessions(&id, None)?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles() {
        let g = Method::GET; let p = Method::POST; let d = Method::DELETE; let u = Method::PUT;
        assert!(allowed("viewer", &g, "/api/workflows"));
        assert!(!allowed("viewer", &p, "/api/workflows"));
        assert!(allowed("viewer", &p, "/api/auth/logout"));
        assert!(!allowed("viewer", &g, "/api/users"));
        assert!(allowed("editor", &p, "/api/workflows"));
        assert!(allowed("editor", &g, "/api/ai"));
        assert!(!allowed("editor", &u, "/api/ai"));
        assert!(!allowed("editor", &d, "/api/users/x"));
        assert!(allowed("admin", &p, "/api/users"));
        assert!(!allowed("ghost", &g, "/api/workflows"));
    }
    #[test]
    fn hashing_and_public_paths() {
        let mut raw = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut raw);
        let sample = hex(&raw);
        let h = hash_password(&sample).unwrap();
        assert!(verify_password(&sample, &h));
        assert!(!verify_password(&sample[1..], &h));
        assert!(is_public("/webhook/lead") && is_public("/") && is_public("/api/auth/login"));
        assert!(!is_public("/webhook-test/lead") && !is_public("/api/workflows"));
    }
}
