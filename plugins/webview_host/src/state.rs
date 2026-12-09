//! Plugin-local state of the webview host panel.

use std::sync::{Mutex, OnceLock};

pub struct State {
    /// Draft URL in the panel's input field.
    pub url: String,
    /// Last opened content (for a short status line).
    pub last_opened: String,
}

impl State {
    fn new() -> Self {
        Self {
            url: "https://www.google.com".to_string(),
            last_opened: String::new(),
        }
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mutex = STATE.get_or_init(|| Mutex::new(State::new()));
    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}
