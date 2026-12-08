//! Runs one native Rust plugin DLL in its own process.
//!
//! The host starts `plugin_runner <port>` and waits for it to connect on
//! localhost. The runner then serves the host's `Load` / `BusEvent` /
//! `Shutdown` messages and forwards the plugin's `HostApi` calls back to the
//! host as [`RunnerMessage`]s. A crash or hang in the plugin therefore stops
//! only this process, and every plugin gets its own real CPU and memory
//! numbers in the Process Monitor.

use libloading::Library;
use kroner_plugin_api::{
    decode_payload, encode_payload, HostApi, PluginInitFn, PluginShutdownFn, RunnerMessage, UiNode,
};
use std::ffi::{c_char, c_void, CStr, CString};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::{Mutex, OnceLock};

type BusCallback = extern "C" fn(*mut c_void, *const c_char, *const c_char, *const u8, usize);

struct Subscription {
    topic: String,
    callback: BusCallback,
    user_data: usize,
}

static WRITER: OnceLock<Mutex<TcpStream>> = OnceLock::new();
static SUBS: Mutex<Vec<Subscription>> = Mutex::new(Vec::new());

fn send(msg: &RunnerMessage) {
    let Some(writer) = WRITER.get() else { return };
    let Ok(line) = serde_json::to_string(msg) else { return };
    let mut stream = writer.lock().unwrap_or_else(|e| e.into_inner());
    let _ = writeln!(stream, "{line}");
    let _ = stream.flush();
}

fn cstr(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned())
    }
}

extern "C" fn c_publish(
    _ctx: *mut c_void,
    _sender: *const c_char,
    topic: *const c_char,
    payload: *const u8,
    payload_len: usize,
) {
    let Some(topic) = cstr(topic) else { return };
    let data = if payload.is_null() || payload_len == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(payload, payload_len) }.to_vec()
    };
    send(&RunnerMessage::Publish {
        topic,
        payload: encode_payload(&data),
    });
}

extern "C" fn c_subscribe(
    _ctx: *mut c_void,
    topic: *const c_char,
    callback: BusCallback,
    user_data: *mut c_void,
) {
    let Some(topic) = cstr(topic) else { return };
    SUBS.lock().unwrap_or_else(|e| e.into_inner()).push(Subscription {
        topic: topic.clone(),
        callback,
        user_data: user_data as usize,
    });
    send(&RunnerMessage::Subscribe { topic });
}

extern "C" fn c_register_process(
    _ctx: *mut c_void,
    pid: u32,
    name: *const c_char,
    _parent_plugin: *const c_char,
) {
    let Some(name) = cstr(name) else { return };
    send(&RunnerMessage::RegisterProcess { pid, name });
}

extern "C" fn c_unregister_process(_ctx: *mut c_void, pid: u32) {
    send(&RunnerMessage::UnregisterProcess { pid });
}

extern "C" fn c_open_webview_panel(
    _ctx: *mut c_void,
    panel_id: *const c_char,
    title: *const c_char,
    url_or_html: *const c_char,
    is_html: bool,
) {
    let (Some(panel_id), Some(title), Some(url_or_html)) =
        (cstr(panel_id), cstr(title), cstr(url_or_html))
    else {
        return;
    };
    send(&RunnerMessage::OpenWebview {
        panel_id,
        title,
        url_or_html,
        is_html,
    });
}

extern "C" fn c_render_panel(
    _ctx: *mut c_void,
    panel_id: *const c_char,
    title: *const c_char,
    ui_json: *const c_char,
) {
    let (Some(panel_id), Some(title), Some(json)) = (cstr(panel_id), cstr(title), cstr(ui_json))
    else {
        return;
    };
    match serde_json::from_str::<UiNode>(&json) {
        Ok(root) => send(&RunnerMessage::RenderPanel {
            panel_id,
            title,
            root,
        }),
        Err(e) => eprintln!("render_panel: invalid UI JSON for '{panel_id}': {e}"),
    }
}

extern "C" fn c_close_panel(_ctx: *mut c_void, panel_id: *const c_char) {
    let Some(panel_id) = cstr(panel_id) else { return };
    send(&RunnerMessage::ClosePanel { panel_id });
}

extern "C" fn c_register_menu_item(
    _ctx: *mut c_void,
    item_id: *const c_char,
    label: *const c_char,
    panel_id: *const c_char,
) {
    let (Some(item_id), Some(label)) = (cstr(item_id), cstr(label)) else {
        return;
    };
    send(&RunnerMessage::MenuItem {
        item_id,
        label,
        panel_id: cstr(panel_id).unwrap_or_default(),
    });
}

/// Calls every callback subscribed to `topic` (or to the `"*"` wildcard).
/// The list is copied first so a callback may subscribe or publish without
/// deadlocking on SUBS.
fn dispatch(sender: &str, topic: &str, payload: &[u8]) {
    let targets: Vec<(BusCallback, usize)> = SUBS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter(|s| s.topic == topic || s.topic == "*")
        .map(|s| (s.callback, s.user_data))
        .collect();
    if targets.is_empty() {
        return;
    }
    let (Ok(c_sender), Ok(c_topic)) = (CString::new(sender), CString::new(topic)) else {
        return;
    };
    for (callback, user_data) in targets {
        callback(
            user_data as *mut c_void,
            c_sender.as_ptr(),
            c_topic.as_ptr(),
            payload.as_ptr(),
            payload.len(),
        );
    }
}

/// Loads the DLL and runs `plugin_init`. Returns the library (kept alive for
/// the plugin's lifetime) and the init result code.
unsafe fn load_plugin(path: &str, api: &HostApi) -> Result<(Library, i32), String> {
    let lib = Library::new(path).map_err(|e| format!("failed to load library: {e}"))?;
    let init: PluginInitFn = *lib
        .get::<PluginInitFn>(b"plugin_init")
        .map_err(|e| format!("missing plugin_init symbol: {e}"))?;
    let code = init(api as *const HostApi);
    Ok((lib, code))
}

fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .expect("usage: plugin_runner <host-port>");

    let stream = TcpStream::connect(("127.0.0.1", port)).expect("cannot connect to host");
    stream.set_nodelay(true).ok();
    let read_half = stream.try_clone().expect("cannot clone socket");
    let _ = WRITER.set(Mutex::new(stream));

    // The API table must outlive the plugin, so it is leaked on purpose.
    let api: &'static HostApi = Box::leak(Box::new(HostApi {
        host_ctx: std::ptr::null_mut(),
        publish: c_publish,
        subscribe: c_subscribe,
        register_process: c_register_process,
        unregister_process: c_unregister_process,
        open_webview_panel: c_open_webview_panel,
        render_panel: c_render_panel,
        close_panel: c_close_panel,
        register_menu_item: c_register_menu_item,
    }));

    let mut lib: Option<Library> = None;
    for line in BufReader::new(read_half).lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<RunnerMessage>(&line) else {
            continue;
        };
        match msg {
            RunnerMessage::Load { path } => {
                let code = match unsafe { load_plugin(&path, api) } {
                    Ok((loaded, code)) => {
                        lib = Some(loaded);
                        code
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        -1
                    }
                };
                send(&RunnerMessage::Loaded { code });
                if code != 0 {
                    break;
                }
            }
            RunnerMessage::BusEvent {
                sender,
                topic,
                payload,
            } => dispatch(&sender, &topic, &decode_payload(&payload)),
            RunnerMessage::Shutdown => break,
            _ => {}
        }
    }

    if let Some(loaded) = &lib {
        unsafe {
            if let Ok(shutdown) = loaded.get::<PluginShutdownFn>(b"plugin_shutdown") {
                shutdown();
            }
        }
    }
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    extern "C" fn counting_callback(_user_data: *mut c_void, _sender: *const c_char, _topic: *const c_char, _payload: *const u8, len: usize) {
        COUNT.fetch_add(1, Ordering::SeqCst);
        LAST_LEN.store(len, Ordering::SeqCst);
    }

    static COUNT: AtomicUsize = AtomicUsize::new(0);
    static LAST_LEN: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn dispatch_reaches_wildcard_subscribers() {
        COUNT.store(0, Ordering::SeqCst);
        SUBS.lock().unwrap_or_else(|e| e.into_inner()).push(Subscription {
            topic: "*".to_string(),
            callback: counting_callback,
            user_data: 0,
        });

        // Exact-topic subscribers get the event...
        dispatch("a", "demo.topic", b"{}");
        assert_eq!(COUNT.load(Ordering::SeqCst), 1);

        // ...and so does the wildcard subscriber on any other topic.
        dispatch("a", "other.topic", b"12345");
        assert_eq!(COUNT.load(Ordering::SeqCst), 2);
        assert_eq!(LAST_LEN.load(Ordering::SeqCst), 5);

        SUBS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
