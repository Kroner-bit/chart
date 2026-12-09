//! Bus wiring: the `bus.snapshot` feed.

use crate::{state, ui};
use kroner_plugin_api::support;
use std::ffi::{c_char, c_void};

/// Kernel topic carrying periodic bus traffic snapshots.
pub const BUS_SNAPSHOT: &str = "bus.snapshot";

pub fn topics() -> Vec<String> {
    vec![
        kroner_plugin_api::ui_event_topic(ui::PANEL_ID),
        BUS_SNAPSHOT.to_string(),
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

    if topic == BUS_SNAPSHOT {
        state::apply_snapshot(&payload);
        crate::mark_dirty();
    }
}

pub fn subscribe_all() {
    for topic in topics() {
        support::subscribe(&topic, on_bus_event, std::ptr::null_mut());
    }
}
