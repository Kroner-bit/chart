//! webview_host plugin: WebView2 panel hosting for the chart host.
//!
//! The kernel creates the native WebView2 child windows; this plugin is the
//! front end: its own panel with a URL field, plus the `webview.open` bus
//! topic that any plugin can publish on to open a page.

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
    support::register_menu("open_webview_host", ui::PANEL_TITLE, Some(ui::PANEL_ID));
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
