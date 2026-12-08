//! Plugin-local state of the bus inspector panel.

use std::sync::{Mutex, OnceLock};

/// How many recent messages the log keeps.
pub const MAX_MSGS: usize = 500;

/// One logged bus message. The payload is kept as lossy UTF-8 text for
/// display and resend.
#[derive(Debug, Clone)]
pub struct Msg {
    pub sender: String,
    pub topic: String,
    pub payload: String,
}

pub struct State {
    /// Recent messages, oldest first (all topics, via the wildcard).
    pub msgs: Vec<Msg>,
    /// (topic, subscriber count) of every known topic, from `bus.snapshot`.
    pub topics: Vec<(String, usize)>,
    /// Draft topic / payload for the Publish form.
    pub topic_input: String,
    pub payload_input: String,
    /// Message list filters.
    pub filter_text: String,
    pub filter_topic: Option<String>,
    /// Show internal service traffic (log feed, snapshots, requests).
    pub show_service: bool,
}

impl State {
    fn new() -> Self {
        Self {
            msgs: Vec::new(),
            topics: Vec::new(),
            topic_input: "demo.topic".to_string(),
            payload_input: "{\"hello\":\"world\"}".to_string(),
            filter_text: String::new(),
            filter_topic: None,
            show_service: false,
        }
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mutex = STATE.get_or_init(|| Mutex::new(State::new()));
    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// Logs one message from the wildcard feed, capping the buffer.
pub fn push_msg(sender: String, topic: String, payload: String) {
    with(|s| {
        s.msgs.push(Msg { sender, topic, payload });
        if s.msgs.len() > MAX_MSGS {
            let excess = s.msgs.len() - MAX_MSGS;
            s.msgs.drain(0..excess);
        }
    });
}

/// Updates the known topic list from a `bus.snapshot` payload.
pub fn apply_topics(payload: &[u8]) {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(payload) else {
        return;
    };
    let Some(topics) = value.get("topics").cloned() else { return };
    let Ok(topics) = serde_json::from_value::<Vec<(String, usize)>>(topics) else { return };
    with(|s| s.topics = topics);
}
