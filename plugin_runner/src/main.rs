//! Runs one native Rust plugin DLL in its own process.
//!
//! The host starts `plugin_runner <port>` and waits for it to connect on
//! localhost. The runner then serves the host's `Load` / `BusEvent` /
//! `Shutdown` messages and forwards the plugin's `HostApi` calls back to the
//! host as [`RunnerMessage`]s. A crash or hang in the plugin therefore stops
//! only this process, and every plugin gets its own real CPU and memory
//! numbers in the Process Monitor.
//!
//! Permissions: the host sends the plugin's capabilities with the `Load`
//! message. Every gated `HostApi` call is checked against them first and
//! refused (with an EPERM log line) when the capability is missing; the
//! plugin can query them with `HostApi::has_capability`. Deny by default:
//! before `Load` the plugin has no capabilities at all.

use libloading::Library;
use kroner_plugin_api::{
    decode_payload, encode_payload, Capability, HostApi, PluginInitFn, PluginShutdownFn, RunnerMessage,
    UiNode,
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
/// Capabilities the host granted this plugin (sent with the `Load` message).
/// Deny by default: empty before `Load`, and a capability not in the set
/// makes every gated `HostApi` call fail with EPERM.
static CAPABILITIES: Mutex<Vec<Capability>> = Mutex::new(Vec::new());
/// This plugin's name (the stem of its DLL path), for the denial log lines.
static PLUGIN_NAME: OnceLock<String> = OnceLock::new();

/// True when the plugin holds `capability`; logs a denial (with the plugin
/// name) when it does not.
fn allowed(capability: Capability) -> bool {
    if CAPABILITIES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&capability)
    {
        return true;
    }
    let name = PLUGIN_NAME.get().map(String::as_str).unwrap_or("?");
    eprintln!(
        "EPERM: plugin '{name}' lacks capability '{}' - call denied",
        capability.as_str()
    );
    false
}

/// Runs `f` only when the plugin holds `capability`.
fn guard<R>(capability: Capability, f: impl FnOnce() -> R) -> Option<R> {
    if allowed(capability) {
        Some(f())
    } else {
        None
    }
}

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
    guard(Capability::BusPublish, || {
        send(&RunnerMessage::Publish {
            topic,
            payload: encode_payload(&data),
        });
    });
}

extern "C" fn c_subscribe(
    _ctx: *mut c_void,
    topic: *const c_char,
    callback: BusCallback,
    user_data: *mut c_void,
) {
    let Some(topic) = cstr(topic) else { return };
    guard(Capability::BusSubscribe, || {
        SUBS.lock().unwrap_or_else(|e| e.into_inner()).push(Subscription {
            topic: topic.clone(),
            callback,
            user_data: user_data as usize,
        });
        send(&RunnerMessage::Subscribe { topic });
    });
}

extern "C" fn c_register_process(
    _ctx: *mut c_void,
    pid: u32,
    name: *const c_char,
    _parent_plugin: *const c_char,
) {
    let Some(name) = cstr(name) else { return };
    guard(Capability::ProcessSpawn, || {
        send(&RunnerMessage::RegisterProcess { pid, name });
    });
}

extern "C" fn c_unregister_process(_ctx: *mut c_void, pid: u32) {
    guard(Capability::ProcessSpawn, || {
        send(&RunnerMessage::UnregisterProcess { pid });
    });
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
    guard(Capability::WebView, || {
        send(&RunnerMessage::OpenWebview {
            panel_id,
            title,
            url_or_html,
            is_html,
        });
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
    guard(Capability::WebView, || {
        match serde_json::from_str::<UiNode>(&json) {
            Ok(root) => send(&RunnerMessage::RenderPanel {
                panel_id,
                title,
                root,
            }),
            Err(e) => eprintln!("render_panel: invalid UI JSON for '{panel_id}': {e}"),
        }
    });
}

extern "C" fn c_close_panel(_ctx: *mut c_void, panel_id: *const c_char) {
    let Some(panel_id) = cstr(panel_id) else { return };
    // No capability needed: a plugin can only close its own panels.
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
    guard(Capability::MenuItem, || {
        send(&RunnerMessage::MenuItem {
            item_id,
            label,
            panel_id: cstr(panel_id).unwrap_or_default(),
        });
    });
}

/// The plugin's view of its own permissions: asks about a capability by its
/// string name (`"webview"`, `"bus.publish"`, ...).
extern "C" fn c_has_capability(_ctx: *mut c_void, capability: *const c_char) -> bool {
    let Some(capability) = cstr(capability).and_then(|s| Capability::from_name(&s)) else {
        return false;
    };
    CAPABILITIES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&capability)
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
        has_capability: c_has_capability,
    }));

    let mut lib: Option<Library> = None;
    for line in BufReader::new(read_half).lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<RunnerMessage>(&line) else {
            continue;
        };
        match msg {
            RunnerMessage::Load { path, capabilities } => {
                // Remember what the host granted (deny by default: anything
                // not in this list is refused from now on).
                *CAPABILITIES.lock().unwrap_or_else(|e| e.into_inner()) = capabilities;
                let name = std::path::Path::new(&path)
                    .file_stem()
                    .map(|n| n.to_string_lossy().into_owned());
                if let Some(name) = name {
                    let _ = PLUGIN_NAME.set(name);
                }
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
    use kroner_plugin_api::Capability;
    use std::io::Read;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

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

    #[test]
    fn gated_calls_require_their_capability() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut peer = listener.accept().unwrap().0;
        peer.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let _ = WRITER.set(Mutex::new(stream));

        let id = CString::new("panel").unwrap();
        let title = CString::new("Panel").unwrap();
        let content = CString::new("about:blank").unwrap();
        let call = || unsafe {
            c_open_webview_panel(
                std::ptr::null_mut(),
                id.as_ptr(),
                title.as_ptr(),
                content.as_ptr(),
                true,
            )
        };
        let name_of = |s: &str| CString::new(s).unwrap();
        let asks = |s: &str| c_has_capability(std::ptr::null_mut(), name_of(s).as_ptr());

        // Deny by default: without the capability the call is refused and
        // nothing is sent to the host.
        CAPABILITIES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        call();
        let mut buf = [0u8; 256];
        assert!(peer.read(&mut buf).is_err(), "denied call must not send anything");
        assert!(!asks("webview"));

        // With the `webview` capability the message goes through...
        *CAPABILITIES.lock().unwrap_or_else(|e| e.into_inner()) = vec![Capability::WebView];
        call();
        let len = peer.read(&mut buf).unwrap();
        let line = String::from_utf8_lossy(&buf[..len]);
        assert!(line.contains("\"open_webview\""), "unexpected message: {line}");
        assert!(asks("webview"));

        // ...and a capability the plugin does not hold is still denied.
        CAPABILITIES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        assert!(!asks("webview"));
    }
}
