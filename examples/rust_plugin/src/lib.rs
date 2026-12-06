use plugin_api::HostApi;
use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicPtr, Ordering};

static HOST_API: AtomicPtr<HostApi> = AtomicPtr::new(std::ptr::null_mut());

/// Panel id of the demo browser window inside the host's dock.
const BROWSER_PANEL_ID: &str = "demo_browser";
/// Any message published on this topic (re)opens the browser window.
const OPEN_TOPIC: &str = "browser.open";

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
    _topic: *const c_char,
    _payload: *const u8,
    _payload_len: usize,
) {
    // Any event on OPEN_TOPIC reopens the browser window.
    let api_ptr = HOST_API.load(Ordering::SeqCst);
    if !api_ptr.is_null() {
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

    // 1. Subscribe to the reopen topic so the window can be reopened from the
    //    Message Bus panel (publish "browser.open" with any payload).
    if let Ok(topic) = CString::new(OPEN_TOPIC) {
        (host.subscribe)(host.host_ctx, topic.as_ptr(), on_bus_event, std::ptr::null_mut());
    }

    // 2. Open the Google.com browser window (WebView2) in the host's dock.
    open_google_browser(host);

    0
}
