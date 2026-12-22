use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::api::{client_ip, ApiState};
use crate::auth::AuthUser;
use crate::config_meta::{ConfigFileDto, ValidationIssue};
use crate::config_service::{ConfigFileKind, ConfigStore, ConfigUpdate};
use crate::error::{ApiJson, ApiQuery, AppError};
use crate::servers;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetConfigResponse {
    pub ini: ConfigFileDto,
    pub sandbox: ConfigFileDto,
    pub restart_required: bool,
    pub preset: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PutConfigBody {
    pub ini: Option<Map<String, Value>>,
    pub sandbox: Option<Map<String, Value>>,
    pub raw_ini: Option<String>,
    pub raw_sandbox: Option<String>,
    pub restart: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PutConfigResponse {
    pub ok: bool,
    pub restart_required: bool,
    pub warnings: Vec<String>,
    pub ini: ConfigFileDto,
    pub sandbox: ConfigFileDto,
}

#[derive(Debug, Deserialize)]
pub struct ValidateBody {
    pub ini: Option<Map<String, Value>>,
    pub sandbox: Option<Map<String, Value>>,
}

#[derive(Debug, Serialize)]
pub struct ValidationErrorDto {
    pub field: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct ValidateResponse {
    pub valid: bool,
    pub errors: Vec<ValidationErrorDto>,
}

#[derive(Debug, Deserialize)]
pub struct RawQuery {
    pub file: String,
}

#[derive(Debug, Deserialize)]
pub struct RawPutBody {
    pub file: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct RawResponse {
    pub file: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RawPutResponse {
    pub ok: bool,
    pub restart_required: bool,
}

pub async fn get_config(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
) -> Result<Json<GetConfigResponse>, AppError> {
    let server = state.server_by_id(&id).await?;
    let store = ConfigStore::new(state.runtime.as_ref(), &server, &state.cfg.data_dir);
    let view = store.view().await?;
    Ok(Json(GetConfigResponse {
        ini: view.ini,
        sandbox: view.sandbox,
        restart_required: view.restart_required,
        preset: None,
    }))
}

pub async fn put_config(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<PutConfigBody>,
) -> Result<Json<PutConfigResponse>, AppError> {
    let server = state.server_by_id(&id).await?;
    let store = ConfigStore::new(state.runtime.as_ref(), &server, &state.cfg.data_dir);
    let update = ConfigUpdate {
        ini: body.ini,
        sandbox: body.sandbox,
        raw_ini: body.raw_ini,
        raw_sandbox: body.raw_sandbox,
    };
    let mut result = store.update(&update, body.restart.unwrap_or(false)).await?;
    let managed_warnings =
        servers::sync_config_summary(&state, &server.id, &result.ini.values).await?;
    result.warnings.extend(managed_warnings);
    state
        .set_restart_required(&server.id, result.restart_required)
        .await?;
    let ip = client_ip(&headers);
    state
        .audit(
            &user.username,
            "config.update",
            &server.name,
            "success",
            Some("Configuration files updated"),
            ip.as_deref(),
        )
        .await;
    if body.restart.unwrap_or(false) && server.is_running() {
        match servers::action(&state, &server.id, "restart", &user.username, ip.as_deref()).await {
            Ok(_) => {
                result.restart_required = false;
                result
                    .warnings
                    .push("Server restarted with the new configuration.".to_string());
            }
            Err(err) => {
                result.warnings.push(format!(
                    "Configuration saved, but restart failed: {}",
                    err.message
                ));
            }
        }
    }
    Ok(Json(PutConfigResponse {
        ok: true,
        restart_required: result.restart_required,
        warnings: result.warnings,
        ini: result.ini,
        sandbox: result.sandbox,
    }))
}

pub async fn validate(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
    ApiJson(body): ApiJson<ValidateBody>,
) -> Result<Json<ValidateResponse>, AppError> {
    let _server = state.server_by_id(&id).await?;
    let issues: Vec<ValidationIssue> =
        ConfigStore::validate(body.ini.as_ref(), body.sandbox.as_ref());
    Ok(Json(ValidateResponse {
        valid: issues.is_empty(),
        errors: issues
            .into_iter()
            .map(|issue| ValidationErrorDto {
                field: issue.field,
                message: issue.message,
            })
            .collect(),
    }))
}

pub async fn get_raw(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    _user: AuthUser,
    ApiQuery(query): ApiQuery<RawQuery>,
) -> Result<Json<RawResponse>, AppError> {
    let kind = ConfigFileKind::parse(&query.file)?;
    let server = state.server_by_id(&id).await?;
    let store = ConfigStore::new(state.runtime.as_ref(), &server, &state.cfg.data_dir);
    let (file, content) = store.get_raw(kind).await?;
    Ok(Json(RawResponse { file, content }))
}

pub async fn put_raw(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<RawPutBody>,
) -> Result<Json<RawPutResponse>, AppError> {
    let kind = ConfigFileKind::parse(&body.file)?;
    let server = state.server_by_id(&id).await?;
    let store = ConfigStore::new(state.runtime.as_ref(), &server, &state.cfg.data_dir);
    store.put_raw(kind, &body.content).await?;
    if kind == ConfigFileKind::Ini {
        let doc = store.load_ini().await?;
        let values: Map<String, Value> = doc.values().into_iter().collect();
        if let Err(err) = servers::sync_config_summary(&state, &server.id, &values).await {
            tracing::warn!(error = %err, "could not sync INI summary after raw write");
        }
    }
    let restart_required = server.is_running();
    state
        .set_restart_required(&server.id, restart_required)
        .await?;
    let ip = client_ip(&headers);
    state
        .audit(
            &user.username,
            "config.update_raw",
            &server.name,
            "success",
            Some(&format!("file={}", kind.as_str())),
            ip.as_deref(),
        )
        .await;
    Ok(Json(RawPutResponse {
        ok: true,
        restart_required,
    }))
}
