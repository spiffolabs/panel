use chrono::{Duration, Utc};
use serde_json::json;

use crate::config_service::ConfigStore;
use crate::db;
use crate::error::AppError;
use crate::mods::known_seed_mods;
use crate::state::AppState;
use crate::util::{iso, now_iso};

const DEMO_ID: &str = "11111111-1111-4111-8111-111111111111";

pub async fn seed_if_needed(state: &AppState) -> Result<(), AppError> {
    if state.cfg.runtime != crate::config::RuntimeKind::Mock || !state.cfg.demo_seed {
        return Ok(());
    }
    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM servers")
        .fetch_one(&state.db)
        .await?;
    if count > 0 {
        restore_mock_state(state).await?;
        return Ok(());
    }
    let seeded = db::get_setting(&state.db, "demoSeededAt").await?;
    if seeded.is_some() {
        return Ok(());
    }
    seed_demo(state).await?;
    db::put_setting(&state.db, "demoSeededAt", &now_iso()).await?;
    Ok(())
}

pub async fn restore_mock_state(state: &AppState) -> Result<(), AppError> {
    if state.cfg.runtime != crate::config::RuntimeKind::Mock {
        return Ok(());
    }
    let Some(mock) = &state.mock else {
        return Ok(());
    };
    let servers = state.list_servers().await?;
    for server in servers {
        let players = state.players(&server.id).await?;
        let list: Vec<(String, String, bool)> = players
            .iter()
            .map(|p| (p.steam_id.clone(), p.name.clone(), p.online != 0))
            .collect();
        if let Err(err) = state.runtime.ensure(&server).await {
            tracing::warn!(error = %err, server = %server.slug, "mock ensure failed");
        }
        mock.restore(&server, &list);
        for player in &state.players(&server.id).await? {
            mock.set_banned(&server.id, &player.steam_id, player.banned != 0);
        }
        if state.metrics.recent(&server.id, 1).is_empty() {
            let online = list.iter().filter(|(_, _, online)| *online).count() as i64;
            state.metrics.seed(&server, online);
        }
        if state.logs.count(&server.id) == 0 && server.is_running() {
            for line in [
                "*** SERVER STARTED ***",
                "Loading world: Riverside, KY",
                "RCON listening on 0.0.0.0:27015",
                "Server is now public and listed in the browser",
            ] {
                state.logs.push(&server.id, "system", "server", line);
            }
            state.logs.push(
                &server.id,
                "info",
                "panel",
                "Panel reconnected to the mock runtime",
            );
        }
    }
    Ok(())
}

async fn seed_demo(state: &AppState) -> Result<(), AppError> {
    let result = seed_demo_inner(state).await;
    if let Err(err) = &result {
        tracing::warn!(error = %err.message, "demo seed failed; rolling back partial seed");
        cleanup_failed_seed(state).await;
    }
    result
}

async fn cleanup_failed_seed(state: &AppState) {
    if let Ok(server) = state.server_by_id(DEMO_ID).await {
        if let Ok(rows) = sqlx::query_as::<_, crate::models::BackupRow>(
            "SELECT * FROM backups WHERE server_id = ?",
        )
        .bind(&server.id)
        .fetch_all(&state.db)
        .await
        {
            for backup in rows {
                if let Some(name) = crate::util::safe_filename(&backup.file_name) {
                    let _ = tokio::fs::remove_file(state.cfg.backups_dir().join(name)).await;
                }
            }
        }
        let _ = state.runtime.remove(&server, true, true).await;
        let _ = sqlx::query("DELETE FROM servers WHERE id = ?")
            .bind(&server.id)
            .execute(&state.db)
            .await;
        state.logs.forget(&server.id);
        state.metrics.remove(&server.id);
    } else {
        let dir = state.cfg.server_dir("riverside-requiem");
        let _ = tokio::fs::remove_dir_all(dir).await;
    }
}

async fn seed_demo_inner(state: &AppState) -> Result<(), AppError> {
    let Some(mock) = &state.mock else {
        return Ok(());
    };
    let now = Utc::now();
    let created = iso(now - Duration::days(6));
    let updated = now_iso();
    let started = iso(now - Duration::hours(2));
    let last_backup = iso(now - Duration::hours(5));
    let name = "Riverside Requiem";
    let slug = "riverside-requiem";
    let server_name = "servertest";
    let mut tx = state.db.begin().await?;

    sqlx::query(
        "INSERT INTO servers (\
         id,name,slug,description,runtime,container_name,image,status,health,\
         server_name,public_name,port,udp_port,rcon_port,rcon_password,admin_password,\
         max_players,map_name,version,pvp,password_protected,cpu_cores,memory_mb,disk_gb,\
         auto_backup_enabled,auto_backup_interval_hours,auto_backup_retention_days,\
         auto_backup_max_count,auto_backup_compression,auto_restart_enabled,\
         auto_restart_daily_at,auto_restart_save_first,restart_required,\
         created_at,updated_at,last_started_at,last_auto_backup_at) \
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(DEMO_ID)
    .bind(name)
    .bind(slug)
    .bind("Hardcore survival, friendly community and a long-running Riverside story.")
    .bind("mock")
    .bind("spiffo-pz-riverside-requiem")
    .bind(&state.cfg.pz_image)
    .bind("running")
    .bind("healthy")
    .bind(server_name)
    .bind(name)
    .bind(16261_i64)
    .bind(16262_i64)
    .bind(27015_i64)
    .bind("riverside-rcon-2026")
    .bind("riverside-admin-2026")
    .bind(24_i64)
    .bind("Riverside, KY")
    .bind("41.78.16")
    .bind(0_i64)
    .bind(0_i64)
    .bind(4.0_f64)
    .bind(8192_i64)
    .bind(50_i64)
    .bind(1_i64)
    .bind(24_i64)
    .bind(14_i64)
    .bind(10_i64)
    .bind("zstd")
    .bind(1_i64)
    .bind("04:30")
    .bind(1_i64)
    .bind(0_i64)
    .bind(&created)
    .bind(&updated)
    .bind(&started)
    .bind(&last_backup)
    .execute(&mut *tx)
    .await?;

    let server =
        sqlx::query_as::<_, crate::models::ServerRow>("SELECT * FROM servers WHERE id = ?")
            .bind(DEMO_ID)
            .fetch_one(&mut *tx)
            .await?;
    state.runtime.ensure(&server).await?;
    crate::config_service::write_defaults(state.runtime.as_ref(), &server, &state.cfg.data_dir)
        .await?;
    create_demo_world(state, &server).await?;
    seed_players(state, &mut tx, &server).await?;
    seed_mods(state, &mut tx, &server).await?;
    tx.commit().await?;
    seed_logs(state, &server).await?;
    state.metrics.seed(&server, 5);
    seed_audit(state).await?;
    let players = state.players(&server.id).await?;
    mock.restore(
        &server,
        &players
            .iter()
            .map(|p| (p.steam_id.clone(), p.name.clone(), p.online != 0))
            .collect::<Vec<_>>(),
    );
    for player in &players {
        mock.set_banned(&server.id, &player.steam_id, player.banned != 0);
    }
    seed_initial_backup(state, &server).await;
    state.logs.push(
        &server.id,
        "system",
        "panel",
        "Demo server seeded by Spiffo Panel",
    );
    tracing::info!(server = %name, "seeded mock demo server");
    Ok(())
}

/// The initial backup is a convenience, never a startup requirement.
async fn seed_initial_backup(state: &AppState, server: &crate::models::ServerRow) {
    let created = crate::backups::create_backup(
        state,
        &server.id,
        crate::backups::CreateBackupBody {
            label: Some("Initial demo backup".to_string()),
            save_first: Some(true),
            compression: Some(server.auto_backup_compression.clone()),
        },
    )
    .await;
    let (created, guard) = match created {
        Ok(created) => created,
        Err(err) => {
            tracing::warn!(error = %err, "initial demo backup could not be queued; continuing");
            state.logs.push(
                &server.id,
                "warn",
                "panel",
                &format!("Initial demo backup skipped: {}", err.message),
            );
            return;
        }
    };
    let result = crate::backups::run_backup(state, &created.backup.id).await;
    drop(guard);
    if let Err(err) = result {
        tracing::warn!(error = %err, "initial demo backup failed; continuing without it");
        state.logs.push(
            &server.id,
            "warn",
            "panel",
            &format!("Initial demo backup failed: {}", err.message),
        );
    }
}

async fn create_demo_world(
    state: &AppState,
    server: &crate::models::ServerRow,
) -> Result<(), AppError> {
    let world = state.cfg.world_dir(&server.slug);
    for dir in ["Saves/Riverside", "db", "Logs", "Server", "Lua", "mods"] {
        tokio::fs::create_dir_all(world.join(dir))
            .await
            .map_err(|e| AppError::internal(e.to_string()))?;
    }
    let files: &[(&str, &str)] = &[
        (
            "Saves/Riverside/players.db",
            "steamid,name,x,y,z\n76561198012345678,RiversideRick,6300,5100,0\n76561198023456789,KaylaQuinn,6172,4988,0\n",
        ),
        (
            "Saves/Riverside/map_meta.txt",
            "map=Riverside, KY\nversion=1\ncells=12x12\nseed=knox-county-1993\n",
        ),
        (
            "db/servertest.db",
            "SQLite format 3\u{0}\u{0}-- mock world database (Spiffo Panel demo)\n",
        ),
        (
            "Logs/server-console.txt",
            "*** SERVER STARTED ***\nLoading world Riverside\n24 zeds simulated nearby\n",
        ),
        (
            "Server/whitelist.txt",
            "76561198034567890\n76561198045678901\n",
        ),
        (
            ".server_healthy",
            "Server started by Spiffo Panel mock runtime\n",
        ),
    ];
    for (file, content) in files {
        tokio::fs::write(world.join(file), content)
            .await
            .map_err(|e| AppError::internal(e.to_string()))?;
    }
    let chunk = vec![0x5Au8; 48 * 1024];
    for (idx, cell) in ["6300_5100", "6316_5100", "6300_5116", "6316_5116"]
        .iter()
        .enumerate()
    {
        let mut data = format!("PZCHUNK {cell} mock\n").into_bytes();
        data.extend_from_slice(&chunk[..16 * 1024 + idx * 1024]);
        tokio::fs::write(
            world.join(format!("Saves/Riverside/chunkdata_{cell}.bin")),
            data,
        )
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;
    }
    Ok(())
}

struct SeedPlayer {
    steam: &'static str,
    name: &'static str,
    username: &'static str,
    online: bool,
    access: &'static str,
    banned: bool,
    whitelisted: bool,
    ip: &'static str,
    profession: &'static str,
    traits: &'static [&'static str],
    playtime: i64,
    position: (f64, f64),
}

async fn seed_players(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    server: &crate::models::ServerRow,
) -> Result<(), AppError> {
    const PLAYERS: &[SeedPlayer] = &[
        SeedPlayer {
            steam: "76561198012345678",
            name: "RiversideRick",
            username: "rick",
            online: true,
            access: "user",
            banned: false,
            whitelisted: true,
            ip: "203.0.113.21",
            profession: "Veteran",
            traits: &["Brave", "Strong", "Slow Healer"],
            playtime: 184_320,
            position: (6300.0, 5100.0),
        },
        SeedPlayer {
            steam: "76561198023456789",
            name: "Kayla Quinn",
            username: "kayla",
            online: true,
            access: "moderator",
            banned: false,
            whitelisted: true,
            ip: "198.51.100.44",
            profession: "Police Officer",
            traits: &["Marksman", "Keen Hearing", "Restless Sleeper"],
            playtime: 402_900,
            position: (6172.0, 4988.0),
        },
        SeedPlayer {
            steam: "76561198098765432",
            name: "Marcus Vale",
            username: "marcus",
            online: true,
            access: "user",
            banned: false,
            whitelisted: false,
            ip: "192.0.2.11",
            profession: "Mechanic",
            traits: &["Amateur Mechanic", "Handy", "Weak Stomach"],
            playtime: 92_400,
            position: (6294.0, 5122.0),
        },
        SeedPlayer {
            steam: "76561198034567890",
            name: "Doc Holloway",
            username: "holloway",
            online: true,
            access: "user",
            banned: false,
            whitelisted: true,
            ip: "203.0.113.88",
            profession: "Doctor",
            traits: &["First Aider", "Fast Reader", "Hemophobic"],
            playtime: 260_100,
            position: (6210.0, 5033.0),
        },
        SeedPlayer {
            steam: "76561198045678901",
            name: "Tessa Rook",
            username: "tessa",
            online: true,
            access: "user",
            banned: false,
            whitelisted: true,
            ip: "198.51.100.77",
            profession: "Burglar",
            traits: &["Burglar", "Gymnast", "Claustrophobic"],
            playtime: 75_600,
            position: (6340.0, 5088.0),
        },
        SeedPlayer {
            steam: "76561198055555555",
            name: "GhostOfMuldraugh",
            username: "ghost",
            online: false,
            access: "admin",
            banned: false,
            whitelisted: true,
            ip: "192.0.2.200",
            profession: "Unemployed",
            traits: &["Organized", "Outdoorsman", "Thin-skinned"],
            playtime: 918_400,
            position: (6000.0, 5000.0),
        },
        SeedPlayer {
            steam: "76561198066666666",
            name: "Big Al",
            username: "bigal",
            online: false,
            access: "moderator",
            banned: false,
            whitelisted: true,
            ip: "203.0.113.140",
            profession: "Fire Officer",
            traits: &["Axe Man", "Stout", "Short Sighted"],
            playtime: 512_300,
            position: (6250.0, 5050.0),
        },
        SeedPlayer {
            steam: "76561198077777777",
            name: "LootGoblin Larry",
            username: "larry",
            online: false,
            access: "banned",
            banned: true,
            whitelisted: false,
            ip: "198.51.100.201",
            profession: "Burglar",
            traits: &["Burglar", "Keen Hearing"],
            playtime: 44_100,
            position: (5800.0, 4700.0),
        },
        SeedPlayer {
            steam: "76561198088888888",
            name: "ZedBait",
            username: "zedbait",
            online: false,
            access: "banned",
            banned: true,
            whitelisted: false,
            ip: "192.0.2.232",
            profession: "Unemployed",
            traits: &["Weak", "Cowardly"],
            playtime: 12_800,
            position: (5900.0, 4900.0),
        },
        SeedPlayer {
            steam: "76561198099999999",
            name: "Mira Cole",
            username: "mira",
            online: false,
            access: "user",
            banned: false,
            whitelisted: true,
            ip: "203.0.113.190",
            profession: "Farmer",
            traits: &["Gardener", "Cat's Eyes", "Hearty Appetite"],
            playtime: 128_500,
            position: (6100.0, 5200.0),
        },
    ];

    let now = Utc::now();
    for (idx, player) in PLAYERS.iter().enumerate() {
        let joined = iso(now - Duration::days(5) + Duration::minutes(idx as i64 * 37));
        let last_seen = if player.online {
            iso(now - Duration::minutes(5))
        } else {
            iso(now - Duration::hours(6 + idx as i64 * 3))
        };
        let position = json!({"x": player.position.0, "y": player.position.1, "z": 0.0});
        let traits = serde_json::to_string(player.traits).unwrap_or_else(|_| "[]".to_string());
        let ban_reason = if player.banned {
            Some("Griefing the Riverside safehouse (repeated)")
        } else {
            None
        };
        sqlx::query(
            "INSERT INTO players (server_id, steam_id, name, username, online, access_level, \
             banned, whitelisted, last_seen, joined_at, playtime_sec, ip, position, profession, \
             traits, avatar_url, ban_reason, prior_access_level, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, ?, ?, ?, ?)",
        )
        .bind(&server.id)
        .bind(player.steam)
        .bind(player.name)
        .bind(player.username)
        .bind(i64::from(player.online))
        .bind(player.access)
        .bind(i64::from(player.banned))
        .bind(i64::from(player.whitelisted))
        .bind(&last_seen)
        .bind(&joined)
        .bind(player.playtime)
        .bind(player.ip)
        .bind(position.to_string())
        .bind(player.profession)
        .bind(&traits)
        .bind(ban_reason)
        .bind(if player.banned { Some("user") } else { None })
        .bind(&joined)
        .bind(&last_seen)
        .execute(&mut **tx)
        .await?;
    }
    let _ = state;
    Ok(())
}

async fn seed_mods(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    server: &crate::models::ServerRow,
) -> Result<(), AppError> {
    let mods = known_seed_mods().await;
    let mut workshop_items = Vec::new();
    let mut mod_ids = Vec::new();
    for (order, item) in mods.iter().enumerate() {
        let mod_id = match item.id.as_str() {
            "2169435993" => "CraftHelper",
            "2616986064" => "MoreTraits",
            "2897447222" => "FRUsedCars",
            other => other,
        };
        workshop_items.push(item.id.clone());
        mod_ids.push(mod_id.to_string());
        sqlx::query(
            "INSERT INTO mods (server_id, workshop_id, mod_id, name, author, description, \
             preview_url, version, enabled, sort_order, size_bytes, updated_at, fetched_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?)",
        )
        .bind(&server.id)
        .bind(&item.id)
        .bind(mod_id)
        .bind(&item.title)
        .bind(&item.creator)
        .bind(&item.description)
        .bind(&item.preview_url)
        .bind(&item.updated_at)
        .bind(order as i64)
        .bind(item.file_size)
        .bind(&item.updated_at)
        .bind(now_iso())
        .execute(&mut **tx)
        .await?;
        if let Ok(value) = serde_json::to_string(item) {
            let _ = sqlx::query(
                "INSERT OR REPLACE INTO mods_cache (workshop_id, json, fetched_at) VALUES (?, ?, ?)",
            )
            .bind(&item.id)
            .bind(value)
            .bind(now_iso())
            .execute(&mut **tx)
            .await;
        }
    }
    let store = ConfigStore::new(state.runtime.as_ref(), server, &state.cfg.data_dir);
    let mut ini = store.load_ini().await?;
    ini.set("WorkshopItems", &workshop_items.join(";"));
    ini.set("Mods", &mod_ids.join(";"));
    state
        .runtime
        .write_server_file(server, &store.ini_rel(), &ini.raw())
        .await?;
    Ok(())
}

async fn seed_logs(state: &AppState, server: &crate::models::ServerRow) -> Result<(), AppError> {
    let lines: &[(&str, &str, &str)] = &[
        ("system", "server", "*** SERVER STARTED ***"),
        ("info", "server", "Loading world: Riverside, KY"),
        ("info", "server", "Map load complete in 12.4s (12x12 cells)"),
        ("info", "server", "RCON listening on 0.0.0.0:27015"),
        ("info", "server", "Workshop items synchronized: 3"),
        (
            "system",
            "server",
            "Server is now public and listed in the browser",
        ),
        (
            "info",
            "server",
            "RiversideRick connected (Steam: 76561198012345678)",
        ),
        (
            "info",
            "server",
            "Kayla Quinn connected (Steam: 76561198023456789)",
        ),
        (
            "chat",
            "server",
            "RiversideRick: morning survivors, bridge is clear",
        ),
        (
            "chat",
            "server",
            "Kayla Quinn: found a generator in the warehouse",
        ),
        (
            "info",
            "server",
            "Marcus Vale connected (Steam: 76561198098765432)",
        ),
        ("info", "server", "Looted the Riverside hardware store"),
        (
            "warn",
            "server",
            "A horde is wandering through the trailer park",
        ),
        (
            "info",
            "server",
            "Doc Holloway connected (Steam: 76561198034567890)",
        ),
        (
            "chat",
            "server",
            "Doc Holloway: anyone need bandages? i have spares",
        ),
        ("system", "server", "Autosave complete (chunks flushed)"),
        (
            "info",
            "server",
            "Tessa Rook connected (Steam: 76561198045678901)",
        ),
        (
            "chat",
            "server",
            "Tessa Rook: the motel is full of zeds, avoid the east wing",
        ),
        ("warn", "server", "Rain easing off, fog rolling in"),
        ("info", "server", "Zombie migration near the farm reported"),
        (
            "admin",
            "rcon",
            "servermsg \"Server restart scheduled at 04:30 UTC\"",
        ),
        (
            "info",
            "server",
            "Kayla Quinn: cleared 23 zeds near the bridge",
        ),
        (
            "chat",
            "server",
            "Marcus Vale: trading two water bottles for a shotgun",
        ),
        ("system", "server", "World saved. Chunks flushed to disk."),
        (
            "info",
            "server",
            "RiversideRick: heading to the mall, wish me luck",
        ),
    ];
    for (level, source, message) in lines {
        state.logs.push(&server.id, level, source, message);
    }
    Ok(())
}

async fn seed_audit(state: &AppState) -> Result<(), AppError> {
    let now = Utc::now();
    let events = [
        (
            "system",
            "server.create",
            "Riverside Requiem",
            "success",
            Some("slug=riverside-requiem"),
        ),
        (
            "system",
            "server.start",
            "Riverside Requiem",
            "success",
            None,
        ),
        (
            "system",
            "backup.completed",
            "Riverside Requiem",
            "success",
            Some("Auto backup (6.2 MB)"),
        ),
        (
            "system",
            "config.update",
            "Riverside Requiem",
            "success",
            Some("Updated sandbox zombies and loot"),
        ),
    ];
    for (idx, (actor, action, target, status, details)) in events.iter().enumerate() {
        let ts = iso(now - Duration::hours(2 + idx as i64));
        sqlx::query(
            "INSERT INTO audit_events (id, ts, actor, action, target, status, details, ip) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(ts)
        .bind(actor)
        .bind(action)
        .bind(target)
        .bind(status)
        .bind(details)
        .bind("127.0.0.1")
        .execute(&state.db)
        .await?;
    }
    let _ = db::put_setting(&state.db, "panelName", "Spiffo Panel").await;
    Ok(())
}

#[cfg(test)]
pub fn test_server_row() -> crate::models::ServerRow {
    crate::models::ServerRow {
        id: DEMO_ID.to_string(),
        name: "Riverside Requiem".to_string(),
        slug: "riverside-requiem".to_string(),
        description: "Test server".to_string(),
        runtime: "mock".to_string(),
        container_name: "spiffo-pz-riverside-requiem".to_string(),
        image: "spiffo/pz-server:latest".to_string(),
        status: "running".to_string(),
        health: "healthy".to_string(),
        server_name: "servertest".to_string(),
        public_name: "Riverside Requiem".to_string(),
        port: 16261,
        udp_port: 16262,
        rcon_port: 27015,
        rcon_password: "test-rcon".to_string(),
        admin_password: "test-admin".to_string(),
        max_players: 24,
        map_name: "Riverside, KY".to_string(),
        version: "41.78.16".to_string(),
        pvp: 0,
        password_protected: 0,
        public_listing: 1,
        cpu_cores: 4.0,
        memory_mb: 8192,
        disk_gb: 50,
        auto_backup_enabled: 1,
        auto_backup_interval_hours: 24,
        auto_backup_retention_days: 14,
        auto_backup_max_count: 10,
        auto_backup_compression: "zstd".to_string(),
        auto_restart_enabled: 1,
        auto_restart_daily_at: "04:30".to_string(),
        auto_restart_save_first: 1,
        restart_required: 0,
        created_at: now_iso(),
        updated_at: now_iso(),
        last_started_at: Some(now_iso()),
        last_auto_backup_at: None,
        last_auto_restart_date: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn initial_backup_failure_does_not_abort_seed() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = crate::config::Config::for_test(dir.path());
        let state = crate::init_state(cfg).await.expect("seed");
        let server = state.server_by_id(DEMO_ID).await.expect("demo server");
        let world = state.cfg.world_dir(&server.slug);
        tokio::fs::remove_dir_all(&world).await.unwrap();
        tokio::fs::write(&world, b"not a directory").await.unwrap();
        // This must log and return, never panic/Err out of startup.
        seed_initial_backup(&state, &server).await;
        assert!(state.server_by_id(DEMO_ID).await.is_ok());
        state.db.close().await;
    }
}
