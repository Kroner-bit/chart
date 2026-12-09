//! Bus wiring: the `process.snapshot` feed and the panel's interaction events.

use crate::{state, ui};
use kroner_plugin_api::support;
use std::ffi::{c_char, c_void};

/// Kernel topics this plugin consumes.
pub const SNAPSHOT: &str = "process.snapshot";
pub const KILL_REQUEST: &str = "process.kill";
pub const UNLOAD_REQUEST: &str = "plugin.unload";

pub fn topics() -> Vec<String> {
    vec![
        kroner_plugin_api::ui_event_topic(ui::PANEL_ID),
        SNAPSHOT.to_string(),
    ]
}

extern "C" fn on_bus_event(
    _user_data: *mut c_void,
    _sender: *const c_char,
    topic: *const c_char,
    payload: *const u8,
    payload_len: usize,
) {
    let Some(topic) = (unsafe { support::event_topic(topic) }) else { return };
    let payload = unsafe { support::event_payload(payload, payload_len) };

    if topic == kroner_plugin_api::ui_event_topic(ui::PANEL_ID) {
        handle_ui_event(&payload);
    } else if topic == SNAPSHOT {
        state::apply_snapshot(&payload);
        crate::mark_dirty();
    }
}

fn handle_ui_event(payload: &[u8]) {
    let Some(ev) = support::decode_event(payload) else { return };
    match (ev.widget_id.as_str(), ev.kind.as_str()) {
        (ui::W_FILTER, "submit") | (ui::W_FILTER, "change") => {
            if let Some(text) = ev.value.as_str() {
                state::with(|s| s.filter = text.to_string());
                crate::mark_dirty();
            }
        }
        (ui::W_KILL, "click") => {
            // Row key: the pid string for kill rows, the plugin path for
            // unload rows.
            if let Some(pid) = ev.value.as_str().and_then(|s| s.parse::<u32>().ok()) {
                support::publish(KILL_REQUEST, &kroner_plugin_api::serde_json::json!({ "pid": pid }));
            }
        }
        (ui::W_UNLOAD, "click") => {
            if let Some(path) = ev.value.as_str() {
                support::publish(UNLOAD_REQUEST, &kroner_plugin_api::serde_json::json!({ "path": path }));
            }
        }
        _ => {}
    }
}

pub fn subscribe_all() {
    for topic in topics() {
        support::subscribe(&topic, on_bus_event, std::ptr::null_mut());
    }
}
