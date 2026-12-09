//! Bus wiring: the wildcard message log, the topic snapshot and the panel's
//! interaction events.

use crate::{state, ui};
use kroner_plugin_api::support;
use std::ffi::{c_char, c_void};

/// Kernel topics this plugin consumes.
pub const BUS_SNAPSHOT: &str = "bus.snapshot";

pub fn topics() -> Vec<String> {
    // The wildcard already delivers `bus.snapshot`; the handler recognises it
    // by topic and feeds the topic list instead of the message log.
    vec![
        kroner_plugin_api::ui_event_topic(ui::PANEL_ID),
        "*".to_string(),
    ]
}

extern "C" fn on_bus_event(
    _user_data: *mut c_void,
    sender: *const c_char,
    topic: *const c_char,
    payload: *const u8,
    payload_len: usize,
) {
    let Some(topic) = (unsafe { support::event_topic(topic) }) else { return };
    let payload = unsafe { support::event_payload(payload, payload_len) };

    if topic == kroner_plugin_api::ui_event_topic(ui::PANEL_ID) {
        handle_ui_event(&payload);
    } else if topic == BUS_SNAPSHOT {
        state::apply_topics(&payload);
        crate::mark_dirty();
    } else if topic != kroner_plugin_api::ui_event_topic(ui::PANEL_ID) {
        // Every other topic came through the wildcard subscription.
        let sender = unsafe { support::event_topic(sender) }.unwrap_or_default();
        state::push_msg(sender, topic, String::from_utf8_lossy(&payload).into_owned());
        crate::mark_dirty();
    }
}

fn handle_ui_event(payload: &[u8]) {
    let Some(ev) = support::decode_event(payload) else { return };
    match (ev.widget_id.as_str(), ev.kind.as_str()) {
        (ui::W_TOPIC_INPUT, "submit") | (ui::W_TOPIC_INPUT, "change") => {
            if let Some(text) = ev.value.as_str() {
                state::with(|s| s.topic_input = text.to_string());
                crate::mark_dirty();
            }
        }
        (ui::W_PAYLOAD_INPUT, "submit") | (ui::W_PAYLOAD_INPUT, "change") => {
            if let Some(text) = ev.value.as_str() {
                state::with(|s| s.payload_input = text.to_string());
                crate::mark_dirty();
            }
        }
        (ui::W_PUBLISH, "click") => {
            let (topic, payload) = state::with(|s| {
                (s.topic_input.trim().to_string(), s.payload_input.clone())
            });
            if !topic.is_empty() {
                support::publish_raw(&topic, payload.as_bytes());
            }
        }
        (ui::W_EMPTY_JSON, "click") => {
            state::with(|s| s.payload_input = "{}".to_string());
            crate::mark_dirty();
        }
        (ui::W_CLEAR_PAYLOAD, "click") => {
            state::with(|s| s.payload_input.clear());
            crate::mark_dirty();
        }
        (ui::W_FILTER_TEXT, "submit") | (ui::W_FILTER_TEXT, "change") => {
            if let Some(text) = ev.value.as_str() {
                state::with(|s| s.filter_text = text.to_string());
                crate::mark_dirty();
            }
        }
        (ui::W_TOPIC_FILTER, "select") => {
            if let Some(text) = ev.value.as_str() {
                let topic = (text != "All topics").then(|| text.to_string());
                state::with(|s| s.filter_topic = topic);
                crate::mark_dirty();
            }
        }
        (ui::W_SHOW_SERVICE, "toggle") => {
            if let Some(on) = ev.value.as_bool() {
                state::with(|s| s.show_service = on);
                crate::mark_dirty();
            }
        }
        (ui::W_CLEAR_LOGS, "click") => {
            state::with(|s| s.msgs.clear());
            crate::mark_dirty();
        }
        (ui::W_USE, "click") | (ui::W_RESEND, "click") => {
            // Row key: JSON pair [topic, payload].
            let Ok(pair) = serde_json::from_str::<(String, String)>(ev.value.as_str().unwrap_or(""))
            else {
                return;
            };
            if ev.widget_id == ui::W_USE {
                state::with(|s| {
                    s.topic_input = pair.0.clone();
                    s.payload_input = pair.1.clone();
                });
                crate::mark_dirty();
            } else {
                support::publish_raw(&pair.0, pair.1.as_bytes());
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
