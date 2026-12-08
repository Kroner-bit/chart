//! bus_inspector plugin: the host's Message Bus panel as a standalone plugin.
//!
//! Subscribes to the bus wildcard topic (`"*"`), logs every message, and
//! publishes from its own form. Use/Resend round-trips messages through the
//! Publish form.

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
    support::register_menu("open_bus_inspector", ui::PANEL_TITLE, Some(ui::PANEL_ID));
    ui::render();

    support::render_loop(Duration::from_millis(250), || {
        if DIRTY.swap(false, Ordering::Relaxed) {
            ui::render();
        }
        true
    });

    0
}

#[no_mangle]
pub unsafe extern "C" fn plugin_shutdown() {}
