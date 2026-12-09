//! plugin_manager_ui plugin: the host's Plugin Manager panel as a standalone
//! plugin.
//!
//! Subscribes to the kernel's `plugin.registry` snapshot and `host.status`,
//! and drives load/unload/refresh through the kernel's request topics.

mod bus;
mod state;
mod ui;

use kroner_plugin_api::{support, HostApi};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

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
    support::register_menu("open_plugin_manager", ui::PANEL_TITLE, Some(ui::PANEL_ID));
    ui::render();

    support::render_loop(Duration::from_millis(250), || {
        // Re-render on state changes, and also while a "Reloaded" badge is
        // showing so it disappears on time (3 s window).
        if DIRTY.swap(false, Ordering::Relaxed) || state::badge_active() {
            ui::render();
        }
        true
    });

    0
}

#[no_mangle]
pub unsafe extern "C" fn plugin_shutdown() {}
