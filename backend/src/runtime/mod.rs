pub mod docker;
pub mod mock;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use futures::stream::BoxStream;

use crate::config::RuntimeKind;
use crate::error::AppError;
use crate::models::{ServerRow, StatsDto};

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("runtime unavailable: {0}")]
    Unavailable(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("runtime operation failed: {0}")]
    Failed(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
}

impl From<RuntimeError> for AppError {
    fn from(value: RuntimeError) -> Self {
        match value {
            RuntimeError::Unavailable(msg) => AppError::unavailable("RUNTIME_UNAVAILABLE", msg),
            RuntimeError::NotFound(msg) => AppError::not_found("RUNTIME_NOT_FOUND", msg),
            RuntimeError::Failed(msg) => AppError::new(
                axum::http::StatusCode::BAD_GATEWAY,
                "RUNTIME_ERROR",
                msg,
                None,
            ),
            RuntimeError::Unsupported(msg) => AppError::unavailable("RUNTIME_UNSUPPORTED", msg),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeStatus {
    pub running: bool,
    pub status: String,
    pub started_at: Option<String>,
    pub uptime_sec: i64,
}

#[derive(Debug, Clone, Default)]
pub struct DockerDiagnostics {
    pub available: bool,
    pub host: String,
    pub server_version: Option<String>,
    pub is_dind: bool,
    pub containers: i64,
    pub cpu_cores: Option<f64>,
    pub memory_mb: Option<i64>,
    pub error: Option<String>,
}

#[async_trait]
pub trait Runtime: Send + Sync {
    fn kind(&self) -> RuntimeKind;

    async fn ensure(&self, server: &ServerRow) -> Result<(), RuntimeError>;

    async fn start(&self, server: &ServerRow) -> Result<(), RuntimeError>;

    async fn stop(&self, server: &ServerRow) -> Result<(), RuntimeError>;

    async fn restart(&self, server: &ServerRow) -> Result<(), RuntimeError>;

    async fn remove(
        &self,
        server: &ServerRow,
        force: bool,
        remove_data: bool,
    ) -> Result<(), RuntimeError>;

    async fn inspect(&self, server: &ServerRow) -> Result<RuntimeStatus, RuntimeError>;

    async fn stats(&self, server: &ServerRow) -> Result<StatsDto, RuntimeError>;

    async fn rcon(&self, server: &ServerRow, command: &str) -> Result<String, RuntimeError>;

    /// Produce an uncompressed tar at a temporary path. The archive contains a
    /// top-level `Zomboid/` directory.
    async fn export_world(&self, server: &ServerRow) -> Result<PathBuf, RuntimeError>;

    /// Replace the world with an uncompressed tar previously produced by export_world.
    async fn import_world(&self, server: &ServerRow, tar_path: &Path) -> Result<(), RuntimeError>;

    /// Resolve internal PZ mod IDs from the workshop volume when available.
    async fn resolve_mod_ids(
        &self,
        _server: &ServerRow,
        _workshop_ids: &[String],
    ) -> Result<HashMap<String, String>, RuntimeError> {
        Ok(HashMap::new())
    }

    async fn read_server_file(
        &self,
        server: &ServerRow,
        relative: &str,
    ) -> Result<Option<String>, RuntimeError>;

    async fn write_server_file(
        &self,
        server: &ServerRow,
        relative: &str,
        content: &str,
    ) -> Result<(), RuntimeError>;

    async fn logs(
        &self,
        server: &ServerRow,
        follow: bool,
        tail: usize,
    ) -> Result<BoxStream<'static, Result<String, RuntimeError>>, RuntimeError>;

    async fn diagnostics(&self) -> DockerDiagnostics {
        DockerDiagnostics::default()
    }
}
