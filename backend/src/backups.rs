use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::archive;
use crate::error::AppError;
use crate::models::{
    AutoBackupDto, BackupCreateResponse, BackupRow, BackupSettingsResponse, BackupsResponse,
    RestoreResponse, RetentionDto, ServerRow,
};
use crate::servers::validate_auto_backup;
use crate::state::{AppState, OperationGuard, RestoreJobState};
use crate::util::{now_iso, parse_iso, safe_filename, sanitize_single_line, sha256_file};

pub const AUTO_BACKUP_LABEL: &str = "Auto backup";

/// Removes a staged temp archive on drop so early returns cannot leak it.
struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBackupBody {
    pub label: Option<String>,
    pub save_first: Option<bool>,
    pub compression: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettingsBody {
    pub retention_days: i64,
    pub max_count: i64,
    pub auto_enabled: Option<bool>,
    pub interval_hours: Option<i64>,
    pub compression: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBody {
    pub create_safety_backup: Option<bool>,
}

pub async fn list_backups(state: &AppState, server_id: &str) -> Result<BackupsResponse, AppError> {
    let server = state.server_by_id(server_id).await?;
    let rows = sqlx::query_as::<_, BackupRow>(
        "SELECT * FROM backups WHERE server_id = ? ORDER BY created_at DESC",
    )
    .bind(&server.id)
    .fetch_all(&state.db)
    .await?;
    let total: i64 = rows
        .iter()
        .filter(|b| b.status == "completed")
        .map(|b| b.size_bytes)
        .sum();
    Ok(BackupsResponse {
        items: rows.iter().map(|b| b.to_dto()).collect(),
        retention: RetentionDto {
            days: server.auto_backup_retention_days,
            max_count: server.auto_backup_max_count,
        },
        total_size_bytes: total,
    })
}

pub async fn create_backup(
    state: &AppState,
    server_id: &str,
    body: CreateBackupBody,
) -> Result<(BackupCreateResponse, OperationGuard), AppError> {
    let server = state.server_by_id(server_id).await?;
    let guard = state.operations.try_acquire(&server.id, "backup")?;
    let response = create_backup_record(state, &server, body).await?;
    Ok((response, guard))
}

pub async fn create_backup_record(
    state: &AppState,
    server: &ServerRow,
    body: CreateBackupBody,
) -> Result<BackupCreateResponse, AppError> {
    let compression = body
        .compression
        .as_deref()
        .unwrap_or(&server.auto_backup_compression)
        .to_string();
    if !matches!(compression.as_str(), "zstd" | "gzip") {
        return Err(AppError::validation(
            "Compression must be zstd or gzip",
            json!([{ "field": "compression", "message": "Invalid compression" }]),
        ));
    }
    let label = body
        .label
        .as_deref()
        .map(|l| sanitize_single_line(l, 80))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "Manual backup".to_string());
    let save_first = body.save_first.unwrap_or(true);
    let id = Uuid::new_v4().to_string();
    let stamp = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let short = &id[..8];
    let ext = if compression == "zstd" { "zst" } else { "gz" };
    let file_name = format!("spiffo-{}-{stamp}-{short}.tar.{ext}", server.slug);
    let now = now_iso();
    sqlx::query(
        "INSERT INTO backups (id, server_id, label, file_name, size_bytes, compression, \
         status, includes_world, save_first, checksum, error, created_at, completed_at) \
         VALUES (?, ?, ?, ?, 0, ?, 'running', 1, ?, NULL, NULL, ?, NULL)",
    )
    .bind(&id)
    .bind(&server.id)
    .bind(&label)
    .bind(&file_name)
    .bind(&compression)
    .bind(i64::from(save_first))
    .bind(&now)
    .execute(&state.db)
    .await?;
    let row = backup_by_id(state, &id).await?;
    state.logs.push(
        &server.id,
        "system",
        "panel",
        &format!("Backup started: {label}"),
    );
    state.emit(
        "backup.updated",
        serde_json::to_value(row.to_dto()).unwrap_or(json!(null)),
    );
    Ok(BackupCreateResponse {
        backup: row.to_dto(),
    })
}

pub fn spawn_worker(state: Arc<AppState>, backup_id: String, guard: OperationGuard) {
    let job = state.background_jobs.track();
    tokio::spawn(async move {
        let _job = job;
        let _guard = guard;
        if let Err(err) = run_backup(&state, &backup_id).await {
            tracing::warn!(backup = %backup_id, error = %err.message, "backup failed");
        }
    });
}

pub async fn run_backup(state: &AppState, backup_id: &str) -> Result<BackupRow, AppError> {
    let backup = backup_by_id(state, backup_id).await?;
    if backup.status != "running" {
        return Ok(backup);
    }
    let server = state.server_by_id(&backup.server_id).await?;
    let result = run_backup_inner(state, &server, &backup).await;
    match result {
        Ok(completed) => {
            let is_safety = backup.label.starts_with("Safety backup before restore")
                || backup.label.starts_with("Rollback safety backup");
            // A restore safety backup must never trigger retention while the
            // restore is still in flight: retention could delete either the
            // safety copy or the source archive being restored.
            if !is_safety {
                if let Err(err) = apply_retention(state, &server, &backup.id).await {
                    tracing::warn!(error = %err, "backup retention failed");
                }
            }
            if backup.label == AUTO_BACKUP_LABEL {
                mark_auto_backup(state, &server.id).await;
            }
            state.emit(
                "backup.updated",
                serde_json::to_value(completed.to_dto()).unwrap_or(json!(null)),
            );
            Ok(completed)
        }
        Err(err) => {
            if backup.label == AUTO_BACKUP_LABEL {
                schedule_auto_backup_retry(state, &server).await;
            }
            let _ = sqlx::query(
                "UPDATE backups SET status = 'failed', error = ?, completed_at = ? WHERE id = ?",
            )
            .bind(&err.message)
            .bind(now_iso())
            .bind(&backup.id)
            .execute(&state.db)
            .await;
            let path = state.cfg.backups_dir().join(&backup.file_name);
            let _ = tokio::fs::remove_file(path).await;
            if let Ok(failed) = backup_by_id(state, &backup.id).await {
                state.emit(
                    "backup.updated",
                    serde_json::to_value(failed.to_dto()).unwrap_or(json!(null)),
                );
            }
            state
                .audit(
                    "system",
                    "backup.failed",
                    &server.name,
                    "failure",
                    Some(&err.message),
                    None,
                )
                .await;
            state.alert(
                "warning",
                "Backup failed",
                &format!("{}: {}", server.name, err.message),
                Some(&server.id),
            );
            state.logs.push(
                &server.id,
                "error",
                "panel",
                &format!("Backup failed: {}", err.message),
            );
            Err(err)
        }
    }
}

async fn run_backup_inner(
    state: &AppState,
    server: &ServerRow,
    backup: &BackupRow,
) -> Result<BackupRow, AppError> {
    if server.is_running() && backup.save_first != 0 {
        let output = state.runtime.rcon(server, "save").await.map_err(|e| {
            AppError::new(
                axum::http::StatusCode::BAD_GATEWAY,
                "SAVE_FAILED",
                format!("World save before backup failed: {e}"),
                None,
            )
        })?;
        state.logs.push(&server.id, "system", "rcon", output.trim());
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    } else if server.is_running() {
        state.logs.push(
            &server.id,
            "warn",
            "panel",
            "Backup requested with saveFirst=false; world was not saved",
        );
    }

    let tar_path = state.runtime.export_world(server).await?;
    let validate_path = tar_path.clone();
    let validation =
        tokio::task::spawn_blocking(move || archive::validate_tar(&validate_path, Some("Zomboid")))
            .await
            .map_err(|e| AppError::internal(e.to_string()))?;
    if let Err(err) = validation {
        let _ = tokio::fs::remove_file(&tar_path).await;
        return Err(AppError::internal(format!(
            "world archive is not restore-safe: {err}"
        )));
    }
    let dest = state.cfg.backups_dir().join(&backup.file_name);
    let compression = backup.compression.clone();
    let tar_for_task = tar_path.clone();
    let dest_for_task = dest.clone();
    let compressed = match tokio::task::spawn_blocking(move || {
        archive::compress_file(&tar_for_task, &dest_for_task, &compression)
    })
    .await
    {
        Ok(result) => result,
        Err(err) => {
            let _ = tokio::fs::remove_file(&tar_path).await;
            return Err(AppError::internal(err.to_string()));
        }
    };
    if let Err(err) = compressed {
        let _ = tokio::fs::remove_file(&tar_path).await;
        return Err(AppError::internal(format!("compression failed: {err}")));
    }
    let _ = tokio::fs::remove_file(&tar_path).await;
    let _ = crate::config::set_perms(&dest, 0o600);

    let checksum = tokio::task::spawn_blocking({
        let dest = dest.clone();
        move || sha256_file(&dest)
    })
    .await
    .map_err(|e| AppError::internal(e.to_string()))?
    .map_err(|e| AppError::internal(e.to_string()))?;
    let size = tokio::fs::metadata(&dest)
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
        .len() as i64;
    let completed_at = now_iso();
    sqlx::query(
        "UPDATE backups SET status = 'completed', size_bytes = ?, checksum = ?, \
         completed_at = ?, error = NULL WHERE id = ?",
    )
    .bind(size)
    .bind(&checksum)
    .bind(&completed_at)
    .bind(&backup.id)
    .execute(&state.db)
    .await?;
    state
        .logs
        .push(&server.id, "system", "panel", "Backup completed");
    backup_by_id(state, &backup.id).await
}

async fn apply_retention(
    state: &AppState,
    server: &ServerRow,
    protected_id: &str,
) -> Result<(), AppError> {
    let rows = sqlx::query_as::<_, BackupRow>(
        "SELECT * FROM backups WHERE server_id = ? AND status = 'completed' \
         ORDER BY completed_at DESC, created_at DESC",
    )
    .bind(&server.id)
    .fetch_all(&state.db)
    .await?;
    let cutoff = Utc::now() - chrono::Duration::days(server.auto_backup_retention_days.max(1));
    let mut ordinary_kept = 0i64;
    let mut safety_kept = 0i64;
    for backup in rows {
        let is_safety = backup.label.starts_with("Safety backup before restore")
            || backup.label.starts_with("Rollback safety backup");
        if backup.id == protected_id {
            if is_safety {
                safety_kept += 1;
            } else {
                ordinary_kept += 1;
            }
            continue;
        }
        if is_safety {
            safety_kept += 1;
            if safety_kept > state.cfg.safety_backup_max.max(1) {
                if let Some(name) = safe_filename(&backup.file_name) {
                    let _ = tokio::fs::remove_file(state.cfg.backups_dir().join(name)).await;
                }
                sqlx::query("DELETE FROM backups WHERE id = ?")
                    .bind(&backup.id)
                    .execute(&state.db)
                    .await?;
            }
            continue;
        }
        let too_old = backup
            .completed_at
            .as_deref()
            .and_then(parse_iso)
            .map(|ts| ts < cutoff)
            .unwrap_or(false);
        let over_count = ordinary_kept >= server.auto_backup_max_count.max(1);
        if too_old || over_count {
            if let Some(name) = safe_filename(&backup.file_name) {
                let _ = tokio::fs::remove_file(state.cfg.backups_dir().join(name)).await;
            }
            sqlx::query("DELETE FROM backups WHERE id = ?")
                .bind(&backup.id)
                .execute(&state.db)
                .await?;
        } else {
            ordinary_kept += 1;
        }
    }
    Ok(())
}

pub async fn update_settings(
    state: &AppState,
    server_id: &str,
    body: BackupSettingsBody,
) -> Result<BackupSettingsResponse, AppError> {
    let server = state.server_by_id(server_id).await?;
    let auto = AutoBackupDto {
        enabled: body.auto_enabled.unwrap_or(server.auto_backup_enabled != 0),
        interval_hours: body
            .interval_hours
            .unwrap_or(server.auto_backup_interval_hours),
        retention_days: body.retention_days,
        max_count: body.max_count,
        compression: body
            .compression
            .unwrap_or_else(|| server.auto_backup_compression.clone()),
    };
    validate_auto_backup(&auto)?;
    sqlx::query(
        "UPDATE servers SET auto_backup_enabled = ?, auto_backup_interval_hours = ?, \
         auto_backup_retention_days = ?, auto_backup_max_count = ?, \
         auto_backup_compression = ?, updated_at = ? WHERE id = ?",
    )
    .bind(i64::from(auto.enabled))
    .bind(auto.interval_hours)
    .bind(auto.retention_days)
    .bind(auto.max_count)
    .bind(&auto.compression)
    .bind(now_iso())
    .bind(&server.id)
    .execute(&state.db)
    .await?;
    state
        .emit_server(&state.server_by_id(&server.id).await?)
        .await;
    Ok(BackupSettingsResponse {
        ok: true,
        auto_backup: auto,
    })
}

pub async fn delete_backup(state: &AppState, backup_id: &str) -> Result<(), AppError> {
    let backup = backup_by_id(state, backup_id).await?;
    if backup.status == "running" {
        return Err(AppError::conflict(
            "BACKUP_RUNNING",
            "Cannot delete a backup while it is running",
        ));
    }
    let _guard = state
        .operations
        .try_acquire(&backup.server_id, "backup.delete")?;
    if let Some(name) = safe_filename(&backup.file_name) {
        let _ = tokio::fs::remove_file(state.cfg.backups_dir().join(name)).await;
    }
    sqlx::query("DELETE FROM backups WHERE id = ?")
        .bind(&backup.id)
        .execute(&state.db)
        .await?;
    state.emit(
        "backup.updated",
        json!({ "id": backup.id, "serverId": backup.server_id, "deleted": true }),
    );
    Ok(())
}

pub async fn backup_file_path(
    state: &AppState,
    backup_id: &str,
) -> Result<(PathBuf, String), AppError> {
    let backup = backup_by_id(state, backup_id).await?;
    if backup.status != "completed" {
        return Err(AppError::conflict(
            "BACKUP_NOT_READY",
            "Backup is not completed yet",
        ));
    }
    let name = safe_filename(&backup.file_name)
        .ok_or_else(|| AppError::internal("Invalid backup file name"))?;
    let path = state.cfg.backups_dir().join(name);
    let exists = tokio::fs::metadata(&path).await.is_ok();
    if !exists {
        return Err(AppError::not_found(
            "BACKUP_FILE_MISSING",
            "Backup archive is missing from storage",
        ));
    }
    Ok((path, backup.file_name))
}

pub async fn restore_backup(
    state: Arc<AppState>,
    backup_id: &str,
    body: RestoreBody,
) -> Result<RestoreResponse, AppError> {
    let backup = backup_by_id(&state, backup_id).await?;
    if backup.status != "completed" {
        return Err(AppError::conflict(
            "BACKUP_NOT_READY",
            "Only completed backups can be restored",
        ));
    }
    let _ = backup_file_path(&state, backup_id).await?;
    let safety = body.create_safety_backup.unwrap_or(true);
    let server = state.server_by_id(&backup.server_id).await?;
    let guard = state.operations.try_acquire(&server.id, "restore")?;
    state
        .logs
        .push(&server.id, "system", "panel", "Restore queued");
    let backup_id = backup_id.to_string();
    let server_id = server.id.clone();
    let label = backup.label.clone();
    let file_name = backup.file_name.clone();
    let started_at = now_iso();
    state.set_restore_job(RestoreJobState {
        backup_id: backup_id.clone(),
        server_id: server_id.clone(),
        label: label.clone(),
        file_name: file_name.clone(),
        status: "running".to_string(),
        message: None,
        started_at: started_at.clone(),
        finished_at: None,
    });
    let job = state.background_jobs.track();
    let state_clone = state.clone();
    tokio::spawn(async move {
        let _job = job;
        let _guard = guard;
        let result = run_restore(&state_clone, &backup_id, safety).await;
        match &result {
            Ok(()) => state_clone.set_restore_job(RestoreJobState {
                backup_id: backup_id.clone(),
                server_id: server_id.clone(),
                label: label.clone(),
                file_name: file_name.clone(),
                status: "completed".to_string(),
                message: Some("Restore completed".to_string()),
                started_at: started_at.clone(),
                finished_at: Some(now_iso()),
            }),
            Err(err) => {
                state_clone.set_restore_job(RestoreJobState {
                    backup_id: backup_id.clone(),
                    server_id: server_id.clone(),
                    label: label.clone(),
                    file_name: file_name.clone(),
                    status: "failed".to_string(),
                    message: Some(err.message.clone()),
                    started_at: started_at.clone(),
                    finished_at: Some(now_iso()),
                });
                tracing::warn!(backup = %backup_id, error = %err.message, "restore failed");
                state_clone.alert("critical", "Restore failed", &err.message, Some(&server_id));
                state_clone
                    .audit(
                        "system",
                        "backup.restore",
                        &server_id,
                        "failure",
                        Some(&err.message),
                        None,
                    )
                    .await;
            }
        }
    });
    Ok(RestoreResponse {
        ok: true,
        message: "Restore started".to_string(),
    })
}

async fn decompress_and_validate(
    state: &AppState,
    archive_path: &std::path::Path,
    compression: &str,
) -> Result<PathBuf, AppError> {
    let tar_path = state
        .cfg
        .tmp_dir()
        .join(format!("restore-{}.tar", Uuid::new_v4()));
    let archive = archive_path.to_path_buf();
    let tar = tar_path.clone();
    let compression = compression.to_string();
    let result = match tokio::task::spawn_blocking(move || {
        archive::decompress_file(&archive, &tar, &compression)?;
        archive::validate_tar(&tar, Some("Zomboid"))?;
        Ok::<(), archive::ArchiveError>(())
    })
    .await
    {
        Ok(result) => result,
        Err(err) => {
            let _ = tokio::fs::remove_file(&tar_path).await;
            return Err(AppError::internal(err.to_string()));
        }
    };
    if let Err(err) = result {
        let _ = tokio::fs::remove_file(&tar_path).await;
        return Err(AppError::bad_request(
            "INVALID_BACKUP",
            format!("Backup archive is unsafe or corrupt: {err}"),
        ));
    }
    Ok(tar_path)
}

async fn restart_after_restore(
    state: &AppState,
    server: &ServerRow,
    was_running: bool,
    health: &str,
) {
    if !was_running {
        let _ = state
            .set_server_status(&server.id, "stopped", Some("unknown"), None)
            .await;
        return;
    }
    match state.runtime.start(server).await {
        Ok(()) => {
            let _ = state
                .set_server_status(&server.id, "running", Some(health), Some(&now_iso()))
                .await;
        }
        Err(err) => {
            tracing::warn!(error = %err, "restart after restore/rollback failed");
            let _ = state
                .set_server_status(&server.id, "error", Some("unhealthy"), None)
                .await;
        }
    }
}

async fn run_restore(state: &AppState, backup_id: &str, safety: bool) -> Result<(), AppError> {
    let backup = backup_by_id(state, backup_id).await?;
    let server = state.server_by_id(&backup.server_id).await?;
    let was_running = server.is_running();

    if let Some(expected) = backup.checksum.clone() {
        let Some(name) = safe_filename(&backup.file_name) else {
            return Err(AppError::internal("Invalid backup file name"));
        };
        let archive = state.cfg.backups_dir().join(name);
        let actual = tokio::task::spawn_blocking(move || sha256_file(&archive))
            .await
            .map_err(|e| AppError::internal(e.to_string()))?
            .map_err(|e| AppError::internal(e.to_string()))?;
        if actual != expected {
            return Err(AppError::bad_request(
                "BACKUP_CHECKSUM_MISMATCH",
                "Backup archive failed its SHA-256 integrity check",
            ));
        }
    }

    let Some(archive_name) = safe_filename(&backup.file_name) else {
        return Err(AppError::internal("Invalid backup file name"));
    };
    let archive_path = state.cfg.backups_dir().join(archive_name);
    // Stage and validate the source BEFORE stopping or touching the world.
    let source_tar = decompress_and_validate(state, &archive_path, &backup.compression).await?;
    let _source_tar_guard = TempFileGuard(source_tar.clone());

    if was_running {
        let _ = state.runtime.rcon(&server, "save").await;
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        let _ = state.runtime.rcon(&server, "quit").await;
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    state.cancel_log_task(&server.id);
    state
        .set_server_status(&server.id, "stopping", None, None)
        .await?;
    if let Err(err) = state.runtime.stop(&server).await {
        let _ = tokio::fs::remove_file(&source_tar).await;
        state
            .set_server_status(&server.id, "error", Some("unhealthy"), None)
            .await?;
        state.alert(
            "critical",
            "Restore failed",
            &format!("{}: could not stop server ({err})", server.name),
            Some(&server.id),
        );
        return Err(err.into());
    }
    let stopped = state
        .set_server_status(&server.id, "stopped", Some("unknown"), None)
        .await?;

    // Always take a rollback backup, even if the caller hid the safety-backup
    // option. Restore must never be able to destroy the only copy of the world.
    let safety_label = format!(
        "Safety backup before restore {}",
        Utc::now().format("%Y-%m-%d %H:%M:%S")
    );
    let safety_created = create_backup_record(
        state,
        &stopped,
        CreateBackupBody {
            label: Some(safety_label),
            save_first: Some(false),
            compression: Some(stopped.auto_backup_compression.clone()),
        },
    )
    .await;
    let safety_backup = match safety_created {
        Ok(created) => match run_backup(state, &created.backup.id).await {
            Ok(row) => row,
            Err(err) => {
                let _ = tokio::fs::remove_file(&source_tar).await;
                restart_after_restore(state, &stopped, was_running, "degraded").await;
                state.alert(
                    "critical",
                    "Restore aborted",
                    &format!(
                        "{}: safety backup failed, original world left intact ({})",
                        server.name, err.message
                    ),
                    Some(&server.id),
                );
                state
                    .audit(
                        "system",
                        "backup.restore",
                        &server.name,
                        "failure",
                        Some("safety backup failed"),
                        None,
                    )
                    .await;
                return Err(AppError::new(
                    axum::http::StatusCode::BAD_GATEWAY,
                    "SAFETY_BACKUP_FAILED",
                    format!("Safety backup failed; restore aborted: {}", err.message),
                    None,
                ));
            }
        },
        Err(err) => {
            let _ = tokio::fs::remove_file(&source_tar).await;
            restart_after_restore(state, &stopped, was_running, "degraded").await;
            state.alert(
                "critical",
                "Restore aborted",
                &format!(
                    "{}: could not register safety backup ({})",
                    server.name, err.message
                ),
                Some(&server.id),
            );
            return Err(err);
        }
    };

    if let Err(import_err) = state.runtime.import_world(&stopped, &source_tar).await {
        let _ = tokio::fs::remove_file(&source_tar).await;
        state.alert(
            "critical",
            "Restore failed; rolling back",
            &format!(
                "{}: import failed ({}); restoring the pre-restore safety copy",
                server.name, import_err
            ),
            Some(&server.id),
        );
        let Some(safety_name) = safe_filename(&safety_backup.file_name) else {
            return Err(AppError::internal("Invalid safety backup file name"));
        };
        let safety_path = state.cfg.backups_dir().join(safety_name);
        let rollback =
            match decompress_and_validate(state, &safety_path, &safety_backup.compression).await {
                Ok(tar) => {
                    let result = state.runtime.import_world(&stopped, &tar).await;
                    let _ = tokio::fs::remove_file(&tar).await;
                    result
                }
                Err(err) => Err(crate::runtime::RuntimeError::Failed(err.message)),
            };
        match rollback {
            Ok(()) => {
                restart_after_restore(state, &stopped, was_running, "degraded").await;
                state
                    .audit(
                        "system",
                        "backup.restore",
                        &server.name,
                        "failure",
                        Some(&format!("import failed; rolled back: {import_err}")),
                        None,
                    )
                    .await;
                state.alert(
                    "critical",
                    "Restore rolled back",
                    &format!(
                        "{}: original world was restored after a failed import",
                        server.name
                    ),
                    Some(&server.id),
                );
            }
            Err(rollback_err) => {
                let _ = state
                    .set_server_status(&stopped.id, "error", Some("unhealthy"), None)
                    .await;
                state
                    .audit(
                        "system",
                        "backup.restore",
                        &server.name,
                        "failure",
                        Some(&format!(
                            "import failed ({import_err}); rollback failed ({rollback_err})"
                        )),
                        None,
                    )
                    .await;
                state.alert(
                    "critical",
                    "Restore rollback failed",
                    &format!(
                        "{}: both restore and rollback failed; manual recovery required",
                        server.name
                    ),
                    Some(&server.id),
                );
            }
        }
        return Err(AppError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "RESTORE_FAILED",
            format!("World restore failed: {import_err}"),
            None,
        ));
    }
    let _ = tokio::fs::remove_file(&source_tar).await;

    state
        .logs
        .push(&server.id, "system", "panel", "World restored from backup");
    if was_running {
        if let Err(err) = state.runtime.start(&stopped).await {
            state
                .set_server_status(&stopped.id, "error", Some("unhealthy"), None)
                .await?;
            state
                .audit(
                    "system",
                    "backup.restore",
                    &server.name,
                    "failure",
                    Some(&format!("restart failed: {err}")),
                    None,
                )
                .await;
            state.alert(
                "critical",
                "Restore completed but restart failed",
                &format!("{}: {}", server.name, err),
                Some(&server.id),
            );
            return Err(err.into());
        }
        let now = now_iso();
        state
            .set_server_status(&stopped.id, "running", Some("healthy"), Some(&now))
            .await?;
        state.set_restart_required(&stopped.id, false).await?;
        state.logs.push(
            &server.id,
            "system",
            "panel",
            "Server restarted after restore",
        );
        state
            .emit_server(&state.server_by_id(&stopped.id).await?)
            .await;
    } else {
        state
            .set_server_status(&stopped.id, "stopped", Some("unknown"), None)
            .await?;
        state.set_restart_required(&stopped.id, false).await?;
    }

    if !safety {
        // The rollback copy served its purpose during this operation. Keep the
        // safety archive only when the caller requested a safety backup.
        if let Some(name) = safe_filename(&safety_backup.file_name) {
            let _ = tokio::fs::remove_file(state.cfg.backups_dir().join(name)).await;
        }
        let _ = sqlx::query("DELETE FROM backups WHERE id = ?")
            .bind(&safety_backup.id)
            .execute(&state.db)
            .await;
    }

    state
        .audit(
            "system",
            "backup.restore.complete",
            &server.name,
            "success",
            Some(&format!("backup={}", backup.id)),
            None,
        )
        .await;
    state.alert(
        "info",
        "Restore completed",
        &format!("{} restored from {}", server.name, backup.label),
        Some(&server.id),
    );
    Ok(())
}

pub async fn backup_by_id(state: &AppState, id: &str) -> Result<BackupRow, AppError> {
    if !is_uuid(id) {
        return Err(AppError::not_found("BACKUP_NOT_FOUND", "Backup not found"));
    }
    sqlx::query_as::<_, BackupRow>("SELECT * FROM backups WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found("BACKUP_NOT_FOUND", "Backup not found"))
}

fn is_uuid(value: &str) -> bool {
    Uuid::parse_str(value).is_ok()
}

pub async fn total_backup_size(state: &AppState) -> i64 {
    sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(size_bytes), 0) FROM backups WHERE status = 'completed'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0)
}

/// Scheduler helper: true when the server is due for an automatic backup.
pub fn auto_backup_due(server: &ServerRow, now: chrono::DateTime<Utc>) -> bool {
    if server.auto_backup_enabled == 0 {
        return false;
    }
    let last = server
        .last_auto_backup_at
        .as_deref()
        .and_then(parse_iso)
        .or_else(|| parse_iso(&server.created_at));
    let Some(last) = last else {
        return true;
    };
    let due = last + chrono::Duration::hours(server.auto_backup_interval_hours.max(1));
    now >= due
}

pub async fn mark_auto_backup(state: &AppState, server_id: &str) {
    let _ = sqlx::query("UPDATE servers SET last_auto_backup_at = ? WHERE id = ?")
        .bind(now_iso())
        .bind(server_id)
        .execute(&state.db)
        .await;
}

/// After a failed automatic backup, place the next attempt five minutes from
/// now instead of leaving the server without backups for a full interval.
async fn schedule_auto_backup_retry(state: &AppState, server: &ServerRow) {
    let retry_at = Utc::now() - chrono::Duration::hours(server.auto_backup_interval_hours.max(1))
        + chrono::Duration::minutes(5);
    let _ = sqlx::query("UPDATE servers SET last_auto_backup_at = ? WHERE id = ?")
        .bind(crate::util::iso(retry_at))
        .bind(&server.id)
        .execute(&state.db)
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[tokio::test]
    async fn safety_backup_is_not_deleted_by_retention_during_restore() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = crate::config::Config::for_test(dir.path());
        cfg.safety_backup_max = 0;
        let state = crate::init_state(cfg).await.unwrap();
        let server = state
            .list_servers()
            .await
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let id = Uuid::new_v4().to_string();
        let now = now_iso();
        sqlx::query(
            "INSERT INTO backups (id, server_id, label, file_name, size_bytes, compression, \
             status, includes_world, save_first, checksum, error, created_at, completed_at) \
             VALUES (?, ?, 'Safety backup before restore test', 'safety.tar.zst', 1, 'zstd', \
             'completed', 1, 0, NULL, NULL, ?, ?)",
        )
        .bind(&id)
        .bind(&server.id)
        .bind(&now)
        .bind(&now)
        .execute(&state.db)
        .await
        .unwrap();
        apply_retention(&state, &server, "other").await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM backups WHERE id = ?")
            .bind(&id)
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(
            count, 1,
            "active restore safety backup must survive retention"
        );
        state.db.close().await;
    }

    #[test]
    fn auto_backup_interval() {
        let mut server = crate::seed::test_server_row();
        server.auto_backup_enabled = 1;
        server.auto_backup_interval_hours = 24;
        let now = Utc.with_ymd_and_hms(2026, 12, 22, 12, 0, 0).unwrap();
        server.last_auto_backup_at = Some("2026-12-22T10:00:00.000Z".to_string());
        assert!(!auto_backup_due(&server, now));
        server.last_auto_backup_at = Some("2026-12-21T10:00:00.000Z".to_string());
        assert!(auto_backup_due(&server, now));
        server.auto_backup_enabled = 0;
        assert!(!auto_backup_due(&server, now));
    }
}
