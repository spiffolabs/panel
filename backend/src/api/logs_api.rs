use std::convert::Infallible;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event, Sse};
use axum::Json;
use futures::Stream;
use serde::Deserialize;

use crate::api::{client_ip, ApiState};
use crate::auth::{AuthUser, SseAuthUser};
use crate::error::{ApiJson, ApiQuery, AppError};
use crate::models::{ConsoleResponse, LogsResponse, OkResponse};
use crate::util::{now_iso, sanitize_single_line};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsQuery {
    pub limit: Option<i64>,
    pub before: Option<String>,
    pub level: Option<String>,
    pub sources: Option<String>,
    pub search: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ConsoleBody {
    pub command: String,
}

const LEVELS: &[&str] = &["debug", "info", "warn", "error", "chat", "admin", "system"];
const SOURCES: &[&str] = &["server", "rcon", "panel"];

pub async fn history(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
    ApiQuery(query): ApiQuery<LogsQuery>,
) -> Result<Json<LogsResponse>, AppError> {
    let _server = state.server_by_id(&id).await?;
    let limit = query.limit.unwrap_or(200).clamp(1, 1000) as usize;
    let before = match query.before.as_deref() {
        Some(value) if !value.is_empty() => Some(value.parse::<i64>().map_err(|_| {
            AppError::bad_request("INVALID_CURSOR", "before must be a numeric log cursor")
        })?),
        _ => None,
    };
    let levels: Vec<String> = match query.level.as_deref().filter(|l| !l.is_empty()) {
        Some(raw) => {
            let parsed: Vec<String> = raw
                .split(',')
                .map(|l| l.trim().to_ascii_lowercase())
                .filter(|l| !l.is_empty())
                .collect();
            if let Some(invalid) = parsed.iter().find(|l| !LEVELS.contains(&l.as_str())) {
                return Err(AppError::bad_request(
                    "INVALID_LEVEL",
                    format!("Unknown log level '{invalid}'"),
                ));
            }
            parsed
        }
        None => Vec::new(),
    };
    let sources: Vec<String> = match query.sources.as_deref().filter(|s| !s.is_empty()) {
        Some(raw) => {
            let parsed: Vec<String> = raw
                .split(',')
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
            if let Some(invalid) = parsed.iter().find(|s| !SOURCES.contains(&s.as_str())) {
                return Err(AppError::bad_request(
                    "INVALID_SOURCE",
                    format!("Unknown log source '{invalid}'"),
                ));
            }
            parsed
        }
        None => Vec::new(),
    };
    let search = query
        .search
        .as_deref()
        .map(|s| sanitize_single_line(s, 200))
        .filter(|s| !s.is_empty());
    let (items, next_cursor) =
        state
            .logs
            .history(&id, limit, before, &levels, &sources, search.as_deref());
    Ok(Json(LogsResponse { items, next_cursor }))
}

pub async fn stream(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: SseAuthUser,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    let _server = state.server_by_id(&id).await?;
    let mut rx = state.logs.subscribe(&id);
    let shutdown = state.shutdown_token.clone();
    let db = state.db.clone();
    let user_id = _user.0.id.clone();
    let token_version = _user.0.token_version;
    let stream = async_stream::stream! {
        let mut ping = tokio::time::interval(Duration::from_secs(15));
        ping.tick().await;
        loop {
            tokio::select! {
                received = rx.recv() => {
                    if !crate::auth::token_version_is_current(&db, &user_id, token_version).await {
                        break;
                    }
                    match received {
                        Ok(line) => {
                            let data = serde_json::to_string(&line)
                                .unwrap_or_else(|_| "{}".to_string());
                            yield Ok(Event::default().event("log").data(data));
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = ping.tick() => {
                    if !crate::auth::token_version_is_current(&db, &user_id, token_version).await {
                        break;
                    }
                    yield Ok(Event::default()
                        .event("ping")
                        .data(serde_json::json!({"ts": now_iso()}).to_string()));
                }
                _ = shutdown.cancelled() => break,
            }
        }
    };
    Ok(Sse::new(stream))
}

pub async fn clear(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
) -> Result<Json<OkResponse>, AppError> {
    let server = state.server_by_id(&id).await?;
    state.logs.clear(&server.id);
    let ip = client_ip(&headers);
    state
        .audit(
            &user.username,
            "logs.clear",
            &server.name,
            "success",
            None,
            ip.as_deref(),
        )
        .await;
    Ok(Json(OkResponse::yes()))
}

pub async fn console(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<ConsoleBody>,
) -> Result<Json<ConsoleResponse>, AppError> {
    let server = state.server_by_id(&id).await?;
    let command = sanitize_single_line(&body.command, 1000);
    if command.is_empty() {
        return Err(AppError::bad_request(
            "EMPTY_COMMAND",
            "Command cannot be empty",
        ));
    }
    let ip = client_ip(&headers);
    let mut lines = Vec::new();
    lines.push(
        state
            .logs
            .push(&server.id, "admin", "panel", &format!("> {command}")),
    );
    let result = state.runtime.rcon(&server, &command).await;
    match result {
        Ok(output) => {
            if !output.trim().is_empty() {
                lines.extend(state.logs.push_text(&server.id, "rcon", &output));
            }
            state
                .audit(
                    &user.username,
                    "server.console",
                    &server.name,
                    "success",
                    Some("Console command executed"),
                    ip.as_deref(),
                )
                .await;
            Ok(Json(ConsoleResponse {
                ok: true,
                output,
                lines,
            }))
        }
        Err(err) => {
            let message = err.to_string();
            lines.push(state.logs.push(
                &server.id,
                "error",
                "rcon",
                &format!("Command failed: {message}"),
            ));
            state
                .audit(
                    &user.username,
                    "server.console",
                    &server.name,
                    "failure",
                    Some(&message),
                    ip.as_deref(),
                )
                .await;
            Err(err.into())
        }
    }
}
