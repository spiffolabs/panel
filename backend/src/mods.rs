use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;
use crate::models::{
    ModsAddResponse, ModsRefreshResponse, ModsResponse, ModsUpdateResponse, ServerRow,
    WorkshopItemDto, WorkshopSearchResponse,
};
use crate::state::AppState;
use crate::util::{now_iso, parse_iso, valid_workshop_id};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsAddBody {
    pub workshop_ids: Vec<String>,
    #[serde(default)]
    pub mod_ids: Option<HashMap<String, String>>,
    #[serde(default)]
    pub items: Option<Vec<ModIdEntry>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModIdEntry {
    pub workshop_id: String,
    pub mod_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsReplaceBody {
    pub workshop_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkshopSearchQuery {
    pub q: Option<String>,
    pub page: Option<i64>,
}

pub async fn list_mods(state: &AppState, server_id: &str) -> Result<ModsResponse, AppError> {
    let server = state.server_by_id(server_id).await?;
    let rows = state.mods(&server.id).await?;
    Ok(ModsResponse {
        items: rows.iter().map(|m| m.to_dto()).collect(),
        restart_required: server.restart_required != 0,
        steam_configured: state.steam_configured().await,
    })
}

fn explicit_mod_ids(body: &ModsAddBody) -> Result<HashMap<String, String>, AppError> {
    let mut hints = body.mod_ids.clone().unwrap_or_default();
    if let Some(items) = &body.items {
        for item in items {
            hints.insert(item.workshop_id.clone(), item.mod_id.clone());
        }
    }
    for (workshop_id, mod_id) in &hints {
        if !valid_workshop_id(workshop_id) {
            return Err(AppError::validation(
                format!("Invalid workshop ID '{workshop_id}'"),
                json!([{ "field": "modIds", "message": "Workshop ID must be numeric" }]),
            ));
        }
        if !valid_mod_id(mod_id) {
            return Err(AppError::validation(
                format!("Invalid internal mod ID '{mod_id}'"),
                json!([{ "field": "modIds", "message": "Characters must be letters, numbers, . _ -" }]),
            ));
        }
    }
    Ok(hints)
}

async fn resolve_internal_ids(
    state: &AppState,
    server: &ServerRow,
    ids: &[String],
    explicit: &HashMap<String, String>,
) -> (HashMap<String, String>, Vec<String>) {
    let missing: Vec<String> = ids
        .iter()
        .filter(|id| !explicit.contains_key(*id))
        .cloned()
        .collect();
    let scanned = if missing.is_empty() {
        HashMap::new()
    } else {
        state
            .runtime
            .resolve_mod_ids(server, &missing)
            .await
            .unwrap_or_default()
    };
    let mut resolved = HashMap::new();
    let mut warnings = Vec::new();
    for id in ids {
        if let Some(mod_id) = explicit.get(id) {
            resolved.insert(id.clone(), mod_id.clone());
        } else if let Some(mod_id) = scanned.get(id) {
            resolved.insert(id.clone(), mod_id.clone());
        } else if let Some(mod_id) = known_mod_id(id) {
            resolved.insert(id.clone(), mod_id);
        } else {
            resolved.insert(id.clone(), id.clone());
            warnings.push(format!(
                "Workshop item {id}: internal Mod ID not found; using the workshop ID as a fallback (the mod may not load)."
            ));
        }
    }
    (resolved, warnings)
}

pub async fn add_mods(
    state: &AppState,
    server_id: &str,
    body: ModsAddBody,
) -> Result<ModsAddResponse, AppError> {
    let server = state.server_by_id(server_id).await?;
    let ids = validate_ids(&body.workshop_ids)?;
    if ids.is_empty() {
        return Err(AppError::validation(
            "workshopIds must not be empty",
            json!([{ "field": "workshopIds", "message": "At least one ID is required" }]),
        ));
    }
    let existing: HashSet<String> = state
        .mods(&server.id)
        .await?
        .into_iter()
        .map(|m| m.workshop_id)
        .collect();
    let new_ids: Vec<String> = ids
        .iter()
        .filter(|id| !existing.contains(*id))
        .cloned()
        .collect();
    let explicit = explicit_mod_ids(&body)?;
    let (resolved, warnings) = resolve_internal_ids(state, &server, &ids, &explicit).await;
    let metadata = fetch_metadata(state, &new_ids).await;
    let mut order = state
        .mods(&server.id)
        .await?
        .iter()
        .map(|m| m.sort_order)
        .max()
        .unwrap_or(-1);
    let mut added = 0;
    for id in &new_ids {
        order += 1;
        let mod_id = resolved.get(id).cloned().unwrap_or_else(|| id.clone());
        if let Some(item) = metadata.iter().find(|m| &m.id == id) {
            cache_item(state, item).await;
            insert_mod(state, &server, item, order, &mod_id).await?;
        } else {
            let fallback = WorkshopItemDto {
                id: id.clone(),
                title: id.clone(),
                description: String::new(),
                preview_url: None,
                creator: String::new(),
                subscriptions: 0,
                file_size: 0,
                updated_at: now_iso(),
                tags: vec![],
            };
            insert_mod(state, &server, &fallback, order, &mod_id).await?;
        }
        added += 1;
    }
    let restart_required = sync_ini(state, &server).await?;
    let items = state
        .mods(&server.id)
        .await?
        .iter()
        .map(|m| m.to_dto())
        .collect();
    Ok(ModsAddResponse {
        items,
        added,
        restart_required,
        warnings,
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModEnabledBody {
    pub enabled: bool,
}

pub async fn set_mod_enabled(
    state: &AppState,
    server_id: &str,
    workshop_id: &str,
    enabled: bool,
) -> Result<ModsUpdateResponse, AppError> {
    if !valid_workshop_id(workshop_id) {
        return Err(AppError::bad_request(
            "INVALID_WORKSHOP_ID",
            "Invalid workshop ID",
        ));
    }
    let server = state.server_by_id(server_id).await?;
    let updated = sqlx::query(
        "UPDATE mods SET enabled = ?, updated_at = ? WHERE server_id = ? AND workshop_id = ?",
    )
    .bind(i64::from(enabled))
    .bind(now_iso())
    .bind(&server.id)
    .bind(workshop_id)
    .execute(&state.db)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found("MOD_NOT_FOUND", "Mod is not installed"));
    }
    let restart_required = sync_ini(state, &server).await?;
    let items = state
        .mods(&server.id)
        .await?
        .iter()
        .map(|m| m.to_dto())
        .collect();
    Ok(ModsUpdateResponse {
        items,
        restart_required,
        warnings: Vec::new(),
    })
}

pub async fn remove_mod(
    state: &AppState,
    server_id: &str,
    workshop_id: &str,
) -> Result<ModsUpdateResponse, AppError> {
    if !valid_workshop_id(workshop_id) {
        return Err(AppError::bad_request(
            "INVALID_WORKSHOP_ID",
            "Invalid workshop ID",
        ));
    }
    let server = state.server_by_id(server_id).await?;
    let deleted = sqlx::query("DELETE FROM mods WHERE server_id = ? AND workshop_id = ?")
        .bind(&server.id)
        .bind(workshop_id)
        .execute(&state.db)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::not_found("MOD_NOT_FOUND", "Mod is not installed"));
    }
    normalize_order(state, &server.id).await?;
    let restart_required = sync_ini(state, &server).await?;
    let items = state
        .mods(&server.id)
        .await?
        .iter()
        .map(|m| m.to_dto())
        .collect();
    Ok(ModsUpdateResponse {
        items,
        restart_required,
        warnings: Vec::new(),
    })
}

pub async fn replace_mods(
    state: &AppState,
    server_id: &str,
    body: ModsReplaceBody,
) -> Result<ModsUpdateResponse, AppError> {
    let server = state.server_by_id(server_id).await?;
    let ids = validate_ids(&body.workshop_ids)?;
    let existing = state.mods(&server.id).await?;
    let existing_ids: HashSet<String> = existing.iter().map(|m| m.workshop_id.clone()).collect();
    let new_ids: Vec<String> = ids
        .iter()
        .filter(|id| !existing_ids.contains(*id))
        .cloned()
        .collect();
    let (resolved, warnings) = resolve_internal_ids(state, &server, &ids, &HashMap::new()).await;
    let metadata = fetch_metadata(state, &new_ids).await;
    for id in &existing_ids {
        if !ids.contains(id) {
            sqlx::query("DELETE FROM mods WHERE server_id = ? AND workshop_id = ?")
                .bind(&server.id)
                .bind(id)
                .execute(&state.db)
                .await?;
        }
    }
    for (order, id) in ids.iter().enumerate() {
        let mod_id = resolved.get(id).cloned().unwrap_or_else(|| id.clone());
        if let Some(item) = metadata.iter().find(|m| &m.id == id) {
            cache_item(state, item).await;
            insert_mod(state, &server, item, order as i64, &mod_id).await?;
        } else {
            let updated = sqlx::query(
                "UPDATE mods SET sort_order = ?, mod_id = ?, updated_at = ? WHERE server_id = ? AND workshop_id = ?",
            )
            .bind(order as i64)
            .bind(&mod_id)
            .bind(now_iso())
            .bind(&server.id)
            .bind(id)
            .execute(&state.db)
            .await?;
            if updated.rows_affected() == 0 {
                let fallback = WorkshopItemDto {
                    id: id.clone(),
                    title: id.clone(),
                    description: String::new(),
                    preview_url: None,
                    creator: String::new(),
                    subscriptions: 0,
                    file_size: 0,
                    updated_at: now_iso(),
                    tags: vec![],
                };
                insert_mod(state, &server, &fallback, order as i64, &mod_id).await?;
            }
        }
    }
    normalize_order(state, &server.id).await?;
    let restart_required = sync_ini(state, &server).await?;
    let items = state
        .mods(&server.id)
        .await?
        .iter()
        .map(|m| m.to_dto())
        .collect();
    Ok(ModsUpdateResponse {
        items,
        restart_required,
        warnings,
    })
}

pub async fn refresh_mods(
    state: &AppState,
    server_id: &str,
) -> Result<ModsRefreshResponse, AppError> {
    let server = state.server_by_id(server_id).await?;
    let rows = state.mods(&server.id).await?;
    let ids: Vec<String> = rows.iter().map(|m| m.workshop_id.clone()).collect();
    let (resolved, mut warnings) =
        resolve_internal_ids(state, &server, &ids, &HashMap::new()).await;
    let details = state
        .steam
        .published_file_details(&ids)
        .await
        .unwrap_or_default();
    let mut updated = 0;
    for item in &details {
        if item.title == item.id {
            continue;
        }
        cache_item(state, item).await;
        let result = sqlx::query(
            "UPDATE mods SET name = ?, author = ?, description = ?, preview_url = ?, \
             size_bytes = ?, updated_at = ?, fetched_at = ? WHERE server_id = ? AND workshop_id = ?",
        )
        .bind(&item.title)
        .bind(&item.creator)
        .bind(&item.description)
        .bind(&item.preview_url)
        .bind(item.file_size)
        .bind(&item.updated_at)
        .bind(now_iso())
        .bind(&server.id)
        .bind(&item.id)
        .execute(&state.db)
        .await?;
        if result.rows_affected() > 0 {
            updated += 1;
        }
    }
    for (workshop_id, mod_id) in &resolved {
        sqlx::query(
            "UPDATE mods SET mod_id = ?, updated_at = ? WHERE server_id = ? AND workshop_id = ?",
        )
        .bind(mod_id)
        .bind(now_iso())
        .bind(&server.id)
        .bind(workshop_id)
        .execute(&state.db)
        .await?;
    }
    // Refresh is also the recovery path for a Mods= list that used workshop
    // IDs as fallbacks.
    sync_ini(state, &server).await?;
    let items = state
        .mods(&server.id)
        .await?
        .iter()
        .map(|m| m.to_dto())
        .collect();
    warnings.sort();
    warnings.dedup();
    Ok(ModsRefreshResponse {
        items,
        updated,
        warnings,
    })
}

pub async fn search_workshop(
    state: &AppState,
    query: WorkshopSearchQuery,
) -> WorkshopSearchResponse {
    let Some(key) = state.steam_key().await else {
        return WorkshopSearchResponse {
            items: vec![],
            total: 0,
            steam_configured: false,
        };
    };
    let q = query
        .q
        .as_deref()
        .map(|v| v.trim().chars().take(200).collect::<String>())
        .unwrap_or_default();
    let q = q.as_str();
    if q.is_empty() {
        return WorkshopSearchResponse {
            items: vec![],
            total: 0,
            steam_configured: true,
        };
    }
    match state
        .steam
        .query_files(&key, q, query.page.unwrap_or(1))
        .await
    {
        Ok((items, total)) => {
            for item in &items {
                cache_item(state, item).await;
            }
            WorkshopSearchResponse {
                items,
                total,
                steam_configured: true,
            }
        }
        Err(err) => {
            tracing::warn!(error = %err, "Steam workshop search failed");
            WorkshopSearchResponse {
                items: vec![],
                total: 0,
                steam_configured: true,
            }
        }
    }
}

pub async fn workshop_item(state: &AppState, id: &str) -> Result<WorkshopItemDto, AppError> {
    if !valid_workshop_id(id) {
        return Err(AppError::bad_request(
            "INVALID_WORKSHOP_ID",
            "Invalid workshop ID",
        ));
    }
    if let Some(cached) = cached_item(state, id).await {
        if cached.1 {
            return Ok(cached.0);
        }
    }
    match state.steam.published_file_details(&[id.to_string()]).await {
        Ok(mut items) => {
            if let Some(item) = items.pop() {
                cache_item(state, &item).await;
                Ok(item)
            } else if let Some((item, _)) = cached_item(state, id).await {
                Ok(item)
            } else {
                Err(AppError::not_found(
                    "WORKSHOP_ITEM_NOT_FOUND",
                    "Workshop item not found",
                ))
            }
        }
        Err(err) => {
            if let Some((item, _)) = cached_item(state, id).await {
                Ok(item)
            } else {
                Err(AppError::unavailable("STEAM_UNAVAILABLE", err))
            }
        }
    }
}

async fn fetch_metadata(state: &AppState, ids: &[String]) -> Vec<WorkshopItemDto> {
    if ids.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for id in ids {
        if let Some((item, _)) = cached_item(state, id).await {
            out.push(item);
        } else {
            missing.push(id.clone());
        }
    }
    if !missing.is_empty() {
        match state.steam.published_file_details(&missing).await {
            Ok(items) => {
                for item in items {
                    out.push(item);
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "Steam workshop metadata unavailable; using IDs");
            }
        }
    }
    out
}

async fn cached_item(state: &AppState, id: &str) -> Option<(WorkshopItemDto, bool)> {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT json, fetched_at FROM mods_cache WHERE workshop_id = ?")
            .bind(id)
            .fetch_optional(&state.db)
            .await
            .ok()?;
    let (json, fetched_at) = row?;
    let item: WorkshopItemDto = serde_json::from_str(&json).ok()?;
    let fresh = parse_iso(&fetched_at)
        .map(|ts| (chrono::Utc::now() - ts).num_hours() < 24)
        .unwrap_or(false);
    Some((item, fresh))
}

async fn cache_item(state: &AppState, item: &WorkshopItemDto) {
    if let Ok(json) = serde_json::to_string(item) {
        let _ = sqlx::query(
            "INSERT INTO mods_cache (workshop_id, json, fetched_at) VALUES (?, ?, ?) \
             ON CONFLICT(workshop_id) DO UPDATE SET json = excluded.json, fetched_at = excluded.fetched_at",
        )
        .bind(&item.id)
        .bind(json)
        .bind(now_iso())
        .execute(&state.db)
        .await;
    }
}

async fn insert_mod(
    state: &AppState,
    server: &ServerRow,
    item: &WorkshopItemDto,
    order: i64,
    mod_id: &str,
) -> Result<(), AppError> {
    let mod_id = mod_id.to_string();
    sqlx::query(
        "INSERT INTO mods (server_id, workshop_id, mod_id, name, author, description, \
         preview_url, version, enabled, sort_order, size_bytes, updated_at, fetched_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?) \
         ON CONFLICT(server_id, workshop_id) DO UPDATE SET \
         name = excluded.name, author = excluded.author, description = excluded.description, \
         preview_url = excluded.preview_url, sort_order = excluded.sort_order, \
         size_bytes = excluded.size_bytes, updated_at = excluded.updated_at, \
         fetched_at = excluded.fetched_at",
    )
    .bind(&server.id)
    .bind(&item.id)
    .bind(&mod_id)
    .bind(&item.title)
    .bind(&item.creator)
    .bind(&item.description)
    .bind(&item.preview_url)
    .bind(&item.updated_at)
    .bind(order)
    .bind(item.file_size)
    .bind(&item.updated_at)
    .bind(now_iso())
    .execute(&state.db)
    .await?;
    Ok(())
}

/// Parse PZ `mod.info` (key=value lines) and return its internal `id=`.
pub fn parse_mod_info_id(content: &str) -> Option<String> {
    for line in content.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("id") {
            continue;
        }
        let value = value.trim().trim_matches('"').trim();
        if !value.is_empty()
            && value.len() <= 100
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        {
            return Some(value.to_string());
        }
    }
    None
}

fn known_mod_id(workshop_id: &str) -> Option<String> {
    let id = match workshop_id {
        "2169435993" => "CraftHelper",
        "2616986064" => "MoreTraits",
        "2897447222" => "FRUsedCars",
        _ => return None,
    };
    Some(id.to_string())
}

pub async fn known_seed_mods() -> Vec<WorkshopItemDto> {
    vec![
        WorkshopItemDto {
            id: "2169435993".to_string(),
            title: "Craft Helper".to_string(),
            description:
                "Adds a searchable crafting helper panel with recipe trees and ingredient tracking."
                    .to_string(),
            preview_url: None,
            creator: "76561198000000001".to_string(),
            subscriptions: 412_000,
            file_size: 1_350_000,
            updated_at: "2025-11-04T10:12:00.000Z".to_string(),
            tags: vec!["Crafting".to_string(), "UI".to_string()],
        },
        WorkshopItemDto {
            id: "2616986064".to_string(),
            title: "More Traits".to_string(),
            description:
                "Adds over 100 new character traits with balanced positive and negative effects."
                    .to_string(),
            preview_url: None,
            creator: "76561198000000002".to_string(),
            subscriptions: 289_000,
            file_size: 980_000,
            updated_at: "2025-09-18T18:44:00.000Z".to_string(),
            tags: vec!["Traits".to_string(), "Character".to_string()],
        },
        WorkshopItemDto {
            id: "2897447222".to_string(),
            title: "Filibuster Rhymes' Used Cars".to_string(),
            description:
                "Adds dozens of era-appropriate used cars, vans and trucks to Knox County."
                    .to_string(),
            preview_url: None,
            creator: "76561198000000003".to_string(),
            subscriptions: 356_000,
            file_size: 42_900_000,
            updated_at: "2025-12-01T07:30:00.000Z".to_string(),
            tags: vec!["Vehicles".to_string(), "Map".to_string()],
        },
    ]
}

fn valid_mod_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn validate_ids(raw: &[String]) -> Result<Vec<String>, AppError> {
    if raw.len() > 200 {
        return Err(AppError::validation(
            "Too many workshop IDs (max 200)",
            json!([{ "field": "workshopIds", "message": "Limit exceeded" }]),
        ));
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for id in raw {
        let id = id.trim();
        if !valid_workshop_id(id) {
            return Err(AppError::validation(
                format!("Invalid workshop ID '{id}'"),
                json!([{ "field": "workshopIds", "message": "Must be numeric" }]),
            ));
        }
        if !seen.insert(id.to_string()) {
            continue;
        }
        out.push(id.to_string());
    }
    Ok(out)
}

async fn normalize_order(state: &AppState, server_id: &str) -> Result<(), AppError> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT workshop_id, sort_order FROM mods WHERE server_id = ? ORDER BY sort_order ASC, workshop_id ASC",
    )
    .bind(server_id)
    .fetch_all(&state.db)
    .await?;
    for (idx, (id, _)) in rows.iter().enumerate() {
        sqlx::query("UPDATE mods SET sort_order = ? WHERE server_id = ? AND workshop_id = ?")
            .bind(idx as i64)
            .bind(server_id)
            .bind(id)
            .execute(&state.db)
            .await?;
    }
    Ok(())
}

async fn sync_ini(state: &AppState, server: &ServerRow) -> Result<bool, AppError> {
    let mods = state.mods(&server.id).await?;
    let workshop_items = mods
        .iter()
        .map(|m| m.workshop_id.clone())
        .collect::<Vec<_>>()
        .join(";");
    let mod_ids = mods
        .iter()
        .filter(|m| m.enabled != 0)
        .map(|m| {
            if m.mod_id.is_empty() {
                m.workshop_id.clone()
            } else {
                m.mod_id.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(";");
    let store = crate::config_service::ConfigStore::new(
        state.runtime.as_ref(),
        server,
        &state.cfg.data_dir,
    );
    let mut ini = store.load_ini().await?;
    ini.set("WorkshopItems", &workshop_items);
    ini.set("Mods", &mod_ids);
    state
        .runtime
        .write_server_file(server, &store.ini_rel(), &ini.raw())
        .await?;
    let restart_required = server.is_running();
    state
        .set_restart_required(&server.id, restart_required)
        .await?;
    Ok(restart_required)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_internal_mod_info_id() {
        assert_eq!(
            parse_mod_info_id("name=More Traits\nid=MoreTraits\n"),
            Some("MoreTraits".to_string())
        );
        assert_eq!(parse_mod_info_id("name = No ID\n"), None);
        assert_eq!(parse_mod_info_id("id=../evil"), None);
    }
}
