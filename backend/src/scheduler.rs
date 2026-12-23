use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use tokio_util::sync::CancellationToken;

use crate::backups;
use crate::players;
use crate::servers;
use crate::state::AppState;

pub fn spawn_background(state: Arc<AppState>, shutdown: CancellationToken) {
    tokio::spawn(supervisor_loop(state.clone(), shutdown.clone()));
    tokio::spawn(scheduler_loop(state, shutdown));
}

async fn supervisor_loop(state: Arc<AppState>, shutdown: CancellationToken) {
    let mut ticker = tokio::time::interval(Duration::from_secs(2));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut last_sample = Instant::now() - Duration::from_secs(60);
    let mut last_limiter_cleanup = Instant::now();
    let mut last_retention_cleanup = Instant::now();
    let mut next_activity: HashMap<String, Instant> = HashMap::new();
    let mut log_attempts: HashMap<String, u32> = HashMap::new();
    let mut last_log_attempt: HashMap<String, Instant> = HashMap::new();
    loop {
        tokio::select! {
            _ = shutdown.cancelled() => break,
            _ = ticker.tick() => {}
        }
        let servers = match state.list_servers().await {
            Ok(servers) => servers,
            Err(err) => {
                tracing::warn!(error = %err, "supervisor could not list servers");
                continue;
            }
        };
        let sample_due = last_sample.elapsed() >= Duration::from_secs(15);
        for server in &servers {
            reconcile_status(&state, server).await;
            if sample_due {
                sample_metrics(&state, server).await;
                if server.is_running() {
                    match players::sync_online(&state, server).await {
                        Ok(true) => {
                            if server.health != "healthy" {
                                let _ = state
                                    .set_server_status(
                                        &server.id,
                                        &server.status,
                                        Some("healthy"),
                                        None,
                                    )
                                    .await;
                            }
                        }
                        Ok(false) => {
                            if server.health != "degraded" {
                                let _ = state
                                    .set_server_status(
                                        &server.id,
                                        &server.status,
                                        Some("degraded"),
                                        None,
                                    )
                                    .await;
                            }
                        }
                        Err(err) => {
                            tracing::debug!(error = %err, "online player sync failed");
                        }
                    }
                }
            }
            if state.cfg.runtime == crate::config::RuntimeKind::Mock && server.is_running() {
                let due = *next_activity
                    .entry(server.id.clone())
                    .or_insert_with(|| Instant::now() + Duration::from_secs(2));
                if Instant::now() >= due {
                    if let Some(mock) = &state.mock {
                        if let Some(activity) = mock.activity(&server.id) {
                            state
                                .logs
                                .push_classified(&server.id, "server", &activity.message);
                        }
                    }
                    let delay = {
                        use rand::Rng;
                        rand::rng().random_range(2..=5)
                    };
                    next_activity.insert(
                        server.id.clone(),
                        Instant::now() + Duration::from_secs(delay),
                    );
                }
            } else {
                next_activity.remove(&server.id);
            }
            if state.cfg.runtime == crate::config::RuntimeKind::Docker && server.status == "running"
            {
                if state.has_log_task(&server.id) {
                    log_attempts.insert(server.id.clone(), 0);
                } else {
                    let now = Instant::now();
                    let attempts = *log_attempts.get(&server.id).unwrap_or(&0);
                    let backoff = Duration::from_secs((1u64 << attempts.min(5)).min(60));
                    let ready = last_log_attempt
                        .get(&server.id)
                        .is_none_or(|last| now.duration_since(*last) >= backoff);
                    if ready {
                        servers::start_docker_log_follower(&state, server);
                        last_log_attempt.insert(server.id.clone(), now);
                        log_attempts.insert(server.id.clone(), attempts.saturating_add(1));
                    }
                }
            } else {
                log_attempts.remove(&server.id);
                last_log_attempt.remove(&server.id);
            }
        }
        if sample_due {
            last_sample = Instant::now();
            state.metrics.cleanup(48);
        }
        if last_limiter_cleanup.elapsed() > Duration::from_secs(3600) {
            state.login_limiter.cleanup();
            last_limiter_cleanup = Instant::now();
        }
        if last_retention_cleanup.elapsed() > Duration::from_secs(3600) {
            if let Err(err) = crate::db::cleanup_retention(&state.db).await {
                tracing::warn!(error = %err, "retention cleanup failed");
            }
            last_retention_cleanup = Instant::now();
        }
    }
}

async fn reconcile_status(state: &AppState, server: &crate::models::ServerRow) {
    match state.runtime.inspect(server).await {
        Ok(status) => {
            let desired = desired_status(status.running, &server.status);
            let health = if status.running {
                if server.health == "unknown" {
                    "healthy"
                } else {
                    server.health.as_str()
                }
            } else if server.status == "error" {
                "unhealthy"
            } else {
                "unknown"
            };
            if desired != server.status || health != server.health {
                if let Err(err) = state
                    .set_server_status(
                        &server.id,
                        desired,
                        Some(health),
                        status.started_at.as_deref(),
                    )
                    .await
                {
                    tracing::debug!(error = %err, "status update failed");
                }
            }
        }
        Err(crate::runtime::RuntimeError::NotFound(_)) => {
            if server.status != "stopped" {
                let _ = state
                    .set_server_status(&server.id, "stopped", Some("unknown"), None)
                    .await;
            }
        }
        Err(err) => {
            tracing::debug!(error = %err, server = %server.slug, "runtime inspect failed");
            if server.health != "unhealthy" && server.status == "running" {
                let _ = state
                    .set_server_status(&server.id, "running", Some("unhealthy"), None)
                    .await;
            }
        }
    }
}

async fn sample_metrics(state: &AppState, server: &crate::models::ServerRow) {
    match state.runtime.stats(server).await {
        Ok(stats) => state.metrics.record(&server.id, &stats),
        Err(err) => {
            tracing::debug!(error = %err, server = %server.slug, "stats sample failed");
        }
    }
}

async fn scheduler_loop(state: Arc<AppState>, shutdown: CancellationToken) {
    let mut ticker = tokio::time::interval(Duration::from_secs(30));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = shutdown.cancelled() => break,
            _ = ticker.tick() => {}
        }
        let servers = match state.list_servers().await {
            Ok(servers) => servers,
            Err(err) => {
                tracing::warn!(error = %err, "scheduler could not list servers");
                continue;
            }
        };
        let now = Utc::now();
        for server in servers {
            if backups::auto_backup_due(&server, now) {
                let running = sqlx::query_scalar::<_, i64>(
                    "SELECT COUNT(*) FROM backups WHERE server_id = ? AND status = 'running'",
                )
                .bind(&server.id)
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);
                if running == 0 {
                    match backups::create_backup(
                        &state,
                        &server.id,
                        backups::CreateBackupBody {
                            label: Some(backups::AUTO_BACKUP_LABEL.to_string()),
                            save_first: Some(true),
                            compression: Some(server.auto_backup_compression.clone()),
                        },
                    )
                    .await
                    {
                        Ok((created, guard)) => {
                            state
                                .audit(
                                    "scheduler",
                                    "backup.create",
                                    &server.id,
                                    "success",
                                    Some(&format!("auto backup={}", created.backup.id)),
                                    None,
                                )
                                .await;
                            backups::spawn_worker(state.clone(), created.backup.id, guard);
                            tracing::info!(server = %server.slug, "automatic backup queued");
                        }
                        Err(err) => {
                            tracing::warn!(error = %err, "could not queue auto backup");
                        }
                    }
                }
            }

            if auto_restart_due(&server, now) {
                let today = now.format("%Y-%m-%d").to_string();
                if !claim_auto_restart(&state, &server.id, &today).await {
                    continue;
                }
                let job = state.background_jobs.track();
                let state_clone = state.clone();
                let id = server.id.clone();
                let name = server.name.clone();
                let save_first = server.auto_restart_save_first != 0;
                tokio::spawn(async move {
                    let _job = job;
                    execute_auto_restart(&state_clone, &id, &name, save_first, &today).await;
                });
            }
        }
    }
}

/// Atomically claim today's scheduled restart. The date doubles as the
/// in-progress marker; a failed restart clears the claim so the scheduler can
/// retry within the same daily window.
async fn claim_auto_restart(state: &AppState, server_id: &str, today: &str) -> bool {
    sqlx::query(
        "UPDATE servers SET last_auto_restart_date = ? \
         WHERE id = ? AND (last_auto_restart_date IS NULL OR last_auto_restart_date != ?)",
    )
    .bind(today)
    .bind(server_id)
    .bind(today)
    .execute(&state.db)
    .await
    .map(|result| result.rows_affected() > 0)
    .unwrap_or(false)
}

async fn release_auto_restart_claim(state: &AppState, server_id: &str, today: &str) {
    let _ = sqlx::query(
        "UPDATE servers SET last_auto_restart_date = NULL \
         WHERE id = ? AND last_auto_restart_date = ?",
    )
    .bind(server_id)
    .bind(today)
    .execute(&state.db)
    .await;
}

async fn execute_auto_restart(
    state: &AppState,
    id: &str,
    name: &str,
    save_first: bool,
    today: &str,
) {
    state
        .logs
        .push(id, "system", "panel", "Automatic daily restart started");
    match servers::automated_restart(state, id, save_first, "scheduler").await {
        Ok(_) => {}
        Err(err) => {
            release_auto_restart_claim(state, id, today).await;
            state.alert(
                "warning",
                "Automatic restart failed",
                &format!("{name}: {}; retrying automatically", err.message),
                Some(id),
            );
        }
    }
}

fn desired_status(runtime_running: bool, db_status: &str) -> &'static str {
    if runtime_running {
        "running"
    } else if db_status == "error" {
        "error"
    } else {
        "stopped"
    }
}

fn auto_restart_due(server: &crate::models::ServerRow, now: chrono::DateTime<Utc>) -> bool {
    if server.auto_restart_enabled == 0 || !server.is_running() {
        return false;
    }
    let Some((hour, minute)) = parse_hhmm(&server.auto_restart_daily_at) else {
        return false;
    };
    let Some(target_today) = now.date_naive().and_hms_opt(hour, minute, 0) else {
        return false;
    };
    let target = chrono::DateTime::<Utc>::from_naive_utc_and_offset(target_today, Utc);
    let since = (now - target).num_minutes();
    if !(0..=60).contains(&since) {
        return false;
    }
    let today = now.format("%Y-%m-%d").to_string();
    server.last_auto_restart_date.as_deref() != Some(today.as_str())
}

fn parse_hhmm(value: &str) -> Option<(u32, u32)> {
    let (h, m) = value.split_once(':')?;
    Some((h.parse().ok()?, m.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn non_running_runtime_never_stays_running() {
        assert_eq!(desired_status(false, "running"), "stopped");
        assert_eq!(desired_status(false, "starting"), "stopped");
        assert_eq!(desired_status(false, "error"), "error");
        assert_eq!(desired_status(true, "stopped"), "running");
    }

    #[tokio::test]
    async fn failed_automatic_restart_can_retry_same_day() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::init_state(crate::config::Config::for_test(dir.path()))
            .await
            .unwrap();
        let server = state
            .list_servers()
            .await
            .unwrap()
            .into_iter()
            .next()
            .expect("seeded server");
        let today = "2026-12-22";
        assert!(claim_auto_restart(&state, &server.id, today).await);
        assert!(
            !claim_auto_restart(&state, &server.id, today).await,
            "second claim the same day must be rejected"
        );
        let guard = state
            .operations
            .try_acquire(&server.id, "manual")
            .expect("operation lock");
        execute_auto_restart(&state, &server.id, &server.name, true, today).await;
        let row = state.server_by_id(&server.id).await.unwrap();
        assert_eq!(
            row.last_auto_restart_date, None,
            "failure must release the daily claim"
        );
        assert!(claim_auto_restart(&state, &server.id, today).await);
        drop(guard);
        execute_auto_restart(&state, &server.id, &server.name, true, today).await;
        let row = state.server_by_id(&server.id).await.unwrap();
        assert_eq!(row.last_auto_restart_date.as_deref(), Some(today));
        assert!(!claim_auto_restart(&state, &server.id, today).await);
        state.db.close().await;
    }

    #[test]
    fn daily_restart_window_and_once_per_day() {
        let mut server = crate::seed::test_server_row();
        server.status = "running".to_string();
        server.auto_restart_enabled = 1;
        server.auto_restart_daily_at = "04:30".to_string();
        let inside = Utc.with_ymd_and_hms(2026, 12, 22, 4, 45, 0).unwrap();
        assert!(auto_restart_due(&server, inside));
        server.last_auto_restart_date = Some("2026-12-22".to_string());
        assert!(!auto_restart_due(&server, inside));
        server.last_auto_restart_date = None;
        let outside = Utc.with_ymd_and_hms(2026, 12, 22, 6, 30, 0).unwrap();
        assert!(!auto_restart_due(&server, outside));
        server.status = "stopped".to_string();
        assert!(!auto_restart_due(&server, inside));
    }
}
