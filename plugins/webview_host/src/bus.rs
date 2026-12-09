//! Bus wiring: the `webview.open` request topic and the panel's events.

use crate::{state, ui};
use kroner_plugin_api::support;
use std::ffi::{c_char, c_void};

/// Any plugin can publish on this topic to open a WebView2 panel:
/// `{"url": "...", "title": "...", "panel_id": "..."}`
/// or `{"html": "...", "title": "...", "panel_id": "..."}`.
pub const OPEN_TOPIC: &str = "webview.open";

pub fn topics() -> Vec<String> {
    vec![
        kroner_plugin_api::ui_event_topic(ui::PANEL_ID),
        OPEN_TOPIC.to_string(),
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
    } else if topic == OPEN_TOPIC {
        if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&payload) {
            let url = value.get("url").and_then(|v| v.as_str());
            let html = value.get("html").and_then(|v| v.as_str());
            let title = value
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(ui::PAGE_TITLE);
            let panel_id = value
                .get("panel_id")
                .and_then(|v| v.as_str())
                .unwrap_or(ui::PAGE_PANEL_ID);
            if let Some(url) = url {
                open_page(panel_id, title, url, false);
            } else if let Some(html) = html {
                open_page(panel_id, title, html, true);
            }
        }
    }
}

fn open_page(panel_id: &str, title: &str, content: &str, is_html: bool) {
    support::open_webview(panel_id, title, content, is_html);
    state::with(|s| {
        s.last_opened = format!(
            "Opened {} ({})",
            if is_html { "HTML" } else { content },
            panel_id
        );
    });
    crate::mark_dirty();
}

fn handle_ui_event(payload: &[u8]) {
    let Some(ev) = support::decode_event(payload) else { return };
    match (ev.widget_id.as_str(), ev.kind.as_str()) {
        (ui::W_URL, "submit") | (ui::W_URL, "change") => {
            if let Some(text) = ev.value.as_str() {
                state::with(|s| s.url = text.to_string());
                crate::mark_dirty();
            }
        }
        (ui::W_OPEN, "click") => {
            let url = state::with(|s| s.url.trim().to_string());
            if !url.is_empty() {
                open_page(ui::PAGE_PANEL_ID, ui::PAGE_TITLE, &url, false);
            }
        }
        (ui::W_CLOSE, "click") => {
            support::close_panel(ui::PAGE_PANEL_ID);
            state::with(|s| s.last_opened.clear());
            crate::mark_dirty();
        }
        _ => {}
    }
}

pub fn subscribe_all() {
    for topic in topics() {
        support::subscribe(&topic, on_bus_event, std::ptr::null_mut());
    }
}
