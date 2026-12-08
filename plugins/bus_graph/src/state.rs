//! Plugin-local state of the bus graph panel.

use kroner_plugin_api::BusEdge;
use std::sync::{Mutex, OnceLock};

pub struct State {
    pub edges: Vec<BusEdge>,
    /// (subscriber, topic) pairs.
    pub subscriptions: Vec<(String, String)>,
    /// (topic, subscriber count) of every known topic.
    pub topics: Vec<(String, usize)>,
}

impl State {
    fn new() -> Self {
        Self {
            edges: Vec::new(),
            subscriptions: Vec::new(),
            topics: Vec::new(),
        }
    }

    pub fn total_msgs_per_sec(&self) -> f64 {
        self.edges.iter().map(|e| e.msgs_per_sec).sum()
    }

    pub fn total_bytes_per_sec(&self) -> f64 {
        self.edges.iter().map(|e| e.bytes_per_sec).sum()
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mutex = STATE.get_or_init(|| Mutex::new(State::new()));
    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// Replaces the state from a `bus.snapshot` payload.
pub fn apply_snapshot(payload: &[u8]) {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(payload) else { return };
    let edges = value
        .get("edges")
        .cloned()
        .and_then(|v| serde_json::from_value::<Vec<BusEdge>>(v).ok())
        .unwrap_or_default();
    let subscriptions = value
        .get("subscriptions")
        .cloned()
        .and_then(|v| serde_json::from_value::<Vec<(String, String)>>(v).ok())
        .unwrap_or_default();
    let topics = value
        .get("topics")
        .cloned()
        .and_then(|v| serde_json::from_value::<Vec<(String, usize)>>(v).ok())
        .unwrap_or_default();
    with(|s| {
        s.edges = edges;
        s.subscriptions = subscriptions;
        s.topics = topics;
    });
}
