use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, RwLock};

use tokio::sync::broadcast;

use crate::models::LogLine;
use crate::util::now_iso;

const MAX_LINES: usize = 2000;
const MAX_LINE_BYTES: usize = 16 * 1024;

struct Ring {
    lines: VecDeque<LogLine>,
    next_id: i64,
}

struct ServerLogs {
    ring: Mutex<Ring>,
    tx: broadcast::Sender<LogLine>,
}

#[derive(Default)]
pub struct LogStore {
    servers: RwLock<HashMap<String, Arc<ServerLogs>>>,
}

impl LogStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn server(&self, server_id: &str) -> Arc<ServerLogs> {
        if let Ok(map) = self.servers.read() {
            if let Some(entry) = map.get(server_id) {
                return entry.clone();
            }
        }
        let mut map = self.servers.write().unwrap_or_else(|e| e.into_inner());
        map.entry(server_id.to_string())
            .or_insert_with(|| {
                let (tx, _) = broadcast::channel(512);
                Arc::new(ServerLogs {
                    ring: Mutex::new(Ring {
                        lines: VecDeque::with_capacity(256),
                        next_id: 1,
                    }),
                    tx,
                })
            })
            .clone()
    }

    pub fn push(&self, server_id: &str, level: &str, source: &str, message: &str) -> LogLine {
        let server = self.server(server_id);
        let mut ring = server.ring.lock().unwrap_or_else(|e| e.into_inner());
        let message = if message.len() > MAX_LINE_BYTES {
            let mut end = MAX_LINE_BYTES;
            while end > 0 && !message.is_char_boundary(end) {
                end -= 1;
            }
            format!("{}…", &message[..end])
        } else {
            message.to_string()
        };
        let line = LogLine {
            id: ring.next_id,
            ts: now_iso(),
            level: level.to_string(),
            source: source.to_string(),
            message,
            server_id: Some(server_id.to_string()),
        };
        ring.next_id += 1;
        ring.lines.push_back(line.clone());
        while ring.lines.len() > MAX_LINES {
            ring.lines.pop_front();
        }
        drop(ring);
        let _ = server.tx.send(line.clone());
        line
    }

    pub fn push_classified(&self, server_id: &str, source: &str, message: &str) -> LogLine {
        let level = classify(message);
        self.push(server_id, level, source, message)
    }

    /// Split a block of text into normalized lines, recording each one.
    pub fn push_text(&self, server_id: &str, source: &str, text: &str) -> Vec<LogLine> {
        let mut out = Vec::new();
        for raw in text.lines() {
            let line = normalize_docker_line(raw);
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            out.push(self.push_classified(server_id, source, trimmed));
        }
        out
    }

    pub fn subscribe(&self, server_id: &str) -> broadcast::Receiver<LogLine> {
        self.server(server_id).tx.subscribe()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn history(
        &self,
        server_id: &str,
        limit: usize,
        before: Option<i64>,
        levels: &[String],
        sources: &[String],
        search: Option<&str>,
    ) -> (Vec<LogLine>, Option<String>) {
        let server = self.server(server_id);
        let ring = server.ring.lock().unwrap_or_else(|e| e.into_inner());
        let needle = search.map(|s| s.to_ascii_lowercase());
        let mut matched: Vec<&LogLine> = ring
            .lines
            .iter()
            .filter(|line| before.is_none_or(|cursor| line.id < cursor))
            .filter(|line| levels.is_empty() || levels.iter().any(|l| l == &line.level))
            .filter(|line| sources.is_empty() || sources.iter().any(|s| s == &line.source))
            .filter(|line| {
                needle
                    .as_ref()
                    .is_none_or(|n| line.message.to_ascii_lowercase().contains(n))
            })
            .collect();
        let total = matched.len();
        let start = total.saturating_sub(limit);
        matched = matched.split_off(start);
        let next_cursor = if start > 0 {
            matched.first().map(|line| line.id.to_string())
        } else {
            None
        };
        (matched.into_iter().cloned().collect(), next_cursor)
    }

    pub fn clear(&self, server_id: &str) -> usize {
        let server = self.server(server_id);
        let mut ring = server.ring.lock().unwrap_or_else(|e| e.into_inner());
        let count = ring.lines.len();
        ring.lines.clear();
        count
    }

    pub fn count(&self, server_id: &str) -> usize {
        let server = self.server(server_id);
        let ring = server.ring.lock().unwrap_or_else(|e| e.into_inner());
        ring.lines.len()
    }

    pub fn forget(&self, server_id: &str) {
        let mut map = self.servers.write().unwrap_or_else(|e| e.into_inner());
        map.remove(server_id);
    }
}

pub fn classify(message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    if lower.contains(" error")
        || lower.starts_with("error")
        || lower.contains("exception")
        || lower.contains("severe")
        || lower.contains("failed")
        || lower.contains("stack trace")
    {
        return "error";
    }
    if lower.contains("warn") || lower.contains("deprecated") {
        return "warn";
    }
    if lower.contains("debug") || lower.starts_with("dbg") {
        return "debug";
    }
    if lower.starts_with("[admin]")
        || lower.contains("admin command")
        || lower.contains("setaccesslevel")
        || lower.contains("kickuser")
        || lower.contains("banuser")
    {
        return "admin";
    }
    if lower.contains("chat:")
        || lower.contains("[chat]")
        || lower.contains(" said:")
        || lower.starts_with("server: chat")
    {
        return "chat";
    }
    if lower.contains("server started")
        || lower.starts_with("***")
        || lower.contains("saving")
        || lower.contains("world saved")
        || lower.contains("loading world")
        || lower.contains("shutdown")
    {
        return "system";
    }
    "info"
}

/// Docker returns `RFC3339 message` when timestamps are requested. Strip the
/// timestamp while keeping the original message; older images prefix lines with
/// `[date time]` which is also removed.
pub fn normalize_docker_line(raw: &str) -> String {
    let line = crate::util::strip_ansi(raw);
    let trimmed = line.trim_end_matches(['\r', '\n']);
    if let Some((prefix, rest)) = trimmed.split_once(' ') {
        if prefix.len() >= 20 && prefix.contains('T') && crate::util::parse_iso(prefix).is_some() {
            return rest.trim_start().to_string();
        }
        if prefix.starts_with('[') && prefix.ends_with(']') && prefix.contains(':') {
            return rest.trim_start().to_string();
        }
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_caps_and_paginates() {
        let store = LogStore::new();
        for i in 0..2100 {
            store.push("s1", "info", "server", &format!("line {i}"));
        }
        assert_eq!(store.count("s1"), 2000);
        let (items, cursor) = store.history("s1", 10, None, &[], &[], None);
        assert_eq!(items.len(), 10);
        assert_eq!(items.last().unwrap().message, "line 2099");
        assert!(cursor.is_some());
        let cursor_id = cursor.unwrap().parse::<i64>().unwrap();
        assert_eq!(items.first().unwrap().id, cursor_id);
        let (older, _) = store.history("s1", 10, Some(cursor_id), &[], &[], None);
        assert_eq!(older.last().unwrap().id, cursor_id - 1);
    }

    #[test]
    fn filters_level_and_search() {
        let store = LogStore::new();
        store.push("s", "info", "server", "hello world");
        store.push("s", "error", "server", "boom happened");
        store.push("s", "chat", "server", "Rick: hello there");
        let (items, _) = store.history("s", 10, None, &["error".to_string()], &[], None);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].level, "error");
        let (items, _) = store.history("s", 10, None, &[], &[], Some("HELLO"));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn truncates_oversized_lines() {
        let store = LogStore::new();
        let huge = "x".repeat(MAX_LINE_BYTES + 500);
        let line = store.push("s", "info", "server", &huge);
        assert!(line.message.len() <= MAX_LINE_BYTES + 3);
        assert!(line.message.ends_with('…'));
        let (items, _) = store.history("s", 10, None, &[], &[], None);
        assert_eq!(items.len(), 1);
        assert!(items[0].message.len() <= MAX_LINE_BYTES + 3);
    }

    #[test]
    fn filters_by_source() {
        let store = LogStore::new();
        store.push("s", "info", "server", "world loaded");
        store.push("s", "info", "rcon", "players");
        store.push("s", "info", "panel", "backup queued");
        let (items, _) = store.history("s", 10, None, &[], &["rcon".to_string()], None);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source, "rcon");
        let (items, _) = store.history(
            "s",
            10,
            None,
            &[],
            &["server".to_string(), "panel".to_string()],
            Some("e"),
        );
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn classifies_levels() {
        assert_eq!(classify("ERROR: java.lang.Exception"), "error");
        assert_eq!(classify("WARN: deprecated option"), "warn");
        assert_eq!(classify("DEBUG: chunk tick"), "debug");
        assert_eq!(classify("Chat: Rick: hi"), "chat");
        assert_eq!(classify("[Admin] kicked user"), "admin");
        assert_eq!(classify("*** SERVER STARTED ***"), "system");
        assert_eq!(classify("LuaEventManager loaded"), "info");
    }

    #[test]
    fn strips_docker_timestamps() {
        assert_eq!(
            normalize_docker_line("2026-12-22T12:01:02.123456789Z *** SERVER STARTED ***"),
            "*** SERVER STARTED ***"
        );
    }
}
