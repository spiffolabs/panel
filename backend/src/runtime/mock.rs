use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::stream::BoxStream;
use rand::Rng;
use uuid::Uuid;

use crate::archive;
use crate::config::RuntimeKind;
use crate::models::{ServerRow, StatsDto};
use crate::runtime::{DockerDiagnostics, Runtime, RuntimeError, RuntimeStatus};
use crate::util::{bytes_to_gb, dir_size_bytes, now_iso, parse_iso, round2, safe_join, valid_slug};

#[derive(Debug)]
struct MockState {
    running: bool,
    started_at: Option<DateTime<Utc>>,
    roster: BTreeMap<String, String>,
    online: BTreeSet<String>,
    banned: BTreeSet<String>,
    saves: u64,
    cpu_base: f64,
    mem_base: f64,
}

impl MockState {
    fn new(server_id: &str) -> Self {
        let hash = server_id.bytes().map(|b| b as u64).sum::<u64>();
        Self {
            running: false,
            started_at: None,
            roster: BTreeMap::new(),
            online: BTreeSet::new(),
            banned: BTreeSet::new(),
            saves: 0,
            cpu_base: 4.0 + (hash % 22) as f64,
            mem_base: 900.0 + (hash % 1100) as f64,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MockActivity {
    pub level: String,
    pub message: String,
}

#[derive(Debug)]
pub struct MockRuntime {
    data_dir: PathBuf,
    tmp_dir: PathBuf,
    state: Mutex<HashMap<String, MockState>>,
}

impl MockRuntime {
    pub fn new(data_dir: PathBuf, tmp_dir: PathBuf) -> Self {
        Self {
            data_dir,
            tmp_dir,
            state: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, MockState>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn world_dir(&self, server: &ServerRow) -> PathBuf {
        self.data_dir
            .join("servers")
            .join(&server.slug)
            .join("Zomboid")
    }

    pub fn restore(&self, server: &ServerRow, players: &[(String, String, bool)]) {
        let mut map = self.lock();
        let state = map
            .entry(server.id.clone())
            .or_insert_with(|| MockState::new(&server.id));
        state.running = server.is_running();
        state.started_at = if state.running {
            server
                .last_started_at
                .as_deref()
                .and_then(parse_iso)
                .or_else(|| Some(Utc::now()))
        } else {
            None
        };
        for (steam, name, online) in players {
            state.roster.insert(steam.clone(), name.clone());
            if *online {
                state.online.insert(steam.clone());
            }
        }
    }

    pub fn set_roster(&self, server_id: &str, players: &[(String, String, bool)]) {
        let mut map = self.lock();
        let state = map
            .entry(server_id.to_string())
            .or_insert_with(|| MockState::new(server_id));
        for (steam, name, online) in players {
            state.roster.insert(steam.clone(), name.clone());
            if *online {
                state.online.insert(steam.clone());
            } else {
                state.online.remove(steam);
            }
        }
    }

    pub fn set_banned(&self, server_id: &str, steam: &str, banned: bool) {
        let mut map = self.lock();
        if let Some(state) = map.get_mut(server_id) {
            if banned {
                state.banned.insert(steam.to_string());
                state.online.remove(steam);
            } else {
                state.banned.remove(steam);
            }
        }
    }

    pub fn set_player_online(&self, server_id: &str, steam: &str, online: bool) {
        let mut map = self.lock();
        if let Some(state) = map.get_mut(server_id) {
            if online {
                state.online.insert(steam.to_string());
            } else {
                state.online.remove(steam);
            }
        }
    }

    pub fn online_players(&self, server_id: &str) -> Vec<(String, String)> {
        let map = self.lock();
        let Some(state) = map.get(server_id) else {
            return Vec::new();
        };
        state
            .online
            .iter()
            .filter_map(|steam| {
                state
                    .roster
                    .get(steam)
                    .map(|name| (steam.clone(), name.clone()))
            })
            .collect()
    }

    pub fn online_count(&self, server_id: &str) -> i64 {
        let map = self.lock();
        map.get(server_id)
            .map(|s| s.online.len() as i64)
            .unwrap_or(0)
    }

    pub fn is_running(&self, server_id: &str) -> bool {
        let map = self.lock();
        map.get(server_id).map(|s| s.running).unwrap_or(false)
    }

    pub fn running_server_ids(&self) -> Vec<String> {
        let map = self.lock();
        map.iter()
            .filter(|(_, s)| s.running)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn activity(&self, server_id: &str) -> Option<MockActivity> {
        let mut map = self.lock();
        let state = map.get_mut(server_id)?;
        if !state.running {
            return None;
        }
        let mut rng = rand::rng();
        let online: Vec<(String, String)> = state
            .online
            .iter()
            .filter_map(|steam| state.roster.get(steam).map(|n| (steam.clone(), n.clone())))
            .collect();
        let offline: Vec<(String, String)> = state
            .roster
            .iter()
            .filter(|(steam, _)| !state.online.contains(*steam) && !state.banned.contains(*steam))
            .map(|(steam, name)| (steam.clone(), name.clone()))
            .collect();

        const CHAT: &[&str] = &[
            "found a sledgehammer in the hardware store, bless",
            "anyone got spare nails? roof collapsed again",
            "zeds are stacking up near the gas station",
            "who took the last can of dog food from the fridge",
            "server runs smooth today, nice",
            "heading to the mall, wish me luck",
            "the helicopter is back. do not go outside",
            "power's still on at the warehouse, charging batteries",
            "I barricaded the west bridge, use the dirt road",
            "is it safe to drink from the river yet?",
            "trading two water bottles for a working shotgun",
        ];
        const LOOT: &[&str] = &[
            "found a duffel bag in a wrecked car",
            "looted the Riverside hardware store",
            "found a generator magazine",
            "picked up a machete from a zombie",
            "searched the motel, mostly rotten food",
        ];
        const ZED: &[&str] = &[
            "a horde is wandering through the trailer park",
            "zombies broke a window at the school",
            "cleared 23 zeds near the bridge",
            "something is banging on the warehouse door",
            "migration noise reported near the farm",
        ];
        const WEATHER: &[&str] = &[
            "rain easing off, fog rolling in",
            "thunderstorm warning for the next hour",
            "temperature dropping, wear layers",
            "clear skies over Knox County",
        ];

        let roll = rng.random_range(0..100);
        if roll < 8 && !offline.is_empty() {
            let (steam, name) = offline[rng.random_range(0..offline.len())].clone();
            state.online.insert(steam.clone());
            let msg = format!("{name} connected (Steam: {steam})");
            return Some(MockActivity {
                level: "info".to_string(),
                message: msg,
            });
        }
        if roll < 14 && online.len() > 2 {
            let (steam, name) = online[rng.random_range(0..online.len())].clone();
            state.online.remove(&steam);
            let msg = format!("{name} disconnected");
            return Some(MockActivity {
                level: "info".to_string(),
                message: msg,
            });
        }
        if roll < 55 {
            if online.is_empty() {
                return Some(MockActivity {
                    level: "info".to_string(),
                    message: "Server idle, waiting for survivors".to_string(),
                });
            }
            let (_, name) = &online[rng.random_range(0..online.len())];
            return Some(MockActivity {
                level: "chat".to_string(),
                message: format!("{name}: {}", CHAT[rng.random_range(0..CHAT.len())]),
            });
        }
        if roll < 70 {
            if online.is_empty() {
                return Some(MockActivity {
                    level: "info".to_string(),
                    message: "World tick completed".to_string(),
                });
            }
            let (_, name) = &online[rng.random_range(0..online.len())];
            return Some(MockActivity {
                level: "info".to_string(),
                message: format!("{name}: {}", LOOT[rng.random_range(0..LOOT.len())]),
            });
        }
        if roll < 84 {
            return Some(MockActivity {
                level: "warn".to_string(),
                message: ZED[rng.random_range(0..ZED.len())].to_string(),
            });
        }
        if roll < 92 {
            return Some(MockActivity {
                level: "info".to_string(),
                message: WEATHER[rng.random_range(0..WEATHER.len())].to_string(),
            });
        }
        state.saves += 1;
        Some(MockActivity {
            level: "system".to_string(),
            message: "Autosave complete (chunks flushed)".to_string(),
        })
    }

    fn command(&self, server: &ServerRow, command: &str) -> Result<String, RuntimeError> {
        let mut map = self.lock();
        let state = map
            .entry(server.id.clone())
            .or_insert_with(|| MockState::new(&server.id));
        if !state.running {
            return Err(RuntimeError::Unavailable(
                "RCON is not available while the server is stopped".to_string(),
            ));
        }
        let trimmed = command.trim();
        let (verb, rest) = trimmed
            .split_once(' ')
            .map(|(a, b)| (a.to_ascii_lowercase(), b.trim()))
            .unwrap_or((trimmed.to_ascii_lowercase(), ""));
        let raw_arg = rest.trim();

        match verb.as_str() {
            "players" => {
                let mut out = format!("Players connected ({}):\n", state.online.len());
                let names: Vec<(String, String)> = state
                    .online
                    .iter()
                    .filter_map(|s| state.roster.get(s).map(|n| (s.clone(), n.clone())))
                    .collect();
                for (steam, name) in names {
                    out.push_str(&format!("- {name} ({steam})\n"));
                }
                Ok(out)
            }
            "save" => {
                state.saves += 1;
                Ok("World saved. Chunks flushed to disk.".to_string())
            }
            "quit" => {
                state.running = false;
                state.started_at = None;
                Ok("Server shutting down.".to_string())
            }
            "servermsg" | "say" => Ok(format!("Server message sent: {rest}")),
            "kickuser" => {
                let target = find_player(state, raw_arg);
                match target {
                    Some((steam, name)) => {
                        state.online.remove(&steam);
                        Ok(format!("Player {name} has been kicked."))
                    }
                    None => Ok(format!("Player \"{raw_arg}\" not found.")),
                }
            }
            "banuser" => {
                let target = find_player(state, raw_arg);
                match target {
                    Some((steam, name)) => {
                        state.online.remove(&steam);
                        state.banned.insert(steam.clone());
                        Ok(format!("Player {name} has been banned."))
                    }
                    None => Ok(format!("Player \"{raw_arg}\" not found.")),
                }
            }
            "unbanuser" => {
                let target = find_player(state, raw_arg);
                if let Some((steam, name)) = target {
                    state.banned.remove(&steam);
                    Ok(format!("Player {name} has been unbanned."))
                } else {
                    Ok(format!("Player \"{raw_arg}\" has been unbanned."))
                }
            }
            "setaccesslevel" => Ok("Access level updated.".to_string()),
            "adduser" => Ok(format!("User \"{raw_arg}\" added to the whitelist.")),
            "removeuser" => Ok(format!("User \"{raw_arg}\" removed from the whitelist.")),
            "reloadoptions" => Ok("Server options reloaded.".to_string()),
            "serverinfo" => Ok(format!(
                "Name: {}\nPort: {}\nMax players: {}\nVersion: {}",
                server.public_name, server.port, server.max_players, server.version
            )),
            "help" => Ok(
                "Commands: players, save, quit, servermsg, kickuser, banuser, unbanuser, \
                 setaccesslevel, adduser, removeuser, reloadoptions, serverinfo, help"
                    .to_string(),
            ),
            _ => Ok(format!(
                "Unknown command \"{trimmed}\". Type \"help\" for a list of commands."
            )),
        }
    }

    fn stats_for(&self, server: &ServerRow, disk_used: f64) -> StatsDto {
        let map = self.lock();
        let running = map.get(&server.id).is_some_and(|s| s.running);
        let (started, saves, players, cpu_base, mem_base) = match map.get(&server.id) {
            Some(state) => (
                state.started_at,
                state.saves,
                state.online.len() as i64,
                state.cpu_base,
                state.mem_base,
            ),
            None => (None, 0, 0, 5.0, 900.0),
        };
        drop(map);

        let uptime = started
            .map(|s| (Utc::now() - s).num_seconds().max(0))
            .unwrap_or(0);
        if !running {
            return StatsDto {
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
            };
        }
        let wobble = ((uptime as f64 / 17.0).sin() * 3.0) + ((uptime as f64 / 7.0).cos() * 1.5);
        let cpu = (cpu_base + wobble + (saves % 7) as f64 * 0.4).clamp(0.5, 92.0);
        let mem = (mem_base + (uptime as f64 / 60.0).min(600.0)).min(server.memory_mb as f64);
        StatsDto {
            cpu_percent: round2(cpu),
            memory_used_mb: round2(mem),
            memory_limit_mb: server.memory_mb as f64,
            disk_used_gb: round2(disk_used),
            disk_limit_gb: server.disk_gb as f64,
            uptime_sec: uptime,
            network_rx_mb: round2(uptime as f64 * 0.014 + saves as f64 * 0.6),
            network_tx_mb: round2(uptime as f64 * 0.006),
            players_online: players,
            sampled_at: now_iso(),
        }
    }
}

fn scan_mod_info_ids(root: &Path) -> Vec<String> {
    let mut stack = vec![root.to_path_buf()];
    let mut visited = 0usize;
    let mut ids = std::collections::BTreeSet::new();
    while let Some(dir) = stack.pop() {
        visited += 1;
        if visited > 5000 {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() && path.file_name().is_some_and(|name| name == "mod.info") {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    if let Some(id) = crate::mods::parse_mod_info_id(&content) {
                        ids.insert(id);
                    }
                }
            }
        }
    }
    ids.into_iter().collect()
}

fn find_player(state: &MockState, arg: &str) -> Option<(String, String)> {
    let arg = parse_player_arg(arg);
    if arg.is_empty() {
        return None;
    }
    let lower = arg.to_ascii_lowercase();
    state
        .online
        .iter()
        .find_map(|steam| {
            state.roster.get(steam).and_then(|name| {
                if steam == &arg || name.to_ascii_lowercase() == lower {
                    Some((steam.clone(), name.clone()))
                } else {
                    None
                }
            })
        })
        .or_else(|| {
            state
                .roster
                .iter()
                .find(|(steam, name)| steam.as_str() == arg || name.to_ascii_lowercase() == lower)
                .map(|(steam, name)| (steam.clone(), name.clone()))
        })
}

/// Extract the player name from `"Kayla Quinn" -r "reason"` or a bare name.
fn parse_player_arg(arg: &str) -> String {
    let arg = arg.trim();
    if let Some(rest) = arg.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
        return rest.to_string();
    }
    arg.split(" -").next().unwrap_or(arg).trim().to_string()
}

#[async_trait]
impl Runtime for MockRuntime {
    fn kind(&self) -> RuntimeKind {
        RuntimeKind::Mock
    }

    async fn ensure(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        if !valid_slug(&server.slug) {
            return Err(RuntimeError::Failed("invalid server slug".to_string()));
        }
        let world = self.world_dir(server);
        for dir in ["Server", "Saves", "db", "Logs"] {
            let path = world.join(dir);
            tokio::fs::create_dir_all(&path)
                .await
                .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        }
        let mut map = self.lock();
        let state = map
            .entry(server.id.clone())
            .or_insert_with(|| MockState::new(&server.id));
        if server.is_running() {
            state.running = true;
            state.started_at = server
                .last_started_at
                .as_deref()
                .and_then(parse_iso)
                .or(state.started_at)
                .or_else(|| Some(Utc::now()));
        }
        Ok(())
    }

    async fn start(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        self.ensure(server).await?;
        let mut map = self.lock();
        let state = map
            .entry(server.id.clone())
            .or_insert_with(|| MockState::new(&server.id));
        state.running = true;
        state.started_at = Some(Utc::now());
        Ok(())
    }

    async fn stop(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        let mut map = self.lock();
        if let Some(state) = map.get_mut(&server.id) {
            state.running = false;
            state.started_at = None;
        }
        Ok(())
    }

    async fn restart(&self, server: &ServerRow) -> Result<(), RuntimeError> {
        self.start(server).await
    }

    async fn remove(
        &self,
        server: &ServerRow,
        _force: bool,
        remove_data: bool,
    ) -> Result<(), RuntimeError> {
        self.lock().remove(&server.id);
        if remove_data {
            let dir = self.data_dir.join("servers").join(&server.slug);
            if dir.exists() {
                tokio::fs::remove_dir_all(&dir)
                    .await
                    .map_err(|e| RuntimeError::Failed(e.to_string()))?;
            }
        }
        Ok(())
    }

    async fn inspect(&self, server: &ServerRow) -> Result<RuntimeStatus, RuntimeError> {
        let map = self.lock();
        let (running, started) = map
            .get(&server.id)
            .map(|s| (s.running, s.started_at))
            .unwrap_or((false, None));
        let uptime = started
            .map(|s| (Utc::now() - s).num_seconds().max(0))
            .unwrap_or(0);
        Ok(RuntimeStatus {
            running,
            status: if running { "running" } else { "stopped" }.to_string(),
            started_at: started.map(crate::util::iso),
            uptime_sec: uptime,
        })
    }

    async fn stats(&self, server: &ServerRow) -> Result<StatsDto, RuntimeError> {
        let world = self.world_dir(server);
        let disk_used = tokio::task::spawn_blocking(move || dir_size_bytes(&world))
            .await
            .unwrap_or(0);
        Ok(self.stats_for(server, bytes_to_gb(disk_used)))
    }

    async fn rcon(&self, server: &ServerRow, command: &str) -> Result<String, RuntimeError> {
        // Small delay to look like a network round trip without slowing the UI.
        tokio::time::sleep(Duration::from_millis(8)).await;
        self.command(server, command)
    }

    async fn export_world(&self, server: &ServerRow) -> Result<PathBuf, RuntimeError> {
        let world = self.world_dir(server);
        if !world.is_dir() {
            tokio::fs::create_dir_all(&world)
                .await
                .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        }
        let dest = self
            .tmp_dir
            .join(format!("world-{}-{}.tar", server.slug, Uuid::new_v4()));
        let dest_clone = dest.clone();
        tokio::task::spawn_blocking(move || {
            archive::create_dir_tar(&world, "Zomboid", &dest_clone)
        })
        .await
        .map_err(|e| RuntimeError::Failed(e.to_string()))?
        .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        Ok(dest)
    }

    async fn import_world(&self, server: &ServerRow, tar_path: &Path) -> Result<(), RuntimeError> {
        let world = self.world_dir(server);
        let server_dir = self.data_dir.join("servers").join(&server.slug);
        let tar = tar_path.to_path_buf();
        tokio::task::spawn_blocking(move || {
            if world.exists() {
                std::fs::remove_dir_all(&world)?;
            }
            archive::extract_tar_safe(&tar, &server_dir, Some("Zomboid"))?;
            for dir in ["Server", "Saves", "db", "Logs"] {
                std::fs::create_dir_all(world.join(dir))?;
            }
            Ok::<(), archive::ArchiveError>(())
        })
        .await
        .map_err(|e| RuntimeError::Failed(e.to_string()))?
        .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        Ok(())
    }

    async fn resolve_mod_ids(
        &self,
        server: &ServerRow,
        workshop_ids: &[String],
    ) -> Result<HashMap<String, String>, RuntimeError> {
        let root = self
            .data_dir
            .join("servers")
            .join(&server.slug)
            .join("workshop")
            .join("content")
            .join("108600");
        let ids = workshop_ids.to_vec();
        tokio::task::spawn_blocking(move || {
            let mut found = HashMap::new();
            for id in ids {
                let dir = root.join(&id);
                if !dir.is_dir() {
                    continue;
                }
                let ids = scan_mod_info_ids(&dir);
                if !ids.is_empty() {
                    found.insert(id, ids.join(";"));
                }
            }
            Ok::<_, RuntimeError>(found)
        })
        .await
        .map_err(|e| RuntimeError::Failed(e.to_string()))?
    }

    async fn read_server_file(
        &self,
        server: &ServerRow,
        relative: &str,
    ) -> Result<Option<String>, RuntimeError> {
        let path = safe_join(&self.world_dir(server), relative)
            .ok_or_else(|| RuntimeError::Failed("invalid path".to_string()))?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => {
                if bytes.len() > 8 * 1024 * 1024 {
                    return Err(RuntimeError::Failed("file is too large".to_string()));
                }
                Ok(Some(String::from_utf8_lossy(&bytes).to_string()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(RuntimeError::Failed(e.to_string())),
        }
    }

    async fn write_server_file(
        &self,
        server: &ServerRow,
        relative: &str,
        content: &str,
    ) -> Result<(), RuntimeError> {
        let path = safe_join(&self.world_dir(server), relative)
            .ok_or_else(|| RuntimeError::Failed("invalid path".to_string()))?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        }
        let tmp = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
        tokio::fs::write(&tmp, content)
            .await
            .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        crate::config::set_perms(&tmp, 0o644).map_err(|e| RuntimeError::Failed(e.to_string()))?;
        tokio::fs::rename(&tmp, &path)
            .await
            .map_err(|e| RuntimeError::Failed(e.to_string()))?;
        Ok(())
    }

    async fn logs(
        &self,
        _server: &ServerRow,
        _follow: bool,
        _tail: usize,
    ) -> Result<BoxStream<'static, Result<String, RuntimeError>>, RuntimeError> {
        Err(RuntimeError::Unsupported(
            "mock logs are generated by the activity simulator".to_string(),
        ))
    }

    async fn diagnostics(&self) -> DockerDiagnostics {
        DockerDiagnostics {
            available: false,
            host: "mock".to_string(),
            server_version: None,
            is_dind: false,
            containers: 0,
            cpu_cores: None,
            memory_mb: None,
            error: None,
        }
    }
}
