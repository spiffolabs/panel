use serde_json::Value;
use tokio::sync::broadcast;

use crate::models::GlobalEvent;
use crate::util::now_iso;

#[derive(Debug, Clone)]
pub struct EventHub {
    tx: broadcast::Sender<GlobalEvent>,
}

impl EventHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(512);
        Self { tx }
    }

    pub fn emit(&self, event_type: &str, payload: Value) {
        let event_type = match event_type {
            "server.updated" | "backup.updated" | "alert" => event_type,
            _ => "event",
        };
        let event = GlobalEvent {
            event_type: event_type.to_string(),
            payload,
            ts: now_iso(),
        };
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<GlobalEvent> {
        self.tx.subscribe()
    }
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_generic_event_type() {
        let hub = EventHub::new();
        let mut rx = hub.subscribe();
        hub.emit("server.updated", serde_json::json!({"id":"s"}));
        assert_eq!(rx.try_recv().unwrap().event_type, "server.updated");
        hub.emit("some.custom.event", serde_json::json!({"x":1}));
        assert_eq!(rx.try_recv().unwrap().event_type, "event");
    }
}
