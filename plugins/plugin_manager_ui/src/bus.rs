//! Bus wiring: the `plugin.registry` + `host.status` feeds and the panel's
//! interaction events.

use crate::{state, ui};
use kroner_plugin_api::support;
use std::ffi::{c_char, c_void};

/// Kernel topics this plugin consumes / requests.
pub const REGISTRY: &str = "plugin.registry";
pub const HOST_STATUS: &str = "host.status";
pub const LOAD_REQUEST: &str = "plugin.load";
pub const UNLOAD_REQUEST: &str = "plugin.unload";
pub const RELOAD_REQUEST: &str = "plugin.reload";
pub const AUTORELOAD_REQUEST: &str = "plugin.autoreload";
pub const REFRESH_REQUEST: &str = "plugin.refresh";

pub fn topics() -> Vec<String> {
    vec![
        kroner_plugin_api::ui_event_topic(ui::PANEL_ID),
        REGISTRY.to_string(),
        HOST_STATUS.to_string(),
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
    } else if topic == REGISTRY {
        state::apply_registry(&payload);
        crate::mark_dirty();
    } else if topic == HOST_STATUS {
        state::apply_status(&payload);
        crate::mark_dirty();
    }
}

fn handle_ui_event(payload: &[u8]) {
    let Some(ev) = support::decode_event(payload) else { return };
    match (ev.widget_id.as_str(), ev.kind.as_str()) {
        (ui::W_LOAD, "click") => {
            if let Some(path) = ev.value.as_str() {
                support::publish(LOAD_REQUEST, &serde_json::json!({ "path": path }));
            }
        }
        (ui::W_UNLOAD, "click") => {
            if let Some(path) = ev.value.as_str() {
                support::publish(UNLOAD_REQUEST, &serde_json::json!({ "path": path }));
            }
        }
        (ui::W_RELOAD, "click") => {
            if let Some(path) = ev.value.as_str() {
                support::publish(RELOAD_REQUEST, &serde_json::json!({ "path": path }));
            }
        }
        (ui::W_AUTO_RELOAD, "toggle") => {
            if let Some(enabled) = ev.value.as_bool() {
                support::publish(AUTORELOAD_REQUEST, &serde_json::json!({ "enabled": enabled }));
            }
        }
        (ui::W_REFRESH, "click") => {
            support::publish(REFRESH_REQUEST, &serde_json::json!({}));
        }
        _ => {}
    }
}

pub fn subscribe_all() {
    for topic in topics() {
        support::subscribe(&topic, on_bus_event, std::ptr::null_mut());
    }
}
