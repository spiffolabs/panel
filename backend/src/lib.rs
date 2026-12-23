pub mod api;
pub mod archive;
pub mod auth;
pub mod backups;
pub mod config;
pub mod config_ini;
pub mod config_meta;
pub mod config_sandbox;
pub mod config_service;
pub mod db;
pub mod error;
pub mod events;
pub mod logs;
pub mod metrics;
pub mod models;
pub mod mods;
pub mod players;
pub mod rcon;
pub mod runtime;
pub mod scheduler;
pub mod seed;
pub mod servers;
pub mod state;
pub mod steam;
pub mod util;

use std::sync::Arc;

use axum::Router;

use crate::auth::AuthService;
use crate::config::{Config, RuntimeKind};
use crate::error::AppError;
use crate::events::EventHub;
use crate::logs::LogStore;
use crate::metrics::MetricsStore;
use crate::runtime::mock::MockRuntime;
use crate::runtime::Runtime;
use crate::state::AppState;
use crate::steam::SteamClient;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

pub async fn init_state(cfg: Config) -> Result<Arc<AppState>, BoxError> {
    cfg.ensure_dirs()?;
    let pool = db::connect(&cfg).await?;
    if let Some(path) = cfg
        .db_url
        .strip_prefix("sqlite://")
        .and_then(|rest| rest.split('?').next())
    {
        let _ = crate::config::set_perms(std::path::Path::new(path), 0o600);
    }
    // A backup interrupted by a panel restart can never finish; remove its
    // partial archive, clear stale temp tars, then surface it as failed.
    let running_files: Vec<String> =
        sqlx::query_scalar("SELECT file_name FROM backups WHERE status = 'running'")
            .fetch_all(&pool)
            .await
            .unwrap_or_default();
    for name in running_files {
        if let Some(name) = util::safe_filename(&name) {
            let _ = tokio::fs::remove_file(cfg.backups_dir().join(name)).await;
        }
    }
    if let Ok(mut entries) = tokio::fs::read_dir(cfg.tmp_dir()).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
    let _ = sqlx::query(
        "UPDATE backups SET status = 'failed', error = 'Interrupted by panel restart', \
         completed_at = ? WHERE status = 'running'",
    )
    .bind(util::now_iso())
    .execute(&pool)
    .await;
    let _ = db::cleanup_retention(&pool).await;
    let auth = Arc::new(AuthService::new(&cfg).await?);
    auth::bootstrap_admin(&pool, cfg.admin_password.as_deref(), None).await?;

    let mock = if cfg.runtime == RuntimeKind::Mock {
        Some(Arc::new(MockRuntime::new(
            cfg.data_dir.clone(),
            cfg.tmp_dir(),
        )))
    } else {
        None
    };
    let runtime: Arc<dyn Runtime> = match &mock {
        Some(mock) => mock.clone(),
        None => Arc::new(runtime::docker::DockerRuntime::new(&cfg)),
    };

    let state = Arc::new(AppState {
        cfg: Arc::new(cfg),
        db: pool,
        runtime,
        mock,
        auth,
        steam: SteamClient::new(),
        logs: Arc::new(LogStore::new()),
        metrics: Arc::new(MetricsStore::new()),
        events: EventHub::new(),
        login_limiter: auth::LoginLimiter::default(),
        sse_tickets: auth::SseTickets::default(),
        started_at: std::time::Instant::now(),
        started_at_utc: chrono::Utc::now(),
        log_tasks: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        log_backfill: Arc::new(state::BackfillTracker::default()),
        operations: Arc::new(state::OperationLocks::default()),
        allocation_lock: tokio::sync::Mutex::new(()),
        background_jobs: Arc::new(state::BackgroundJobs::default()),
        restore_jobs: std::sync::Mutex::new(std::collections::HashMap::new()),
        shutdown_token: tokio_util::sync::CancellationToken::new(),
    });

    seed::seed_if_needed(&state).await?;
    Ok(state)
}

pub fn build_router(state: Arc<AppState>) -> Router {
    api::router(state)
}

pub async fn run(cfg: Config) -> Result<(), BoxError> {
    let state = init_state(cfg).await?;
    let shutdown = state.shutdown_token.clone();
    scheduler::spawn_background(state.clone(), shutdown.clone());
    let router = build_router(state.clone());
    let listener = tokio::net::TcpListener::bind(&state.cfg.bind).await?;
    tracing::info!(
        bind = %state.cfg.bind,
        "Spiffo Panel listening ({})",
        state.cfg.startup_summary()
    );
    let serve_token = shutdown.clone();
    let result = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown_signal().await;
        serve_token.cancel();
    })
    .await;
    shutdown.cancel();
    if !state
        .background_jobs
        .wait_idle(std::time::Duration::from_secs(25))
        .await
    {
        tracing::warn!("shutdown timed out waiting for background backup/restore jobs");
    }
    state.db.close().await;
    result.map_err(|e| AppError::internal(e.to_string()))?;
    tracing::info!("Spiffo Panel stopped");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
