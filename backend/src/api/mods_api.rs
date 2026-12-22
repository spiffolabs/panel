use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;

use crate::api::{client_ip, ApiState};
use crate::auth::AuthUser;
use crate::error::{ApiJson, ApiQuery, AppError};
use crate::models::{
    ModsAddResponse, ModsRefreshResponse, ModsResponse, ModsUpdateResponse, WorkshopItemDto,
    WorkshopSearchResponse,
};
use crate::mods::{self, ModEnabledBody, ModsAddBody, ModsReplaceBody, WorkshopSearchQuery};

pub async fn list(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Json<ModsResponse>, AppError> {
    Ok(Json(mods::list_mods(&state, &id).await?))
}

pub async fn add(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<ModsAddBody>,
) -> Result<Json<ModsAddResponse>, AppError> {
    let ip = client_ip(&headers);
    let count = body.workshop_ids.len();
    let response = mods::add_mods(&state, &id, body).await?;
    state
        .audit(
            &user.username,
            "mods.add",
            &id,
            "success",
            Some(&format!("requested={count} added={}", response.added)),
            ip.as_deref(),
        )
        .await;
    Ok(Json(response))
}

pub async fn set_enabled(
    State(state): State<ApiState>,
    Path((id, workshop_id)): Path<(String, String)>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<ModEnabledBody>,
) -> Result<Json<ModsUpdateResponse>, AppError> {
    let ip = client_ip(&headers);
    let response = mods::set_mod_enabled(&state, &id, &workshop_id, body.enabled).await?;
    state
        .audit(
            &user.username,
            if body.enabled {
                "mods.enable"
            } else {
                "mods.disable"
            },
            &id,
            "success",
            Some(&workshop_id),
            ip.as_deref(),
        )
        .await;
    Ok(Json(response))
}

pub async fn remove(
    State(state): State<ApiState>,
    Path((id, workshop_id)): Path<(String, String)>,
    headers: HeaderMap,
    user: AuthUser,
) -> Result<Json<ModsUpdateResponse>, AppError> {
    let ip = client_ip(&headers);
    let response = mods::remove_mod(&state, &id, &workshop_id).await?;
    state
        .audit(
            &user.username,
            "mods.remove",
            &id,
            "success",
            Some(&workshop_id),
            ip.as_deref(),
        )
        .await;
    Ok(Json(response))
}

pub async fn replace(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<ModsReplaceBody>,
) -> Result<Json<ModsUpdateResponse>, AppError> {
    let ip = client_ip(&headers);
    let count = body.workshop_ids.len();
    let response = mods::replace_mods(&state, &id, body).await?;
    state
        .audit(
            &user.username,
            "mods.reorder",
            &id,
            "success",
            Some(&format!("count={count}")),
            ip.as_deref(),
        )
        .await;
    Ok(Json(response))
}

pub async fn refresh(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
) -> Result<Json<ModsRefreshResponse>, AppError> {
    let ip = client_ip(&headers);
    let response = mods::refresh_mods(&state, &id).await?;
    state
        .audit(
            &user.username,
            "mods.refresh",
            &id,
            "success",
            Some(&format!("updated={}", response.updated)),
            ip.as_deref(),
        )
        .await;
    Ok(Json(response))
}

pub async fn search(
    State(state): State<ApiState>,
    _user: AuthUser,
    ApiQuery(query): ApiQuery<WorkshopSearchQuery>,
) -> Result<Json<WorkshopSearchResponse>, AppError> {
    Ok(Json(mods::search_workshop(&state, query).await))
}

pub async fn item(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Json<WorkshopItemDto>, AppError> {
    Ok(Json(mods::workshop_item(&state, &id).await?))
}
