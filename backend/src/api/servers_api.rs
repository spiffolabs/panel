use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;

use crate::api::client_ip;
use crate::api::ApiState;
use crate::auth::AuthUser;
use crate::error::{ApiJson, ApiQuery, AppError};
use crate::models::{
    ActionResponse, HistoryResponse, MetricsDto, OkResponse, ServerDetailResponse, ServersResponse,
};
use crate::servers::{self, ActionBody, CreateServerBody, HistoryQuery, UpdateServerBody};

#[derive(Debug, Deserialize)]
pub struct ForceQuery {
    pub force: Option<bool>,
}

pub async fn list(
    State(state): State<ApiState>,
    _user: AuthUser,
) -> Result<Json<ServersResponse>, AppError> {
    Ok(Json(servers::list_servers(&state).await?))
}

pub async fn create(
    State(state): State<ApiState>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<CreateServerBody>,
) -> Result<(StatusCode, Json<crate::models::ServerDto>), AppError> {
    let ip = client_ip(&headers);
    let server = servers::create_server(&state, body, &user.username, ip.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(server)))
}

pub async fn detail(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Json<ServerDetailResponse>, AppError> {
    Ok(Json(servers::get_server(&state, &id).await?))
}

pub async fn update(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<UpdateServerBody>,
) -> Result<Json<crate::models::ServerDto>, AppError> {
    let ip = client_ip(&headers);
    Ok(Json(
        servers::update_server(&state, &id, body, &user.username, ip.as_deref()).await?,
    ))
}

#[allow(clippy::too_many_arguments)]
pub async fn remove(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiQuery(query): ApiQuery<ForceQuery>,
) -> Result<Json<OkResponse>, AppError> {
    let ip = client_ip(&headers);
    servers::delete_server(
        &state,
        &id,
        query.force.unwrap_or(false),
        &user.username,
        ip.as_deref(),
    )
    .await?;
    Ok(Json(OkResponse::yes()))
}

pub async fn action(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<ActionBody>,
) -> Result<Json<ActionResponse>, AppError> {
    let ip = client_ip(&headers);
    Ok(Json(
        servers::action(&state, &id, &body.action, &user.username, ip.as_deref()).await?,
    ))
}

pub async fn metrics(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Json<MetricsDto>, AppError> {
    Ok(Json(servers::metrics(&state, &id).await?))
}

pub async fn history(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
    ApiQuery(query): ApiQuery<HistoryQuery>,
) -> Result<Json<HistoryResponse>, AppError> {
    Ok(Json(
        servers::history(&state, &id, query.range.as_deref()).await?,
    ))
}
