use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use axum::http::StatusCode;
use serde::Serialize;

use sqlx::SqlitePool;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::auth::{AuthService, LoginLimiter, SseTickets};
use crate::config::Config;
use crate::db;
use crate::error::AppError;
use crate::events::EventHub;
use crate::logs::LogStore;
use crate::metrics::MetricsStore;
use crate::models::{AuditEventDto, AuditRow, ModRow, PlayerRow, ServerDto, ServerRow};
use crate::runtime::mock::MockRuntime;
use crate::runtime::Runtime;
use crate::steam::SteamClient;

pub struct AppState {
    pub cfg: Arc<Config>,
    pub db: SqlitePool,
    pub runtime: Arc<dyn Runtime>,
    pub mock: Option<Arc<MockRuntime>>,
    pub auth: Arc<AuthService>,
    pub steam: SteamClient,
    pub logs: Arc<LogStore>,
    pub metrics: Arc<MetricsStore>,
    pub events: EventHub,
    pub login_limiter: LoginLimiter,
    pub sse_tickets: SseTickets,
    pub started_at: Instant,
    pub started_at_utc: chrono::DateTime<chrono::Utc>,
    pub log_tasks: Arc<std::sync::Mutex<HashMap<String, LogTask>>>,
    pub log_backfill: Arc<BackfillTracker>,
    pub operations: Arc<OperationLocks>,
    pub allocation_lock: tokio::sync::Mutex<()>,
    pub background_jobs: Arc<BackgroundJobs>,
    pub restore_jobs: std::sync::Mutex<HashMap<String, RestoreJobState>>,
    pub shutdown_token: CancellationToken,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreJobState {
    pub backup_id: String,
    pub server_id: String,
    pub label: String,
    pub file_name: String,
    pub status: String,
    pub message: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LogTask {
    pub id: uuid::Uuid,
    pub token: CancellationToken,
}

/// Tracks detached backup/restore/restart jobs so graceful shutdown can let an
/// in-flight world operation finish instead of closing SQLite underneath it.
#[derive(Debug, Default)]
pub struct BackgroundJobs {
    active: AtomicUsize,
    notify: Notify,
}

#[derive(Debug)]
pub struct BackgroundJobGuard(Arc<BackgroundJobs>);

impl BackgroundJobs {
    pub fn track(self: &Arc<Self>) -> BackgroundJobGuard {
        self.active.fetch_add(1, Ordering::SeqCst);
        BackgroundJobGuard(self.clone())
    }

    pub async fn wait_idle(&self, timeout: std::time::Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if self.active.load(Ordering::SeqCst) == 0 {
                return true;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            let _ = tokio::time::timeout(
                remaining.min(std::time::Duration::from_millis(100)),
                self.notify.notified(),
            )
            .await;
        }
    }
}

impl Drop for BackgroundJobGuard {
    fn drop(&mut self) {
        if self.0.active.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.notify.notify_waiters();
        }
    }
}

#[derive(Debug, Default)]
pub struct BackfillTracker {
    claimed: std::sync::Mutex<HashSet<String>>,
}

impl BackfillTracker {
    /// True exactly once per server/process lifetime.
    pub fn claim(&self, server_id: &str) -> bool {
        self.claimed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(server_id.to_string())
    }

    pub fn release(&self, server_id: &str) {
        self.claimed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(server_id);
    }

    pub fn forget(&self, server_id: &str) {
        self.release(server_id);
    }
}

#[derive(Debug, Default)]
pub struct OperationLocks {
    active: std::sync::Mutex<HashMap<String, String>>,
}

impl OperationLocks {
    pub fn try_acquire(
        self: &Arc<Self>,
        server_id: &str,
        kind: &str,
    ) -> Result<OperationGuard, AppError> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = active.get(server_id) {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "OPERATION_IN_PROGRESS",
                format!("Another operation is already running ({existing})"),
                Some(serde_json::json!({"operation": existing})),
            ));
        }
        active.insert(server_id.to_string(), kind.to_string());
        Ok(OperationGuard {
            locks: self.clone(),
            server_id: server_id.to_string(),
            kind: kind.to_string(),
        })
    }

    pub fn active_kind(&self, server_id: &str) -> Option<String> {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(server_id)
            .cloned()
    }
}

pub struct OperationGuard {
    locks: Arc<OperationLocks>,
    server_id: String,
    kind: String,
}

impl std::fmt::Debug for OperationGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OperationGuard")
            .field("server_id", &self.server_id)
            .field("kind", &self.kind)
            .finish()
    }
}

impl Drop for OperationGuard {
    fn drop(&mut self) {
        let mut active = self.locks.active.lock().unwrap_or_else(|e| e.into_inner());
        if active
            .get(&self.server_id)
            .is_some_and(|kind| kind == &self.kind)
        {
            active.remove(&self.server_id);
        }
    }
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("runtime", &self.cfg.runtime)
            .finish_non_exhaustive()
    }
}

impl AppState {
    pub fn uptime_sec(&self) -> i64 {
        self.started_at.elapsed().as_secs() as i64
    }

    pub fn emit(&self, event_type: &str, payload: serde_json::Value) {
        self.events.emit(event_type, payload);
    }

    pub fn set_restore_job(&self, job: RestoreJobState) {
        if let Ok(mut map) = self.restore_jobs.lock() {
            map.insert(job.server_id.clone(), job.clone());
        }
        self.emit(
            "restore.updated",
            serde_json::to_value(job).unwrap_or(serde_json::json!(null)),
        );
    }

    pub fn restore_job(&self, server_id: &str) -> Option<RestoreJobState> {
        self.restore_jobs
            .lock()
            .ok()
            .and_then(|map| map.get(server_id).cloned())
    }

    pub fn alert(&self, severity: &str, title: &str, message: &str, server_id: Option<&str>) {
        let alert = serde_json::json!({
            "id": uuid::Uuid::new_v4().to_string(),
            "severity": severity,
            "title": title,
            "message": message,
            "ts": crate::util::now_iso(),
            "serverId": server_id,
        });
        self.emit("alert", alert);
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn audit(
        &self,
        actor: &str,
        action: &str,
        target: &str,
        status: &str,
        details: Option<&str>,
        ip: Option<&str>,
    ) {
        if let Err(err) =
            db::write_audit(&self.db, actor, action, target, status, details, ip).await
        {
            tracing::warn!(error = %err, "failed to write audit event");
        }
    }

    pub async fn steam_key(&self) -> Option<String> {
        db::effective_steam_key(&self.db, self.cfg.steam_api_key.as_deref()).await
    }

    pub async fn steam_configured(&self) -> bool {
        self.steam_key().await.is_some()
    }

    pub async fn server_by_id(&self, id: &str) -> Result<ServerRow, AppError> {
        sqlx::query_as::<_, ServerRow>("SELECT * FROM servers WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.db)
            .await?
            .ok_or_else(|| AppError::not_found("SERVER_NOT_FOUND", "Server not found"))
    }

    pub async fn list_servers(&self) -> Result<Vec<ServerRow>, AppError> {
        Ok(
            sqlx::query_as::<_, ServerRow>("SELECT * FROM servers ORDER BY created_at ASC")
                .fetch_all(&self.db)
                .await?,
        )
    }

    pub async fn players_online(&self, server_id: &str) -> i64 {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM players WHERE server_id = ? AND online = 1",
        )
        .bind(server_id)
        .fetch_one(&self.db)
        .await
        .unwrap_or(0)
    }

    pub async fn mods_count(&self, server_id: &str) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM mods WHERE server_id = ?")
            .bind(server_id)
            .fetch_one(&self.db)
            .await
            .unwrap_or(0)
    }

    pub async fn server_dto(&self, server: &ServerRow) -> ServerDto {
        let online = self.players_online(&server.id).await;
        let mods = self.mods_count(&server.id).await;
        server.to_dto(online, mods)
    }

    /// Bulk variant used by list/dashboard to avoid two queries per server.
    pub async fn server_dtos(&self, servers: &[ServerRow]) -> Vec<ServerDto> {
        let online: Vec<(String, i64)> = sqlx::query_as(
            "SELECT server_id, COUNT(*) FROM players WHERE online = 1 GROUP BY server_id",
        )
        .fetch_all(&self.db)
        .await
        .unwrap_or_default();
        let mods: Vec<(String, i64)> =
            sqlx::query_as("SELECT server_id, COUNT(*) FROM mods GROUP BY server_id")
                .fetch_all(&self.db)
                .await
                .unwrap_or_default();
        let online: HashMap<String, i64> = online.into_iter().collect();
        let mods: HashMap<String, i64> = mods.into_iter().collect();
        servers
            .iter()
            .map(|server| {
                server.to_dto(
                    *online.get(&server.id).unwrap_or(&0),
                    *mods.get(&server.id).unwrap_or(&0),
                )
            })
            .collect()
    }

    pub async fn emit_server(&self, server: &ServerRow) {
        let dto = self.server_dto(server).await;
        if let Ok(value) = serde_json::to_value(dto) {
            self.emit("server.updated", value);
        }
    }

    pub async fn set_server_status(
        &self,
        server_id: &str,
        status: &str,
        health: Option<&str>,
        last_started: Option<&str>,
    ) -> Result<ServerRow, AppError> {
        let now = crate::util::now_iso();
        sqlx::query(
            "UPDATE servers SET status = ?, \
             health = COALESCE(?, health), \
             last_started_at = COALESCE(?, last_started_at), \
             updated_at = ? WHERE id = ?",
        )
        .bind(status)
        .bind(health)
        .bind(last_started)
        .bind(&now)
        .bind(server_id)
        .execute(&self.db)
        .await?;
        let row = self.server_by_id(server_id).await?;
        self.emit_server(&row).await;
        Ok(row)
    }

    pub async fn set_restart_required(
        &self,
        server_id: &str,
        required: bool,
    ) -> Result<(), AppError> {
        sqlx::query("UPDATE servers SET restart_required = ?, updated_at = ? WHERE id = ?")
            .bind(if required { 1 } else { 0 })
            .bind(crate::util::now_iso())
            .bind(server_id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn players(&self, server_id: &str) -> Result<Vec<PlayerRow>, AppError> {
        Ok(sqlx::query_as::<_, PlayerRow>(
            "SELECT * FROM players WHERE server_id = ? ORDER BY name COLLATE NOCASE",
        )
        .bind(server_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn mods(&self, server_id: &str) -> Result<Vec<ModRow>, AppError> {
        Ok(sqlx::query_as::<_, ModRow>(
            "SELECT * FROM mods WHERE server_id = ? ORDER BY sort_order ASC, workshop_id ASC",
        )
        .bind(server_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn recent_audit(&self, limit: i64) -> Result<Vec<AuditEventDto>, AppError> {
        let rows =
            sqlx::query_as::<_, AuditRow>("SELECT * FROM audit_events ORDER BY ts DESC LIMIT ?")
                .bind(limit)
                .fetch_all(&self.db)
                .await?;
        Ok(rows.iter().map(|r| r.to_dto()).collect())
    }

    /// Track a docker log-follower task keyed by server id.
    pub fn register_log_task(&self, server_id: &str, token: CancellationToken) -> uuid::Uuid {
        let id = uuid::Uuid::new_v4();
        let mut map = self.log_tasks.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = map.insert(
            server_id.to_string(),
            LogTask {
                id,
                token: token.clone(),
            },
        ) {
            old.token.cancel();
        }
        id
    }

    pub fn has_log_task(&self, server_id: &str) -> bool {
        let map = self.log_tasks.lock().unwrap_or_else(|e| e.into_inner());
        map.contains_key(server_id)
    }

    pub fn finish_log_task(&self, server_id: &str, task_id: uuid::Uuid) {
        let mut map = self.log_tasks.lock().unwrap_or_else(|e| e.into_inner());
        if map.get(server_id).is_some_and(|task| task.id == task_id) {
            map.remove(server_id);
        }
    }

    pub fn cancel_log_task(&self, server_id: &str) {
        let mut map = self.log_tasks.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = map.remove(server_id) {
            task.token.cancel();
        }
    }

    pub async fn push_server_log(&self, server_id: &str, source: &str, message: &str) {
        self.logs.push_classified(server_id, source, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_start_backfill_claimed_once() {
        let tracker = BackfillTracker::default();
        assert!(tracker.claim("s1"));
        assert!(!tracker.claim("s1"));
        tracker.release("s1");
        assert!(tracker.claim("s1"));
        tracker.forget("s1");
        assert!(tracker.claim("s1"));
        assert!(tracker.claim("s2"));
    }
}
