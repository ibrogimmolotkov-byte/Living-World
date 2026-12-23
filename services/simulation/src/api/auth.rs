use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{COOKIE, HOST, ORIGIN, REFERER, RETRY_AFTER, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::config::AppConfig;
use crate::simulation::engine::SimulationEngine;

pub const SESSION_COOKIE_NAME: &str = "lw_session";
const SESSION_TTL_SECONDS: i64 = 7 * 24 * 3600;
const DEFAULT_LOGIN_MAX_ATTEMPTS: usize = 5;
const DEFAULT_LOGIN_WINDOW: Duration = Duration::from_secs(60);
const DEFAULT_LOGIN_LOCKOUT: Duration = Duration::from_secs(60);

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone)]
pub struct AuthenticatedSession {
    pub session_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginPayload {
    pub access_code: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatusResponse {
    pub authenticated: bool,
    pub session_id: String,
}

#[derive(Debug, Clone)]
struct AttemptBucket {
    failures: usize,
    window_started: Instant,
    locked_until: Option<Instant>,
}

/// In-memory per-client brute-force limiter for POST /api/v1/auth/login.
#[derive(Debug, Clone)]
pub struct LoginRateLimiter {
    max_attempts: usize,
    window: Duration,
    lockout: Duration,
    buckets: Arc<Mutex<HashMap<String, AttemptBucket>>>,
}

impl Default for LoginRateLimiter {
    fn default() -> Self {
        Self::new(
            DEFAULT_LOGIN_MAX_ATTEMPTS,
            DEFAULT_LOGIN_WINDOW,
            DEFAULT_LOGIN_LOCKOUT,
        )
    }
}

impl LoginRateLimiter {
    pub fn new(max_attempts: usize, window: Duration, lockout: Duration) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            window,
            lockout,
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Returns `Some(retry_after_seconds)` if the client is currently locked out.
    pub async fn check_locked(&self, key: &str) -> Option<u64> {
        let now = Instant::now();
        let mut map = self.buckets.lock().await;
        if let Some(bucket) = map.get_mut(key) {
            if let Some(until) = bucket.locked_until {
                if now < until {
                    let secs = until.duration_since(now).as_secs().max(1);
                    return Some(secs);
                }
                // Lockout expired — recover cleanly.
                bucket.locked_until = None;
                bucket.failures = 0;
                bucket.window_started = now;
            } else if now.duration_since(bucket.window_started) >= self.window {
                bucket.failures = 0;
                bucket.window_started = now;
            }
        }
        None
    }

    /// Records a failed attempt. Returns `Some(retry_after_seconds)` if lockout just triggered.
    pub async fn record_failure(&self, key: &str) -> Option<u64> {
        let now = Instant::now();
        let mut map = self.buckets.lock().await;

        // Opportunistic cleanup to keep map bounded.
        if map.len() > 2048 {
            map.retain(|_, b| {
                b.locked_until.map(|u| now < u).unwrap_or(false)
                    || now.duration_since(b.window_started) < self.window
            });
        }

        let bucket = map.entry(key.to_string()).or_insert(AttemptBucket {
            failures: 0,
            window_started: now,
            locked_until: None,
        });

        if now.duration_since(bucket.window_started) >= self.window {
            bucket.failures = 0;
            bucket.window_started = now;
        }

        bucket.failures += 1;
        if bucket.failures >= self.max_attempts {
            bucket.locked_until = Some(now + self.lockout);
            return Some(self.lockout.as_secs().max(1));
        }
        None
    }

    pub async fn record_success(&self, key: &str) {
        let mut map = self.buckets.lock().await;
        map.remove(key);
    }
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    if a_bytes.len() != b_bytes.len() {
        return false;
    }
    bool::from(a_bytes.ct_eq(b_bytes))
}

fn sign_token(secret: &str, payload: &str) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn create_signed_session_value(secret: &str, session_id: &str) -> String {
    let exp = Utc::now().timestamp() + SESSION_TTL_SECONDS;
    let payload = format!("{session_id}.{exp}");
    let sig = sign_token(secret, &payload);
    format!("{payload}.{sig}")
}

pub fn verify_signed_session_value(secret: &str, token: &str) -> Option<AuthenticatedSession> {
    let mut parts = token.split('.');
    let session_id = parts.next()?;
    let exp_str = parts.next()?;
    let provided_sig = parts.next()?;
    if parts.next().is_some() || session_id.is_empty() {
        return None;
    }

    let exp: i64 = exp_str.parse().ok()?;
    if Utc::now().timestamp() > exp {
        return None;
    }

    let payload = format!("{session_id}.{exp_str}");
    let expected_sig = sign_token(secret, &payload);
    if !constant_time_str_eq(provided_sig, &expected_sig) {
        return None;
    }

    Some(AuthenticatedSession {
        session_id: session_id.to_string(),
    })
}

pub fn extract_session_from_headers(
    headers: &HeaderMap,
    secret: &str,
) -> Option<AuthenticatedSession> {
    let cookie_header = headers.get(COOKIE)?.to_str().ok()?;
    for pair in cookie_header.split(';') {
        let trimmed = pair.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == SESSION_COOKIE_NAME {
                return verify_signed_session_value(secret, v.trim());
            }
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedOrigin {
    scheme: String,
    host: String,
    port: u16,
}

fn default_port_for_scheme(scheme: &str) -> Option<u16> {
    match scheme {
        "http" => Some(80),
        "https" => Some(443),
        _ => None,
    }
}

fn parse_host_and_port(authority: &str, default_port: u16) -> Option<(String, u16)> {
    let auth = authority.trim();
    if auth.is_empty()
        || auth.contains('@')
        || auth.contains(' ')
        || auth.contains('\\')
        || auth.contains('?')
        || auth.contains('#')
    {
        return None;
    }

    if let Some(rest) = auth.strip_prefix('[') {
        // IPv6 literal, e.g. [::1] or [::1]:8080
        let close = rest.find(']')?;
        let host = format!("[{}]", rest[..close].to_ascii_lowercase());
        let after = &rest[close + 1..];
        let port = if after.is_empty() {
            default_port
        } else {
            let p = after.strip_prefix(':')?;
            p.parse::<u16>().ok()?
        };
        return Some((host, port));
    }

    if let Some((h, p)) = auth.rsplit_once(':') {
        if h.is_empty() || h.contains(':') {
            return None;
        }
        let port = p.parse::<u16>().ok()?;
        Some((h.to_ascii_lowercase(), port))
    } else {
        Some((auth.to_ascii_lowercase(), default_port))
    }
}

/// Strictly parses an HTTP(S) Origin string into normalized (scheme, host, port).
/// Rejects paths, query strings, fragments, userinfo, and non-HTTP(S) schemes.
fn parse_origin(raw: &str) -> Option<ParsedOrigin> {
    let trimmed = raw.trim().trim_end_matches('/');
    let (scheme_raw, rest) = trimmed.split_once("://")?;
    let scheme = scheme_raw.to_ascii_lowercase();
    let default_port = default_port_for_scheme(&scheme)?;

    if rest.contains('/') || rest.contains('?') || rest.contains('#') {
        return None;
    }

    let (host, port) = parse_host_and_port(rest, default_port)?;
    Some(ParsedOrigin { scheme, host, port })
}

/// Strictly parses the origin portion (scheme, host, port) from a Referer URL.
fn parse_referer_origin(raw: &str) -> Option<ParsedOrigin> {
    let trimmed = raw.trim();
    let (scheme_raw, rest) = trimmed.split_once("://")?;
    let scheme = scheme_raw.to_ascii_lowercase();
    let default_port = default_port_for_scheme(&scheme)?;

    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    let (host, port) = parse_host_and_port(authority, default_port)?;
    Some(ParsedOrigin { scheme, host, port })
}

/// Validates whether a given parsed Origin strictly matches (scheme, hostname, port)
/// against either `config.cors_allowed_origins` or the server's same-origin `Host`
/// with the expected transport scheme (`https` when `cookie_secure` is true, else `http`).
fn is_parsed_origin_allowed(
    candidate: &ParsedOrigin,
    headers: &HeaderMap,
    config: &AppConfig,
) -> bool {
    if config
        .cors_allowed_origins
        .iter()
        .filter_map(|allowed| parse_origin(allowed))
        .any(|allowed| allowed == *candidate)
    {
        return true;
    }

    if let Some(host_hdr) = headers.get(HOST).and_then(|v| v.to_str().ok()) {
        let expected_scheme = if config.cookie_secure {
            "https"
        } else {
            "http"
        };
        if let Some(default_port) = default_port_for_scheme(expected_scheme) {
            if let Some((expected_host, expected_port)) =
                parse_host_and_port(host_hdr, default_port)
            {
                let expected = ParsedOrigin {
                    scheme: expected_scheme.to_string(),
                    host: expected_host,
                    port: expected_port,
                };
                if *candidate == expected {
                    return true;
                }
            }
        }
    }

    false
}

/// Validates whether a raw `Origin` header string is strictly allowed (scheme + host + port).
pub fn is_origin_allowed(origin: &str, headers: &HeaderMap, config: &AppConfig) -> bool {
    let Some(parsed) = parse_origin(origin) else {
        return false;
    };
    is_parsed_origin_allowed(&parsed, headers, config)
}

fn csrf_error(code: &str, message: &str) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({
            "error": {
                "code": code,
                "message": message
            }
        })),
    )
        .into_response()
}

/// Validates CSRF headers for state-changing requests.
/// Rejects requests with `Sec-Fetch-Site: cross-site`, missing BOTH `Origin` and `Referer`,
/// malformed origins, or mismatched scheme/hostname/port.
pub fn validate_csrf(headers: &HeaderMap, config: &AppConfig) -> Result<(), Response> {
    if let Some(sfs) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        if sfs.eq_ignore_ascii_case("cross-site") {
            return Err(csrf_error(
                "CSRF_BLOCKED",
                "Cross-site state-changing request rejected",
            ));
        }
    }

    if let Some(origin_hdr) = headers.get(ORIGIN) {
        let origin = origin_hdr
            .to_str()
            .map_err(|_| csrf_error("CSRF_ORIGIN_INVALID", "Invalid Origin header"))?;
        let parsed = parse_origin(origin)
            .ok_or_else(|| csrf_error("CSRF_ORIGIN_INVALID", "Malformed Origin header"))?;
        if !is_parsed_origin_allowed(&parsed, headers, config) {
            return Err(csrf_error("CSRF_ORIGIN_DENIED", "Origin not allowed"));
        }
        return Ok(());
    }

    if let Some(referer_hdr) = headers.get(REFERER) {
        let referer = referer_hdr
            .to_str()
            .map_err(|_| csrf_error("CSRF_REFERER_INVALID", "Invalid Referer header"))?;
        let parsed = parse_referer_origin(referer)
            .ok_or_else(|| csrf_error("CSRF_REFERER_INVALID", "Malformed Referer header"))?;
        if !is_parsed_origin_allowed(&parsed, headers, config) {
            return Err(csrf_error(
                "CSRF_REFERER_DENIED",
                "Referer origin not allowed",
            ));
        }
        return Ok(());
    }

    Err(csrf_error(
        "CSRF_ORIGIN_MISSING",
        "Origin or Referer header required for state-changing requests",
    ))
}

fn build_session_cookie_header(value: &str, max_age: i64, secure: bool) -> HeaderValue {
    let secure_attr = if secure { "; Secure" } else { "" };
    let cookie = format!(
        "{SESSION_COOKIE_NAME}={value}; HttpOnly; Path=/; SameSite=Lax; Max-Age={max_age}{secure_attr}"
    );
    HeaderValue::from_str(&cookie).expect("valid Set-Cookie header")
}

/// Resolves the client IP for rate limiting.
/// Always uses the actual TCP peer IP by default. `X-Forwarded-For` is honored ONLY when
/// the direct TCP peer IP is listed in `trusted_proxies`, walking right-to-left to pick
/// the nearest non-trusted hop so spoofed client-supplied entries cannot bypass limits.
fn extract_client_key(
    headers: &HeaderMap,
    connect_info: Option<&ConnectInfo<SocketAddr>>,
    trusted_proxies: &[IpAddr],
) -> String {
    let Some(ConnectInfo(addr)) = connect_info else {
        return "unknown-client".to_string();
    };
    let peer_ip = addr.ip();

    if !trusted_proxies.contains(&peer_ip) {
        return peer_ip.to_string();
    }

    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        for raw_ip in xff.split(',').rev() {
            let trimmed = raw_ip.trim();
            let Ok(ip) = trimmed.parse::<IpAddr>() else {
                // Malformed entry in forwarded chain: fail closed to TCP peer IP.
                return peer_ip.to_string();
            };
            if !trusted_proxies.contains(&ip) {
                return ip.to_string();
            }
        }
    }

    peer_ip.to_string()
}

pub async fn login_handler(
    State(engine): State<SimulationEngine>,
    headers: HeaderMap,
    connect_info: Option<axum::extract::Extension<ConnectInfo<SocketAddr>>>,
    Json(payload): Json<LoginPayload>,
) -> Response {
    if let Err(resp) = validate_csrf(&headers, &engine.config) {
        return resp;
    }

    let client_key = extract_client_key(
        &headers,
        connect_info.as_ref().map(|e| &e.0),
        &engine.config.trusted_proxies,
    );
    if let Some(retry_after) = engine.login_limiter.check_locked(&client_key).await {
        let mut resp = (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": {
                    "code": "TOO_MANY_ATTEMPTS",
                    "message": "Too many login attempts. Please try again later."
                }
            })),
        )
            .into_response();
        if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
            resp.headers_mut().insert(RETRY_AFTER, val);
        }
        return resp;
    }

    if !constant_time_str_eq(
        payload.access_code.trim(),
        engine.config.app_access_code.trim(),
    ) {
        if let Some(retry_after) = engine.login_limiter.record_failure(&client_key).await {
            let mut resp = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "error": {
                        "code": "TOO_MANY_ATTEMPTS",
                        "message": "Too many login attempts. Please try again later."
                    }
                })),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
                resp.headers_mut().insert(RETRY_AFTER, val);
            }
            return resp;
        }
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "error": {
                    "code": "INVALID_ACCESS_CODE",
                    "message": "Invalid access code"
                }
            })),
        )
            .into_response();
    }

    engine.login_limiter.record_success(&client_key).await;

    // Reuse existing valid session_id if user re-authenticates, otherwise mint a new UUID
    let session_id = extract_session_from_headers(&headers, &engine.config.session_secret)
        .map(|s| s.session_id)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let signed = create_signed_session_value(&engine.config.session_secret, &session_id);
    let cookie =
        build_session_cookie_header(&signed, SESSION_TTL_SECONDS, engine.config.cookie_secure);

    let mut resp = (
        StatusCode::OK,
        Json(AuthStatusResponse {
            authenticated: true,
            session_id,
        }),
    )
        .into_response();
    resp.headers_mut().insert(SET_COOKIE, cookie);
    resp
}

pub async fn me_handler(State(engine): State<SimulationEngine>, headers: HeaderMap) -> Response {
    match extract_session_from_headers(&headers, &engine.config.session_secret) {
        Some(session) => (
            StatusCode::OK,
            Json(AuthStatusResponse {
                authenticated: true,
                session_id: session.session_id,
            }),
        )
            .into_response(),
        None => (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "error": {
                    "code": "UNAUTHENTICATED",
                    "message": "Authentication required"
                }
            })),
        )
            .into_response(),
    }
}

pub async fn logout_handler(
    State(engine): State<SimulationEngine>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = validate_csrf(&headers, &engine.config) {
        return resp;
    }
    let cookie = build_session_cookie_header("", 0, engine.config.cookie_secure);
    let mut resp = (StatusCode::OK, Json(json!({ "authenticated": false }))).into_response();
    resp.headers_mut().insert(SET_COOKIE, cookie);
    resp
}

/// Middleware enforcing valid HMAC-signed HttpOnly session cookie + CSRF check on state-changing requests.
pub async fn session_and_csrf_guard(
    State(engine): State<SimulationEngine>,
    mut req: Request,
    next: Next,
) -> Response {
    let Some(session) = extract_session_from_headers(req.headers(), &engine.config.session_secret)
    else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "error": {
                    "code": "UNAUTHENTICATED",
                    "message": "Valid session cookie required"
                }
            })),
        )
            .into_response();
    };

    if matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        if let Err(resp) = validate_csrf(req.headers(), &engine.config) {
            return resp;
        }
    }

    req.extensions_mut().insert(session);
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppEnv;

    fn sample_config(cookie_secure: bool, allowed: Vec<&str>) -> AppConfig {
        AppConfig {
            app_env: if cookie_secure {
                AppEnv::Production
            } else {
                AppEnv::Development
            },
            host: "127.0.0.1".to_string(),
            port: 8080,
            database_url: "postgres://unused".to_string(),
            default_start_date: "0844-04-01T08:00:00".to_string(),
            default_map_width: 64,
            default_map_height: 64,
            base_game_minutes_per_real_second: 1.0,
            autosave_interval_seconds: 30,
            app_access_code: "test-access-code".to_string(),
            session_secret: "0123456789abcdef0123456789abcdef".to_string(),
            cookie_secure,
            cors_allowed_origins: allowed.into_iter().map(String::from).collect(),
            trusted_proxies: Vec::new(),
            static_dir: None,
            memory_wal_path: None,
        }
    }

    #[test]
    fn csrf_rejects_missing_origin_and_referer() {
        let cfg = sample_config(false, vec!["http://localhost:5173"]);
        let mut headers = HeaderMap::new();
        headers.insert(HOST, HeaderValue::from_static("localhost:8080"));
        assert!(validate_csrf(&headers, &cfg).is_err());
    }

    #[test]
    fn csrf_enforces_exact_scheme_host_and_port() {
        let cfg = sample_config(true, vec!["https://living-world.example:8443"]);
        let mut base = HeaderMap::new();
        base.insert(HOST, HeaderValue::from_static("living-world.example:8443"));

        // Wrong scheme
        let mut wrong_scheme = base.clone();
        wrong_scheme.insert(
            ORIGIN,
            HeaderValue::from_static("http://living-world.example:8443"),
        );
        assert!(validate_csrf(&wrong_scheme, &cfg).is_err());

        // Wrong port
        let mut wrong_port = base.clone();
        wrong_port.insert(
            ORIGIN,
            HeaderValue::from_static("https://living-world.example:9999"),
        );
        assert!(validate_csrf(&wrong_port, &cfg).is_err());

        // Exact match passes
        let mut exact = base.clone();
        exact.insert(
            ORIGIN,
            HeaderValue::from_static("https://living-world.example:8443"),
        );
        assert!(validate_csrf(&exact, &cfg).is_ok());

        // Spoofed referer containing allowed host in path fails
        let mut spoofed_ref = base.clone();
        spoofed_ref.insert(
            REFERER,
            HeaderValue::from_static("https://evil.example/https://living-world.example:8443/play"),
        );
        assert!(validate_csrf(&spoofed_ref, &cfg).is_err());

        // Valid referer with exact origin passes
        let mut valid_ref = base;
        valid_ref.insert(
            REFERER,
            HeaderValue::from_static("https://living-world.example:8443/play"),
        );
        assert!(validate_csrf(&valid_ref, &cfg).is_ok());
    }

    #[tokio::test]
    async fn login_rate_limiter_locks_and_recovers() {
        let limiter = LoginRateLimiter::new(3, Duration::from_secs(5), Duration::from_millis(80));
        let key = "127.0.0.1";

        assert!(limiter.record_failure(key).await.is_none());
        assert!(limiter.record_failure(key).await.is_none());
        assert!(limiter.record_failure(key).await.is_some());
        assert!(limiter.check_locked(key).await.is_some());

        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(limiter.check_locked(key).await.is_none());
    }

    #[test]
    fn extract_client_key_ignores_xff_from_untrusted_peer() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("1.2.3.4, 5.6.7.8"),
        );
        let peer = ConnectInfo("127.0.0.1:40000".parse::<SocketAddr>().unwrap());
        let key = extract_client_key(&headers, Some(&peer), &[]);
        assert_eq!(key, "127.0.0.1");
    }

    #[test]
    fn extract_client_key_honors_xff_only_from_trusted_proxy_right_to_left() {
        let trusted: Vec<IpAddr> = vec!["10.0.0.1".parse().unwrap()];
        let mut headers = HeaderMap::new();
        // Client spoofed 1.2.3.4, trusted proxy appended real client 203.0.113.9
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("1.2.3.4, 203.0.113.9"),
        );
        let trusted_peer = ConnectInfo("10.0.0.1:50000".parse::<SocketAddr>().unwrap());
        assert_eq!(
            extract_client_key(&headers, Some(&trusted_peer), &trusted),
            "203.0.113.9"
        );

        let unknown_proxy = ConnectInfo("10.0.0.99:50000".parse::<SocketAddr>().unwrap());
        assert_eq!(
            extract_client_key(&headers, Some(&unknown_proxy), &trusted),
            "10.0.0.99"
        );
    }
}
