use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{FromRequestParts, Query};
use axum::http::request::Parts;
use axum::http::HeaderMap;
use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

use crate::config::Config;
use crate::db;
use crate::error::AppError;
use crate::models::{AuthResponse, UserDto, UserRow};
use crate::state::AppState;
use crate::util::{now_iso, random_hex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub username: String,
    pub role: String,
    #[serde(default)]
    pub ver: i64,
    pub iat: i64,
    pub exp: i64,
}

pub struct JwtService {
    encoding: EncodingKey,
    decoding: DecodingKey,
    ttl_hours: i64,
}

impl std::fmt::Debug for JwtService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JwtService").finish_non_exhaustive()
    }
}

impl JwtService {
    pub fn new(secret: &[u8], ttl_hours: i64) -> Self {
        Self {
            encoding: EncodingKey::from_secret(secret),
            decoding: DecodingKey::from_secret(secret),
            ttl_hours,
        }
    }

    pub fn issue(&self, user: &UserRow) -> Result<String, AppError> {
        let now = Utc::now().timestamp();
        let claims = Claims {
            sub: user.id.clone(),
            username: user.username.clone(),
            role: user.role.clone(),
            ver: user.token_version,
            iat: now,
            exp: now + self.ttl_hours * 3600,
        };
        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding)
            .map_err(|e| AppError::internal(format!("failed to issue token: {e}")))
    }

    pub fn verify(&self, token: &str) -> Result<Claims, AppError> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 30;
        validation.validate_exp = true;
        decode::<Claims>(token, &self.decoding, &validation)
            .map(|data| data.claims)
            .map_err(|_| AppError::unauthorized("Invalid or expired session"))
    }
}

const SSE_TICKET_TTL_SECS: i64 = 60;

#[derive(Debug, Clone)]
struct SseTicketEntry {
    user: AuthUser,
    expires_at: i64,
}

/// One-time, short-lived stream tickets for EventSource. Long-lived JWTs are
/// never accepted in query strings.
#[derive(Debug, Default)]
pub struct SseTickets {
    inner: Mutex<HashMap<String, SseTicketEntry>>,
}

impl SseTickets {
    pub fn issue(&self, user: &AuthUser) -> (String, i64) {
        let now = Utc::now().timestamp();
        let ticket = random_hex(24);
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, entry| entry.expires_at > now);
        if map.len() >= 4096 {
            if let Some(oldest) = map
                .iter()
                .min_by_key(|(_, entry)| entry.expires_at)
                .map(|(key, _)| key.clone())
            {
                map.remove(&oldest);
            }
        }
        map.insert(
            ticket.clone(),
            SseTicketEntry {
                user: user.clone(),
                expires_at: now + SSE_TICKET_TTL_SECS,
            },
        );
        (ticket, SSE_TICKET_TTL_SECS)
    }

    pub fn redeem(&self, ticket: &str) -> Option<AuthUser> {
        let now = Utc::now().timestamp();
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, entry| entry.expires_at > now);
        match map.remove(ticket) {
            Some(entry) if entry.expires_at > now => Some(entry.user),
            _ => None,
        }
    }
}

pub struct AuthService {
    pub jwt: JwtService,
    dummy_hash: String,
}

impl std::fmt::Debug for AuthService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthService").finish_non_exhaustive()
    }
}

impl AuthService {
    pub async fn new(cfg: &Config) -> Result<Self, AppError> {
        let secret = match cfg.jwt_secret.clone() {
            Some(secret) => secret,
            None => load_or_create_secret(&cfg.jwt_secret_path()).await?,
        };
        let dummy = random_hex(24);
        let dummy_hash = tokio::task::spawn_blocking(move || hash_password(&dummy))
            .await
            .map_err(|_| AppError::internal("password hashing task failed"))??;
        Ok(Self {
            jwt: JwtService::new(secret.as_bytes(), cfg.jwt_ttl_hours),
            dummy_hash,
        })
    }

    pub fn dummy_hash(&self) -> &str {
        &self.dummy_hash
    }
}

pub async fn load_or_create_secret(path: &Path) -> Result<String, AppError> {
    if let Ok(existing) = tokio::fs::read_to_string(path).await {
        let trimmed = existing.trim();
        if trimmed.len() >= 32 {
            let _ = crate::config::set_perms(path, 0o600);
            return Ok(trimmed.to_string());
        }
    }
    let secret = random_hex(32);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
    tokio::fs::write(&tmp, format!("{secret}\n")).await?;
    crate::config::set_perms(&tmp, 0o600)?;
    tokio::fs::rename(&tmp, path).await?;
    Ok(secret)
}

static HASH_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Number of Argon2 hashes performed by this process (used by regression tests).
pub fn password_hash_calls() -> usize {
    HASH_CALLS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    HASH_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let salt = SaltString::encode_b64(&rand::random::<[u8; 16]>())
        .map_err(|e| AppError::internal(format!("salt generation failed: {e}")))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::internal(format!("password hashing failed: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn validate_username(username: &str) -> Result<(), AppError> {
    let valid = (3..=32).contains(&username.len())
        && username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
    if !valid {
        return Err(AppError::validation(
            "Username must be 3-32 characters (letters, numbers, . _ -)",
            json!([{ "field": "username", "message": "Invalid username" }]),
        ));
    }
    Ok(())
}

pub fn validate_password(password: &str) -> Result<(), AppError> {
    if password.len() < 8 {
        return Err(AppError::validation(
            "Password must be at least 8 characters",
            json!([{ "field": "password", "message": "Password too short" }]),
        ));
    }
    if password.len() > 200 {
        return Err(AppError::validation(
            "Password is too long",
            json!([{ "field": "password", "message": "Password too long" }]),
        ));
    }
    Ok(())
}

pub async fn find_user_by_username(
    pool: &SqlitePool,
    username: &str,
) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, username, password_hash, role, token_version, created_at FROM users WHERE username = ? COLLATE NOCASE",
    )
    .bind(username)
    .fetch_optional(pool)
    .await
}

pub async fn find_user_by_id(pool: &SqlitePool, id: &str) -> Result<Option<UserRow>, sqlx::Error> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, username, password_hash, role, token_version, created_at FROM users WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn bootstrap_admin(
    pool: &SqlitePool,
    password: Option<&str>,
    actor_ip: Option<&str>,
) -> Result<(), AppError> {
    let Some(password) = password else {
        return Ok(());
    };
    validate_password(password)?;
    if db::count_users(pool).await? > 0 {
        return Ok(());
    }
    let hash = hash_password(password)?;
    let id = Uuid::new_v4().to_string();
    let created = now_iso();
    let inserted = sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, created_at) \
         SELECT ?, 'admin', ?, 'admin', ? WHERE NOT EXISTS (SELECT 1 FROM users)",
    )
    .bind(&id)
    .bind(&hash)
    .bind(&created)
    .execute(pool)
    .await?;
    if inserted.rows_affected() > 0 {
        db::write_audit(
            pool,
            "system",
            "auth.bootstrap",
            "admin",
            "success",
            Some("Created admin from SPIFFO_ADMIN_PASSWORD"),
            actor_ip,
        )
        .await?;
    }
    Ok(())
}

pub async fn setup_admin(
    pool: &SqlitePool,
    auth: &AuthService,
    username: &str,
    password: &str,
    ip: Option<&str>,
) -> Result<AuthResponse, AppError> {
    validate_username(username)?;
    validate_password(password)?;
    if db::count_users(pool).await? > 0 {
        return Err(AppError::conflict(
            "SETUP_ALREADY_DONE",
            "Panel setup has already been completed",
        ));
    }
    let hash = tokio::task::spawn_blocking({
        let password = password.to_string();
        move || hash_password(&password)
    })
    .await
    .map_err(|_| AppError::internal("password hashing task failed"))??;

    let id = Uuid::new_v4().to_string();
    let created = now_iso();
    let inserted = sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, created_at) \
         SELECT ?, ?, ?, 'admin', ? WHERE NOT EXISTS (SELECT 1 FROM users)",
    )
    .bind(&id)
    .bind(username)
    .bind(&hash)
    .bind(&created)
    .execute(pool)
    .await?;

    if inserted.rows_affected() == 0 {
        return Err(AppError::conflict(
            "SETUP_ALREADY_DONE",
            "Panel setup has already been completed",
        ));
    }

    let user = UserRow {
        id,
        username: username.to_string(),
        password_hash: hash,
        role: "admin".to_string(),
        token_version: 0,
        created_at: created,
    };
    let token = auth.jwt.issue(&user)?;
    db::write_audit(
        pool,
        username,
        "auth.setup",
        "panel",
        "success",
        Some("Initial admin created"),
        ip,
    )
    .await?;
    Ok(AuthResponse {
        token,
        user: user.to_dto(),
    })
}

/// Deliberately uniform failure behaviour for unknown users and wrong passwords.
pub async fn verify_login(
    pool: &SqlitePool,
    auth: &AuthService,
    username: &str,
    password: &str,
) -> Result<Option<UserRow>, AppError> {
    let user = find_user_by_username(pool, username).await?;
    let hash = user
        .as_ref()
        .map(|u| u.password_hash.clone())
        .unwrap_or_else(|| auth.dummy_hash.clone());
    let password = password.to_string();
    let ok = tokio::task::spawn_blocking(move || verify_password(&password, &hash))
        .await
        .map_err(|_| AppError::internal("password verify task failed"))?;
    if ok && user.is_some() {
        Ok(user)
    } else {
        Ok(None)
    }
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub role: String,
    pub token_version: i64,
}

async fn authenticate_headers(
    parts: &Parts,
    state: &AppState,
    allow_sse_ticket: bool,
) -> Result<AuthUser, AppError> {
    if let Some(token) = header_token(&parts.headers) {
        let claims = state.auth.jwt.verify(&token)?;
        let user = find_user_by_id(&state.db, &claims.sub)
            .await?
            .ok_or_else(|| AppError::unauthorized("Session no longer valid"))?;
        if claims.ver != user.token_version {
            return Err(AppError::unauthorized("Session has been signed out"));
        }
        return Ok(AuthUser {
            id: user.id,
            username: user.username,
            role: user.role,
            token_version: user.token_version,
        });
    }
    if allow_sse_ticket {
        if let Some(ticket) = query_param(&parts.uri, "ticket") {
            let user = state
                .sse_tickets
                .redeem(&ticket)
                .ok_or_else(|| AppError::unauthorized("Invalid or expired stream ticket"))?;
            if !token_version_is_current(&state.db, &user.id, user.token_version).await {
                return Err(AppError::unauthorized("Session has been signed out"));
            }
            return Ok(user);
        }
    }
    Err(AppError::unauthorized("Authentication required"))
}

/// Used by long-lived SSE streams to notice logout/token rotation promptly.
pub async fn token_version_is_current(pool: &SqlitePool, user_id: &str, expected: i64) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT token_version FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .is_some_and(|version| version == expected)
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync + std::ops::Deref<Target = AppState>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, AppError> {
        authenticate_headers(parts, state, false).await
    }
}

/// SSE connections authenticate with a one-time `?ticket=` because EventSource
/// cannot set an Authorization header. The header path still works for tools
/// and tests; normal API routes use `AuthUser` (header only).
#[derive(Debug, Clone)]
pub struct SseAuthUser(pub AuthUser);

impl<S> FromRequestParts<S> for SseAuthUser
where
    S: Send + Sync + std::ops::Deref<Target = AppState>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, AppError> {
        Ok(SseAuthUser(authenticate_headers(parts, state, true).await?))
    }
}

fn header_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(axum::http::header::AUTHORIZATION)?;
    let value = raw.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    if scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty() {
        Some(token.trim().to_string())
    } else {
        None
    }
}

fn query_param(uri: &axum::http::Uri, key: &str) -> Option<String> {
    let query = uri.query()?;
    let pairs = Query::<HashMap<String, String>>::try_from_uri(
        &format!("http://localhost/?{query}").parse().ok()?,
    )
    .ok()?;
    pairs.0.get(key).cloned().filter(|v| !v.is_empty())
}

// ---------- Login rate limiting ----------

#[derive(Debug, Default)]
pub struct LoginLimiter {
    inner: std::sync::Mutex<std::collections::HashMap<String, Attempt>>,
}

#[derive(Debug, Clone, Copy)]
struct Attempt {
    count: u32,
    window_start: i64,
    blocked_until: i64,
}

impl LoginLimiter {
    pub fn check(&self, key: &str) -> Result<(), u64> {
        self.check_with_limit(key, 5)
    }

    pub fn check_with_limit(&self, key: &str, limit: u32) -> Result<(), u64> {
        let now = Utc::now().timestamp();
        let map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(attempt) = map.get(key) {
            if attempt.blocked_until > now {
                return Err((attempt.blocked_until - now).max(1) as u64);
            }
            if now - attempt.window_start <= 300 && attempt.count >= limit.max(1) {
                return Err((300 - (now - attempt.window_start)).max(1) as u64);
            }
        }
        Ok(())
    }

    pub fn record_failure(&self, key: &str) -> Option<u64> {
        self.record_failure_with_limit(key, 5)
    }

    pub fn record_failure_with_limit(&self, key: &str, limit: u32) -> Option<u64> {
        let now = Utc::now().timestamp();
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let entry = map.entry(key.to_string()).or_insert(Attempt {
            count: 0,
            window_start: now,
            blocked_until: 0,
        });
        if now - entry.window_start > 300 {
            entry.count = 0;
            entry.window_start = now;
            entry.blocked_until = 0;
        }
        entry.count += 1;
        if entry.count >= limit.max(1) {
            entry.blocked_until = now + 300;
            Some(300)
        } else {
            None
        }
    }

    pub fn record_success(&self, key: &str) {
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        map.remove(key);
    }

    pub fn cleanup(&self) {
        let now = Utc::now().timestamp();
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, v| now - v.window_start < 3600 && v.blocked_until <= now);
    }
}

pub fn user_dto(user: &UserRow) -> UserDto {
    user.to_dto()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupBody {
    pub username: String,
    pub password: String,
    pub panel_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginBody {
    pub username: String,
    pub password: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_verifies() {
        let hash = hash_password("correct horse battery staple").expect("hash");
        assert!(verify_password("correct horse battery staple", &hash));
        assert!(!verify_password("wrong password", &hash));
    }

    #[test]
    fn limiter_blocks_after_five() {
        let limiter = LoginLimiter::default();
        for _ in 0..4 {
            assert_eq!(limiter.record_failure("u"), None);
        }
        assert_eq!(limiter.record_failure("u"), Some(300));
        assert!(limiter.check("u").is_err());
        limiter.record_success("u");
        assert!(limiter.check("u").is_ok());
    }

    #[test]
    fn limiter_check_with_limit_honors_limit() {
        let limiter = LoginLimiter::default();
        assert_eq!(limiter.record_failure("k"), None);
        assert!(limiter.check_with_limit("k", 1).is_err());
        assert!(limiter.check_with_limit("k", 2).is_ok());
    }

    #[test]
    fn jwt_roundtrip() {
        let svc = JwtService::new(b"0123456789abcdef0123456789abcdef", 1);
        let user = UserRow {
            id: Uuid::new_v4().to_string(),
            username: "admin".to_string(),
            password_hash: String::new(),
            role: "admin".to_string(),
            token_version: 0,
            created_at: now_iso(),
        };
        let token = svc.issue(&user).expect("token");
        let claims = svc.verify(&token).expect("claims");
        assert_eq!(claims.sub, user.id);
        assert_eq!(claims.username, "admin");
    }
}
