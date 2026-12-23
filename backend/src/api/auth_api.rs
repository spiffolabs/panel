use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Serialize;

use crate::api::{auth_client_ip, client_ip, ApiState, PeerIp};
use crate::auth::{self, AuthUser, LoginBody, SetupBody};
use crate::db;
use crate::error::{ApiJson, AppError};
use crate::models::{AuthResponse, MeResponse, OkResponse, SetupStatus};
use crate::util::{now_iso, sanitize_single_line};

pub async fn setup_status(State(state): State<ApiState>) -> Result<Json<SetupStatus>, AppError> {
    let users = db::count_users(&state.db).await?;
    Ok(Json(SetupStatus {
        needs_setup: users == 0,
    }))
}

pub async fn setup(
    State(state): State<ApiState>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<SetupBody>,
) -> Result<Json<AuthResponse>, AppError> {
    let ip = client_ip(&headers);
    let panel_name = body
        .panel_name
        .as_deref()
        .map(|name| sanitize_single_line(name, 60))
        .filter(|name| !name.is_empty());
    let response = auth::setup_admin(
        &state.db,
        &state.auth,
        body.username.trim(),
        &body.password,
        ip.as_deref(),
    )
    .await?;
    if let Some(panel_name) = panel_name {
        db::put_setting(&state.db, "panelName", &panel_name).await?;
        db::put_setting(&state.db, "settingsUpdatedAt", &now_iso()).await?;
    }
    Ok(Json(response))
}

pub async fn login(
    State(state): State<ApiState>,
    headers: HeaderMap,
    peer: PeerIp,
    ApiJson(body): ApiJson<LoginBody>,
) -> Result<Json<AuthResponse>, AppError> {
    let ip = auth_client_ip(&headers, peer.0, state.cfg.peer_trusted(peer.0));
    let username = body.username.trim().to_string();
    if username.is_empty() || body.password.is_empty() {
        return Err(AppError::unauthorized("Invalid username or password"));
    }
    if username.len() > 64 || body.password.len() > 200 {
        return Err(AppError::unauthorized("Invalid username or password"));
    }
    // Per source+username throttle plus a small process-wide ceiling. Headers
    // are only trusted when SPIFFO_TRUST_PROXY=true, so spoofing/rotating
    // X-Real-IP/X-Forwarded-For cannot bypass the per-source key.
    let source = ip.as_deref().unwrap_or("unknown");
    let limiter_key = format!("ip|{source}|{}", username.to_ascii_lowercase());
    let ip_key = format!("ip|{source}");
    let global_key = "global|login";
    if let Err(retry) = state.login_limiter.check(&limiter_key) {
        return Err(AppError::too_many(retry));
    }
    if let Err(retry) = state.login_limiter.check_with_limit(&ip_key, 20) {
        return Err(AppError::too_many(retry));
    }
    // A process-wide ceiling must not let an unauthenticated attacker lock the
    // real administrator out. We only enforce it after password verification:
    // correct credentials still succeed and reset the ceiling, while invalid
    // ones receive the throttled response.
    let global_limited = state
        .login_limiter
        .check_with_limit(global_key, 200)
        .is_err();
    match auth::verify_login(&state.db, &state.auth, &username, &body.password).await? {
        Some(user) => {
            state.login_limiter.record_success(&limiter_key);
            state.login_limiter.record_success(&ip_key);
            state.login_limiter.record_success(global_key);
            let token = state.auth.jwt.issue(&user)?;
            state
                .audit(
                    &user.username,
                    "auth.login",
                    "panel",
                    "success",
                    None,
                    ip.as_deref(),
                )
                .await;
            Ok(Json(AuthResponse {
                token,
                user: user.to_dto(),
            }))
        }
        None => {
            let blocked = state.login_limiter.record_failure(&limiter_key);
            let ip_blocked = state.login_limiter.record_failure_with_limit(&ip_key, 20);
            let global_blocked = if global_limited {
                Some(300)
            } else {
                state
                    .login_limiter
                    .record_failure_with_limit(global_key, 200)
            };
            let actor = crate::util::sanitize_single_line(&username, 64);
            state
                .audit(
                    &actor,
                    "auth.login",
                    "panel",
                    "failure",
                    Some("Invalid username or password"),
                    ip.as_deref(),
                )
                .await;
            match blocked.or(ip_blocked).or(global_blocked) {
                Some(retry) => Err(AppError::too_many(retry)),
                None => Err(AppError::unauthorized("Invalid username or password")),
            }
        }
    }
}

pub async fn me(
    State(state): State<ApiState>,
    user: AuthUser,
) -> Result<Json<MeResponse>, AppError> {
    let row = auth::find_user_by_id(&state.db, &user.id)
        .await?
        .ok_or_else(|| AppError::unauthorized("Session no longer valid"))?;
    Ok(Json(MeResponse { user: row.to_dto() }))
}

pub async fn logout(
    State(state): State<ApiState>,
    headers: HeaderMap,
    user: AuthUser,
) -> Result<Json<OkResponse>, AppError> {
    let updated = sqlx::query("UPDATE users SET token_version = token_version + 1 WHERE id = ?")
        .bind(&user.id)
        .execute(&state.db)
        .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::unauthorized("Session no longer valid"));
    }
    let ip = crate::api::client_ip(&headers);
    state
        .audit(
            &user.username,
            "auth.logout",
            "panel",
            "success",
            Some("Session tokens invalidated"),
            ip.as_deref(),
        )
        .await;
    Ok(Json(OkResponse::yes()))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SseTicketResponse {
    pub ticket: String,
    pub expires_in: i64,
}

pub async fn sse_ticket(State(state): State<ApiState>, user: AuthUser) -> Json<SseTicketResponse> {
    let (ticket, expires_in) = state.sse_tickets.issue(&user);
    Json(SseTicketResponse { ticket, expires_in })
}
