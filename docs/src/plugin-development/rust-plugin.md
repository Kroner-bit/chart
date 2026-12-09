# Rust plugin (C-ABI)

A natív Rust plugin egy `cdylib` dinamikus könyvtár, amely a
`plugin_api::HostApi` struktúrán keresztül kommunikál a futtató környezettel.
A futás mindig a **`plugin_runner.exe`** izolált folyamatában történik.

## Projekt beállítás

```toml
[package]
name = "my_rust_plugin"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
kroner_plugin_api = "1.2"
```

> **Két stílus:** a nyers C-ABI közvetlenül a `HostApi` vtable függvény-
> pointereit hívja; az **`support`** feature (a `kroner_plugin_api`
> `support` modul) safe wrappereket ad (`support::publish`,
> `support::render`, ...). Új pluginnál a `support` réteg ajánlott.

## Belépési pontok

* **`plugin_init(api: *const HostApi) -> i32`** *(kötelező)* — betöltéskor
  hívódik. `0` = siker; más érték esetén a host hibának tekinti és
  leállítja a `plugin_runner` folyamatot.
* **`plugin_shutdown()`** *(opcionális)* — unload előtt: alfolyamatok,
  háttérszálak leállítása.

A `plugin_init` kapott pointert tárold (statikusan vagy
`support::init(api)`-val), és **soha ne szabadítsd fel** — a host
tulajdonosa.

## A nyers C-ABI példa

```rust
use kroner_plugin_api::{ButtonVariant, HostApi, UiEvent, UiNode, ui_event_topic};
use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicPtr, Ordering};

static HOST_API: AtomicPtr<HostApi> = AtomicPtr::new(std::ptr::null_mut());

extern "C" fn on_ui_event(
    _user_data: *mut c_void,
    _sender: *const c_char,
    _topic: *const c_char,
    payload: *const u8,
    payload_len: usize,
) {
    let bytes = unsafe { std::slice::from_raw_parts(payload, payload_len) };
    if let Ok(ev) = kroner_plugin_api::serde_json::from_slice::<UiEvent>(bytes) {
        if ev.widget_id == "btn_ping" && ev.kind == "click" {
            let api = unsafe { &*HOST_API.load(Ordering::SeqCst) };
            let sender = CString::new("my_plugin").unwrap();
            let topic = CString::new("demo.topic").unwrap();
            let msg = br#"{"msg":"clicked"}"#;
            (api.publish)(api.host_ctx, sender.as_ptr(), topic.as_ptr(), msg.as_ptr(), msg.len());
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn plugin_init(api: *const HostApi) -> i32 {
    if api.is_null() {
        return -1;
    }
    HOST_API.store(api as *mut HostApi, Ordering::SeqCst);
    let host = &*api;

    let panel_id = "my_rust_panel";
    let ev_topic = CString::new(ui_event_topic(panel_id)).unwrap();
    (host.subscribe)(host.host_ctx, ev_topic.as_ptr(), on_ui_event, std::ptr::null_mut());

    let ui = UiNode::column(vec![
        UiNode::heading("Rust Plugin Panel"),
        UiNode::button("btn_ping", "Send Ping", ButtonVariant::Primary),
    ]);
    let ui_json = CString::new(kroner_plugin_api::serde_json::to_string(&ui).unwrap()).unwrap();
    let pid_c = CString::new(panel_id).unwrap();
    let title_c = CString::new("My Rust Panel").unwrap();
    (host.render_panel)(host.host_ctx, pid_c.as_ptr(), title_c.as_ptr(), ui_json.as_ptr());

    0
}

#[no_mangle]
pub unsafe extern "C" fn plugin_shutdown() {
    // Alfolyamatok vagy háttérszálak leállítása
}
```

> **Callback biztonság:** a `plugin_runner` a `on_bus_event` callback
> meghívása *előtt* lemásolja a feliratkozói listát, így a callback
> belsejéből biztonságosan hívható a `publish` és a `subscribe`
> (deadlock nélkül).

## Deploy

1. `cargo build --release` → `target/release/<név>.dll`.
2. A DLL + a manifest (`<név>.plugin.toml` vagy `<név>/plugin.toml`) a
   host `plugins/` mappájába.
3. A host **Load** gombbal vagy első indításkor automatikusan betölti.

## Capability-k

A védett hívások (`publish`, `subscribe`, `render_panel`,
`open_webview_panel`, `register_menu_item`, `register_process`) a
manifest `[capabilities]` szekciójától függnek — lásd
[Capability-k](capabilities.md).

## Gyakori hibák

| Tünet | Ok |
|---|---|
| `plugin_init` nem hívódik | nem `cdylib` crate-type, vagy hiányzó `#[no_mangle] extern "C"` |
| `EPERM: capability denied` | a manifest `[capabilities]` szekció hiányzik vagy üres |
| `plugin_runner.exe not found` | a `plugin_runner.exe` nincs a `host.exe` mellett (workspace build kell) |
| Panel nem nyílik | `webview = false` a manifestben, vagy hibás UiNode JSON |
