use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use bollard::models::{
    ContainerCreateBody, ContainerSummary, HostConfig, HostConfigLogConfig, Mount, MountType,
    PortBinding, RestartPolicy, RestartPolicyNameEnum, VolumeCreateRequest,
};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, DownloadFromContainerOptionsBuilder, InspectContainerOptions,
    ListContainersOptionsBuilder, LogsOptionsBuilder, RemoveContainerOptionsBuilder,
    RemoveVolumeOptionsBuilder, RestartContainerOptionsBuilder, StatsOptionsBuilder,
    StopContainerOptionsBuilder, UploadToContainerOptionsBuilder, WaitContainerOptionsBuilder,
};
use bollard::{body_full, body_try_stream, Docker, API_DEFAULT_VERSION};
use bytes::Bytes;
use futures::stream::BoxStream;
use futures::{StreamExt, TryStreamExt};
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::config::{Config, RuntimeKind};
use crate::models::{ServerRow, StatsDto};
use crate::rcon::{parse_player_output, RconClient};
use crate::runtime::{DockerDiagnostics, Runtime, RuntimeError, RuntimeStatus};
use crate::util::{bytes_to_mb, now_iso, parse_iso, round2, safe_join};

const PZ_HOME: &str = "/home/steam/Zomboid";
const PZ_UID: u64 = 10001;
const PZ_GID: u64 = 10001;
const PZ_PARENT: &str = "/home/steam";
const DOCKER_TIMEOUT_SECS: u64 = 30;
const PZ_INSTALL: &str = "/home/steam/pz";
const CONTAINER_RCON_PORT: u16 = 27015;
const CONTAINER_GAME_PORT: u16 = 16261;
const CONTAINER_UDP_PORT: u16 = 16262;

#[derive(Debug)]
pub struct DockerRuntime {
    client: Result<Docker, String>,
    docker_host: String,
    tmp_dir: PathBuf,
    rcon_host: Option<String>,
    rcon_idle: Duration,
    stop_timeout: i32,
}

impl DockerRuntime {
    pub fn new(cfg: &Config) -> Self {
        let host = cfg.docker_host.clone();
        let client = connect_docker(&host);
        if let Err(err) = &client {
            tracing::warn!(host = %host, error = %err, "Docker is not reachable; runtime calls will return 503");
        }
        Self {
            client,
            docker_host: host,
            tmp_dir: cfg.tmp_dir(),
            rcon_host: cfg.rcon_host.clone(),
            rcon_idle: Duration::from_millis(cfg.rcon_idle_ms),
            stop_timeout: cfg.stop_timeout_secs as i32,
        }
    }

    fn docker(&self) -> Result<&Docker, RuntimeError> {
        self.client.as_ref().map_err(|err| {
            RuntimeError::Unavailable(format!(
                "Docker is not reachable at {}: {err}",
                self.docker_host
            ))
        })
    }

    fn volume_data(server: &ServerRow) -> String {
        format!("spiffo-pz-{}-data", server.slug)
    }

    fn volume_mods(server: &ServerRow) -> String {
        format!("spiffo-pz-{}-mods", server.slug)
    }

    fn volume_install(server: &ServerRow) -> String {
        format!("spiffo-pz-{}-install", server.slug)
    }

    fn is_managed_container(
        info: &bollard::models::ContainerInspectResponse,
        server: &ServerRow,
    ) -> bool {
        info.config
            .as_ref()
            .and_then(|config| config.labels.as_ref())
            .is_some_and(|labels| {
                labels
                    .get("spiffo.managed")
                    .is_some_and(|value| value == "true")
                    && labels
                        .get("spiffo.server.id")
                        .is_some_and(|value| value == &server.id)
            })
    }

    async fn ensure_volumes(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        let docker = self.docker()?;
        for name in [
            Self::volume_data(server),
            Self::volume_mods(server),
            Self::volume_install(server),
        ] {
            let mut labels = HashMap::new();
            labels.insert("spiffo.managed".to_string(), "true".to_string());
            labels.insert("spiffo.server.slug".to_string(), server.slug.clone());
            docker
                .create_volume(VolumeCreateRequest {
                    name: Some(name.clone()),
                    labels: Some(labels),
                    ..Default::default()
                })
                .await
                .map_err(|e| docker_error("create volume", e))?;
        }
        Ok(())
    }

    fn build_container_body(&self, server: &ServerRow) -> ContainerCreateBody {
        let mut port_bindings: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
        port_bindings.insert(
            format!("{CONTAINER_GAME_PORT}/udp"),
            Some(vec![PortBinding {
                host_ip: Some("0.0.0.0".to_string()),
                host_port: Some(server.port.to_string()),
            }]),
        );
        port_bindings.insert(
            format!("{CONTAINER_GAME_PORT}/tcp"),
            Some(vec![PortBinding {
                host_ip: Some("0.0.0.0".to_string()),
                host_port: Some(server.port.to_string()),
            }]),
        );
        port_bindings.insert(
            format!("{CONTAINER_UDP_PORT}/udp"),
            Some(vec![PortBinding {
                host_ip: Some("0.0.0.0".to_string()),
                host_port: Some(server.udp_port.to_string()),
            }]),
        );
        port_bindings.insert(
            format!("{CONTAINER_RCON_PORT}/tcp"),
            Some(vec![PortBinding {
                host_ip: Some("0.0.0.0".to_string()),
                host_port: Some(server.rcon_port.to_string()),
            }]),
        );

        let mounts = vec![
            Mount {
                target: Some(PZ_HOME.to_string()),
                source: Some(Self::volume_data(server)),
                typ: Some(MountType::VOLUME),
                ..Default::default()
            },
            Mount {
                target: Some(PZ_INSTALL.to_string()),
                source: Some(Self::volume_install(server)),
                typ: Some(MountType::VOLUME),
                ..Default::default()
            },
            Mount {
                target: Some(format!("{PZ_INSTALL}/steamapps/workshop")),
                source: Some(Self::volume_mods(server)),
                typ: Some(MountType::VOLUME),
                ..Default::default()
            },
        ];

        let env = Self::desired_env(server);

        let mut labels = HashMap::new();
        labels.insert("spiffo.managed".to_string(), "true".to_string());
        labels.insert("spiffo.server.id".to_string(), server.id.clone());
        labels.insert("spiffo.server.slug".to_string(), server.slug.clone());

        ContainerCreateBody {
            image: Some(server.image.clone()),
            env: Some(env),
            labels: Some(labels),
            exposed_ports: Some(vec![
                format!("{CONTAINER_GAME_PORT}/udp"),
                format!("{CONTAINER_GAME_PORT}/tcp"),
                format!("{CONTAINER_UDP_PORT}/udp"),
                format!("{CONTAINER_RCON_PORT}/tcp"),
            ]),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            tty: Some(false),
            host_config: Some(HostConfig {
                nano_cpus: Some((server.cpu_cores * 1_000_000_000.0) as i64),
                memory: Some(server.memory_mb * 1024 * 1024),
                memory_swap: Some(server.memory_mb * 1024 * 1024),
                pids_limit: Some(512),
                port_bindings: Some(port_bindings),
                mounts: Some(mounts),
                restart_policy: Some(RestartPolicy {
                    name: Some(RestartPolicyNameEnum::UNLESS_STOPPED),
                    maximum_retry_count: None,
                }),
                log_config: Some(Self::bounded_log_config()),
                init: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    /// Split a container's memory limit into JVM initial/max heap. Keep a
    /// quarter (clamped to 512 MiB..2 GiB) for ZGC, metaspace and native libs;
    /// with only 256 MiB of headroom PZ build 42 is OOM-killed while loading
    /// tile definitions.
    fn java_memory_mb(memory_mb: i64) -> (i64, i64) {
        let overhead = (memory_mb / 4).clamp(512, 2048);
        let xmx = (memory_mb - overhead).max(256);
        let xms = (xmx / 2).max(256).min(xmx);
        (xms, xmx)
    }

    /// Environment understood by deploy/pz (and kept compatible with older
    /// ZOMBOID_* based PZ images).
    fn desired_env(server: &ServerRow) -> Vec<String> {
        let (xms, xmx) = Self::java_memory_mb(server.memory_mb);
        let public = if server.public_listing != 0 {
            "true"
        } else {
            "false"
        };
        vec![
            "HOME=/home/steam".to_string(),
            "TZ=UTC".to_string(),
            format!("SERVERNAME={}", server.server_name),
            "ADMIN_USERNAME=admin".to_string(),
            format!("ADMIN_PASSWORD={}", server.admin_password),
            format!("RCON_PORT={CONTAINER_RCON_PORT}"),
            format!("RCON_PASSWORD={}", server.rcon_password),
            format!("PORT={CONTAINER_GAME_PORT}"),
            format!("UDP_PORT={CONTAINER_UDP_PORT}"),
            "STEAM_PORT1=8766".to_string(),
            "STEAM_PORT2=8767".to_string(),
            "SERVER_PASSWORD=".to_string(),
            format!("PUBLIC_NAME={}", server.public_name),
            format!("PUBLIC={public}"),
            "STEAM_VAC=true".to_string(),
            "NOSTEAM=0".to_string(),
            format!("MEMORY={xmx}m"),
            "BETA=".to_string(),
            "FORCE_UPDATE=0".to_string(),
            format!("PZ_DIR={PZ_INSTALL}"),
            format!("PZ_DATA={PZ_HOME}"),
            // Compatibility with older community PZ images.
            format!("ZOMBOID_SERVER_NAME={}", server.server_name),
            format!("ZOMBOID_SERVER_PUBLIC_NAME={}", server.public_name),
            format!("ZOMBOID_ADMIN_PASSWORD={}", server.admin_password),
            format!("ZOMBOID_RCON_PASSWORD={}", server.rcon_password),
            format!("ZOMBOID_RCON_PORT={CONTAINER_RCON_PORT}"),
            format!("ZOMBOID_PORT_1={CONTAINER_GAME_PORT}"),
            format!("ZOMBOID_PORT_2={CONTAINER_UDP_PORT}"),
            format!("ZOMBOID_XMX={xmx}m"),
            format!("ZOMBOID_XMS={xms}m"),
            "ZOMBOID_SERVER_PRESET=Apocalypse".to_string(),
            "ZOMBOID_MOD_FOLDERS=workshop,steam,mods".to_string(),
            "ZOMBOID_NO_STEAM=false".to_string(),
            format!("SPIFFO_SERVER_ID={}", server.id),
        ]
    }

    fn env_mismatch(actual: Option<&Vec<String>>, desired: &[String]) -> bool {
        let Some(actual) = actual else {
            return true;
        };
        let actual: HashMap<&str, &str> = actual
            .iter()
            .filter_map(|entry| entry.split_once('='))
            .collect();
        desired.iter().any(|entry| {
            let Some((key, value)) = entry.split_once('=') else {
                return true;
            };
            actual.get(key).copied() != Some(value)
        })
    }

    fn ports_mismatch(
        port_bindings: Option<&bollard::models::PortMap>,
        server: &ServerRow,
    ) -> bool {
        let Some(bindings) = port_bindings else {
            return true;
        };
        let expected = [
            (format!("{CONTAINER_GAME_PORT}/udp"), server.port),
            (format!("{CONTAINER_GAME_PORT}/tcp"), server.port),
            (format!("{CONTAINER_UDP_PORT}/udp"), server.udp_port),
            (format!("{CONTAINER_RCON_PORT}/tcp"), server.rcon_port),
        ];
        expected.iter().any(|(key, wanted)| {
            bindings
                .get(key)
                .and_then(|value| value.as_ref())
                .and_then(|value| value.first())
                .and_then(|binding| binding.host_port.as_deref())
                .and_then(|port| port.parse::<i64>().ok())
                != Some(*wanted)
        })
    }

    fn resources_mismatch(host_config: Option<&HostConfig>, server: &ServerRow) -> bool {
        let Some(host) = host_config else {
            return true;
        };
        let wanted_cpu = (server.cpu_cores * 1_000_000_000.0) as i64;
        let wanted_mem = server.memory_mb * 1024 * 1024;
        host.nano_cpus != Some(wanted_cpu)
            || host.memory != Some(wanted_mem)
            || host.pids_limit != Some(512)
    }

    fn bounded_log_config() -> HostConfigLogConfig {
        let mut config = HashMap::new();
        config.insert("max-size".to_string(), "10m".to_string());
        config.insert("max-file".to_string(), "3".to_string());
        HostConfigLogConfig {
            typ: Some("json-file".to_string()),
            config: Some(config),
        }
    }

    async fn create_container(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        let docker = self.docker()?;
        self.ensure_volumes(server).await?;
        let options = CreateContainerOptionsBuilder::new()
            .name(&server.container_name)
            .build();
        docker
            .create_container(Some(options), self.build_container_body(server))
            .await
            .map(|_| ())
            .map_err(|e| {
                let msg = format!("create container: {e}");
                if msg.contains("No such image") || msg.contains("404") {
                    RuntimeError::Failed(format!(
                        "Image '{}' is not available in the Docker host. Pull it first or set SPIFFO_PZ_IMAGE.",
                        server.image
                    ))
                } else {
                    docker_error("create container", e)
                }
            })
    }

    async fn rcon_endpoint(&self, server: &ServerRow) -> Result<(String, u16), RuntimeError> {
        if let Some(host) = &self.rcon_host {
            return Ok((host.clone(), server.rcon_port as u16));
        }
        let docker = self.docker()?;
        let inspect = docker
            .inspect_container(&server.container_name, None)
            .await
            .map_err(|e| docker_error("inspect container", e))?;
        let ip = inspect
            .network_settings
            .and_then(|n| n.networks)
            .and_then(|networks| {
                networks
                    .values()
                    .find_map(|endpoint| endpoint.ip_address.clone())
            })
            .filter(|ip| !ip.is_empty());
        match ip {
            Some(ip) => Ok((ip, CONTAINER_RCON_PORT)),
            None => Ok(("127.0.0.1".to_string(), server.rcon_port as u16)),
        }
    }

    async fn run_volume_helper(
        &self,
        server: &ServerRow,
        script: &str,
    ) -> Result<(), RuntimeError> {
        let docker = self.docker()?;
        let name = format!(
            "spiffo-pz-{}-helper-{}",
            server.slug,
            &Uuid::new_v4().to_string()[..8]
        );
        let body = ContainerCreateBody {
            image: Some(server.image.clone()),
            entrypoint: Some(vec!["/bin/sh".to_string(), "-c".to_string()]),
            cmd: Some(vec![script.to_string()]),
            host_config: Some(HostConfig {
                mounts: Some(vec![Mount {
                    target: Some(PZ_HOME.to_string()),
                    source: Some(Self::volume_data(server)),
                    typ: Some(MountType::VOLUME),
                    ..Default::default()
                }]),
                network_mode: Some("none".to_string()),
                auto_remove: Some(true),
                log_config: Some(Self::bounded_log_config()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let options = CreateContainerOptionsBuilder::new().name(&name).build();
        let created = docker
            .create_container(Some(options), body)
            .await
            .map_err(|e| docker_error("create helper container", e));
        created?;
        let mut wait = docker.wait_container(
            &name,
            Some(
                WaitContainerOptionsBuilder::new()
                    .condition("not-running")
                    .build(),
            ),
        );
        if let Err(err) = docker.start_container(&name, None).await {
            let _ = docker
                .remove_container(
                    &name,
                    Some(RemoveContainerOptionsBuilder::new().force(true).build()),
                )
                .await;
            return Err(docker_error("start helper container", err));
        }
        let result = wait
            .try_next()
            .await
            .map_err(|e| docker_error("wait helper container", e));
        let _ = docker
            .remove_container(
                &name,
                Some(RemoveContainerOptionsBuilder::new().force(true).build()),
            )
            .await;
        match result? {
            Some(status) if status.status_code != 0 => Err(RuntimeError::Failed(format!(
                "helper container failed (exit {})",
                status.status_code
            ))),
            _ => Ok(()),
        }
    }

    async fn wipe_world(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        let script = format!(
            "set -eu; rm -rf {PZ_HOME}/* {PZ_HOME}/.[!.]* {PZ_HOME}/..?*; \
             mkdir -p {PZ_HOME}/Server {PZ_HOME}/Saves; \
             chown {PZ_UID}:{PZ_GID} {PZ_HOME} {PZ_HOME}/Server {PZ_HOME}/Saves"
        );
        self.run_volume_helper(server, &script).await
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn connect_docker(host: &str) -> Result<Docker, String> {
    if let Some(path) = host.strip_prefix("unix://") {
        Docker::connect_with_unix(path, DOCKER_TIMEOUT_SECS, API_DEFAULT_VERSION)
            .map_err(|e| e.to_string())
    } else if host.starts_with("tcp://") || host.starts_with("http://") {
        Docker::connect_with_http(host, DOCKER_TIMEOUT_SECS, API_DEFAULT_VERSION)
            .map_err(|e| e.to_string())
    } else {
        Docker::connect_with_host(host).map_err(|e| e.to_string())
    }
}

fn is_not_found(err: &bollard::errors::Error) -> bool {
    matches!(
        err,
        bollard::errors::Error::DockerResponseServerError {
            status_code: 404,
            ..
        }
    )
}

fn docker_error(context: &str, err: bollard::errors::Error) -> RuntimeError {
    if is_not_found(&err) {
        return RuntimeError::NotFound(format!("{context}: container not found"));
    }
    match &err {
        bollard::errors::Error::DockerResponseServerError { status_code, .. }
            if *status_code == 409 || *status_code == 500 || *status_code == 400 =>
        {
            RuntimeError::Failed(format!("{context}: {err}"))
        }
        _ => RuntimeError::Unavailable(format!("Docker unavailable ({context}): {err}")),
    }
}

#[async_trait]
impl Runtime for DockerRuntime {
    fn kind(&self) -> RuntimeKind {
        RuntimeKind::Docker
    }

    async fn ensure(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        let docker = self.docker()?;
        self.ensure_volumes(server).await?;
        match docker.inspect_container(&server.container_name, None).await {
            Ok(info) => {
                if !Self::is_managed_container(&info, server) {
                    return Err(RuntimeError::Failed(format!(
                        "container {} already exists and is not managed by this server",
                        server.container_name
                    )));
                }
                let image_changed = info
                    .config
                    .as_ref()
                    .and_then(|c| c.image.as_deref())
                    .is_some_and(|image| image != server.image);
                let resources_changed = Self::resources_mismatch(info.host_config.as_ref(), server);
                let desired_env = Self::desired_env(server);
                let env_changed = Self::env_mismatch(
                    info.config.as_ref().and_then(|config| config.env.as_ref()),
                    &desired_env,
                );
                let ports_changed = info
                    .host_config
                    .as_ref()
                    .is_some_and(|host| Self::ports_mismatch(host.port_bindings.as_ref(), server));
                if image_changed || resources_changed || env_changed || ports_changed {
                    docker
                        .remove_container(
                            &server.container_name,
                            Some(RemoveContainerOptionsBuilder::new().force(true).build()),
                        )
                        .await
                        .map_err(|e| docker_error("recreate container", e))?;
                    self.create_container(server).await?;
                }
            }
            Err(e) if is_not_found(&e) => self.create_container(server).await?,
            Err(e) => return Err(docker_error("inspect container", e)),
        }
        Ok(())
    }

    async fn start(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        self.ensure(server).await?;
        let docker = self.docker()?;
        docker
            .start_container(&server.container_name, None)
            .await
            .map_err(|e| docker_error("start container", e))?;
        Ok(())
    }

    async fn stop(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        let docker = self.docker()?;
        match docker
            .stop_container(
                &server.container_name,
                Some(
                    StopContainerOptionsBuilder::new()
                        .t(self.stop_timeout)
                        .build(),
                ),
            )
            .await
        {
            Ok(_) => Ok(()),
            Err(e) if is_not_found(&e) => Ok(()),
            Err(e) => Err(docker_error("stop container", e)),
        }
    }

    async fn restart(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        self.ensure(server).await?;
        let docker = self.docker()?;
        docker
            .restart_container(
                &server.container_name,
                Some(
                    RestartContainerOptionsBuilder::new()
                        .t(self.stop_timeout)
                        .build(),
                ),
            )
            .await
            .map_err(|e| docker_error("restart container", e))?;
        Ok(())
    }

    async fn remove(
        &self,
        server: &ServerRow,
        force: bool,
        remove_data: bool,
    ) -> Result<(), RuntimeError> {
        let docker = self.docker()?;
        match docker.inspect_container(&server.container_name, None).await {
            Ok(info) if !Self::is_managed_container(&info, server) => {
                return Err(RuntimeError::Failed(format!(
                    "container {} is not managed by this server; refusing to remove it",
                    server.container_name
                )));
            }
            Ok(_) => {}
            Err(e) if is_not_found(&e) => {}
            Err(e) => return Err(docker_error("inspect container before remove", e)),
        }
        match docker
            .remove_container(
                &server.container_name,
                Some(RemoveContainerOptionsBuilder::new().force(force).build()),
            )
            .await
        {
            Ok(_) => {}
            Err(e) if is_not_found(&e) => {}
            Err(e) => return Err(docker_error("remove container", e)),
        }
        if remove_data {
            for volume in [
                Self::volume_data(server),
                Self::volume_mods(server),
                Self::volume_install(server),
            ] {
                match docker
                    .remove_volume(
                        &volume,
                        Some(RemoveVolumeOptionsBuilder::new().force(true).build()),
                    )
                    .await
                {
                    Ok(_) => {}
                    Err(e) if is_not_found(&e) => {}
                    Err(e) => return Err(docker_error("remove volume", e)),
                }
            }
        }
        Ok(())
    }

    async fn inspect(&self, server: &ServerRow) -> Result<RuntimeStatus, RuntimeError> {
        let docker = self.docker()?;
        let inspect = docker
            .inspect_container(&server.container_name, None)
            .await
            .map_err(|e| docker_error("inspect container", e))?;
        let state = inspect.state.unwrap_or_default();
        let running = state.running.unwrap_or(false);
        let status = if state.restarting.unwrap_or(false) {
            "restarting"
        } else if running {
            "running"
        } else if state.dead.unwrap_or(false) {
            "error"
        } else {
            "stopped"
        };
        let started_at = state.started_at.filter(|s| !s.starts_with("0001-"));
        let uptime = started_at
            .as_deref()
            .and_then(parse_iso)
            .map(|s| (chrono::Utc::now() - s).num_seconds().max(0))
            .unwrap_or(0);
        Ok(RuntimeStatus {
            running,
            status: status.to_string(),
            started_at,
            uptime_sec: uptime,
        })
    }

    async fn stats(&self, server: &ServerRow) -> Result<StatsDto, RuntimeError> {
        let docker = self.docker()?;
        let inspect = docker
            .inspect_container(
                &server.container_name,
                Some(InspectContainerOptions { size: true }),
            )
            .await
            .map_err(|e| docker_error("inspect container", e))?;
        let running = inspect
            .state
            .as_ref()
            .and_then(|state| state.running)
            .unwrap_or(false);
        let disk_used = inspect
            .size_rw
            .map(|bytes| bytes_to_mb(bytes.max(0) as u64) / 1024.0)
            .unwrap_or(0.0);
        if !running {
            return Ok(StatsDto {
                cpu_percent: 0.0,
                memory_used_mb: 0.0,
                memory_limit_mb: server.memory_mb as f64,
                disk_used_gb: round2(disk_used),
                disk_limit_gb: server.disk_gb as f64,
                uptime_sec: 0,
                network_rx_mb: 0.0,
                network_tx_mb: 0.0,
                players_online: 0,
                sampled_at: now_iso(),
            });
        }
        let options = StatsOptionsBuilder::new()
            .stream(false)
            .one_shot(true)
            .build();
        let response = docker
            .stats(&server.container_name, Some(options))
            .try_next()
            .await
            .map_err(|e| docker_error("container stats", e))?
            .ok_or_else(|| RuntimeError::Failed("no stats returned by Docker".to_string()))?;

        let cpu = response.cpu_stats.as_ref();
        let pre = response.precpu_stats.as_ref();
        let cpu_delta = cpu
            .and_then(|c| c.cpu_usage.as_ref().and_then(|u| u.total_usage))
            .unwrap_or(0)
            .saturating_sub(
                pre.and_then(|c| c.cpu_usage.as_ref().and_then(|u| u.total_usage))
                    .unwrap_or(0),
            );
        let system_delta = cpu
            .and_then(|c| c.system_cpu_usage)
            .unwrap_or(0)
            .saturating_sub(pre.and_then(|c| c.system_cpu_usage).unwrap_or(0));
        let online_cpus = cpu.and_then(|c| c.online_cpus).unwrap_or(1).max(1) as f64;
        let cpu_percent = if system_delta > 0 {
            (cpu_delta as f64 / system_delta as f64) * online_cpus * 100.0
        } else {
            0.0
        };

        let mem = response.memory_stats.as_ref();
        let usage = mem.and_then(|m| m.usage).unwrap_or(0);
        let cache = mem
            .and_then(|m| m.stats.as_ref())
            .and_then(|stats| stats.get("cache").or_else(|| stats.get("inactive_file")))
            .copied()
            .unwrap_or(0);
        let mem_used = usage.saturating_sub(cache);
        let mem_limit = mem
            .and_then(|m| m.limit)
            .unwrap_or((server.memory_mb * 1024 * 1024) as u64);

        let (mut rx, mut tx) = (0u64, 0u64);
        if let Some(networks) = response.networks {
            for net in networks.values() {
                rx = rx.saturating_add(net.rx_bytes.unwrap_or(0));
                tx = tx.saturating_add(net.tx_bytes.unwrap_or(0));
            }
        }

        let started = inspect
            .state
            .as_ref()
            .and_then(|s| s.started_at.clone())
            .filter(|s| !s.starts_with("0001-"));
        let uptime = started
            .as_deref()
            .and_then(parse_iso)
            .map(|s| (chrono::Utc::now() - s).num_seconds().max(0))
            .unwrap_or(0);

        let players = match self.rcon(server, "players").await {
            Ok(output) => parse_player_output(&output).len() as i64,
            Err(_) => 0,
        };

        Ok(StatsDto {
            cpu_percent: round2(cpu_percent.clamp(0.0, 100.0)),
            memory_used_mb: round2(bytes_to_mb(mem_used)),
            memory_limit_mb: round2(bytes_to_mb(mem_limit)),
            disk_used_gb: round2(disk_used),
            disk_limit_gb: server.disk_gb as f64,
            uptime_sec: uptime,
            network_rx_mb: round2(bytes_to_mb(rx)),
            network_tx_mb: round2(bytes_to_mb(tx)),
            players_online: players,
            sampled_at: now_iso(),
        })
    }

    async fn rcon(&self, server: &ServerRow, command: &str) -> Result<String, RuntimeError> {
        let (host, port) = self.rcon_endpoint(server).await?;
        let mut client =
            RconClient::connect(&host, port, &server.rcon_password, Duration::from_secs(4))
                .await
                .map_err(|e| match e {
                    crate::rcon::RconError::Auth => RuntimeError::Failed(
                        "RCON authentication failed (check RCON password)".to_string(),
                    ),
                    crate::rcon::RconError::Timeout => {
                        RuntimeError::Failed("RCON connection timed out".to_string())
                    }
                    other => RuntimeError::Failed(format!("RCON error: {other}")),
                })?;
        client
            .exec_timeout_with_idle(command, Duration::from_secs(12), self.rcon_idle)
            .await
            .map_err(|e| RuntimeError::Failed(format!("RCON command failed: {e}")))
    }

    async fn export_world(&self, server: &ServerRow) -> Result<PathBuf, RuntimeError> {
        let docker = self.docker()?;
        let dest = self
            .tmp_dir
            .join(format!("world-{}-{}.tar", server.slug, Uuid::new_v4()));
        let result = async {
            let mut file = tokio::fs::File::create(&dest)
                .await
                .map_err(|e| RuntimeError::Failed(e.to_string()))?;
            let options = DownloadFromContainerOptionsBuilder::new()
                .path(PZ_HOME)
                .build();
            let mut stream = docker.download_from_container(&server.container_name, Some(options));
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| docker_error("download world", e))?;
                file.write_all(&chunk)
                    .await
                    .map_err(|e| RuntimeError::Failed(e.to_string()))?;
            }
            file.flush()
                .await
                .map_err(|e| RuntimeError::Failed(e.to_string()))?;
            Ok(())
        }
        .await;
        if let Err(err) = result {
            let _ = tokio::fs::remove_file(&dest).await;
            return Err(err);
        }
        // Docker's archive endpoint includes FIFOs/symlinks. Strip them before
        // the backup pipeline validates and compresses the tar.
        let clean = dest.with_extension("clean.tar");
        let src = dest.clone();
        let dst = clean.clone();
        let sanitized = tokio::task::spawn_blocking(move || {
            crate::archive::sanitize_tar(&src, &dst, Some("Zomboid"))
        })
        .await
        .map_err(|e| RuntimeError::Failed(format!("sanitize world archive: {e}")))?;
        if let Err(err) = sanitized {
            let _ = tokio::fs::remove_file(&dest).await;
            let _ = tokio::fs::remove_file(&clean).await;
            return Err(RuntimeError::Failed(format!(
                "sanitize world archive: {err}"
            )));
        }
        if let Err(err) = tokio::fs::rename(&clean, &dest).await {
            let _ = tokio::fs::remove_file(&dest).await;
            let _ = tokio::fs::remove_file(&clean).await;
            return Err(RuntimeError::Failed(format!(
                "replace world archive: {err}"
            )));
        }
        Ok(dest)
    }

    async fn import_world(&self, server: &ServerRow, tar_path: &Path) -> Result<(), RuntimeError> {
        self.ensure(server).await?;
        self.wipe_world(server).await?;
        let docker = self.docker()?;
        // The archive root is `Zomboid/...`; extract into /home/steam so it
        // becomes /home/steam/Zomboid (uploading to / would create /Zomboid).
        let options = UploadToContainerOptionsBuilder::new()
            .path(PZ_PARENT)
            .build();
        let file = tokio::fs::File::open(tar_path)
            .await
            .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        docker
            .upload_to_container(
                &server.container_name,
                Some(options),
                body_try_stream(ReaderStream::new(file)),
            )
            .await
            .map_err(|e| docker_error("upload world", e))?;
        Ok(())
    }

    async fn resolve_mod_ids(
        &self,
        server: &ServerRow,
        workshop_ids: &[String],
    ) -> Result<HashMap<String, String>, RuntimeError> {
        let docker = self.docker()?;
        let mut found = HashMap::new();
        for workshop_id in workshop_ids {
            let path = format!("{PZ_INSTALL}/steamapps/workshop/content/108600/{workshop_id}");
            let tmp = self
                .tmp_dir
                .join(format!("mod-{workshop_id}-{}.tar", Uuid::new_v4()));
            let mut file = tokio::fs::File::create(&tmp)
                .await
                .map_err(|e| RuntimeError::Failed(e.to_string()))?;
            let options = DownloadFromContainerOptionsBuilder::new()
                .path(&path)
                .build();
            let mut stream = docker.download_from_container(&server.container_name, Some(options));
            let mut failed = None;
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(chunk) => {
                        if let Err(err) = file.write_all(&chunk).await {
                            failed = Some(RuntimeError::Failed(err.to_string()));
                            break;
                        }
                    }
                    Err(err) if is_not_found(&err) => {
                        failed = Some(RuntimeError::NotFound("mod not installed".to_string()));
                        break;
                    }
                    Err(err) => {
                        failed = Some(docker_error("read workshop mod", err));
                        break;
                    }
                }
            }
            let _ = file.flush().await;
            drop(file);
            if let Some(err) = failed {
                let _ = tokio::fs::remove_file(&tmp).await;
                if matches!(err, RuntimeError::NotFound(_)) {
                    continue;
                }
                return Err(err);
            }
            let tmp_for_task = tmp.clone();
            let parsed = tokio::task::spawn_blocking(move || {
                let result = (|| -> Vec<String> {
                    let mut ids = std::collections::BTreeSet::new();
                    let Ok(file) = std::fs::File::open(&tmp_for_task) else {
                        return Vec::new();
                    };
                    let mut tar_archive = tar::Archive::new(file);
                    let Ok(mut archive) = tar_archive.entries() else {
                        return Vec::new();
                    };
                    for entry in archive.by_ref().flatten() {
                        let mut entry = entry;
                        if !entry.header().entry_type().is_file() {
                            continue;
                        }
                        let is_mod_info = entry
                            .path()
                            .ok()
                            .and_then(|path| path.file_name().map(|name| name == "mod.info"))
                            .unwrap_or(false);
                        if !is_mod_info || entry.size() > 1024 * 1024 {
                            continue;
                        }
                        let mut content = String::new();
                        if entry.read_to_string(&mut content).is_ok() {
                            if let Some(id) = crate::mods::parse_mod_info_id(&content) {
                                ids.insert(id);
                            }
                        }
                    }
                    ids.into_iter().collect()
                })();
                let _ = std::fs::remove_file(&tmp_for_task);
                result
            })
            .await
            .map_err(|e| RuntimeError::Failed(e.to_string()))?;
            if !parsed.is_empty() {
                found.insert(workshop_id.clone(), parsed.join(";"));
            }
        }
        Ok(found)
    }

    async fn read_server_file(
        &self,
        server: &ServerRow,
        relative: &str,
    ) -> Result<Option<String>, RuntimeError> {
        let docker = self.docker()?;
        let Some(path) = safe_join(Path::new(PZ_HOME), relative) else {
            return Err(RuntimeError::Failed("invalid config path".to_string()));
        };
        let options = DownloadFromContainerOptionsBuilder::new()
            .path(&path.to_string_lossy())
            .build();
        let tmp = self.tmp_dir.join(format!("file-{}.tar", Uuid::new_v4()));
        let mut file = tokio::fs::File::create(&tmp)
            .await
            .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        let mut stream = docker.download_from_container(&server.container_name, Some(options));
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(chunk) => {
                    if let Err(err) = file.write_all(&chunk).await {
                        let _ = tokio::fs::remove_file(&tmp).await;
                        return Err(RuntimeError::Failed(err.to_string()));
                    }
                }
                Err(e) if is_not_found(&e) => {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    return Ok(None);
                }
                Err(e) => {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    return Err(docker_error("read config", e));
                }
            }
        }
        if let Err(err) = file.flush().await {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(RuntimeError::Failed(err.to_string()));
        }
        drop(file);
        let tmp_for_task = tmp.clone();
        let content =
            tokio::task::spawn_blocking(move || -> Result<Option<String>, std::io::Error> {
                let result = (|| {
                    let file = std::fs::File::open(&tmp_for_task)?;
                    let mut archive = tar::Archive::new(file);
                    for entry in archive.entries()? {
                        let mut entry = entry?;
                        if entry.header().entry_type().is_file() {
                            let mut content = String::new();
                            entry.read_to_string(&mut content)?;
                            return Ok(Some(content));
                        }
                    }
                    Ok(None)
                })();
                let _ = std::fs::remove_file(&tmp_for_task);
                result
            })
            .await
            .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        content.map_err(|e| RuntimeError::Failed(e.to_string()))
    }

    async fn write_server_file(
        &self,
        server: &ServerRow,
        relative: &str,
        content: &str,
    ) -> Result<(), RuntimeError> {
        let docker = self.docker()?;
        if content.contains('\0') {
            return Err(RuntimeError::Failed(
                "configuration contains NUL bytes".to_string(),
            ));
        }
        let Some(path) = safe_join(Path::new(PZ_HOME), relative) else {
            return Err(RuntimeError::Failed("invalid config path".to_string()));
        };
        let Some(parent) = path.parent() else {
            return Err(RuntimeError::Failed("invalid config path".to_string()));
        };
        let temp = parent.join(format!(".spiffo-{}.tmp", Uuid::new_v4()));
        let content = content.to_string();
        let temp_for_tar = temp.clone();
        let tar_bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, std::io::Error> {
            let mut builder = tar::Builder::new(Vec::new());
            let mut dir = PathBuf::new();
            let relatives: Vec<_> = temp_for_tar
                .strip_prefix("/")
                .unwrap_or(&temp_for_tar)
                .components()
                .map(|component| component.as_os_str().to_owned())
                .collect();
            for part in relatives.iter().take(relatives.len().saturating_sub(1)) {
                dir.push(part);
                let mut header = tar::Header::new_gnu();
                header.set_entry_type(tar::EntryType::Directory);
                header.set_size(0);
                header.set_uid(PZ_UID);
                header.set_gid(PZ_GID);
                header.set_mode(0o755);
                header.set_cksum();
                builder.append_data(&mut header, &dir, std::io::empty())?;
            }
            let relative = temp_for_tar.strip_prefix("/").unwrap_or(&temp_for_tar);
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_uid(PZ_UID);
            header.set_gid(PZ_GID);
            header.set_mode(0o600);
            header.set_cksum();
            builder.append_data(&mut header, relative, content.as_bytes())?;
            builder.finish()?;
            builder.into_inner()
        })
        .await
        .map_err(|e| RuntimeError::Failed(e.to_string()))?
        .map_err(|e| RuntimeError::Failed(e.to_string()))?;

        let options = UploadToContainerOptionsBuilder::new().path("/").build();
        if let Err(err) = docker
            .upload_to_container(
                &server.container_name,
                Some(options),
                body_full(Bytes::from(tar_bytes)),
            )
            .await
        {
            let cleanup = format!("rm -f -- {}", shell_quote(&temp.to_string_lossy()));
            let _ = self.run_volume_helper(server, &cleanup).await;
            return Err(docker_error("write config temp", err));
        }
        let script = format!(
            "mv -f -- {temp_path} {target} && chown {PZ_UID}:{PZ_GID} {target} && chmod 600 {target}",
            temp_path = shell_quote(&temp.to_string_lossy()),
            target = shell_quote(&path.to_string_lossy()),
        );
        if let Err(err) = self.run_volume_helper(server, &script).await {
            let cleanup = format!("rm -f -- {}", shell_quote(&temp.to_string_lossy()));
            let _ = self.run_volume_helper(server, &cleanup).await;
            return Err(err);
        }
        Ok(())
    }

    async fn logs(
        &self,
        server: &ServerRow,
        follow: bool,
        tail: usize,
    ) -> Result<BoxStream<'static, Result<String, RuntimeError>>, RuntimeError> {
        let docker = self.docker()?.clone();
        let options = LogsOptionsBuilder::new()
            .follow(follow)
            .stdout(true)
            .stderr(true)
            .timestamps(true)
            .tail(&tail.to_string())
            .build();
        let stream = docker
            .logs(&server.container_name, Some(options))
            .map(|item| {
                item.map(|line| line.to_string())
                    .map_err(|e| RuntimeError::Failed(format!("docker logs: {e}")))
            })
            .boxed();
        Ok(stream)
    }

    async fn diagnostics(&self) -> DockerDiagnostics {
        let mut out = DockerDiagnostics {
            host: self.docker_host.clone(),
            is_dind: self.docker_host.contains("dind") || self.docker_host.starts_with("tcp://"),
            ..Default::default()
        };
        let Ok(docker) = self.docker() else {
            out.error = Some("Docker socket is not reachable".to_string());
            return out;
        };
        match docker.version().await {
            Ok(version) => {
                out.available = true;
                out.server_version = version.version;
            }
            Err(err) => {
                out.error = Some(err.to_string());
                return out;
            }
        }
        if let Ok(info) = docker.info().await {
            out.cpu_cores = info.ncpu.map(|n| n as f64);
            out.memory_mb = info.mem_total.map(|m| m / (1024 * 1024));
            if info.name.as_deref().is_some_and(|n| n.contains("dind")) {
                out.is_dind = true;
            }
        }
        let mut filters: HashMap<String, Vec<String>> = HashMap::new();
        filters.insert("label".to_string(), vec!["spiffo.managed=true".to_string()]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        if let Ok(containers) = docker.list_containers(Some(options)).await {
            out.containers = containers
                .iter()
                .filter(|c: &&ContainerSummary| {
                    c.names
                        .as_ref()
                        .is_some_and(|names| names.iter().any(|n| n.contains("spiffo-pz-")))
                })
                .count() as i64;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pz_container_uses_bounded_json_file_logs() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::for_test(dir.path());
        cfg.docker_host = format!("unix:///tmp/spiffo-no-socket-{}.sock", Uuid::new_v4());
        let runtime = DockerRuntime::new(&cfg);
        let server = crate::seed::test_server_row();
        let body = runtime.build_container_body(&server);
        let host = body.host_config.unwrap();
        let log = host.log_config.unwrap();
        assert_eq!(log.typ.as_deref(), Some("json-file"));
        let config = log.config.unwrap();
        assert_eq!(config.get("max-size").map(String::as_str), Some("10m"));
        assert_eq!(config.get("max-file").map(String::as_str), Some("3"));
        assert_eq!(host.pids_limit, Some(512));
    }

    #[test]
    fn missing_or_mismatched_resource_limits_trigger_recreate() {
        let server = crate::seed::test_server_row();
        let wanted_cpu = (server.cpu_cores * 1_000_000_000.0) as i64;
        let wanted_mem = server.memory_mb * 1024 * 1024;
        assert!(DockerRuntime::resources_mismatch(None, &server));
        let missing = HostConfig::default();
        assert!(DockerRuntime::resources_mismatch(Some(&missing), &server));
        let zeroed = HostConfig {
            nano_cpus: Some(0),
            memory: Some(0),
            pids_limit: Some(512),
            ..Default::default()
        };
        assert!(DockerRuntime::resources_mismatch(Some(&zeroed), &server));
        let no_pids = HostConfig {
            nano_cpus: Some(wanted_cpu),
            memory: Some(wanted_mem),
            pids_limit: None,
            ..Default::default()
        };
        assert!(DockerRuntime::resources_mismatch(Some(&no_pids), &server));
        let matching = HostConfig {
            nano_cpus: Some(wanted_cpu),
            memory: Some(wanted_mem),
            pids_limit: Some(512),
            ..Default::default()
        };
        assert!(!DockerRuntime::resources_mismatch(Some(&matching), &server));
    }

    #[test]
    fn java_heap_leaves_quarter_headroom_for_jvm_overhead() {
        assert_eq!(DockerRuntime::java_memory_mb(4096), (1536, 3072));
        assert_eq!(DockerRuntime::java_memory_mb(6144), (2304, 4608));
        assert_eq!(DockerRuntime::java_memory_mb(8192), (3072, 6144));
        assert_eq!(DockerRuntime::java_memory_mb(512), (256, 256));
    }
}
