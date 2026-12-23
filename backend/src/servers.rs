use std::time::Instant;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::config::RuntimeKind;
use crate::db;
use crate::error::AppError;
use crate::models::{
    ActionResponse, AutoBackupDto, AutoRestartDto, BackupRow, HealthCheckDto, HistoryResponse,
    MetricsDto, ResourcesDto, ServerDetailResponse, ServerDto, ServerRow, ServersResponse,
    StatsDto,
};
use crate::state::AppState;
use crate::util::{
    disk_usage, now_iso, random_password, sanitize_single_line, slugify, valid_server_name,
    valid_slug,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortsInput {
    pub port: Option<i64>,
    pub udp_port: Option<i64>,
    pub rcon_port: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesInput {
    pub cpu_cores: Option<f64>,
    pub memory_mb: Option<i64>,
    pub disk_gb: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoBackupInput {
    pub enabled: Option<bool>,
    pub interval_hours: Option<i64>,
    pub retention_days: Option<i64>,
    pub max_count: Option<i64>,
    pub compression: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoRestartInput {
    pub enabled: Option<bool>,
    pub daily_at: Option<String>,
    pub save_first: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateServerBody {
    pub name: String,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub image: Option<String>,
    pub server_name: Option<String>,
    pub public_name: Option<String>,
    pub ports: Option<PortsInput>,
    pub resources: Option<ResourcesInput>,
    pub auto_backup: Option<AutoBackupInput>,
    pub auto_restart: Option<AutoRestartInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateServerBody {
    pub name: Option<String>,
    pub description: Option<String>,
    pub resources: Option<ResourcesInput>,
    pub auto_backup: Option<AutoBackupInput>,
    pub auto_restart: Option<AutoRestartInput>,
    pub image: Option<String>,
    pub public_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionBody {
    pub action: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryQuery {
    pub range: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryQueryResponse {
    pub points: Vec<crate::models::HistoryPointDto>,
}

pub async fn list_servers(state: &AppState) -> Result<ServersResponse, AppError> {
    let rows = state.list_servers().await?;
    let items = state.server_dtos(&rows).await;
    Ok(ServersResponse { items })
}

pub async fn get_server(state: &AppState, id: &str) -> Result<ServerDetailResponse, AppError> {
    let row = state.server_by_id(id).await?;
    let stats = match state.runtime.stats(&row).await {
        Ok(stats) => stats,
        Err(crate::runtime::RuntimeError::Unavailable(message)) => {
            return Err(AppError::unavailable("RUNTIME_UNAVAILABLE", message));
        }
        Err(err) => {
            tracing::warn!(error = %err, server = %row.slug, "could not read runtime stats");
            StatsDto::empty(&row)
        }
    };
    let health = health_checks(state, &row).await;
    Ok(ServerDetailResponse {
        server: state.server_dto(&row).await,
        stats,
        health,
    })
}

pub async fn create_server(
    state: &AppState,
    body: CreateServerBody,
    actor: &str,
    ip: Option<&str>,
) -> Result<ServerDto, AppError> {
    let name = sanitize_single_line(&body.name, 80);
    if name.is_empty() {
        return Err(AppError::validation(
            "Server name is required",
            json!([{ "field": "name", "message": "Name is required" }]),
        ));
    }
    let description = body
        .description
        .as_deref()
        .map(|d| sanitize_single_line(d, 500))
        .unwrap_or_default();
    let slug = match body.slug.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(slug) => slug.trim().to_ascii_lowercase(),
        None => slugify(&name),
    };
    if !valid_slug(&slug) {
        return Err(AppError::validation(
            "Slug may only contain lowercase letters, numbers and dashes",
            json!([{ "field": "slug", "message": "Invalid slug" }]),
        ));
    }
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM servers WHERE slug = ?")
        .bind(&slug)
        .fetch_one(&state.db)
        .await?
        > 0
    {
        return Err(AppError::conflict(
            "SLUG_TAKEN",
            "A server with this slug already exists",
        ));
    }

    let server_name = body
        .server_name
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| slug.replace('-', "").chars().take(40).collect());
    if !valid_server_name(&server_name) {
        return Err(AppError::validation(
            "serverName must be 1-40 letters, numbers, dashes or underscores",
            json!([{ "field": "serverName", "message": "Invalid server name" }]),
        ));
    }
    let public_name = body
        .public_name
        .as_deref()
        .map(|p| sanitize_single_line(p, 120))
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| name.clone());
    let image = body
        .image
        .as_deref()
        .map(|i| i.trim().to_string())
        .unwrap_or_else(|| state.cfg.pz_image.clone());
    validate_image(&image)?;

    let defaults = db::settings_snapshot(&state.db).await?;
    let auto = AutoBackupDto {
        enabled: body
            .auto_backup
            .as_ref()
            .and_then(|a| a.enabled)
            .unwrap_or(true),
        interval_hours: body
            .auto_backup
            .as_ref()
            .and_then(|a| a.interval_hours)
            .unwrap_or(defaults.backup_defaults.interval_hours),
        retention_days: body
            .auto_backup
            .as_ref()
            .and_then(|a| a.retention_days)
            .unwrap_or(defaults.backup_defaults.retention_days),
        max_count: body
            .auto_backup
            .as_ref()
            .and_then(|a| a.max_count)
            .unwrap_or(defaults.backup_defaults.max_count),
        compression: body
            .auto_backup
            .as_ref()
            .and_then(|a| a.compression.clone())
            .unwrap_or(defaults.backup_defaults.compression),
    };
    validate_auto_backup(&auto)?;
    let restart = AutoRestartDto {
        enabled: body
            .auto_restart
            .as_ref()
            .and_then(|a| a.enabled)
            .unwrap_or(false),
        daily_at: body
            .auto_restart
            .as_ref()
            .and_then(|a| a.daily_at.clone())
            .unwrap_or_else(|| "04:30".to_string()),
        save_first: body
            .auto_restart
            .as_ref()
            .and_then(|a| a.save_first)
            .unwrap_or(true),
    };
    validate_auto_restart(&restart)?;

    let resources = validate_resources(ResourcesDto {
        cpu_cores: body
            .resources
            .as_ref()
            .and_then(|r| r.cpu_cores)
            .unwrap_or(2.0),
        memory_mb: body
            .resources
            .as_ref()
            .and_then(|r| r.memory_mb)
            .unwrap_or(4096),
        disk_gb: body
            .resources
            .as_ref()
            .and_then(|r| r.disk_gb)
            .unwrap_or(20),
    })?;

    let allocation_guard = state.allocation_lock.lock().await;
    let (port, udp_port, rcon_port) = allocate_ports(state, &body.ports).await?;

    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let container_name = format!("spiffo-pz-{slug}");
    if !crate::util::valid_container_slug(&slug) {
        return Err(AppError::bad_request(
            "INVALID_SLUG",
            "Invalid container name",
        ));
    }
    let rcon_password = random_password(20);
    let admin_password = random_password(20);

    sqlx::query(
        "INSERT INTO servers (\
         id,name,slug,description,runtime,container_name,image,status,health,\
         server_name,public_name,port,udp_port,rcon_port,rcon_password,admin_password,\
         max_players,map_name,version,pvp,password_protected,cpu_cores,memory_mb,disk_gb,\
         auto_backup_enabled,auto_backup_interval_hours,auto_backup_retention_days,\
         auto_backup_max_count,auto_backup_compression,auto_restart_enabled,\
         auto_restart_daily_at,auto_restart_save_first,restart_required,\
         created_at,updated_at) \
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(&id)
    .bind(&name)
    .bind(&slug)
    .bind(&description)
    .bind(state.cfg.runtime.as_str())
    .bind(&container_name)
    .bind(&image)
    .bind("stopped")
    .bind("unknown")
    .bind(&server_name)
    .bind(&public_name)
    .bind(port)
    .bind(udp_port)
    .bind(rcon_port)
    .bind(&rcon_password)
    .bind(&admin_password)
    .bind(16_i64)
    .bind("Riverside, KY")
    .bind("41.78.16")
    .bind(0_i64)
    .bind(0_i64)
    .bind(resources.cpu_cores)
    .bind(resources.memory_mb)
    .bind(resources.disk_gb)
    .bind(i64::from(auto.enabled))
    .bind(auto.interval_hours)
    .bind(auto.retention_days)
    .bind(auto.max_count)
    .bind(&auto.compression)
    .bind(i64::from(restart.enabled))
    .bind(&restart.daily_at)
    .bind(i64::from(restart.save_first))
    .bind(0_i64)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|err| {
        if err
            .to_string()
            .contains("UNIQUE constraint failed: servers.")
        {
            AppError::conflict("PORT_IN_USE", "A selected port is already allocated")
        } else {
            AppError::from(err)
        }
    })?;
    drop(allocation_guard);

    let row = state.server_by_id(&id).await?;
    let provision = async {
        state.runtime.ensure(&row).await?;
        crate::config_service::write_defaults(state.runtime.as_ref(), &row, &state.cfg.data_dir)
            .await?;
        Ok::<(), AppError>(())
    }
    .await;
    if let Err(err) = provision {
        let _ = state.runtime.remove(&row, true, true).await;
        let _ = sqlx::query("DELETE FROM servers WHERE id = ?")
            .bind(&id)
            .execute(&state.db)
            .await;
        state
            .audit(
                actor,
                "server.create",
                &name,
                "failure",
                Some(&err.message),
                ip,
            )
            .await;
        return Err(err);
    }

    state
        .audit(actor, "server.create", &name, "success", Some(&slug), ip)
        .await;
    state.logs.push(
        &id,
        "system",
        "panel",
        &format!("Server {name} created by {actor}"),
    );
    state.emit_server(&row).await;
    Ok(state.server_dto(&row).await)
}

pub async fn update_server(
    state: &AppState,
    id: &str,
    body: UpdateServerBody,
    actor: &str,
    ip: Option<&str>,
) -> Result<ServerDto, AppError> {
    let mut row = state.server_by_id(id).await?;
    let mut restart_needed = row.restart_required != 0;
    let mut identity_changed = false;
    if let Some(name) = body.name.as_deref() {
        let name = sanitize_single_line(name, 80);
        if name.is_empty() {
            return Err(AppError::bad_request(
                "INVALID_NAME",
                "Name cannot be empty",
            ));
        }
        row.name = name;
    }
    if let Some(description) = body.description.as_deref() {
        let description = sanitize_single_line(description, 500);
        if description != row.description {
            row.description = description;
            identity_changed = true;
            if row.is_running() {
                restart_needed = true;
            }
        }
    }
    if let Some(resources) = &body.resources {
        let next = ResourcesDto {
            cpu_cores: resources.cpu_cores.unwrap_or(row.cpu_cores),
            memory_mb: resources.memory_mb.unwrap_or(row.memory_mb),
            disk_gb: resources.disk_gb.unwrap_or(row.disk_gb),
        };
        let validated = validate_resources(next)?;
        if validated.cpu_cores != row.cpu_cores
            || validated.memory_mb != row.memory_mb
            || validated.disk_gb != row.disk_gb
        {
            if row.is_running() {
                restart_needed = true;
            }
            row.cpu_cores = validated.cpu_cores;
            row.memory_mb = validated.memory_mb;
            row.disk_gb = validated.disk_gb;
        }
    }
    if let Some(auto) = &body.auto_backup {
        if let Some(enabled) = auto.enabled {
            row.auto_backup_enabled = i64::from(enabled);
        }
        if let Some(interval) = auto.interval_hours {
            row.auto_backup_interval_hours = interval;
        }
        if let Some(days) = auto.retention_days {
            row.auto_backup_retention_days = days;
        }
        if let Some(max) = auto.max_count {
            row.auto_backup_max_count = max;
        }
        if let Some(compression) = &auto.compression {
            row.auto_backup_compression = compression.clone();
        }
        validate_auto_backup(&row.auto_backup())?;
    }
    if let Some(auto) = &body.auto_restart {
        if let Some(enabled) = auto.enabled {
            row.auto_restart_enabled = i64::from(enabled);
        }
        if let Some(daily) = &auto.daily_at {
            row.auto_restart_daily_at = daily.clone();
        }
        if let Some(save_first) = auto.save_first {
            row.auto_restart_save_first = i64::from(save_first);
        }
        validate_auto_restart(&row.auto_restart())?;
    }
    if let Some(image) = body.image.as_deref() {
        validate_image(image)?;
        if image != row.image {
            row.image = image.trim().to_string();
            if row.is_running() {
                restart_needed = true;
            }
        }
    }
    if let Some(public_name) = body.public_name.as_deref() {
        let public_name = sanitize_single_line(public_name, 120);
        if public_name.is_empty() {
            return Err(AppError::bad_request(
                "INVALID_PUBLIC_NAME",
                "Public name cannot be empty",
            ));
        }
        if public_name != row.public_name {
            row.public_name = public_name;
            identity_changed = true;
            if row.is_running() {
                restart_needed = true;
            }
        }
    }

    let now = now_iso();
    sqlx::query(
        "UPDATE servers SET name=?, description=?, image=?, public_name=?, cpu_cores=?, \
         memory_mb=?, disk_gb=?, auto_backup_enabled=?, auto_backup_interval_hours=?, \
         auto_backup_retention_days=?, auto_backup_max_count=?, auto_backup_compression=?, \
         auto_restart_enabled=?, auto_restart_daily_at=?, auto_restart_save_first=?, \
         public_listing=?, restart_required=?, updated_at=? WHERE id=?",
    )
    .bind(&row.name)
    .bind(&row.description)
    .bind(&row.image)
    .bind(&row.public_name)
    .bind(row.cpu_cores)
    .bind(row.memory_mb)
    .bind(row.disk_gb)
    .bind(row.auto_backup_enabled)
    .bind(row.auto_backup_interval_hours)
    .bind(row.auto_backup_retention_days)
    .bind(row.auto_backup_max_count)
    .bind(&row.auto_backup_compression)
    .bind(row.auto_restart_enabled)
    .bind(&row.auto_restart_daily_at)
    .bind(row.auto_restart_save_first)
    .bind(row.public_listing)
    .bind(i64::from(restart_needed))
    .bind(&now)
    .bind(&row.id)
    .execute(&state.db)
    .await?;
    row.updated_at = now.clone();
    row.restart_required = i64::from(restart_needed);

    if identity_changed {
        if let Err(err) = sync_public_name(state, &row).await {
            tracing::warn!(error = %err, "could not update PublicName in INI");
        }
    }

    state
        .audit(
            actor,
            "server.update",
            &row.name,
            "success",
            Some(&format!("server={}", row.id)),
            ip,
        )
        .await;
    state.emit_server(&row).await;
    Ok(state.server_dto(&row).await)
}

async fn sync_public_name(state: &AppState, row: &ServerRow) -> Result<(), AppError> {
    let store =
        crate::config_service::ConfigStore::new(state.runtime.as_ref(), row, &state.cfg.data_dir);
    let mut doc = store.load_ini().await?;
    let mut changed = false;
    if doc.get("PublicName").is_some() {
        doc.set("PublicName", &row.public_name);
        changed = true;
    }
    if doc.get("PublicDescription").is_some() {
        doc.set("PublicDescription", &row.description);
        changed = true;
    }
    if changed {
        state
            .runtime
            .write_server_file(row, &store.ini_rel(), &doc.raw())
            .await?;
    }
    Ok(())
}

pub async fn delete_server(
    state: &AppState,
    id: &str,
    force: bool,
    actor: &str,
    ip: Option<&str>,
) -> Result<(), AppError> {
    let row = state.server_by_id(id).await?;
    let _guard = state.operations.try_acquire(&row.id, "server.delete")?;
    let runtime_running = match state.runtime.inspect(&row).await {
        Ok(status) => status.running,
        Err(crate::runtime::RuntimeError::NotFound(_)) => false,
        Err(_) => row.is_running(),
    };
    let running = runtime_running || row.is_running();
    if running && !force {
        return Err(AppError::conflict(
            "SERVER_RUNNING",
            "Stop the server before deleting it, or use ?force=true",
        ));
    }
    if running {
        let _ = stop_server_internal(state, &row, row.is_running() || runtime_running).await;
    }
    state.cancel_log_task(&row.id);
    state.log_backfill.forget(&row.id);

    // Container/volumes first: if this fails, backups and panel records stay
    // intact so the operator can retry instead of losing recovery data.
    state.runtime.remove(&row, force, true).await.map_err(|e| {
        tracing::warn!(error = %e, "runtime remove failed during server delete");
        AppError::from(e)
    })?;

    let backups = sqlx::query_as::<_, BackupRow>("SELECT * FROM backups WHERE server_id = ?")
        .bind(&row.id)
        .fetch_all(&state.db)
        .await?;
    for backup in backups {
        if let Some(name) = crate::util::safe_filename(&backup.file_name) {
            let path = state.cfg.backups_dir().join(name);
            let _ = tokio::fs::remove_file(path).await;
        }
    }

    sqlx::query("DELETE FROM servers WHERE id = ?")
        .bind(&row.id)
        .execute(&state.db)
        .await?;
    state.logs.forget(&row.id);
    state.metrics.remove(&row.id);

    state
        .audit(
            actor,
            "server.delete",
            &row.name,
            "success",
            Some(&route_name(&row)),
            ip,
        )
        .await;
    state.emit(
        "server.updated",
        json!({ "id": row.id, "deleted": true, "slug": row.slug }),
    );
    Ok(())
}

fn route_name(row: &ServerRow) -> String {
    format!("slug={} id={}", row.slug, row.id)
}

pub async fn action(
    state: &AppState,
    id: &str,
    action: &str,
    actor: &str,
    ip: Option<&str>,
) -> Result<ActionResponse, AppError> {
    action_internal(state, id, action, actor, ip, true).await
}

pub async fn automated_restart(
    state: &AppState,
    id: &str,
    save_first: bool,
    actor: &str,
) -> Result<ActionResponse, AppError> {
    action_internal(state, id, "restart", actor, None, save_first).await
}

async fn action_internal(
    state: &AppState,
    id: &str,
    action: &str,
    actor: &str,
    ip: Option<&str>,
    save_first: bool,
) -> Result<ActionResponse, AppError> {
    let row = state.server_by_id(id).await?;
    let action = action.trim().to_ascii_lowercase();
    let lock_kind = match action.as_str() {
        "start" => Some("server.start"),
        "stop" | "quit" => Some("server.stop"),
        "restart" => Some("server.restart"),
        _ => None,
    };
    let _guard = match lock_kind {
        Some(kind) => Some(state.operations.try_acquire(&row.id, kind)?),
        None => None,
    };
    let result: Result<(String, ServerRow), AppError> = match action.as_str() {
        "start" => start_server(state, &row)
            .await
            .map(|r| ("Server started".to_string(), r)),
        "stop" => stop_server(state, &row)
            .await
            .map(|r| ("Server stopped".to_string(), r)),
        "restart" => restart_server(state, &row, save_first)
            .await
            .map(|r| ("Server restarted".to_string(), r)),
        "save" => save_world(state, &row)
            .await
            .map(|message| (message, row.clone())),
        "quit" => quit_server(state, &row)
            .await
            .map(|r| ("Server saved and shut down".to_string(), r)),
        other => {
            return Err(AppError::bad_request(
                "INVALID_ACTION",
                format!("Unknown action '{other}'. Use start, stop, restart, save or quit."),
            ))
        }
    };
    match result {
        Ok((message, updated)) => {
            state
                .audit(
                    actor,
                    &format!("server.{action}"),
                    &row.name,
                    "success",
                    Some(&route_name(&row)),
                    ip,
                )
                .await;
            state
                .logs
                .push(&row.id, "system", "panel", &format!("{message} ({actor})"));
            Ok(ActionResponse {
                ok: true,
                message,
                server: state.server_dto(&updated).await,
            })
        }
        Err(err) => {
            state
                .audit(
                    actor,
                    &format!("server.{action}"),
                    &row.name,
                    "failure",
                    Some(&err.message),
                    ip,
                )
                .await;
            Err(err)
        }
    }
}

async fn start_server(state: &AppState, row: &ServerRow) -> Result<ServerRow, AppError> {
    let current = state.server_by_id(&row.id).await?;
    if current.status == "running" {
        // DB status can be stale after an external stop/crash. Only treat the
        // start as a no-op after the runtime confirms it is really running.
        match state.runtime.inspect(&current).await {
            Ok(status) if status.running => return Ok(current),
            _ => {}
        }
    }
    state
        .set_server_status(&row.id, "starting", Some("unknown"), None)
        .await?;
    state
        .logs
        .push(&row.id, "system", "panel", "Starting server...");
    if let Err(err) = state.runtime.start(row).await {
        let failed = state
            .set_server_status(&row.id, "error", Some("unhealthy"), None)
            .await?;
        state.alert(
            "critical",
            "Server failed to start",
            &format!("{}: {}", row.name, err),
            Some(&row.id),
        );
        let _ = failed;
        return Err(err.into());
    }
    let now = now_iso();
    let updated = state
        .set_server_status(&row.id, "running", Some("healthy"), Some(&now))
        .await?;
    state.set_restart_required(&row.id, false).await?;
    state.logs.push(
        &row.id,
        "system",
        "panel",
        "Server started; RCON and world save pipeline available",
    );
    spawn_docker_logs(state, &updated);
    Ok(updated)
}

async fn stop_server(state: &AppState, row: &ServerRow) -> Result<ServerRow, AppError> {
    if row.status == "stopped" {
        match state.runtime.inspect(row).await {
            Ok(status) if status.running => return stop_server_internal(state, row, false).await,
            _ => return Ok(row.clone()),
        }
    }
    stop_server_internal(state, row, false).await
}

async fn stop_server_internal(
    state: &AppState,
    row: &ServerRow,
    force: bool,
) -> Result<ServerRow, AppError> {
    state
        .set_server_status(&row.id, "stopping", None, None)
        .await?;
    state
        .logs
        .push(&row.id, "system", "panel", "Stopping server...");
    if !force {
        save_and_quit(state, row, true).await;
    }
    state.cancel_log_task(&row.id);
    let stopped = match state.runtime.stop(row).await {
        Ok(()) => {
            state
                .set_server_status(&row.id, "stopped", Some("unknown"), None)
                .await?
        }
        Err(err) => {
            if force {
                tracing::warn!(error = %err, "force stop failed");
                state
                    .set_server_status(&row.id, "stopped", Some("unknown"), None)
                    .await?
            } else {
                state
                    .set_server_status(&row.id, "error", Some("unhealthy"), None)
                    .await?;
                return Err(err.into());
            }
        }
    };
    state
        .logs
        .push(&row.id, "system", "panel", "Server stopped");
    Ok(stopped)
}

async fn save_and_quit(state: &AppState, row: &ServerRow, wait: bool) {
    match state.runtime.rcon(row, "save").await {
        Ok(output) => {
            let text = output.trim();
            state.logs.push(
                &row.id,
                "system",
                "rcon",
                if text.is_empty() { "World saved" } else { text },
            );
        }
        Err(err) => {
            tracing::warn!(error = %err, slug = %row.slug, "save before stop failed");
            state.logs.push(
                &row.id,
                "warn",
                "panel",
                &format!("Save before stop failed: {err}"),
            );
            state.alert(
                "warning",
                "Save before stop failed",
                &format!("{}: {err}", row.name),
                Some(&row.id),
            );
        }
    }
    if wait {
        let delay = if state.cfg.runtime == RuntimeKind::Docker {
            2
        } else {
            0
        };
        if delay > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
        }
    }
    match state.runtime.rcon(row, "quit").await {
        Ok(output) => {
            state.logs.push(&row.id, "system", "rcon", output.trim());
        }
        Err(err) => {
            tracing::warn!(error = %err, slug = %row.slug, "quit over RCON failed");
        }
    }
    if state.cfg.runtime == RuntimeKind::Docker {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

async fn quit_only(state: &AppState, row: &ServerRow) {
    match state.runtime.rcon(row, "quit").await {
        Ok(output) => {
            state.logs.push(&row.id, "system", "rcon", output.trim());
        }
        Err(err) => {
            tracing::warn!(error = %err, slug = %row.slug, "quit over RCON failed");
        }
    }
    if state.cfg.runtime == RuntimeKind::Docker {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

async fn restart_server(
    state: &AppState,
    row: &ServerRow,
    save_first: bool,
) -> Result<ServerRow, AppError> {
    state
        .set_server_status(&row.id, "restarting", None, None)
        .await?;
    state
        .logs
        .push(&row.id, "system", "panel", "Restarting server...");
    if row.is_running() {
        if save_first {
            save_and_quit(state, row, true).await;
        } else {
            quit_only(state, row).await;
        }
        state.cancel_log_task(&row.id);
        if let Err(err) = state.runtime.stop(row).await {
            tracing::warn!(error = %err, "stop during restart failed; continuing with restart");
        }
    }
    if let Err(err) = state.runtime.start(row).await {
        state
            .set_server_status(&row.id, "error", Some("unhealthy"), None)
            .await?;
        state.alert(
            "critical",
            "Server failed to restart",
            &format!("{}: {}", row.name, err),
            Some(&row.id),
        );
        return Err(err.into());
    }
    let now = now_iso();
    let updated = state
        .set_server_status(&row.id, "running", Some("healthy"), Some(&now))
        .await?;
    state.set_restart_required(&row.id, false).await?;
    state
        .logs
        .push(&row.id, "system", "panel", "Server restarted");
    spawn_docker_logs(state, &updated);
    Ok(updated)
}

async fn save_world(state: &AppState, row: &ServerRow) -> Result<String, AppError> {
    if !row.is_running() {
        return Err(AppError::conflict(
            "SERVER_STOPPED",
            "Server must be running to save the world",
        ));
    }
    let output = state.runtime.rcon(row, "save").await?;
    state.logs.push(&row.id, "system", "rcon", output.trim());
    Ok(if output.trim().is_empty() {
        "World saved".to_string()
    } else {
        output.trim().to_string()
    })
}

async fn quit_server(state: &AppState, row: &ServerRow) -> Result<ServerRow, AppError> {
    if !row.is_running() {
        return Err(AppError::conflict(
            "SERVER_STOPPED",
            "Server is not running",
        ));
    }
    save_and_quit(state, row, true).await;
    state.cancel_log_task(&row.id);
    if let Err(err) = state.runtime.stop(row).await {
        tracing::warn!(error = %err, "container stop after quit failed");
    }
    state
        .set_server_status(&row.id, "stopped", Some("unknown"), None)
        .await
}

pub(crate) fn start_docker_log_follower(state: &AppState, row: &ServerRow) {
    spawn_docker_logs(state, row)
}

/// Never persist server credentials in the panel log buffer, even if a
/// container image prints argv or configuration to stdout.
fn redact_log_secrets(line: &str, server: &ServerRow) -> String {
    let mut out = line.to_string();
    for secret in [&server.admin_password, &server.rcon_password] {
        if !secret.is_empty() {
            out = out.replace(secret, "***");
        }
    }
    out
}

fn spawn_docker_logs(state: &AppState, row: &ServerRow) {
    if state.cfg.runtime != RuntimeKind::Docker {
        return;
    }
    let runtime = state.runtime.clone();
    let logs = state.logs.clone();
    let tasks = state.log_tasks.clone();
    let backfill = state.log_backfill.clone();
    let row_clone = row.clone();
    let token = tokio_util::sync::CancellationToken::new();
    // Backfill exactly once per process, on the first successful follower.
    // Reconnects must not replay the last 200 lines already buffered.
    let claimed_backfill = backfill.claim(&row.id);
    let tail = if claimed_backfill { 200 } else { 0 };
    let task_id = state.register_log_task(&row.id, token.clone());
    tokio::spawn(async move {
        let stream = match runtime.logs(&row_clone, true, tail).await {
            Ok(stream) => stream,
            Err(err) => {
                tracing::debug!(error = %err, "docker log follower could not start");
                if claimed_backfill {
                    backfill.release(&row_clone.id);
                }
                if let Ok(mut map) = tasks.lock() {
                    if map
                        .get(&row_clone.id)
                        .is_some_and(|task| task.id == task_id)
                    {
                        map.remove(&row_clone.id);
                    }
                }
                return;
            }
        };
        let server_id = row_clone.id.clone();
        futures::pin_mut!(stream);
        loop {
            tokio::select! {
                _ = token.cancelled() => break,
                item = futures::StreamExt::next(&mut stream) => {
                    match item {
                        Some(Ok(line)) => {
                            let line = redact_log_secrets(&line, &row_clone);
                            logs.push_text(&server_id, "server", &line);
                        }
                        Some(Err(err)) => {
                            tracing::warn!(error = %err, "docker log stream ended");
                            break;
                        }
                        None => break,
                    }
                }
            }
        }
        if let Ok(mut map) = tasks.lock() {
            if map.get(&server_id).is_some_and(|task| task.id == task_id) {
                map.remove(&server_id);
            }
        }
    });
}

pub async fn metrics(state: &AppState, id: &str) -> Result<MetricsDto, AppError> {
    let row = state.server_by_id(id).await?;
    let stats = state
        .runtime
        .stats(&row)
        .await
        .unwrap_or_else(|_| StatsDto::empty(&row));
    state.metrics.record(&row.id, &stats);
    Ok(MetricsDto {
        stats,
        history: state.metrics.recent(&row.id, 500),
    })
}

pub async fn history(
    state: &AppState,
    id: &str,
    range: Option<&str>,
) -> Result<HistoryResponse, AppError> {
    let row = state.server_by_id(id).await?;
    let range = match range.unwrap_or("1h") {
        "1h" => "1h",
        "24h" => "24h",
        other => {
            return Err(AppError::bad_request(
                "INVALID_RANGE",
                format!("range must be 1h or 24h, got '{other}'"),
            ))
        }
    };
    Ok(HistoryResponse {
        points: state.metrics.history(&row.id, range),
    })
}

pub async fn health_checks(state: &AppState, row: &ServerRow) -> Vec<HealthCheckDto> {
    let mut checks = Vec::new();

    let start = Instant::now();
    let inspect = state.runtime.inspect(row).await;
    let latency = start.elapsed().as_millis() as i64;
    match inspect {
        Ok(status) if status.running => checks.push(HealthCheckDto {
            key: "container".to_string(),
            label: "Container".to_string(),
            status: "pass".to_string(),
            message: format!("Running ({})", human_uptime(status.uptime_sec)),
            latency_ms: Some(latency),
        }),
        Ok(_) => checks.push(HealthCheckDto {
            key: "container".to_string(),
            label: "Container".to_string(),
            status: "warn".to_string(),
            message: "Container is stopped".to_string(),
            latency_ms: Some(latency),
        }),
        Err(err) => checks.push(HealthCheckDto {
            key: "container".to_string(),
            label: "Container".to_string(),
            status: "fail".to_string(),
            message: err.to_string(),
            latency_ms: Some(latency),
        }),
    }

    if row.is_running() {
        let start = Instant::now();
        let rcon = tokio::time::timeout(
            std::time::Duration::from_secs(4),
            state.runtime.rcon(row, "players"),
        )
        .await;
        let latency = start.elapsed().as_millis() as i64;
        match rcon {
            Ok(Ok(_)) => checks.push(HealthCheckDto {
                key: "rcon".to_string(),
                label: "RCON".to_string(),
                status: "pass".to_string(),
                message: "Authenticated and responsive".to_string(),
                latency_ms: Some(latency),
            }),
            Ok(Err(err)) => checks.push(HealthCheckDto {
                key: "rcon".to_string(),
                label: "RCON".to_string(),
                status: "fail".to_string(),
                message: err.to_string(),
                latency_ms: Some(latency),
            }),
            Err(_) => checks.push(HealthCheckDto {
                key: "rcon".to_string(),
                label: "RCON".to_string(),
                status: "fail".to_string(),
                message: "RCON timed out".to_string(),
                latency_ms: Some(latency),
            }),
        }
        checks.push(HealthCheckDto {
            key: "save".to_string(),
            label: "World save".to_string(),
            status: "pass".to_string(),
            message: "Save pipeline ready (save-before-stop enforced)".to_string(),
            latency_ms: None,
        });
    } else {
        checks.push(HealthCheckDto {
            key: "rcon".to_string(),
            label: "RCON".to_string(),
            status: "unknown".to_string(),
            message: "Server is stopped".to_string(),
            latency_ms: None,
        });
        checks.push(HealthCheckDto {
            key: "save".to_string(),
            label: "World save".to_string(),
            status: "unknown".to_string(),
            message: "Server is stopped".to_string(),
            latency_ms: None,
        });
    }

    let (_total, free) = disk_usage(&state.cfg.data_dir);
    let free_gb = free as f64 / 1e9_f64;
    checks.push(HealthCheckDto {
        key: "disk".to_string(),
        label: "Disk".to_string(),
        status: if free < 1024 * 1024 * 1024 {
            "fail"
        } else if free < 5 * 1024 * 1024 * 1024 {
            "warn"
        } else {
            "pass"
        }
        .to_string(),
        message: format!("{:.1} GB free on panel volume", free_gb),
        latency_ms: None,
    });

    let last_backup = sqlx::query_as::<_, BackupRow>(
        "SELECT * FROM backups WHERE server_id = ? AND status = 'completed' \
         ORDER BY completed_at DESC LIMIT 1",
    )
    .bind(&row.id)
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten();
    match &last_backup {
        Some(backup) => {
            let old = backup
                .completed_at
                .as_deref()
                .and_then(crate::util::parse_iso)
                .map(|ts| (Utc::now() - ts).num_hours())
                .unwrap_or(0);
            let interval = row.auto_backup_interval_hours.max(1);
            checks.push(HealthCheckDto {
                key: "backups".to_string(),
                label: "Backups".to_string(),
                status: if old > interval * 2 { "warn" } else { "pass" }.to_string(),
                message: format!("Last backup {}", human_uptime(old * 3600)),
                latency_ms: None,
            });
        }
        None => checks.push(HealthCheckDto {
            key: "backups".to_string(),
            label: "Backups".to_string(),
            status: "warn".to_string(),
            message: "No completed backups yet".to_string(),
            latency_ms: None,
        }),
    }

    if state.steam_configured().await {
        checks.push(HealthCheckDto {
            key: "steam".to_string(),
            label: "Steam Workshop".to_string(),
            status: "pass".to_string(),
            message: "Steam API key configured".to_string(),
            latency_ms: None,
        });
    } else {
        checks.push(HealthCheckDto {
            key: "steam".to_string(),
            label: "Steam Workshop".to_string(),
            status: "warn".to_string(),
            message: "No Steam API key; workshop search is disabled".to_string(),
            latency_ms: None,
        });
    }
    checks
}

fn human_uptime(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m", seconds / 60)
    } else if seconds < 86400 {
        format!("{}h {}m", seconds / 3600, (seconds % 3600) / 60)
    } else {
        format!("{}d {}h", seconds / 86400, (seconds % 86400) / 3600)
    }
}

/// Reflect editable INI fields back into the server summary so the UI and the
/// Docker container environment stay authoritative and consistent.
pub async fn sync_config_summary(
    state: &AppState,
    server_id: &str,
    values: &Map<String, Value>,
) -> Result<Vec<String>, AppError> {
    let _allocation_guard = state.allocation_lock.lock().await;
    let mut server = state.server_by_id(server_id).await?;
    let mut warnings = Vec::new();
    let before = (
        server.public_name.clone(),
        server.description.clone(),
        server.max_players,
        server.pvp,
        server.map_name.clone(),
        server.password_protected,
        server.public_listing,
        server.rcon_password.clone(),
        server.port,
        server.udp_port,
        server.rcon_port,
    );

    if let Some(name) = values.get("PublicName").and_then(value_string) {
        let name = sanitize_single_line(&name, 120);
        if !name.is_empty() {
            server.public_name = name;
        }
    }
    if let Some(description) = values.get("PublicDescription").and_then(value_string) {
        server.description = sanitize_single_line(&description, 500);
    }
    if let Some(public) = values.get("Public").and_then(value_bool) {
        server.public_listing = i64::from(public);
    }
    if let Some(max) = values.get("MaxPlayers").and_then(value_i64) {
        if (1..=100).contains(&max) {
            server.max_players = max;
        } else {
            warnings.push(
                "MaxPlayers outside 1-100 was not applied to the server summary.".to_string(),
            );
        }
    }
    if let Some(pvp) = values.get("PVP").and_then(value_bool) {
        server.pvp = i64::from(pvp);
    }
    if let Some(map) = values.get("Map").and_then(value_string) {
        let map = sanitize_single_line(&map, 120);
        if !map.is_empty() {
            server.map_name = map;
        }
    }
    server.password_protected = values
        .get("Password")
        .and_then(value_string)
        .is_some_and(|password| !password.is_empty()) as i64;
    if let Some(password) = values.get("RCONPassword").and_then(value_string) {
        if !password.is_empty() && password != server.rcon_password {
            server.rcon_password = password.chars().take(64).collect();
            if server.is_running() {
                warnings.push(
                    "RCONPassword changed. Restart the server so the container and panel use the new password; RCON actions may fail until then."
                        .to_string(),
                );
            }
        }
    }

    let config_ports = (
        values
            .get("DefaultPort")
            .or_else(|| values.get("Port"))
            .and_then(value_i64),
        values.get("UDPPort").and_then(value_i64),
        values.get("RCONPort").and_then(value_i64),
    );
    if server.runtime == "docker" {
        let expected = (16261, 16262, 27015);
        if config_ports.0 != Some(expected.0)
            || config_ports.1 != Some(expected.1)
            || config_ports.2 != Some(expected.2)
        {
            warnings.push(
                "Container ports are managed by the panel mapping; change them in Server settings, not the INI."
                    .to_string(),
            );
        }
        let steam_ports_ok = values
            .get("SteamPort1")
            .and_then(value_i64)
            .is_none_or(|port| port == 8766)
            && values
                .get("SteamPort2")
                .and_then(value_i64)
                .is_none_or(|port| port == 8767);
        if !steam_ports_ok {
            warnings.push(
                "Steam query ports are managed by the container and cannot be changed in the INI."
                    .to_string(),
            );
        }
    } else if let (Some(port), Some(udp), Some(rcon)) = config_ports {
        let valid = [port, udp, rcon].iter().all(|p| (1024..=65535).contains(p));
        let used: Vec<(i64, i64, i64)> =
            sqlx::query_as("SELECT port, udp_port, rcon_port FROM servers WHERE id != ?")
                .bind(&server.id)
                .fetch_all(&state.db)
                .await?;
        let mut taken = std::collections::HashSet::new();
        for (p, u, r) in used {
            taken.insert(p);
            taken.insert(u);
            taken.insert(r);
        }
        let conflict = port == udp
            || port == rcon
            || udp == rcon
            || taken.contains(&port)
            || taken.contains(&udp)
            || taken.contains(&rcon);
        if valid && !conflict {
            server.port = port;
            server.udp_port = udp;
            server.rcon_port = rcon;
        } else {
            warnings.push("Port changes were not applied: invalid or already in use.".to_string());
        }
    }

    let after = (
        server.public_name.clone(),
        server.description.clone(),
        server.max_players,
        server.pvp,
        server.map_name.clone(),
        server.password_protected,
        server.public_listing,
        server.rcon_password.clone(),
        server.port,
        server.udp_port,
        server.rcon_port,
    );
    if before != after {
        sqlx::query(
            "UPDATE servers SET public_name = ?, description = ?, max_players = ?, pvp = ?, \
             map_name = ?, password_protected = ?, public_listing = ?, rcon_password = ?, \
             port = ?, udp_port = ?, rcon_port = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&server.public_name)
        .bind(&server.description)
        .bind(server.max_players)
        .bind(server.pvp)
        .bind(&server.map_name)
        .bind(server.password_protected)
        .bind(server.public_listing)
        .bind(&server.rcon_password)
        .bind(server.port)
        .bind(server.udp_port)
        .bind(server.rcon_port)
        .bind(now_iso())
        .bind(&server.id)
        .execute(&state.db)
        .await?;
        state
            .emit_server(&state.server_by_id(&server.id).await?)
            .await;
    }
    if let Some(mods) = values.get("Mods").and_then(value_string) {
        sync_mod_enabled_flags(state, &server.id, &mods).await?;
    }
    Ok(warnings)
}

/// Keep `mods.enabled` consistent with a `Mods=` line saved through the
/// config API or raw INI editor, so later mod operations do not resurrect a
/// disabled mod.
fn normalize_mod_token(token: &str) -> &str {
    let token = token.trim();
    token.strip_prefix('\\').unwrap_or(token).trim()
}

/// True when a `Mods=` value references this mod, handling multi-ID rows
/// (`ID1;ID2`) and Build 42 leading backslashes (`\\ModID`).
fn mod_is_active_in_ini(mods_value: &str, mod_id: &str, workshop_id: &str) -> bool {
    let active: std::collections::HashSet<&str> = mods_value
        .split(';')
        .map(normalize_mod_token)
        .filter(|id| !id.is_empty())
        .collect();
    if active.contains(normalize_mod_token(workshop_id)) {
        return true;
    }
    mod_id
        .split(';')
        .map(normalize_mod_token)
        .any(|id| !id.is_empty() && active.contains(id))
}

async fn sync_mod_enabled_flags(
    state: &AppState,
    server_id: &str,
    mods_value: &str,
) -> Result<(), AppError> {
    for row in state.mods(server_id).await? {
        let is_active = mod_is_active_in_ini(mods_value, &row.mod_id, &row.workshop_id);
        let wanted = i64::from(is_active);
        if row.enabled != wanted {
            sqlx::query(
                "UPDATE mods SET enabled = ?, updated_at = ? WHERE server_id = ? AND workshop_id = ?",
            )
            .bind(wanted)
            .bind(now_iso())
            .bind(server_id)
            .bind(&row.workshop_id)
            .execute(&state.db)
            .await?;
        }
    }
    Ok(())
}

fn value_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn value_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) if text.eq_ignore_ascii_case("true") => Some(true),
        Value::String(text) if text.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

fn value_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        Value::Bool(flag) => Some(i64::from(*flag)),
        _ => None,
    }
}

fn validate_image(image: &str) -> Result<(), AppError> {
    let valid = !image.is_empty()
        && image.len() <= 300
        && image.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'/' | b':' | b'.' | b'_' | b'-' | b'@')
        });
    if !valid {
        return Err(AppError::validation(
            "Invalid Docker image reference",
            json!([{ "field": "image", "message": "Invalid image reference" }]),
        ));
    }
    Ok(())
}

fn validate_resources(resources: ResourcesDto) -> Result<ResourcesDto, AppError> {
    if !(0.25..=64.0).contains(&resources.cpu_cores) {
        return Err(AppError::validation(
            "cpuCores must be between 0.25 and 64",
            json!([{ "field": "resources.cpuCores", "message": "Out of range" }]),
        ));
    }
    if !(512..=131072).contains(&resources.memory_mb) {
        return Err(AppError::validation(
            "memoryMb must be between 512 and 131072",
            json!([{ "field": "resources.memoryMb", "message": "Out of range" }]),
        ));
    }
    if !(1..=4096).contains(&resources.disk_gb) {
        return Err(AppError::validation(
            "diskGb must be between 1 and 4096",
            json!([{ "field": "resources.diskGb", "message": "Out of range" }]),
        ));
    }
    Ok(resources)
}

pub fn validate_auto_backup(auto: &AutoBackupDto) -> Result<(), AppError> {
    if !(1..=168).contains(&auto.interval_hours) {
        return Err(AppError::validation(
            "Backup interval must be between 1 and 168 hours",
            json!([{ "field": "autoBackup.intervalHours", "message": "Out of range" }]),
        ));
    }
    if !(1..=3650).contains(&auto.retention_days) {
        return Err(AppError::validation(
            "Retention must be between 1 and 3650 days",
            json!([{ "field": "autoBackup.retentionDays", "message": "Out of range" }]),
        ));
    }
    if !(1..=1000).contains(&auto.max_count) {
        return Err(AppError::validation(
            "maxCount must be between 1 and 1000",
            json!([{ "field": "autoBackup.maxCount", "message": "Out of range" }]),
        ));
    }
    if !matches!(auto.compression.as_str(), "zstd" | "gzip") {
        return Err(AppError::validation(
            "Compression must be zstd or gzip",
            json!([{ "field": "autoBackup.compression", "message": "Invalid compression" }]),
        ));
    }
    Ok(())
}

pub fn validate_auto_restart(auto: &AutoRestartDto) -> Result<(), AppError> {
    if !valid_daily_at(&auto.daily_at) {
        return Err(AppError::validation(
            "dailyAt must be HH:MM in UTC",
            json!([{ "field": "autoRestart.dailyAt", "message": "Invalid time" }]),
        ));
    }
    Ok(())
}

pub fn valid_daily_at(value: &str) -> bool {
    let Some((h, m)) = value.split_once(':') else {
        return false;
    };
    if h.len() != 2
        || m.len() != 2
        || !h.bytes().all(|b| b.is_ascii_digit())
        || !m.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let (Ok(h), Ok(m)) = (h.parse::<u32>(), m.parse::<u32>()) else {
        return false;
    };
    h < 24 && m < 60
}

async fn allocate_ports(
    state: &AppState,
    input: &Option<PortsInput>,
) -> Result<(i64, i64, i64), AppError> {
    let used: Vec<(i64, i64, i64)> =
        sqlx::query_as("SELECT port, udp_port, rcon_port FROM servers")
            .fetch_all(&state.db)
            .await?;
    let mut used_ports = std::collections::HashSet::new();
    for (port, udp, rcon) in used {
        used_ports.insert(port);
        used_ports.insert(udp);
        used_ports.insert(rcon);
    }

    if state.cfg.runtime == RuntimeKind::Docker {
        let (min, max) = state.cfg.udp_port_range;
        for (field, value) in [
            ("port", input.as_ref().and_then(|p| p.port)),
            ("udpPort", input.as_ref().and_then(|p| p.udp_port)),
        ] {
            if let Some(value) = value {
                if !(min..=max).contains(&value) {
                    return Err(AppError::validation(
                        format!("Docker mode only publishes game ports in the {min}-{max} range"),
                        json!([{ "field": field, "message": "Out of published DinD port range" }]),
                    ));
                }
            }
        }
    }
    let mut provided = Vec::new();
    if let Some(ports) = input {
        for value in [ports.port, ports.udp_port, ports.rcon_port]
            .into_iter()
            .flatten()
        {
            if !(1024..=65535).contains(&value) {
                return Err(AppError::validation(
                    "Ports must be between 1024 and 65535",
                    json!([{ "field": "ports", "message": "Out of range" }]),
                ));
            }
            provided.push(value);
        }
    }
    let mut seen = std::collections::HashSet::new();
    for port in &provided {
        if !seen.insert(*port) || used_ports.contains(port) {
            return Err(AppError::conflict(
                "PORT_IN_USE",
                format!("Port {port} is already allocated"),
            ));
        }
    }
    used_ports.extend(provided.iter().copied());

    let (udp_min, udp_max) = state.cfg.udp_port_range;
    let port = match input.as_ref().and_then(|p| p.port) {
        Some(port) => port,
        None => {
            // Prefer a consecutive game/UDP pair inside the configured range.
            let mut candidate = udp_min;
            let mut paired = None;
            while candidate < udp_max && candidate <= 65_534 {
                if !used_ports.contains(&candidate) && !used_ports.contains(&(candidate + 1)) {
                    paired = Some(candidate);
                    break;
                }
                candidate += 2;
            }
            paired
                .or_else(|| find_free_port(&used_ports, udp_min, udp_max, None))
                .ok_or_else(|| {
                    AppError::unavailable(
                        "NO_PORTS",
                        format!("No free game ports in the {udp_min}-{udp_max} range"),
                    )
                })?
        }
    };
    used_ports.insert(port);
    let udp_port = match input.as_ref().and_then(|p| p.udp_port) {
        Some(port) => port,
        None => {
            let preferred = (port >= udp_min && port < udp_max).then_some(port + 1);
            find_free_port(&used_ports, udp_min, udp_max, preferred).ok_or_else(|| {
                AppError::unavailable(
                    "NO_PORTS",
                    format!("No free UDP ports in the {udp_min}-{udp_max} range"),
                )
            })?
        }
    };
    used_ports.insert(udp_port);
    let (rcon_min, rcon_max) = state.cfg.rcon_port_range;
    let rcon_port = match input.as_ref().and_then(|p| p.rcon_port) {
        Some(port) => port,
        None => find_free_port(&used_ports, rcon_min, rcon_max, None).ok_or_else(|| {
            AppError::unavailable(
                "NO_PORTS",
                format!("No free RCON ports in the {rcon_min}-{rcon_max} range"),
            )
        })?,
    };
    Ok((port, udp_port, rcon_port))
}

fn find_free_port(
    used: &std::collections::HashSet<i64>,
    min: i64,
    max: i64,
    preferred: Option<i64>,
) -> Option<i64> {
    if !(1024..=65_535).contains(&min) || !(1024..=65_535).contains(&max) || min > max {
        return None;
    }
    let span = max - min + 1;
    let start = preferred
        .filter(|port| (min..=max).contains(port))
        .unwrap_or(min);
    (0..span)
        .map(|offset| min + ((start - min + offset) % span))
        .find(|candidate| !used.contains(candidate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn mods_ini_matching_handles_multi_id_and_backslash() {
        assert!(mod_is_active_in_ini("ModA;ModB", "ModA;ModB", "123"));
        assert!(mod_is_active_in_ini("ModA;ModB", "ModC;ModB", "123"));
        assert!(mod_is_active_in_ini("\\ModA;Other", "ModA", "123"));
        assert!(mod_is_active_in_ini("123", "ModA", "123"));
        assert!(!mod_is_active_in_ini("ModA;Other", "ModB;ModC", "123"));
        assert!(!mod_is_active_in_ini("", "ModA", "123"));
    }

    #[test]
    fn find_free_port_wraps_and_respects_bounds() {
        let mut used = std::collections::HashSet::new();
        assert_eq!(
            find_free_port(&used, 16261, 16300, Some(16262)),
            Some(16262)
        );
        used.insert(16262);
        assert_eq!(
            find_free_port(&used, 16261, 16300, Some(16262)),
            Some(16263)
        );
        // Preferred out of range falls back to the configured range start.
        assert_eq!(
            find_free_port(&used, 16261, 16300, Some(70_000)),
            Some(16261)
        );
        // Full range wraps and returns None when exhausted.
        let full: std::collections::HashSet<i64> = (27015..=27016).collect();
        assert_eq!(find_free_port(&full, 27015, 27016, Some(27016)), None);
        assert_eq!(find_free_port(&used, 0, 1023, None), None);
    }

    #[test]
    fn validates_daily_time() {
        assert!(valid_daily_at("04:30"));
        assert!(valid_daily_at("00:00"));
        assert!(!valid_daily_at("24:00"));
        assert!(!valid_daily_at("4:30"));
        assert!(!valid_daily_at("04:60"));
        assert!(!valid_daily_at("noon"));
    }

    #[test]
    fn validates_resources() {
        assert!(validate_resources(ResourcesDto::default()).is_ok());
        assert!(validate_resources(ResourcesDto {
            cpu_cores: 0.0,
            ..Default::default()
        })
        .is_err());
    }

    #[test]
    fn test_config_defaults() {
        let cfg = Config::for_test("/tmp/spiffo-test");
        assert_eq!(cfg.runtime, RuntimeKind::Mock);
        assert!(!crate::util::parse_bool_env(Some("0".to_string()), true));
    }

    #[test]
    fn log_lines_redact_server_secrets() {
        let mut server = crate::seed::test_server_row();
        server.admin_password = "admin-secret-123".to_string();
        server.rcon_password = "rcon-secret-456".to_string();
        let line = "pzexe: arg: admin-secret-123 rcon-secret-456";
        assert_eq!(redact_log_secrets(line, &server), "pzexe: arg: *** ***");
    }
}
