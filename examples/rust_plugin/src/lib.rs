use kroner_plugin_api::{HostApi, MENU_TOPIC};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicPtr, Ordering};

static HOST_API: AtomicPtr<HostApi> = AtomicPtr::new(std::ptr::null_mut());

/// Panel id of the demo browser window inside the host's dock.
const BROWSER_PANEL_ID: &str = "demo_browser";
/// Any message published on this topic (re)opens the browser window.
const OPEN_TOPIC: &str = "browser.open";
/// Id of this plugin's entry in the host's Window menu.
const MENU_ITEM_ID: &str = "open_browser";

fn open_google_browser(api: &HostApi) {
    let id = CString::new(BROWSER_PANEL_ID).unwrap();
    let title = CString::new("Demo Browser").unwrap();
    let url = CString::new("https://www.google.com").unwrap();
    (api.open_webview_panel)(
        api.host_ctx,
        id.as_ptr(),
        title.as_ptr(),
        url.as_ptr(),
        false, // false => treat the string as a URL, not HTML
    );
}

extern "C" fn on_bus_event(
    _user_data: *mut c_void,
    _sender: *const c_char,
    topic: *const c_char,
    payload: *const u8,
    payload_len: usize,
) {
    let api_ptr = HOST_API.load(Ordering::SeqCst);
    if api_ptr.is_null() || topic.is_null() {
        return;
    }
    let topic = unsafe { CStr::from_ptr(topic) }.to_string_lossy();
    let is_our_menu_click = topic == MENU_TOPIC
        && !payload.is_null()
        && payload_len > 0
        && std::str::from_utf8(unsafe { std::slice::from_raw_parts(payload, payload_len) })
            .map(|text| text.contains(&format!("\"{MENU_ITEM_ID}\"")))
            .unwrap_or(false);
    // Open on `browser.open`, or when our own menu entry was clicked.
    if topic == OPEN_TOPIC || is_our_menu_click {
        unsafe { open_google_browser(&*api_ptr) };
    }
}

/// Entry point called by the Host.
/// Note: Any Python sub-plugin spawned or embedded by this Rust plugin
/// only receives this plugin's local `sub_api` (e.g. via stdin/stdout or PyO3),
/// never the `HostApi` pointer.
#[no_mangle]
pub unsafe extern "C" fn plugin_init(api: *const HostApi) -> i32 {
    if api.is_null() {
        return -1;
    }
    HOST_API.store(api as *mut HostApi, Ordering::SeqCst);
    let host = &*api;

    // 1. Reopen channels: the `browser.open` topic and clicks on our menu entry.
    for topic in [OPEN_TOPIC, MENU_TOPIC] {
        if let Ok(topic) = CString::new(topic) {
            (host.subscribe)(host.host_ctx, topic.as_ptr(), on_bus_event, std::ptr::null_mut());
        }
    }

    // 2. Add "Demo Browser" to the host's Window menu. No panel id: the host
    //    publishes a click event instead, and we open the browser above.
    if let (Ok(id), Ok(label)) = (CString::new(MENU_ITEM_ID), CString::new("Demo Browser")) {
        (host.register_menu_item)(host.host_ctx, id.as_ptr(), label.as_ptr(), std::ptr::null());
    }

    // 3. Open the Google.com browser window (WebView2) in the host's dock.
    open_google_browser(host);

    0
}
