use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use chrono::{Duration, Utc};

use crate::models::{HistoryPointDto, MetricPointDto, ServerRow, StatsDto};
use crate::util::{iso, parse_iso, round2};

#[derive(Debug, Clone)]
pub struct MetricPoint {
    pub ts: String,
    pub cpu_percent: f64,
    pub memory_used_mb: f64,
    pub players_online: i64,
    pub disk_gb: f64,
}

#[derive(Default)]
pub struct MetricsStore {
    inner: Mutex<HashMap<String, VecDeque<MetricPoint>>>,
}

impl MetricsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, server_id: &str, stats: &StatsDto) {
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let entry = map.entry(server_id.to_string()).or_default();
        entry.push_back(MetricPoint {
            ts: stats.sampled_at.clone(),
            cpu_percent: stats.cpu_percent,
            memory_used_mb: stats.memory_used_mb,
            players_online: stats.players_online,
            disk_gb: stats.disk_used_gb,
        });
        while entry.len() > 7000 {
            entry.pop_front();
        }
    }

    pub fn remove(&self, server_id: &str) {
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        map.remove(server_id);
    }

    pub fn seed(&self, server: &ServerRow, online: i64) {
        let now = Utc::now();
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let entry = map.entry(server.id.clone()).or_default();
        if !entry.is_empty() {
            return;
        }
        let hash = server.id.bytes().map(|b| b as f64).sum::<f64>();
        for step in (0..=288).rev() {
            let ts = now - Duration::minutes(step * 5);
            let phase = (step as f64 * 0.31) + hash;
            let cpu = (9.0 + phase.sin().abs() * 17.0 + (step % 7) as f64 * 0.8).clamp(2.0, 85.0);
            let mem = 1100.0 + (phase.cos().abs() * 700.0) + (step % 5) as f64 * 18.0;
            let players = ((online as f64 + (phase * 0.7).sin() * 2.4).round() as i64).max(0);
            entry.push_back(MetricPoint {
                ts: iso(ts),
                cpu_percent: round2(cpu),
                memory_used_mb: round2(mem.min(server.memory_mb as f64)),
                players_online: players,
                disk_gb: 0.8,
            });
        }
    }

    pub fn history(&self, server_id: &str, range: &str) -> Vec<HistoryPointDto> {
        let cutoff = Utc::now()
            - match range {
                "1h" => Duration::hours(1),
                _ => Duration::hours(24),
            };
        let map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = map.get(server_id) else {
            return Vec::new();
        };
        entry
            .iter()
            .filter(|point| parse_iso(&point.ts).is_some_and(|ts| ts >= cutoff))
            .map(|point| HistoryPointDto {
                ts: point.ts.clone(),
                cpu_percent: point.cpu_percent,
                memory_mb: point.memory_used_mb,
                players_online: point.players_online,
                disk_gb: point.disk_gb,
            })
            .collect()
    }

    pub fn recent(&self, server_id: &str, limit: usize) -> Vec<MetricPointDto> {
        let map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = map.get(server_id) else {
            return Vec::new();
        };
        let start = entry.len().saturating_sub(limit);
        entry
            .iter()
            .skip(start)
            .map(|point| MetricPointDto {
                ts: point.ts.clone(),
                cpu_percent: point.cpu_percent,
                memory_used_mb: point.memory_used_mb,
                players_online: point.players_online,
            })
            .collect()
    }

    pub fn latest(&self, server_id: &str) -> Option<MetricPoint> {
        let map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        map.get(server_id).and_then(|entry| entry.back().cloned())
    }

    pub fn cleanup(&self, max_age_hours: i64) {
        let cutoff = Utc::now() - Duration::hours(max_age_hours);
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for entry in map.values_mut() {
            while let Some(front) = entry.front() {
                let old = parse_iso(&front.ts).is_some_and(|ts| ts < cutoff);
                if old || entry.len() > 7000 {
                    entry.pop_front();
                } else {
                    break;
                }
            }
        }
    }
}
