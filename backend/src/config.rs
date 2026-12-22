use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::util::{now_iso, parse_bool_env};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeKind {
    Mock,
    Docker,
}

impl RuntimeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mock => "mock",
            Self::Docker => "docker",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedCidr {
    network: IpAddr,
    prefix: u8,
}

impl TrustedCidr {
    pub fn parse(value: &str) -> Result<Self, String> {
        let value = value.trim();
        let (addr, prefix) = match value.split_once('/') {
            Some((addr, prefix)) => (addr, Some(prefix)),
            None => (value, None),
        };
        let network = addr
            .parse::<IpAddr>()
            .map_err(|_| format!("invalid CIDR address '{value}'"))?;
        let max = match network {
            IpAddr::V4(_) => 32,
            IpAddr::V6(_) => 128,
        };
        let prefix = match prefix {
            Some(prefix) => prefix
                .parse::<u8>()
                .map_err(|_| format!("invalid CIDR prefix '{value}'"))?,
            None => max,
        };
        if prefix > max {
            return Err(format!("CIDR prefix out of range '{value}'"));
        }
        Ok(Self { network, prefix })
    }

    pub fn contains(&self, peer: IpAddr) -> bool {
        match (self.network, peer) {
            (IpAddr::V4(network), IpAddr::V4(peer)) => {
                let mask = if self.prefix == 0 {
                    0
                } else {
                    u32::MAX << (32 - self.prefix)
                };
                (u32::from(network) & mask) == (u32::from(peer) & mask)
            }
            (IpAddr::V6(network), IpAddr::V6(peer)) => {
                let mask = if self.prefix == 0 {
                    0
                } else {
                    u128::MAX << (128 - self.prefix)
                };
                (u128::from(network) & mask) == (u128::from(peer) & mask)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: String,
    pub data_dir: PathBuf,
    pub db_url: String,
    pub runtime: RuntimeKind,
    pub docker_host: String,
    pub pz_image: String,
    pub rcon_host: Option<String>,
    pub steam_api_key: Option<String>,
    pub cors_origin: String,
    pub admin_password: Option<String>,
    pub demo_seed: bool,
    pub log_filter: String,
    pub jwt_ttl_hours: i64,
    pub jwt_secret: Option<String>,
    pub udp_port_range: (i64, i64),
    pub rcon_port_range: (i64, i64),
    pub rcon_idle_ms: u64,
    pub trust_proxy: bool,
    pub trust_proxy_cidrs: Vec<TrustedCidr>,
    pub safety_backup_max: i64,
    pub stop_timeout_secs: u64,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let data_dir = PathBuf::from(
            std::env::var("SPIFFO_DATA_DIR").unwrap_or_else(|_| "./data".to_string()),
        );
        let data_dir = if data_dir.is_absolute() {
            data_dir
        } else {
            std::env::current_dir()
                .map_err(|e| e.to_string())?
                .join(data_dir)
        };

        let runtime = match std::env::var("SPIFFO_RUNTIME")
            .unwrap_or_else(|_| "mock".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "docker" => RuntimeKind::Docker,
            "mock" | "" => RuntimeKind::Mock,
            other => return Err(format!("invalid SPIFFO_RUNTIME={other}")),
        };

        let db_url = std::env::var("SPIFFO_DB_URL")
            .unwrap_or_else(|_| format!("sqlite://{}/spiffo.db?mode=rwc", data_dir.display()));

        let jwt_ttl_hours = std::env::var("SPIFFO_JWT_TTL_HOURS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(168)
            .clamp(1, 24 * 90);

        let udp_port_range = parse_range("SPIFFO_PZ_UDP_RANGE", (16261, 16300))?;
        let rcon_port_range = parse_range("SPIFFO_PZ_TCP_RANGE", (27015, 27040))?;
        let trust_proxy_cidrs = std::env::var("SPIFFO_TRUST_PROXY_CIDRS")
            .ok()
            .map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .map(TrustedCidr::parse)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();

        Ok(Self {
            bind: std::env::var("SPIFFO_BIND").unwrap_or_else(|_| "0.0.0.0:8080".to_string()),
            data_dir,
            db_url,
            runtime,
            docker_host: std::env::var("SPIFFO_DOCKER_HOST")
                .unwrap_or_else(|_| "unix:///var/run/docker.sock".to_string()),
            pz_image: std::env::var("SPIFFO_PZ_IMAGE")
                .unwrap_or_else(|_| "spiffo/pz-server:latest".to_string()),
            rcon_host: std::env::var("SPIFFO_RCON_HOST")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            steam_api_key: std::env::var("SPIFFO_STEAM_API_KEY")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            cors_origin: std::env::var("SPIFFO_CORS_ORIGIN")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "http://localhost:5173".to_string()),
            admin_password: std::env::var("SPIFFO_ADMIN_PASSWORD")
                .ok()
                .filter(|v| v.len() >= 8),
            demo_seed: parse_bool_env(std::env::var("SPIFFO_DEMO_SEED").ok(), true),
            log_filter: std::env::var("SPIFFO_LOG")
                .or_else(|_| std::env::var("RUST_LOG"))
                .unwrap_or_else(|_| "info".to_string()),
            jwt_ttl_hours,
            jwt_secret: std::env::var("SPIFFO_JWT_SECRET")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| value.len() >= 32),
            udp_port_range,
            rcon_port_range,
            rcon_idle_ms: std::env::var("SPIFFO_RCON_IDLE_MS")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(750)
                .clamp(100, 5000),
            trust_proxy: parse_bool_env(std::env::var("SPIFFO_TRUST_PROXY").ok(), false),
            trust_proxy_cidrs,
            safety_backup_max: std::env::var("SPIFFO_SAFETY_BACKUP_MAX")
                .ok()
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(5)
                .clamp(0, 1000),
            stop_timeout_secs: std::env::var("SPIFFO_STOP_TIMEOUT_SECS")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(120)
                .clamp(10, 600),
        })
    }

    /// Whether headers from the direct peer may be trusted as proxy headers.
    pub fn peer_trusted(&self, peer: Option<IpAddr>) -> bool {
        if !self.trust_proxy_cidrs.is_empty() {
            return peer.is_some_and(|ip| {
                self.trust_proxy_cidrs
                    .iter()
                    .any(|network| network.contains(ip))
            });
        }
        self.trust_proxy
    }

    pub fn servers_dir(&self) -> PathBuf {
        self.data_dir.join("servers")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    pub fn tmp_dir(&self) -> PathBuf {
        self.data_dir.join("tmp")
    }

    pub fn jwt_secret_path(&self) -> PathBuf {
        self.data_dir.join("jwt.secret")
    }

    pub fn server_dir(&self, slug: &str) -> PathBuf {
        self.servers_dir().join(slug)
    }

    pub fn world_dir(&self, slug: &str) -> PathBuf {
        self.server_dir(slug).join("Zomboid")
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            self.data_dir.clone(),
            self.servers_dir(),
            self.backups_dir(),
            self.tmp_dir(),
        ] {
            std::fs::create_dir_all(&dir)?;
            set_perms(&dir, 0o700)?;
        }
        Ok(())
    }

    pub fn startup_summary(&self) -> String {
        format!(
            "runtime={} dataDir={} bind={} db={}",
            self.runtime.as_str(),
            self.data_dir.display(),
            self.bind,
            short_db(&self.db_url)
        )
    }

    pub fn for_test(data_dir: impl AsRef<Path>) -> Self {
        let data_dir = data_dir.as_ref().to_path_buf();
        Self {
            bind: "127.0.0.1:0".to_string(),
            db_url: format!("sqlite://{}/test.db?mode=rwc", data_dir.display()),
            data_dir,
            runtime: RuntimeKind::Mock,
            docker_host: "unix:///var/run/docker.sock".to_string(),
            pz_image: "spiffo/pz-server:latest".to_string(),
            rcon_host: None,
            steam_api_key: None,
            cors_origin: "http://localhost:5173".to_string(),
            admin_password: None,
            demo_seed: true,
            log_filter: "warn".to_string(),
            jwt_ttl_hours: 1,
            jwt_secret: None,
            udp_port_range: (16261, 16300),
            rcon_port_range: (27015, 27040),
            rcon_idle_ms: 750,
            trust_proxy: false,
            trust_proxy_cidrs: Vec::new(),
            safety_backup_max: 5,
            stop_timeout_secs: 120,
        }
    }

    pub fn timestamp_now(&self) -> String {
        now_iso()
    }
}

fn short_db(url: &str) -> String {
    if let Some(idx) = url.find('?') {
        url[..idx].to_string()
    } else {
        url.to_string()
    }
}

fn parse_range(var: &str, default: (i64, i64)) -> Result<(i64, i64), String> {
    let Some(raw) = std::env::var(var)
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        return Ok(default);
    };
    let Some((start, end)) = raw.split_once('-') else {
        return Err(format!("{var} must look like {}-{}", default.0, default.1));
    };
    let start = start
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("{var} start is not a number"))?;
    let end = end
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("{var} end is not a number"))?;
    if !(1024..=65535).contains(&start) || !(1024..=65535).contains(&end) || start > end {
        return Err(format!("{var} must be a valid port range"));
    }
    Ok((start, end))
}

pub fn set_perms(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}
