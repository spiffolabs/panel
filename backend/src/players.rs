use std::collections::HashSet;

use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;
use crate::models::{
    BroadcastResponse, PlayerActionResponse, PlayerDto, PlayerRow, PlayersResponse, ServerRow,
};
use crate::rcon::parse_player_output;
use crate::state::AppState;
use crate::util::{now_iso, rcon_arg, sanitize_single_line, valid_steam_id};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayersQuery {
    pub search: Option<String>,
    pub online: Option<bool>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    pub sort: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerActionBody {
    pub action: String,
    pub reason: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastBody {
    pub message: String,
}

/// Merge live RCON players into the stored player table.
pub async fn sync_online(state: &AppState, server: &ServerRow) -> Result<bool, AppError> {
    if !server.is_running() {
        sqlx::query(
            "UPDATE players SET online = 0, last_seen = COALESCE(last_seen, ?), updated_at = ?              WHERE server_id = ?",
        )
        .bind(now_iso())
        .bind(now_iso())
        .bind(&server.id)
        .execute(&state.db)
        .await?;
        return Ok(true);
    }
    let output = match tokio::time::timeout(
        std::time::Duration::from_secs(4),
        state.runtime.rcon(server, "players"),
    )
    .await
    {
        Ok(Ok(output)) => output,
        Ok(Err(err)) => {
            tracing::debug!(error = %err, server = %server.slug, "players RCON unavailable");
            return Ok(false);
        }
        Err(_) => return Ok(false),
    };
    let online = parse_player_output(&output);
    let now = now_iso();
    let mut seen = HashSet::new();
    for (name, steam_id) in &online {
        if !valid_steam_id(steam_id) {
            continue;
        }
        seen.insert(steam_id.clone());
        sqlx::query(
            "INSERT INTO players (server_id, steam_id, name, online, last_seen, joined_at, created_at, updated_at) \
             VALUES (?, ?, ?, 1, ?, ?, ?, ?) \
             ON CONFLICT(server_id, steam_id) DO UPDATE SET \
             name = excluded.name, online = 1, last_seen = excluded.last_seen, \
             joined_at = COALESCE(players.joined_at, excluded.joined_at), updated_at = excluded.updated_at",
        )
        .bind(&server.id)
        .bind(steam_id)
        .bind(name)
        .bind(&now)
        .bind(&now)
        .bind(&now)
        .bind(&now)
        .execute(&state.db)
        .await?;
    }
    let rows = sqlx::query_as::<_, PlayerRow>("SELECT * FROM players WHERE server_id = ?")
        .bind(&server.id)
        .fetch_all(&state.db)
        .await?;
    for row in rows {
        if row.online != 0 && !seen.contains(&row.steam_id) {
            sqlx::query(
                "UPDATE players SET online = 0, last_seen = ?, updated_at = ?                  WHERE server_id = ? AND steam_id = ?",
            )
                .bind(&now)
                .bind(&now)
                .bind(&server.id)
                .bind(&row.steam_id)
                .execute(&state.db)
                .await?;
        }
    }
    Ok(true)
}

pub async fn list_players(
    state: &AppState,
    server_id: &str,
    query: PlayersQuery,
) -> Result<PlayersResponse, AppError> {
    let server = state.server_by_id(server_id).await?;
    merge_whitelist_file(state, &server).await;
    sync_online(state, &server).await?;
    let mut rows = state.players(&server.id).await?;

    let search = query.search.unwrap_or_default().to_ascii_lowercase();
    if !search.is_empty() {
        rows.retain(|p| {
            p.name.to_ascii_lowercase().contains(&search)
                || p.steam_id.contains(&search)
                || p.username
                    .as_deref()
                    .is_some_and(|u| u.to_ascii_lowercase().contains(&search))
        });
    }
    if let Some(online) = query.online {
        rows.retain(|p| (p.online != 0) == online);
    }
    match query.sort.as_deref().unwrap_or("name") {
        "lastSeen" => rows.sort_by(|a, b| b.last_seen.cmp(&a.last_seen)),
        "name" => rows.sort_by_key(|a| a.name.to_ascii_lowercase()),
        other => {
            return Err(AppError::bad_request(
                "INVALID_SORT",
                format!("sort must be name or lastSeen, got '{other}'"),
            ))
        }
    }
    let total = rows.len() as i64;
    let page = query.page.unwrap_or(1).clamp(1, 100_000);
    let per_page = query.per_page.unwrap_or(50).clamp(1, 200);
    let start = ((page - 1) * per_page) as usize;
    let mut page_rows: Vec<PlayerRow> = rows
        .into_iter()
        .skip(start)
        .take(per_page as usize)
        .collect();

    enrich_avatars(state, &mut page_rows).await;
    Ok(PlayersResponse {
        items: page_rows.iter().map(|p| p.to_dto()).collect(),
        total,
        page,
        per_page,
    })
}

async fn enrich_avatars(state: &AppState, rows: &mut [PlayerRow]) {
    let Some(key) = state.steam_key().await else {
        return;
    };
    let missing: Vec<String> = rows
        .iter()
        .filter(|p| p.avatar_url.is_none())
        .map(|p| p.steam_id.clone())
        .collect();
    if missing.is_empty() {
        return;
    }
    let avatars = match tokio::time::timeout(
        std::time::Duration::from_secs(3),
        state.steam.player_avatars(&key, &missing),
    )
    .await
    {
        Ok(Ok(map)) => map,
        _ => return,
    };
    for row in rows.iter_mut() {
        if row.avatar_url.is_none() {
            if let Some(url) = avatars.get(&row.steam_id) {
                row.avatar_url = Some(url.clone());
                let _ = sqlx::query(
                    "UPDATE players SET avatar_url = ?, updated_at = ? WHERE server_id = ? AND steam_id = ?",
                )
                .bind(url)
                .bind(now_iso())
                .bind(&row.server_id)
                .bind(&row.steam_id)
                .execute(&state.db)
                .await;
            }
        }
    }
}

pub async fn get_player(
    state: &AppState,
    server_id: &str,
    steam_id: &str,
) -> Result<PlayerDto, AppError> {
    if !valid_steam_id(steam_id) {
        return Err(AppError::bad_request(
            "INVALID_STEAM_ID",
            "Invalid Steam ID",
        ));
    }
    let server = state.server_by_id(server_id).await?;
    merge_whitelist_file(state, &server).await;
    sync_online(state, &server).await?;
    let row = sqlx::query_as::<_, PlayerRow>(
        "SELECT * FROM players WHERE server_id = ? AND steam_id = ?",
    )
    .bind(&server.id)
    .bind(steam_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("PLAYER_NOT_FOUND", "Player not found"))?;
    let mut rows = vec![row];
    enrich_avatars(state, &mut rows).await;
    Ok(rows.remove(0).to_dto())
}

pub async fn player_action(
    state: &AppState,
    server_id: &str,
    steam_id: &str,
    body: PlayerActionBody,
    actor: &str,
    ip: Option<&str>,
) -> Result<PlayerActionResponse, AppError> {
    if !valid_steam_id(steam_id) {
        return Err(AppError::bad_request(
            "INVALID_STEAM_ID",
            "Invalid Steam ID",
        ));
    }
    let server = state.server_by_id(server_id).await?;
    sync_online(state, &server).await?;
    let player = sqlx::query_as::<_, PlayerRow>(
        "SELECT * FROM players WHERE server_id = ? AND steam_id = ?",
    )
    .bind(&server.id)
    .bind(steam_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("PLAYER_NOT_FOUND", "Player not found"))?;

    let action = body.action.trim().to_ascii_lowercase();
    let reason = body.reason.as_deref().map(|r| sanitize_single_line(r, 200));
    let message = body
        .message
        .as_deref()
        .map(|m| sanitize_single_line(m, 300))
        .filter(|m| !m.is_empty());

    let mut response_message = String::new();
    match action.as_str() {
        "kick" | "ban" => {
            if !server.is_running() {
                return Err(AppError::conflict(
                    "SERVER_STOPPED",
                    "Server must be running to kick or ban a player",
                ));
            }
            let command = if action == "kick" {
                format!("kickuser {}", rcon_arg(&player.name))
            } else {
                let mut command = format!("banuser {}", rcon_arg(&player.name));
                if let Some(reason) = reason.as_deref().filter(|r| !r.is_empty()) {
                    command.push_str(&format!(" -r {}", rcon_arg(reason)));
                }
                command
            };
            // Deliver the optional player-facing message before removing them.
            if let Some(message) = &message {
                state
                    .runtime
                    .rcon(&server, &format!("servermsg {}", rcon_arg(message)))
                    .await?;
            }
            let output = state.runtime.rcon(&server, &command).await?;
            let past_tense = if action == "kick" { "kicked" } else { "banned" };
            state.logs.push(
                &server.id,
                "admin",
                "rcon",
                &format!("{actor} {past_tense} {}: {}", player.name, output.trim()),
            );
            response_message = output.trim().to_string();
            if response_message.is_empty() {
                response_message = format!("Player {} {past_tense}", player.name);
            }
            if action == "kick" {
                sqlx::query(
                    "UPDATE players SET online = 0, last_seen = ?, updated_at = ? \
                     WHERE server_id = ? AND steam_id = ?",
                )
                .bind(now_iso())
                .bind(now_iso())
                .bind(&server.id)
                .bind(&player.steam_id)
                .execute(&state.db)
                .await?;
                if let Some(mock) = &state.mock {
                    mock.set_player_online(&server.id, &player.steam_id, false);
                }
            } else {
                if let Some(mock) = &state.mock {
                    mock.set_banned(&server.id, &player.steam_id, true);
                }
                sqlx::query(
                    "UPDATE players SET online = 0, banned = 1, \
                     prior_access_level = access_level, access_level = 'banned', \
                     ban_reason = ?, last_seen = ?, updated_at = ? WHERE server_id = ? AND steam_id = ?",
                )
                .bind(reason.as_deref())
                .bind(now_iso())
                .bind(now_iso())
                .bind(&server.id)
                .bind(&player.steam_id)
                .execute(&state.db)
                .await?;
            }
        }
        "unban" => {
            if server.is_running() {
                let output = state
                    .runtime
                    .rcon(&server, &format!("unbanuser {}", rcon_arg(&player.name)))
                    .await?;
                response_message = output.trim().to_string();
            }
            if let Some(mock) = &state.mock {
                mock.set_banned(&server.id, &player.steam_id, false);
            }
            sqlx::query(
                "UPDATE players SET banned = 0, \
                 access_level = CASE WHEN prior_access_level IN ('admin','moderator','user') \
                    THEN prior_access_level ELSE 'user' END, \
                 prior_access_level = NULL, ban_reason = NULL, \
                 updated_at = ? WHERE server_id = ? AND steam_id = ?",
            )
            .bind(now_iso())
            .bind(&server.id)
            .bind(&player.steam_id)
            .execute(&state.db)
            .await?;
            if response_message.is_empty() {
                response_message = format!("Player {} unbanned", player.name);
            }
            state.logs.push(
                &server.id,
                "admin",
                "panel",
                &format!("{actor} unbanned {}", player.name),
            );
        }
        "whitelist_add" | "whitelist_remove" => {
            let add = action == "whitelist_add";
            let identity = player.username.as_deref().unwrap_or(&player.name);
            let command = whitelist_command(add, identity, &player.steam_id);
            if server.is_running() {
                state.runtime.rcon(&server, &command).await?;
            }
            let update = sqlx::query(
                "UPDATE players SET whitelisted = ?, updated_at = ? WHERE server_id = ? AND steam_id = ?",
            )
            .bind(i64::from(add))
            .bind(now_iso())
            .bind(&server.id)
            .bind(&player.steam_id)
            .execute(&state.db)
            .await;
            if let Err(err) = update {
                let compensation = if add {
                    whitelist_command(false, identity, &player.steam_id)
                } else {
                    whitelist_command(true, identity, &player.steam_id)
                };
                let compensation_result = if server.is_running() {
                    state.runtime.rcon(&server, &compensation).await
                } else {
                    Ok(String::new())
                };
                let message = match compensation_result {
                    Ok(_) => format!(
                        "Whitelist database update failed; RCON change was rolled back: {err}"
                    ),
                    Err(comp_err) => format!(
                        "Whitelist database update failed and RCON rollback failed: {err}; {comp_err}"
                    ),
                };
                state.logs.push(&server.id, "error", "panel", &message);
                state
                    .audit(
                        actor,
                        &format!("player.{action}"),
                        &format!("{} ({})", player.name, player.steam_id),
                        "failure",
                        Some(&message),
                        ip,
                    )
                    .await;
                return Err(AppError::internal(message));
            }
            if let Err(err) = sync_whitelist_file(state, &server).await {
                tracing::warn!(error = %err, "could not write whitelist file");
            }
            response_message = format!(
                "{} {} the whitelist",
                player.name,
                if add { "added to" } else { "removed from" }
            );
            state.logs.push(
                &server.id,
                "admin",
                "panel",
                &format!(
                    "{actor} {} whitelist for {}",
                    if add { "added" } else { "removed" },
                    player.name
                ),
            );
        }
        "make_admin" | "remove_admin" => {
            let level = if action == "make_admin" {
                "admin"
            } else {
                "user"
            };
            if server.is_running() {
                let output = state
                    .runtime
                    .rcon(
                        &server,
                        &format!("setaccesslevel {} {}", rcon_arg(&player.name), level),
                    )
                    .await?;
                response_message = output.trim().to_string();
            }
            sqlx::query(
                "UPDATE players SET access_level = ?, updated_at = ? \
                 WHERE server_id = ? AND steam_id = ?",
            )
            .bind(level)
            .bind(now_iso())
            .bind(&server.id)
            .bind(&player.steam_id)
            .execute(&state.db)
            .await?;
            if response_message.is_empty() {
                response_message = format!(
                    "{} is now {}",
                    player.name,
                    if level == "admin" {
                        "an admin"
                    } else {
                        "a regular user"
                    }
                );
            }
            state.logs.push(
                &server.id,
                "admin",
                "panel",
                &format!("{actor} set access level of {} to {}", player.name, level),
            );
        }
        other => {
            return Err(AppError::bad_request(
                "INVALID_ACTION",
                format!(
                    "Unknown action '{other}'. Use kick, ban, unban, whitelist_add, \
                     whitelist_remove, make_admin or remove_admin."
                ),
            ))
        }
    }

    state
        .audit(
            actor,
            &format!("player.{action}"),
            &format!("{} ({})", player.name, player.steam_id),
            "success",
            reason.as_deref(),
            ip,
        )
        .await;

    let updated = sqlx::query_as::<_, PlayerRow>(
        "SELECT * FROM players WHERE server_id = ? AND steam_id = ?",
    )
    .bind(&server.id)
    .bind(&player.steam_id)
    .fetch_one(&state.db)
    .await?;
    Ok(PlayerActionResponse {
        ok: true,
        message: response_message,
        player: updated.to_dto(),
    })
}

pub async fn broadcast(
    state: &AppState,
    server_id: &str,
    body: BroadcastBody,
    actor: &str,
    ip: Option<&str>,
) -> Result<BroadcastResponse, AppError> {
    let message = sanitize_single_line(&body.message, 500);
    if message.is_empty() {
        return Err(AppError::validation(
            "Message is required",
            json!([{ "field": "message", "message": "Message is required" }]),
        ));
    }
    let server = state.server_by_id(server_id).await?;
    if !server.is_running() {
        return Err(AppError::conflict(
            "SERVER_STOPPED",
            "Server must be running to broadcast",
        ));
    }
    let output = state
        .runtime
        .rcon(&server, &format!("servermsg {}", rcon_arg(&message)))
        .await?;
    state.logs.push(
        &server.id,
        "admin",
        "panel",
        &format!("Broadcast: {message}"),
    );
    state
        .audit(
            actor,
            "server.broadcast",
            &server.name,
            "success",
            Some(&message),
            ip,
        )
        .await;
    Ok(BroadcastResponse {
        ok: true,
        message: if output.trim().is_empty() {
            "Broadcast sent".to_string()
        } else {
            output.trim().to_string()
        },
    })
}

/// Best-effort import of a PZ `whitelist.txt` (Steam IDs or usernames) into the
/// panel database. Panel edits are never removed by this merge.
async fn merge_whitelist_file(state: &AppState, server: &ServerRow) {
    let contents = match state
        .runtime
        .read_server_file(server, "Server/whitelist.txt")
        .await
    {
        Ok(Some(contents)) => contents,
        _ => return,
    };
    for line in contents.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let _ = sqlx::query(
            "UPDATE players SET whitelisted = 1, updated_at = ? WHERE server_id = ?              AND (steam_id = ? OR username = ? COLLATE NOCASE OR name = ? COLLATE NOCASE)",
        )
        .bind(now_iso())
        .bind(&server.id)
        .bind(line)
        .bind(line)
        .bind(line)
        .execute(&state.db)
        .await;
    }
}

fn whitelist_command(add: bool, identity: &str, steam_id: &str) -> String {
    if add {
        format!("adduser {} {}", rcon_arg(identity), rcon_arg(steam_id))
    } else {
        format!("removeuser {}", rcon_arg(identity))
    }
}

async fn sync_whitelist_file(state: &AppState, server: &ServerRow) -> Result<(), AppError> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT steam_id FROM players WHERE server_id = ? AND whitelisted = 1 ORDER BY name",
    )
    .bind(&server.id)
    .fetch_all(&state.db)
    .await?;
    let content = ids.join("\n") + if ids.is_empty() { "" } else { "\n" };
    state
        .runtime
        .write_server_file(server, "Server/whitelist.txt", &content)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist_uses_adduser_and_removeuser() {
        assert_eq!(
            whitelist_command(true, "marcus", "76561198098765432"),
            "adduser \"marcus\" \"76561198098765432\""
        );
        assert_eq!(
            whitelist_command(false, "marcus", "76561198098765432"),
            "removeuser \"marcus\""
        );
    }
}
