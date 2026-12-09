//! Bus wiring: the log feed, the panel's own interaction events and the
//! actions behind its buttons.

use crate::{state, ui};
use kroner_plugin_api::support;
use std::ffi::{c_char, c_void};
use std::time::{SystemTime, UNIX_EPOCH};

/// How many lines an export keeps at most (same cap as the view buffer).
const MAX_EXPORT_LINES: usize = 50_000;

/// Every topic this plugin subscribes to.
pub fn topics() -> Vec<String> {
    vec![
        kroner_plugin_api::ui_event_topic(ui::PANEL_ID),
        crate::LOG_LINE.to_string(),
    ]
}

/// One callback for every subscription; the topic argument selects.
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
    } else if topic == crate::LOG_LINE {
        // One formatted log line per message, sent as plain UTF-8.
        let line = String::from_utf8_lossy(&payload).into_owned();
        state::push_line(line);
        crate::mark_dirty();
    }
}

fn handle_ui_event(payload: &[u8]) {
    let Some(ev) = support::decode_event(payload) else { return };
    if ev.kind != "click" && ev.kind != "submit" && ev.kind != "change" && ev.kind != "toggle" {
        return;
    }
    match (ev.widget_id.as_str(), ev.kind.as_str()) {
        (ui::W_FILTER, "submit") | (ui::W_FILTER, "change") => {
            if let Some(text) = ev.value.as_str() {
                state::with(|s| s.filter = text.to_string());
                crate::mark_dirty();
            }
        }
        (ui::W_SHOW_DEBUG, "toggle") => {
            if let Some(on) = ev.value.as_bool() {
                state::with(|s| s.show_debug = on);
                crate::mark_dirty();
            }
        }
        (ui::W_CLEAR, "click") => {
            state::with(|s| {
                s.lines.clear();
                s.status.clear();
            });
            crate::mark_dirty();
        }
        (ui::W_OPEN_FILE, "click") => {
            let path = state::with(|s| s.log_path.clone());
            open_in_editor(&path);
            state::with(|s| s.status = format!("Opened {path} in the default editor"));
            crate::mark_dirty();
        }
        (ui::W_EXPORT, "click") => {
            let path = export_visible();
            state::with(|s| {
                s.status = match path {
                    Some(p) => format!("Exported to {p}"),
                    None => "Export failed".to_string(),
                };
            });
            crate::mark_dirty();
        }
        _ => {}
    }
}

fn open_in_editor(path: &str) {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", path])
        .spawn();
}

/// Writes the currently visible lines to `logs/export-<unix_seconds>.log`.
fn export_visible() -> Option<String> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("logs").join(format!("export-{secs}.log"))))?;
    let _ = std::fs::create_dir_all(path.parent()?);
    let text = state::with(|s| {
        let needle = s.filter.to_lowercase();
        s.lines
            .iter()
            .filter(|l| s.show_debug || !(l.contains(" DEBUG ") || l.contains(" TRACE ")))
            .filter(|l| needle.is_empty() || l.to_lowercase().contains(&needle))
            .take(MAX_EXPORT_LINES)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    });
    std::fs::write(&path, text).ok()?;
    Some(path.to_string_lossy().into_owned())
}

/// Subscribes to every topic. Called once from `plugin_init`.
pub fn subscribe_all() {
    for topic in topics() {
        support::subscribe(&topic, on_bus_event, std::ptr::null_mut());
    }
}
