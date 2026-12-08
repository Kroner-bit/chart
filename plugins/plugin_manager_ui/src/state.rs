//! Plugin-local state of the plugin manager panel.

use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Registry {
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub available: Vec<Entry>,
    #[serde(default)]
    pub loaded: Vec<Loaded>,
    #[serde(default)]
    pub autostart: Vec<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub is_python: bool,
    #[serde(default)]
    pub loaded: bool,
    #[serde(default)]
    pub pending: bool,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Loaded {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub is_python: bool,
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub topics: Vec<String>,
}

pub struct State {
    pub registry: Registry,
    /// Latest `host.status` text ("Plugin loaded", errors, ...).
    pub status: String,
}

impl State {
    fn new() -> Self {
        Self {
            registry: Registry::default(),
            status: String::new(),
        }
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mutex = STATE.get_or_init(|| Mutex::new(State::new()));
    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// Replaces the registry from a `plugin.registry` payload.
pub fn apply_registry(payload: &[u8]) {
    if let Ok(registry) = serde_json::from_slice::<Registry>(payload) {
        with(|s| s.registry = registry);
    }
}

/// Replaces the status text from a `host.status` payload (a JSON string).
pub fn apply_status(payload: &[u8]) {
    if let Ok(text) = serde_json::from_slice::<String>(payload) {
        with(|s| s.status = text);
    }
}
