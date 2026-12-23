use std::collections::HashMap;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::models::WorkshopItemDto;
use crate::util::{iso, sanitize_single_line};

#[derive(Debug, Clone)]
pub struct SteamClient {
    http: reqwest::Client,
    base: String,
}

impl SteamClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(8))
                .user_agent("SpiffoPanel/0.1 (+https://github.com/spiffo-labs/panel)")
                .build()
                .unwrap_or_default(),
            base: "https://api.steampowered.com".to_string(),
        }
    }

    /// GetPublishedFileDetails does not require an API key.
    pub async fn published_file_details(
        &self,
        ids: &[String],
    ) -> Result<Vec<WorkshopItemDto>, String> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut form: Vec<(String, String)> =
            vec![("itemcount".to_string(), ids.len().to_string())];
        for (idx, id) in ids.iter().enumerate() {
            form.push((format!("publishedfileids[{idx}]"), id.clone()));
        }
        let response = self
            .http
            .post(format!(
                "{}/ISteamRemoteStorage/GetPublishedFileDetails/v1/",
                self.base
            ))
            .form(&form)
            .send()
            .await
            .map_err(|e| format!("Steam request failed: {}", e.without_url()))?;
        if !response.status().is_success() {
            return Err(format!("Steam returned {}", response.status()));
        }
        let payload: Value = response
            .json()
            .await
            .map_err(|e| format!("Steam response was not JSON: {}", e.without_url()))?;
        let details = payload
            .get("response")
            .and_then(|r| r.get("publishedfiledetails"))
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(details.iter().filter_map(parse_item).collect())
    }

    pub async fn query_files(
        &self,
        api_key: &str,
        query: &str,
        page: i64,
    ) -> Result<(Vec<WorkshopItemDto>, i64), String> {
        let params = [
            ("key", api_key.to_string()),
            ("appid", "108600".to_string()),
            ("search_text", query.to_string()),
            ("page", page.clamp(1, 100).to_string()),
            ("numperpage", "20".to_string()),
            ("query_type", "9".to_string()),
            ("return_previews", "true".to_string()),
            ("return_short_description", "true".to_string()),
            ("return_tags", "true".to_string()),
        ];
        let response = self
            .http
            .get(format!(
                "{}/IPublishedFileService/QueryFiles/v1/",
                self.base
            ))
            .query(&params)
            .send()
            .await
            .map_err(|e| format!("Steam request failed: {}", e.without_url()))?;
        if !response.status().is_success() {
            return Err(format!("Steam returned {}", response.status()));
        }
        let payload: Value = response
            .json()
            .await
            .map_err(|e| format!("Steam response was not JSON: {}", e.without_url()))?;
        let response = payload.get("response").cloned().unwrap_or(Value::Null);
        let total = response
            .get("total")
            .and_then(|v| v.as_i64())
            .unwrap_or_default();
        let items = response
            .get("publishedfiledetails")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(parse_item).collect::<Vec<_>>())
            .unwrap_or_default();
        Ok((items, total))
    }

    pub async fn player_avatars(
        &self,
        api_key: &str,
        steam_ids: &[String],
    ) -> Result<HashMap<String, String>, String> {
        if steam_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let mut out = HashMap::new();
        for chunk in steam_ids.chunks(100) {
            let ids = chunk.join(",");
            let response = self
                .http
                .get(format!("{}/ISteamUser/GetPlayerSummaries/v2/", self.base))
                .query(&[("key", api_key), ("steamids", &ids)])
                .send()
                .await
                .map_err(|e| format!("Steam request failed: {}", e.without_url()))?;
            if !response.status().is_success() {
                return Err(format!("Steam returned {}", response.status()));
            }
            let payload: Value = response
                .json()
                .await
                .map_err(|e| format!("Steam response was not JSON: {}", e.without_url()))?;
            if let Some(players) = payload
                .get("response")
                .and_then(|r| r.get("players"))
                .and_then(|p| p.as_array())
            {
                for player in players {
                    let Some(steamid) = player.get("steamid").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let avatar = player
                        .get("avatarfull")
                        .or_else(|| player.get("avatarmedium"))
                        .or_else(|| player.get("avatar"))
                        .and_then(|v| v.as_str());
                    if let Some(avatar) = avatar.filter(|a| a.starts_with("https://")) {
                        out.insert(steamid.to_string(), avatar.to_string());
                    }
                }
            }
        }
        Ok(out)
    }
}

impl Default for SteamClient {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_item(value: &Value) -> Option<WorkshopItemDto> {
    if value
        .get("result")
        .and_then(|v| v.as_i64())
        .is_some_and(|result| result != 1)
    {
        return None;
    }
    let id = value
        .get("publishedfileid")
        .and_then(|v| v.as_str())
        .or_else(|| value.get("id").and_then(|v| v.as_str()))?
        .to_string();
    let title = value
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(&id)
        .to_string();
    let description = value
        .get("description")
        .or_else(|| value.get("short_description"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .chars()
        .take(4000)
        .collect();
    let preview_url = value
        .get("preview_url")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("https://"))
        .map(|s| s.to_string());
    let creator = value
        .get("creator")
        .map(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| v.to_string())
        })
        .unwrap_or_default();
    let subscriptions = value
        .get("subscriptions")
        .or_else(|| value.get("subscriptions_count"))
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0);
    let file_size = value
        .get("file_size")
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_u64().map(|u| u as i64))
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0);
    let updated_at = value
        .get("time_updated")
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
        .map(iso)
        .unwrap_or_else(crate::util::now_iso);
    let tags = value
        .get("tags")
        .and_then(|v| v.as_array())
        .map(|tags| {
            tags.iter()
                .filter_map(|tag| {
                    tag.get("tag")
                        .and_then(|v| v.as_str())
                        .or_else(|| tag.as_str())
                        .map(|s| sanitize_single_line(s, 40))
                })
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Some(WorkshopItemDto {
        id,
        title: sanitize_single_line(&title, 300),
        description,
        preview_url,
        creator,
        subscriptions,
        file_size,
        updated_at,
        tags,
    })
}
