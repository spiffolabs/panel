use std::collections::HashSet;
use std::str::FromStr;
use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use crate::config::Config;
use crate::util::now_iso;

const MIGRATION_0001: &str = include_str!("../migrations/0001_init.sql");

pub async fn connect(cfg: &Config) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(&cfg.db_url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(options)
        .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS _migrations (version TEXT PRIMARY KEY NOT NULL, applied_at TEXT NOT NULL)",
    )
    .execute(&pool)
    .await?;

    let applied: Option<String> =
        sqlx::query_scalar("SELECT version FROM _migrations WHERE version = ?")
            .bind("0001_init")
            .fetch_optional(&pool)
            .await?;

    if applied.is_none() {
        let mut tx = pool.begin().await?;
        for statement in MIGRATION_0001.split(';') {
            let sql = statement.trim();
            if sql.is_empty() {
                continue;
            }
            sqlx::query(sql).execute(&mut *tx).await?;
        }
        sqlx::query("INSERT OR REPLACE INTO _migrations (version, applied_at) VALUES (?, ?)")
            .bind("0001_init")
            .bind(now_iso())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }

    ensure_schema_columns(&pool, cfg).await?;
    seed_default_settings(&pool).await?;

    Ok(pool)
}

async fn ensure_schema_columns(pool: &SqlitePool, cfg: &Config) -> Result<(), sqlx::Error> {
    for (table, column, ddl) in [
        (
            "servers",
            "public_listing",
            "ALTER TABLE servers ADD COLUMN public_listing INTEGER NOT NULL DEFAULT 1",
        ),
        (
            "users",
            "token_version",
            "ALTER TABLE users ADD COLUMN token_version INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "players",
            "prior_access_level",
            "ALTER TABLE players ADD COLUMN prior_access_level TEXT",
        ),
        (
            "backups",
            "save_first",
            "ALTER TABLE backups ADD COLUMN save_first INTEGER NOT NULL DEFAULT 1",
        ),
    ] {
        if !has_column(pool, table, column).await? {
            sqlx::query(ddl).execute(pool).await?;
        }
    }
    repair_duplicate_ports(pool, cfg.udp_port_range, cfg.rcon_port_range).await?;
    for ddl in [
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_servers_port_unique ON servers(port)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_servers_udp_port_unique ON servers(udp_port)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_servers_rcon_port_unique ON servers(rcon_port)",
    ] {
        sqlx::query(ddl).execute(pool).await?;
    }
    Ok(())
}

async fn repair_duplicate_ports(
    pool: &SqlitePool,
    udp_range: (i64, i64),
    rcon_range: (i64, i64),
) -> Result<(), sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, name, slug, port, udp_port, rcon_port, created_at \
         FROM servers ORDER BY created_at ASC, id ASC",
    )
    .fetch_all(pool)
    .await?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut used = HashSet::new();
    let mut repairs = Vec::new();
    for row in &rows {
        let id: String = row.try_get("id")?;
        let name: String = row.try_get("name")?;
        let slug: String = row.try_get("slug")?;
        let original = [
            row.try_get::<i64, _>("port")?,
            row.try_get::<i64, _>("udp_port")?,
            row.try_get::<i64, _>("rcon_port")?,
        ];
        let mut next = original;
        for (index, value) in original.iter().enumerate() {
            let range = if index == 2 { rcon_range } else { udp_range };
            let keep = (1024..=65535).contains(value) && used.insert(*value);
            if !keep {
                let Some(candidate) = allocate_port(&mut used, range) else {
                    return Err(sqlx::Error::Protocol(format!(
                        "Could not repair duplicate host ports: no free ports in {}-{} for server '{}' ({}). Fix duplicate port assignments and restart.",
                        range.0, range.1, name, id
                    )));
                };
                next[index] = candidate;
                tracing::warn!(
                    server = %slug,
                    from = *value,
                    to = candidate,
                    "reassigned duplicate/invalid host port"
                );
            }
        }
        if next != original {
            repairs.push((id, next));
        }
    }
    for (id, ports) in repairs {
        sqlx::query("UPDATE servers SET port = ?, udp_port = ?, rcon_port = ? WHERE id = ?")
            .bind(ports[0])
            .bind(ports[1])
            .bind(ports[2])
            .bind(&id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

fn allocate_port(used: &mut HashSet<i64>, range: (i64, i64)) -> Option<i64> {
    for candidate in range.0..=range.1 {
        if (1024..=65535).contains(&candidate) && used.insert(candidate) {
            return Some(candidate);
        }
    }
    None
}

async fn has_column(pool: &SqlitePool, table: &str, column: &str) -> Result<bool, sqlx::Error> {
    let rows = sqlx::query(&format!("PRAGMA table_info({table})"))
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().any(|row| {
        row.try_get::<String, _>("name")
            .map(|name| name == column)
            .unwrap_or(false)
    }))
}

/// Keep bounded caches/audit tables from growing without limit.
pub async fn cleanup_retention(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let audit_cutoff = (chrono::Utc::now() - chrono::Duration::days(90))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let cache_cutoff = (chrono::Utc::now() - chrono::Duration::days(30))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    sqlx::query("DELETE FROM audit_events WHERE ts < ?")
        .bind(&audit_cutoff)
        .execute(pool)
        .await?;
    sqlx::query(
        "DELETE FROM audit_events WHERE id NOT IN (\
         SELECT id FROM audit_events ORDER BY ts DESC LIMIT 10000)",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "DELETE FROM mods_cache WHERE fetched_at < ? AND workshop_id NOT IN (SELECT workshop_id FROM mods)",
    )
    .bind(&cache_cutoff)
    .execute(pool)
    .await?;
    sqlx::query(
        "DELETE FROM mods_cache WHERE workshop_id NOT IN (\
         SELECT workshop_id FROM mods_cache ORDER BY fetched_at DESC LIMIT 2000)",
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn seed_default_settings(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let defaults = [
        ("panelName", "Spiffo Panel".to_string()),
        ("timezone", "UTC".to_string()),
        ("backupRetentionDays", "14".to_string()),
        ("backupMaxCount", "10".to_string()),
        ("backupCompression", "zstd".to_string()),
        ("backupIntervalHours", "24".to_string()),
        ("settingsUpdatedAt", now_iso()),
    ];
    for (key, value) in defaults {
        sqlx::query("INSERT OR IGNORE INTO settings (key, value) VALUES (?, ?)")
            .bind(key)
            .bind(value)
            .execute(pool)
            .await?;
    }
    Ok(())
}

pub async fn get_setting(pool: &SqlitePool, key: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(pool)
        .await
}

pub async fn put_setting(pool: &SqlitePool, key: &str, value: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_setting(pool: &SqlitePool, key: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM settings WHERE key = ?")
        .bind(key)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn setting_bool(pool: &SqlitePool, key: &str, default: bool) -> bool {
    match get_setting(pool, key).await {
        Ok(Some(v)) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "" | "0" | "false" | "no" | "off"
        ),
        _ => default,
    }
}

pub async fn setting_i64(pool: &SqlitePool, key: &str, default: i64) -> i64 {
    get_setting(pool, key)
        .await
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

pub async fn settings_snapshot(
    pool: &SqlitePool,
) -> Result<crate::models::SettingsDto, sqlx::Error> {
    use crate::models::{BackupDefaultsDto, SettingsDto};

    let panel_name = get_setting(pool, "panelName")
        .await?
        .unwrap_or_else(|| "Spiffo Panel".to_string());
    let timezone = get_setting(pool, "timezone")
        .await?
        .unwrap_or_else(|| "UTC".to_string());
    let steam_key = get_setting(pool, "steamApiKey").await?;
    let env_key = std::env::var("SPIFFO_STEAM_API_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let backup_defaults = BackupDefaultsDto {
        retention_days: setting_i64(pool, "backupRetentionDays", 14).await,
        max_count: setting_i64(pool, "backupMaxCount", 10).await,
        compression: get_setting(pool, "backupCompression")
            .await?
            .unwrap_or_else(|| "zstd".to_string()),
        interval_hours: setting_i64(pool, "backupIntervalHours", 24).await,
    };
    Ok(SettingsDto {
        panel_name,
        timezone,
        steam_api_key_set: steam_key.is_some_and(|v| !v.trim().is_empty()) || env_key.is_some(),
        backup_defaults,
        updated_at: get_setting(pool, "settingsUpdatedAt")
            .await?
            .unwrap_or_else(now_iso),
    })
}

pub async fn effective_steam_key(pool: &SqlitePool, env_key: Option<&str>) -> Option<String> {
    if let Ok(Some(key)) = get_setting(pool, "steamApiKey").await {
        if !key.trim().is_empty() {
            return Some(key);
        }
    }
    env_key.map(|v| v.to_string())
}

#[allow(clippy::too_many_arguments)]
pub async fn write_audit(
    pool: &SqlitePool,
    actor: &str,
    action: &str,
    target: &str,
    status: &str,
    details: Option<&str>,
    ip: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_events (id, ts, actor, action, target, status, details, ip) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(now_iso())
    .bind(actor)
    .bind(action)
    .bind(target)
    .bind(status)
    .bind(details)
    .bind(ip)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn count_users(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    let row = sqlx::query("SELECT COUNT(*) AS n FROM users")
        .fetch_one(pool)
        .await?;
    Ok(row.get::<i64, _>("n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn repairs_duplicate_ports_before_unique_indexes() {
        let dir = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}/legacy.db?mode=rwc", dir.path().display());
        let options = SqliteConnectOptions::from_str(&url)
            .unwrap()
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        for ddl in [
            "CREATE TABLE servers (
                id TEXT PRIMARY KEY, name TEXT, slug TEXT, port INTEGER,
                udp_port INTEGER, rcon_port INTEGER, created_at TEXT
            )",
            "CREATE TABLE users (id TEXT PRIMARY KEY)",
            "CREATE TABLE players (steam_id TEXT)",
            "CREATE TABLE backups (id TEXT PRIMARY KEY)",
        ] {
            sqlx::query(ddl).execute(&pool).await.unwrap();
        }
        for (idx, id) in ["a", "b", "c"].iter().enumerate() {
            sqlx::query(
                "INSERT INTO servers (id,name,slug,port,udp_port,rcon_port,created_at) \
                 VALUES (?, 'Server', ?, 16261, 16262, 27015, ?)",
            )
            .bind(id)
            .bind(id)
            .bind(format!("2026-01-0{}T00:00:00.000Z", idx + 1))
            .execute(&pool)
            .await
            .unwrap();
        }

        let cfg = Config::for_test(dir.path());
        ensure_schema_columns(&pool, &cfg).await.unwrap();
        let rows: Vec<(String, i64, i64, i64)> =
            sqlx::query_as("SELECT id, port, udp_port, rcon_port FROM servers ORDER BY created_at")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(rows[0], ("a".to_string(), 16261, 16262, 27015));
        let mut all = HashSet::new();
        for (id, port, udp, rcon) in &rows {
            assert!((16261..=16300).contains(port), "{id}");
            assert!((16261..=16300).contains(udp), "{id}");
            assert!((27015..=27040).contains(rcon), "{id}");
            for value in [port, udp, rcon] {
                assert!(
                    all.insert(*value),
                    "duplicate port {value} remained: {rows:?}"
                );
            }
        }
        let indexes: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' \
             AND name IN ('idx_servers_port_unique','idx_servers_udp_port_unique','idx_servers_rcon_port_unique')",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(indexes, 3);
        pool.close().await;
    }
}
