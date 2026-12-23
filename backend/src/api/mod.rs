pub mod auth_api;
pub mod backups_api;
pub mod config_api;
pub mod logs_api;
pub mod misc_api;
pub mod mods_api;
pub mod players_api;
pub mod servers_api;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::Router;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::{DefaultOnFailure, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::config::RuntimeKind;
use crate::state::AppState;

pub type ApiState = Arc<AppState>;

pub fn router(state: ApiState) -> Router {
    let cors = build_cors(&state);
    Router::new()
        .route("/health", get(misc_api::health))
        .route("/api/v1/health", get(misc_api::health))
        .route("/api/v1/auth/setup-status", get(auth_api::setup_status))
        .route("/api/v1/auth/setup", post(auth_api::setup))
        .route("/api/v1/auth/login", post(auth_api::login))
        .route("/api/v1/auth/me", get(auth_api::me))
        .route("/api/v1/auth/logout", post(auth_api::logout))
        .route("/api/v1/auth/sse-ticket", post(auth_api::sse_ticket))
        .route(
            "/api/v1/servers",
            get(servers_api::list).post(servers_api::create),
        )
        .route(
            "/api/v1/servers/{id}",
            get(servers_api::detail)
                .patch(servers_api::update)
                .delete(servers_api::remove),
        )
        .route("/api/v1/servers/{id}/actions", post(servers_api::action))
        .route("/api/v1/servers/{id}/metrics", get(servers_api::metrics))
        .route("/api/v1/servers/{id}/history", get(servers_api::history))
        .route(
            "/api/v1/servers/{id}/logs",
            get(logs_api::history).delete(logs_api::clear),
        )
        .route("/api/v1/servers/{id}/logs/stream", get(logs_api::stream))
        .route("/api/v1/servers/{id}/console", post(logs_api::console))
        .route("/api/v1/servers/{id}/players", get(players_api::list))
        .route(
            "/api/v1/servers/{id}/players/{steam_id}",
            get(players_api::detail),
        )
        .route(
            "/api/v1/servers/{id}/players/{steam_id}/action",
            post(players_api::action),
        )
        .route(
            "/api/v1/servers/{id}/broadcast",
            post(players_api::broadcast),
        )
        .route(
            "/api/v1/servers/{id}/mods",
            get(mods_api::list)
                .post(mods_api::add)
                .put(mods_api::replace),
        )
        .route(
            "/api/v1/servers/{id}/mods/{workshop_id}",
            delete(mods_api::remove).patch(mods_api::set_enabled),
        )
        .route("/api/v1/servers/{id}/mods/refresh", post(mods_api::refresh))
        .route("/api/v1/steam/workshop/search", get(mods_api::search))
        .route("/api/v1/steam/workshop/{id}", get(mods_api::item))
        .route(
            "/api/v1/servers/{id}/config",
            get(config_api::get_config).put(config_api::put_config),
        )
        .route(
            "/api/v1/servers/{id}/config/validate",
            post(config_api::validate),
        )
        .route(
            "/api/v1/servers/{id}/config/raw",
            get(config_api::get_raw).put(config_api::put_raw),
        )
        .route(
            "/api/v1/servers/{id}/backups",
            get(backups_api::list).post(backups_api::create),
        )
        .route(
            "/api/v1/servers/{id}/backups/settings",
            put(backups_api::settings),
        )
        .route(
            "/api/v1/servers/{id}/restore/status",
            get(backups_api::restore_status),
        )
        .route("/api/v1/backups/{id}", delete(backups_api::remove))
        .route("/api/v1/backups/{id}/download", get(backups_api::download))
        .route("/api/v1/backups/{id}/restore", post(backups_api::restore))
        .route("/api/v1/dashboard", get(misc_api::dashboard))
        .route("/api/v1/events", get(misc_api::events))
        .route("/api/v1/system", get(misc_api::system))
        .route(
            "/api/v1/settings",
            get(misc_api::get_settings).put(misc_api::put_settings),
        )
        .route("/api/v1/audit", get(misc_api::audit))
        .fallback(|| async { crate::error::AppError::not_found("NOT_FOUND", "Endpoint not found") })
        .method_not_allowed_fallback(|| async {
            crate::error::AppError::new(
                axum::http::StatusCode::METHOD_NOT_ALLOWED,
                "METHOD_NOT_ALLOWED",
                "Method not allowed for this endpoint",
                None,
            )
        })
        .layer(middleware::from_fn_with_state(
            state.clone(),
            resolve_client_ip_headers,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            reject_oversize_content_length,
        ))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES as usize))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|request: &axum::http::Request<_>| {
                    tracing::info_span!(
                        "http_request",
                        method = %request.method(),
                        path = request.uri().path(),
                    )
                })
                .on_response(DefaultOnResponse::new().level(Level::DEBUG))
                .on_failure(DefaultOnFailure::new().level(Level::WARN)),
        )
        .layer(cors)
        .with_state(state)
}

const MAX_REQUEST_BYTES: u64 = 2 * 1024 * 1024;

async fn resolve_client_ip_headers(
    State(state): State<ApiState>,
    mut request: Request,
    next: Next,
) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip());
    let trusted = state.cfg.peer_trusted(peer);
    if !trusted {
        request
            .headers_mut()
            .remove(axum::http::header::HeaderName::from_static(
                "x-forwarded-for",
            ));
        request
            .headers_mut()
            .remove(axum::http::header::HeaderName::from_static("x-real-ip"));
        if let Some(peer) = peer {
            if let Ok(value) = HeaderValue::from_str(&peer.to_string()) {
                request.headers_mut().insert(
                    axum::http::header::HeaderName::from_static("x-real-ip"),
                    value,
                );
            }
        }
    } else if !request.headers().contains_key("x-real-ip") {
        if let Some(peer) = peer {
            if let Ok(value) = HeaderValue::from_str(&peer.to_string()) {
                request.headers_mut().insert(
                    axum::http::header::HeaderName::from_static("x-real-ip"),
                    value,
                );
            }
        }
    }
    next.run(request).await
}

async fn reject_oversize_content_length(
    State(_state): State<ApiState>,
    request: Request,
    next: Next,
) -> Response {
    if let Some(length) = request
        .headers()
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
    {
        if length > MAX_REQUEST_BYTES {
            return crate::error::AppError::payload_too_large().into_response();
        }
    }
    next.run(request).await
}

fn build_cors(state: &AppState) -> CorsLayer {
    let origins: Vec<axum::http::HeaderValue> = state
        .cfg
        .cors_origin
        .split(',')
        .filter_map(|origin| origin.trim().parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers(Any);
    if state.cfg.cors_origin.trim() == "*" {
        cors.allow_origin(Any)
    } else {
        cors.allow_origin(origins)
    }
}

/// Peer address supplied by axum's connect-info service. Optional so router
/// unit tests can omit it.
#[derive(Debug, Clone, Copy, Default)]
pub struct PeerIp(pub Option<IpAddr>);

impl<S> FromRequestParts<S> for PeerIp
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| addr.ip());
        Ok(PeerIp(ip))
    }
}

pub fn auth_client_ip(
    headers: &HeaderMap,
    peer: Option<IpAddr>,
    trusted_proxy: bool,
) -> Option<String> {
    if trusted_proxy {
        if let Some(ip) = client_ip(headers) {
            return Some(ip);
        }
    }
    peer.map(|ip| ip.to_string())
}

pub fn client_ip(headers: &HeaderMap) -> Option<String> {
    // nginx overwrites X-Real-IP; prefer it over the append-only XFF chain.
    for header in ["x-real-ip", "x-forwarded-for"] {
        if let Some(value) = headers.get(header).and_then(|v| v.to_str().ok()) {
            if let Some(first) = value.split(',').next() {
                let first = first.trim();
                if !first.is_empty() && first.len() <= 64 {
                    return Some(first.to_string());
                }
            }
        }
    }
    None
}

pub fn is_docker(state: &AppState) -> bool {
    state.cfg.runtime == RuntimeKind::Docker
}
