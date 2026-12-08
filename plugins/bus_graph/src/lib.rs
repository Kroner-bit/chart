//! bus_graph plugin: the host's Bus Graph panel as a standalone plugin.
//!
//! Subscribes to the kernel's `bus.snapshot` topic and renders the
//! three-column graph (publishers -> topics -> subscribers) plus the
//! traffic-per-topic table. The painting lives in `kroner_ui_kit`
//! (`UiNode::BusGraph`).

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
    support::register_menu("open_bus_graph", ui::PANEL_TITLE, Some(ui::PANEL_ID));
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
