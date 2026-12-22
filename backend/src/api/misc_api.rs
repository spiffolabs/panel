use std::convert::Infallible;
use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::sse::{Event, Sse};
use axum::Json;
use chrono::Utc;
use futures::Stream;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::api::{client_ip, ApiState};
use crate::auth::{AuthUser, SseAuthUser};
use crate::backups;
use crate::db;
use crate::error::{ApiJson, ApiQuery, AppError};
use crate::models::{
    AlertDto, AuditResponse, BackupDefaultsDto, DashboardResponse, DashboardSystem,
    DashboardTotals, DockerInfoDto, DockerLimitsDto, HealthResponse, ServerWithStats, SettingsDto,
    StatsDto, SteamStatusDto, StorageDto, SystemInfoDto,
};
use crate::servers::validate_auto_backup;
use crate::util::{bytes_to_gb, dir_size_bytes, disk_usage, now_iso, sanitize_single_line};

pub async fn health(State(state): State<ApiState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_sec: state.uptime_sec(),
        runtime: state.cfg.runtime.as_str().to_string(),
    })
}

pub async fn dashboard(
    State(state): State<ApiState>,
    _user: AuthUser,
) -> Result<Json<DashboardResponse>, AppError> {
    let rows = state.list_servers().await?;
    let dtos = state.server_dtos(&rows).await;
    let mut servers = Vec::with_capacity(rows.len());
    let mut totals = DashboardTotals {
        servers: rows.len() as i64,
        running: 0,
        players_online: 0,
        backups_size_bytes: backups::total_backup_size(&state).await,
        cpu_percent: 0.0,
        memory_used_mb: 0.0,
    };
    for (idx, row) in rows.iter().enumerate() {
        let stats = state
            .runtime
            .stats(row)
            .await
            .unwrap_or_else(|_| StatsDto::empty(row));
        if row.status == "running" {
            totals.running += 1;
        }
        totals.players_online += stats.players_online;
        totals.cpu_percent += stats.cpu_percent;
        totals.memory_used_mb += stats.memory_used_mb;
        servers.push(ServerWithStats {
            server: dtos[idx].clone(),
            stats,
        });
    }
    totals.cpu_percent = crate::util::round2(totals.cpu_percent);
    totals.memory_used_mb = crate::util::round2(totals.memory_used_mb);

    let diagnostics = state.runtime.diagnostics().await;
    let steam_configured = state.steam_configured().await;
    let mut alerts = Vec::new();
    for row in &rows {
        if row.status == "error" {
            alerts.push(AlertDto {
                id: Uuid::new_v4().to_string(),
                severity: "critical".to_string(),
                title: "Server error".to_string(),
                message: format!("{} is in an error state", row.name),
                ts: now_iso(),
                server_id: Some(row.id.clone()),
            });
        } else if row.health == "unhealthy" {
            alerts.push(AlertDto {
                id: Uuid::new_v4().to_string(),
                severity: "critical".to_string(),
                title: "Unhealthy server".to_string(),
                message: format!("{} failed its runtime health checks", row.name),
                ts: now_iso(),
                server_id: Some(row.id.clone()),
            });
        } else if row.health == "degraded" {
            alerts.push(AlertDto {
                id: Uuid::new_v4().to_string(),
                severity: "warning".to_string(),
                title: "Degraded server".to_string(),
                message: format!("{} is running in a degraded state", row.name),
                ts: now_iso(),
                server_id: Some(row.id.clone()),
            });
        }
    }
    let failed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM backups WHERE status = 'failed' AND created_at >= ?",
    )
    .bind(crate::util::iso(Utc::now() - chrono::Duration::hours(24)))
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    if failed > 0 {
        alerts.push(AlertDto {
            id: Uuid::new_v4().to_string(),
            severity: "warning".to_string(),
            title: "Recent backup failures".to_string(),
            message: format!("{failed} backup(s) failed in the last 24 hours"),
            ts: now_iso(),
            server_id: None,
        });
    }
    if state.cfg.runtime == crate::config::RuntimeKind::Docker && !diagnostics.available {
        alerts.push(AlertDto {
            id: Uuid::new_v4().to_string(),
            severity: "critical".to_string(),
            title: "Docker unavailable".to_string(),
            message: diagnostics
                .error
                .clone()
                .unwrap_or_else(|| "Docker Engine API is not reachable".to_string()),
            ts: now_iso(),
            server_id: None,
        });
    }
    if !steam_configured {
        alerts.push(AlertDto {
            id: Uuid::new_v4().to_string(),
            severity: "info".to_string(),
            title: "Steam API key not configured".to_string(),
            message: "Workshop search and Steam avatars are disabled until a key is added."
                .to_string(),
            ts: now_iso(),
            server_id: None,
        });
    }
    let (_, free) = disk_usage(&state.cfg.data_dir);
    if free < 5 * 1024 * 1024 * 1024 {
        alerts.push(AlertDto {
            id: Uuid::new_v4().to_string(),
            severity: if free < 1024 * 1024 * 1024 {
                "critical"
            } else {
                "warning"
            }
            .to_string(),
            title: "Low disk space".to_string(),
            message: format!("{:.1} GB free on the panel volume", bytes_to_gb(free)),
            ts: now_iso(),
            server_id: None,
        });
    }
    alerts.truncate(12);

    Ok(Json(DashboardResponse {
        totals,
        servers,
        alerts,
        recent: state.recent_audit(10).await?,
        system: DashboardSystem {
            version: env!("CARGO_PKG_VERSION").to_string(),
            runtime: state.cfg.runtime.as_str().to_string(),
            steam_configured,
            docker_available: diagnostics.available,
            uptime_sec: state.uptime_sec(),
        },
    }))
}

pub async fn system(
    State(state): State<ApiState>,
    _user: AuthUser,
) -> Result<Json<SystemInfoDto>, AppError> {
    let diagnostics = state.runtime.diagnostics().await;
    let (total, free) = disk_usage(&state.cfg.data_dir);
    let backups_dir = state.cfg.backups_dir();
    let backups_bytes = tokio::task::spawn_blocking(move || dir_size_bytes(&backups_dir))
        .await
        .unwrap_or(0);
    Ok(Json(SystemInfoDto {
        version: env!("CARGO_PKG_VERSION").to_string(),
        runtime: state.cfg.runtime.as_str().to_string(),
        uptime_sec: state.uptime_sec(),
        docker: DockerInfoDto {
            available: diagnostics.available,
            host: diagnostics.host,
            server_version: diagnostics.server_version,
            is_dind: diagnostics.is_dind,
            containers: diagnostics.containers,
            limits: DockerLimitsDto {
                cpu_cores: diagnostics.cpu_cores,
                memory_mb: diagnostics.memory_mb,
            },
        },
        storage: StorageDto {
            data_dir: state.cfg.data_dir.display().to_string(),
            free_gb: bytes_to_gb(free),
            total_gb: bytes_to_gb(total),
            backups_gb: bytes_to_gb(backups_bytes),
        },
        steam: SteamStatusDto {
            configured: state.steam_configured().await,
        },
    }))
}

pub async fn get_settings(
    State(state): State<ApiState>,
    _user: AuthUser,
) -> Result<Json<SettingsDto>, AppError> {
    Ok(Json(db::settings_snapshot(&state.db).await?))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsBody {
    pub panel_name: Option<String>,
    pub steam_api_key: Option<String>,
    pub timezone: Option<String>,
    pub backup_defaults: Option<BackupDefaultsDto>,
}

pub async fn put_settings(
    State(state): State<ApiState>,
    headers: HeaderMap,
    user: AuthUser,
    ApiJson(body): ApiJson<UpdateSettingsBody>,
) -> Result<Json<SettingsDto>, AppError> {
    // Validate the complete request before persisting anything.
    let panel_name = match &body.panel_name {
        Some(panel_name) => {
            let panel_name = sanitize_single_line(panel_name, 60);
            if panel_name.is_empty() {
                return Err(AppError::validation(
                    "Panel name cannot be empty",
                    json!([{ "field": "panelName", "message": "Required" }]),
                ));
            }
            Some(panel_name)
        }
        None => None,
    };
    let timezone = match &body.timezone {
        Some(timezone) => {
            let timezone = timezone.trim().to_string();
            let valid = (1..=64).contains(&timezone.len())
                && timezone
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '+' | '-' | ':'));
            if !valid {
                return Err(AppError::validation(
                    "Invalid timezone",
                    json!([{ "field": "timezone", "message": "Use an IANA name such as UTC or Europe/Berlin" }]),
                ));
            }
            Some(timezone)
        }
        None => None,
    };
    let backup_defaults = match &body.backup_defaults {
        Some(defaults) => {
            let auto = crate::models::AutoBackupDto {
                enabled: true,
                interval_hours: defaults.interval_hours,
                retention_days: defaults.retention_days,
                max_count: defaults.max_count,
                compression: defaults.compression.clone(),
            };
            validate_auto_backup(&auto)?;
            Some(defaults.clone())
        }
        None => None,
    };
    let steam_key = match &body.steam_api_key {
        Some(key) => {
            let key = key.trim();
            if key.is_empty() {
                Some(None)
            } else {
                let valid = key.len() <= 128 && key.bytes().all(|b| b.is_ascii_graphic());
                if !valid {
                    return Err(AppError::validation(
                        "Invalid Steam API key",
                        json!([{ "field": "steamApiKey", "message": "Invalid characters" }]),
                    ));
                }
                Some(Some(key.to_string()))
            }
        }
        None => None,
    };
    let key_details = match &steam_key {
        Some(Some(_)) => Some("Steam API key updated"),
        Some(None) => Some("Steam API key cleared"),
        None => None,
    };

    let mut tx = state.db.begin().await?;
    if let Some(panel_name) = &panel_name {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ('panelName', ?) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(panel_name)
        .execute(&mut *tx)
        .await?;
    }
    if let Some(timezone) = &timezone {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ('timezone', ?) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(timezone)
        .execute(&mut *tx)
        .await?;
    }
    if let Some(defaults) = &backup_defaults {
        for (key, value) in [
            ("backupRetentionDays", defaults.retention_days.to_string()),
            ("backupMaxCount", defaults.max_count.to_string()),
            ("backupCompression", defaults.compression.clone()),
            ("backupIntervalHours", defaults.interval_hours.to_string()),
        ] {
            sqlx::query(
                "INSERT INTO settings (key, value) VALUES (?, ?) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )
            .bind(key)
            .bind(value)
            .execute(&mut *tx)
            .await?;
        }
    }
    match &steam_key {
        Some(Some(key)) => {
            sqlx::query(
                "INSERT INTO settings (key, value) VALUES ('steamApiKey', ?) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )
            .bind(key)
            .execute(&mut *tx)
            .await?;
        }
        Some(None) => {
            sqlx::query("DELETE FROM settings WHERE key = 'steamApiKey'")
                .execute(&mut *tx)
                .await?;
        }
        None => {}
    }
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES ('settingsUpdatedAt', ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(now_iso())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let ip = client_ip(&headers);
    state
        .audit(
            &user.username,
            "settings.update",
            "panel",
            "success",
            key_details,
            ip.as_deref(),
        )
        .await;
    Ok(Json(db::settings_snapshot(&state.db).await?))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditQuery {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

pub async fn audit(
    State(state): State<ApiState>,
    _user: AuthUser,
    ApiQuery(query): ApiQuery<AuditQuery>,
) -> Result<Json<AuditResponse>, AppError> {
    let page = query.page.unwrap_or(1).clamp(1, 100_000);
    let per_page = query.per_page.unwrap_or(50).clamp(1, 200);
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_events")
        .fetch_one(&state.db)
        .await?;
    let rows = sqlx::query_as::<_, crate::models::AuditRow>(
        "SELECT * FROM audit_events ORDER BY ts DESC LIMIT ? OFFSET ?",
    )
    .bind(per_page)
    .bind((page - 1) * per_page)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(AuditResponse {
        items: rows.iter().map(|r| r.to_dto()).collect(),
        total,
        page,
        per_page,
    }))
}

pub async fn events(
    State(state): State<ApiState>,
    _user: SseAuthUser,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.events.subscribe();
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
                        Ok(event) => {
                            let data = serde_json::to_string(&event)
                                .unwrap_or_else(|_| "{}".to_string());
                            yield Ok(Event::default().event(&event.event_type).data(data));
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
                        .data(json!({"ts": now_iso()}).to_string()));
                }
                _ = shutdown.cancelled() => break,
            }
        }
    };
    Sse::new(stream)
}
