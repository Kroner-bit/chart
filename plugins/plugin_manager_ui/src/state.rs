//! Plugin-local state of the plugin manager panel.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long the "Reloaded" badge stays visible next to a plugin (Phase 5).
pub(crate) const RELOAD_BADGE: Duration = Duration::from_secs(3);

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
    #[serde(default)]
    pub auto_reload: bool,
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
    #[serde(default)]
    pub reloading: bool,
}

pub struct State {
    pub registry: Registry,
    /// Latest `host.status` text ("Plugin loaded", errors, ...).
    pub status: String,
    /// (plugin name, when its "Reloaded" badge appeared). Cleared after
    /// [`RELOAD_BADGE`] so the panel shows the badge for 3 seconds.
    pub reloaded: Option<(String, Instant)>,
}

impl State {
    fn new() -> Self {
        Self {
            registry: Registry::default(),
            status: String::new(),
            reloaded: None,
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
/// `Reloaded <name>` messages also arm the 3-second "Reloaded" badge.
pub fn apply_status(payload: &[u8]) {
    if let Ok(text) = serde_json::from_slice::<String>(payload) {
        with(|s| {
            if let Some(name) = text.strip_prefix("Reloaded ") {
                let name = name.trim().to_string();
                if !name.is_empty() {
                    s.reloaded = Some((name, Instant::now()));
                }
            }
            s.status = text;
        });
    }
}

/// True while a "Reloaded" badge is showing (drives the 250 ms render loop
/// so the badge disappears on time).
pub fn badge_active() -> bool {
    with(|s| {
        if let Some((_, at)) = &s.reloaded {
            if at.elapsed() < RELOAD_BADGE {
                return true;
            }
            s.reloaded = None;
        }
        false
    })
}
