use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;

use crate::api::{client_ip, ApiState};
use crate::auth::AuthUser;
use crate::error::{ApiJson, ApiQuery, AppError};
use crate::models::{BroadcastResponse, PlayerActionResponse, PlayerDto, PlayersResponse};
use crate::players::{self, BroadcastBody, PlayerActionBody, PlayersQuery};

pub async fn list(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
    ApiQuery(query): ApiQuery<PlayersQuery>,
) -> Result<Json<PlayersResponse>, AppError> {
    Ok(Json(players::list_players(&state, &id, query).await?))
}

pub async fn detail(
    State(state): State<ApiState>,
    Path((id, steam_id)): Path<(String, String)>,
    _user: AuthUser,
) -> Result<Json<PlayerDto>, AppError> {
    Ok(Json(players::get_player(&state, &id, &steam_id).await?))
}

pub async fn action(
    State(state): State<ApiState>,
    Path((id, steam_id)): Path<(String, String)>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<PlayerActionBody>,
) -> Result<Json<PlayerActionResponse>, AppError> {
    let ip = client_ip(&headers);
    match players::player_action(&state, &id, &steam_id, body, &user.username, ip.as_deref()).await
    {
        Ok(response) => Ok(Json(response)),
        Err(err) => {
            state
                .audit(
                    &user.username,
                    "player.action",
                    &format!("{id}/{steam_id}"),
                    "failure",
                    Some(&err.message),
                    ip.as_deref(),
                )
                .await;
            Err(err)
        }
    }
}

pub async fn broadcast(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<BroadcastBody>,
) -> Result<Json<BroadcastResponse>, AppError> {
    let ip = client_ip(&headers);
    Ok(Json(
        players::broadcast(&state, &id, body, &user.username, ip.as_deref()).await?,
    ))
}
