use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::util::round2;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: String,
    pub username: String,
    pub role: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResponse {
    pub token: String,
    pub user: UserDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeResponse {
    pub user: UserDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub needs_setup: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OkResponse {
    pub ok: bool,
}

impl OkResponse {
    pub fn yes() -> Self {
        Self { ok: true }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDto {
    pub server_name: String,
    pub public_name: String,
    pub port: i64,
    pub udp_port: i64,
    pub rcon_port: i64,
    pub max_players: i64,
    pub players_online: i64,
    pub map_name: String,
    pub version: String,
    pub pvp: bool,
    pub password_protected: bool,
    pub mods_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesDto {
    pub cpu_cores: f64,
    pub memory_mb: i64,
    pub disk_gb: i64,
}

impl Default for ResourcesDto {
    fn default() -> Self {
        Self {
            cpu_cores: 2.0,
            memory_mb: 4096,
            disk_gb: 20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoBackupDto {
    pub enabled: bool,
    pub interval_hours: i64,
    pub retention_days: i64,
    pub max_count: i64,
    pub compression: String,
}

impl Default for AutoBackupDto {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_hours: 24,
            retention_days: 14,
            max_count: 10,
            compression: "zstd".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoRestartDto {
    pub enabled: bool,
    pub daily_at: String,
    pub save_first: bool,
}

impl Default for AutoRestartDto {
    fn default() -> Self {
        Self {
            enabled: false,
            daily_at: "04:30".to_string(),
            save_first: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDto {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub runtime: String,
    pub container_name: String,
    pub image: String,
    pub status: String,
    pub health: String,
    pub game: GameDto,
    pub resources: ResourcesDto,
    pub auto_backup: AutoBackupDto,
    pub auto_restart: AutoRestartDto,
    pub created_at: String,
    pub updated_at: String,
    pub last_started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsDto {
    pub cpu_percent: f64,
    pub memory_used_mb: f64,
    pub memory_limit_mb: f64,
    pub disk_used_gb: f64,
    pub disk_limit_gb: f64,
    pub uptime_sec: i64,
    pub network_rx_mb: f64,
    pub network_tx_mb: f64,
    pub players_online: i64,
    pub sampled_at: String,
}

impl StatsDto {
    pub fn empty(server: &ServerRow) -> Self {
        Self {
            cpu_percent: 0.0,
            memory_used_mb: 0.0,
            memory_limit_mb: server.memory_mb as f64,
            disk_used_gb: 0.0,
            disk_limit_gb: server.disk_gb as f64,
            uptime_sec: 0,
            network_rx_mb: 0.0,
            network_tx_mb: 0.0,
            players_online: 0,
            sampled_at: crate::util::now_iso(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricPointDto {
    pub ts: String,
    pub cpu_percent: f64,
    pub memory_used_mb: f64,
    pub players_online: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPointDto {
    pub ts: String,
    pub cpu_percent: f64,
    pub memory_mb: f64,
    pub players_online: i64,
    pub disk_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResponse {
    pub points: Vec<HistoryPointDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsDto {
    #[serde(flatten)]
    pub stats: StatsDto,
    pub history: Vec<MetricPointDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckDto {
    pub key: String,
    pub label: String,
    pub status: String,
    pub message: String,
    pub latency_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDetailResponse {
    pub server: ServerDto,
    pub stats: StatsDto,
    pub health: Vec<HealthCheckDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServersResponse {
    pub items: Vec<ServerDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResponse {
    pub ok: bool,
    pub message: String,
    pub server: ServerDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub id: i64,
    pub ts: String,
    pub level: String,
    pub source: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsResponse {
    pub items: Vec<LogLine>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleResponse {
    pub ok: bool,
    pub output: String,
    pub lines: Vec<LogLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionDto {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerDto {
    pub steam_id: String,
    pub name: String,
    pub username: Option<String>,
    pub online: bool,
    pub access_level: String,
    pub banned: bool,
    pub whitelisted: bool,
    pub last_seen: Option<String>,
    pub joined_at: Option<String>,
    pub playtime_sec: i64,
    pub steam_avatar_url: Option<String>,
    pub ip: Option<String>,
    pub position: Option<PositionDto>,
    pub profession: Option<String>,
    pub traits: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayersResponse {
    pub items: Vec<PlayerDto>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerActionResponse {
    pub ok: bool,
    pub message: String,
    pub player: PlayerDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastResponse {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDto {
    pub workshop_id: String,
    pub mod_id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub preview_url: Option<String>,
    pub version: String,
    pub enabled: bool,
    pub order: i64,
    pub size_bytes: Option<i64>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsResponse {
    pub items: Vec<ModDto>,
    pub restart_required: bool,
    pub steam_configured: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsAddResponse {
    pub items: Vec<ModDto>,
    pub added: i64,
    pub restart_required: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsUpdateResponse {
    pub items: Vec<ModDto>,
    pub restart_required: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsRefreshResponse {
    pub items: Vec<ModDto>,
    pub updated: i64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopItemDto {
    pub id: String,
    pub title: String,
    pub description: String,
    pub preview_url: Option<String>,
    pub creator: String,
    pub subscriptions: i64,
    pub file_size: i64,
    pub updated_at: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopSearchResponse {
    pub items: Vec<WorkshopItemDto>,
    pub total: i64,
    pub steam_configured: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDto {
    pub id: String,
    pub server_id: String,
    pub label: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub compression: String,
    pub status: String,
    pub includes_world: bool,
    pub checksum: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupsResponse {
    pub items: Vec<BackupDto>,
    pub retention: RetentionDto,
    pub total_size_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionDto {
    pub days: i64,
    pub max_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCreateResponse {
    pub backup: BackupDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettingsResponse {
    pub ok: bool,
    pub auto_backup: AutoBackupDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResponse {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardTotals {
    pub servers: i64,
    pub running: i64,
    pub players_online: i64,
    pub backups_size_bytes: i64,
    pub cpu_percent: f64,
    pub memory_used_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerWithStats {
    #[serde(flatten)]
    pub server: ServerDto,
    pub stats: StatsDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertDto {
    pub id: String,
    pub severity: String,
    pub title: String,
    pub message: String,
    pub ts: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSystem {
    pub version: String,
    pub runtime: String,
    pub steam_configured: bool,
    pub docker_available: bool,
    pub uptime_sec: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardResponse {
    pub totals: DashboardTotals,
    pub servers: Vec<ServerWithStats>,
    pub alerts: Vec<AlertDto>,
    pub recent: Vec<AuditEventDto>,
    pub system: DashboardSystem,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerLimitsDto {
    pub cpu_cores: Option<f64>,
    pub memory_mb: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerInfoDto {
    pub available: bool,
    pub host: String,
    pub server_version: Option<String>,
    pub is_dind: bool,
    pub containers: i64,
    pub limits: DockerLimitsDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageDto {
    pub data_dir: String,
    pub free_gb: f64,
    pub total_gb: f64,
    pub backups_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamStatusDto {
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfoDto {
    pub version: String,
    pub runtime: String,
    pub uptime_sec: i64,
    pub docker: DockerInfoDto,
    pub storage: StorageDto,
    pub steam: SteamStatusDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDefaultsDto {
    pub retention_days: i64,
    pub max_count: i64,
    pub compression: String,
    pub interval_hours: i64,
}

impl Default for BackupDefaultsDto {
    fn default() -> Self {
        Self {
            retention_days: 14,
            max_count: 10,
            compression: "zstd".to_string(),
            interval_hours: 24,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub panel_name: String,
    pub timezone: String,
    pub steam_api_key_set: bool,
    pub backup_defaults: BackupDefaultsDto,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEventDto {
    pub id: String,
    pub ts: String,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub status: String,
    pub details: Option<String>,
    pub ip: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditResponse {
    pub items: Vec<AuditEventDto>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GlobalEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub payload: Value,
    pub ts: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub uptime_sec: i64,
    pub runtime: String,
}

// ---------- Internal database rows ----------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ServerRow {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub runtime: String,
    pub container_name: String,
    pub image: String,
    pub status: String,
    pub health: String,
    pub server_name: String,
    pub public_name: String,
    pub port: i64,
    pub udp_port: i64,
    pub rcon_port: i64,
    pub rcon_password: String,
    pub admin_password: String,
    pub max_players: i64,
    pub map_name: String,
    pub version: String,
    pub pvp: i64,
    pub password_protected: i64,
    pub public_listing: i64,
    pub cpu_cores: f64,
    pub memory_mb: i64,
    pub disk_gb: i64,
    pub auto_backup_enabled: i64,
    pub auto_backup_interval_hours: i64,
    pub auto_backup_retention_days: i64,
    pub auto_backup_max_count: i64,
    pub auto_backup_compression: String,
    pub auto_restart_enabled: i64,
    pub auto_restart_daily_at: String,
    pub auto_restart_save_first: i64,
    pub restart_required: i64,
    pub created_at: String,
    pub updated_at: String,
    pub last_started_at: Option<String>,
    pub last_auto_backup_at: Option<String>,
    pub last_auto_restart_date: Option<String>,
}

impl ServerRow {
    pub fn is_running(&self) -> bool {
        matches!(self.status.as_str(), "running" | "starting" | "restarting")
    }

    pub fn auto_backup(&self) -> AutoBackupDto {
        AutoBackupDto {
            enabled: self.auto_backup_enabled != 0,
            interval_hours: self.auto_backup_interval_hours,
            retention_days: self.auto_backup_retention_days,
            max_count: self.auto_backup_max_count,
            compression: self.auto_backup_compression.clone(),
        }
    }

    pub fn auto_restart(&self) -> AutoRestartDto {
        AutoRestartDto {
            enabled: self.auto_restart_enabled != 0,
            daily_at: self.auto_restart_daily_at.clone(),
            save_first: self.auto_restart_save_first != 0,
        }
    }

    pub fn resources(&self) -> ResourcesDto {
        ResourcesDto {
            cpu_cores: round2(self.cpu_cores),
            memory_mb: self.memory_mb,
            disk_gb: self.disk_gb,
        }
    }

    pub fn to_dto(&self, players_online: i64, mods_count: i64) -> ServerDto {
        ServerDto {
            id: self.id.clone(),
            name: self.name.clone(),
            slug: self.slug.clone(),
            description: self.description.clone(),
            runtime: self.runtime.clone(),
            container_name: self.container_name.clone(),
            image: self.image.clone(),
            status: self.status.clone(),
            health: self.health.clone(),
            game: GameDto {
                server_name: self.server_name.clone(),
                public_name: self.public_name.clone(),
                port: self.port,
                udp_port: self.udp_port,
                rcon_port: self.rcon_port,
                max_players: self.max_players,
                players_online,
                map_name: self.map_name.clone(),
                version: self.version.clone(),
                pvp: self.pvp != 0,
                password_protected: self.password_protected != 0,
                mods_count,
            },
            resources: self.resources(),
            auto_backup: self.auto_backup(),
            auto_restart: self.auto_restart(),
            created_at: self.created_at.clone(),
            updated_at: self.updated_at.clone(),
            last_started_at: self.last_started_at.clone(),
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlayerRow {
    pub server_id: String,
    pub steam_id: String,
    pub name: String,
    pub username: Option<String>,
    pub online: i64,
    pub access_level: String,
    pub banned: i64,
    pub whitelisted: i64,
    pub last_seen: Option<String>,
    pub joined_at: Option<String>,
    pub playtime_sec: i64,
    pub ip: Option<String>,
    pub position: Option<String>,
    pub profession: Option<String>,
    pub traits: String,
    pub avatar_url: Option<String>,
    pub ban_reason: Option<String>,
    pub prior_access_level: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl PlayerRow {
    pub fn to_dto(&self) -> PlayerDto {
        let position = self
            .position
            .as_deref()
            .and_then(|raw| serde_json::from_str::<PositionDto>(raw).ok());
        let traits = serde_json::from_str::<Vec<String>>(&self.traits).unwrap_or_default();
        PlayerDto {
            steam_id: self.steam_id.clone(),
            name: self.name.clone(),
            username: self.username.clone(),
            online: self.online != 0,
            access_level: self.access_level.clone(),
            banned: self.banned != 0,
            whitelisted: self.whitelisted != 0,
            last_seen: self.last_seen.clone(),
            joined_at: self.joined_at.clone(),
            playtime_sec: self.playtime_sec,
            steam_avatar_url: self.avatar_url.clone(),
            ip: self.ip.clone(),
            position,
            profession: self.profession.clone(),
            traits,
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ModRow {
    pub server_id: String,
    pub workshop_id: String,
    pub mod_id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub preview_url: Option<String>,
    pub version: String,
    pub enabled: i64,
    pub sort_order: i64,
    pub size_bytes: Option<i64>,
    pub updated_at: Option<String>,
    pub fetched_at: Option<String>,
}

impl ModRow {
    pub fn to_dto(&self) -> ModDto {
        ModDto {
            workshop_id: self.workshop_id.clone(),
            mod_id: self.mod_id.clone(),
            name: self.name.clone(),
            author: self.author.clone(),
            description: self.description.clone(),
            preview_url: self.preview_url.clone(),
            version: self.version.clone(),
            enabled: self.enabled != 0,
            order: self.sort_order,
            size_bytes: self.size_bytes,
            updated_at: self.updated_at.clone(),
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BackupRow {
    pub id: String,
    pub server_id: String,
    pub label: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub compression: String,
    pub status: String,
    pub includes_world: i64,
    pub save_first: i64,
    pub checksum: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

impl BackupRow {
    pub fn to_dto(&self) -> BackupDto {
        BackupDto {
            id: self.id.clone(),
            server_id: self.server_id.clone(),
            label: self.label.clone(),
            file_name: self.file_name.clone(),
            size_bytes: self.size_bytes,
            compression: self.compression.clone(),
            status: self.status.clone(),
            includes_world: self.includes_world != 0,
            checksum: self.checksum.clone(),
            error: self.error.clone(),
            created_at: self.created_at.clone(),
            completed_at: self.completed_at.clone(),
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AuditRow {
    pub id: String,
    pub ts: String,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub status: String,
    pub details: Option<String>,
    pub ip: Option<String>,
}

impl AuditRow {
    pub fn to_dto(&self) -> AuditEventDto {
        AuditEventDto {
            id: self.id.clone(),
            ts: self.ts.clone(),
            actor: self.actor.clone(),
            action: self.action.clone(),
            target: self.target.clone(),
            status: self.status.clone(),
            details: self.details.clone(),
            ip: self.ip.clone(),
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub role: String,
    pub token_version: i64,
    pub created_at: String,
}

impl UserRow {
    pub fn to_dto(&self) -> UserDto {
        UserDto {
            id: self.id.clone(),
            username: self.username.clone(),
            role: self.role.clone(),
            created_at: self.created_at.clone(),
        }
    }
}
