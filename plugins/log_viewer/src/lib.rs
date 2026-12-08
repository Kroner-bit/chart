//! log_viewer plugin: the host's Logs panel as a standalone plugin.
//!
//! Subscribes to the kernel's `log.line` topic, tails the feed in a
//! virtualized log view and offers filtering, export, open-file and clear.

mod bus;
mod state;
mod ui;

use kroner_plugin_api::{support, HostApi};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Kernel topic carrying one formatted log line per message.
pub const LOG_LINE: &str = "log.line";

static DIRTY: AtomicBool = AtomicBool::new(false);

pub fn mark_dirty() {
    DIRTY.store(true, Ordering::Relaxed);
}

#[no_mangle]
pub unsafe extern "C" fn plugin_init(api: *const HostApi) -> i32 {
    if !support::init(api) {
        return -1;
    }

    bus::subscribe_all();

    // "Logs" entry in the host's Window menu; clicking it also focuses the panel.
    support::register_menu("open_log_viewer", ui::PANEL_TITLE, Some(ui::PANEL_ID));

    // First render so the panel exists even before the first log line.
    ui::render();

    // Re-render while dirty (log lines arrive on the bus callback thread,
    // rendering happens here, throttled to 4 Hz).
    support::render_loop(Duration::from_millis(250), || {
        if DIRTY.swap(false, Ordering::Relaxed) {
            ui::render();
        }
        true
    });

    0
}

#[no_mangle]
pub unsafe extern "C" fn plugin_shutdown() {
    // Nothing to clean up: the host closes this plugin's panels and drops
    // its subscriptions on unload.
}
