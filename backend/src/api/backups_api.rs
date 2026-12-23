use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::Json;
use tokio_util::io::ReaderStream;

use crate::api::{client_ip, ApiState};
use crate::auth::AuthUser;
use crate::backups::{self, BackupSettingsBody, CreateBackupBody, RestoreBody};
use crate::error::{ApiJson, AppError};
use crate::models::{
    BackupCreateResponse, BackupSettingsResponse, BackupsResponse, OkResponse, RestoreResponse,
};
use serde::Serialize;

pub async fn list(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Json<BackupsResponse>, AppError> {
    Ok(Json(backups::list_backups(&state, &id).await?))
}

pub async fn create(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<CreateBackupBody>,
) -> Result<(StatusCode, Json<BackupCreateResponse>), AppError> {
    let ip = client_ip(&headers);
    let (response, guard) = backups::create_backup(&state, &id, body).await?;
    let backup_id = response.backup.id.clone();
    let label = response.backup.label.clone();
    backups::spawn_worker(state.clone(), backup_id.clone(), guard);
    state
        .audit(
            &user.username,
            "backup.create",
            &id,
            "success",
            Some(&format!("backup={backup_id} label={label}")),
            ip.as_deref(),
        )
        .await;
    Ok((StatusCode::ACCEPTED, Json(response)))
}

pub async fn settings(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<BackupSettingsBody>,
) -> Result<Json<BackupSettingsResponse>, AppError> {
    let ip = client_ip(&headers);
    let response = backups::update_settings(&state, &id, body).await?;
    state
        .audit(
            &user.username,
            "backup.settings",
            &id,
            "success",
            None,
            ip.as_deref(),
        )
        .await;
    Ok(Json(response))
}

pub async fn remove(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
) -> Result<Json<OkResponse>, AppError> {
    let ip = client_ip(&headers);
    backups::delete_backup(&state, &id).await?;
    state
        .audit(
            &user.username,
            "backup.delete",
            &id,
            "success",
            None,
            ip.as_deref(),
        )
        .await;
    Ok(Json(OkResponse::yes()))
}

pub async fn download(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Response, AppError> {
    let (path, file_name) = backups::backup_file_path(&state, &id).await?;
    let file = tokio::fs::File::open(&path)
        .await
        .map_err(|e| AppError::internal(format!("could not open backup: {e}")))?;
    let len = file
        .metadata()
        .await
        .map_err(|e| AppError::internal(format!("could not stat backup: {e}")))?
        .len();
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{file_name}\""))
        .map_err(|_| AppError::internal("invalid backup filename"))?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CONTENT_LENGTH, len.to_string())
        .body(body)
        .map_err(|e| AppError::internal(e.to_string()))
}

pub async fn restore(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<RestoreBody>,
) -> Result<(StatusCode, Json<RestoreResponse>), AppError> {
    let ip = client_ip(&headers);
    let response = backups::restore_backup(state.clone(), &id, body).await?;
    state
        .audit(
            &user.username,
            "backup.restore",
            &id,
            "success",
            Some("Restore started"),
            ip.as_deref(),
        )
        .await;
    Ok((StatusCode::ACCEPTED, Json(response)))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreStatusResponse {
    pub job: Option<crate::state::RestoreJobState>,
}

pub async fn restore_status(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Json<RestoreStatusResponse>, AppError> {
    let _server = state.server_by_id(&id).await?;
    Ok(Json(RestoreStatusResponse {
        job: state.restore_job(&id),
    }))
}
