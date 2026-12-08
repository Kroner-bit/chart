# Plugin Migration Terv

## Cél
Minden beépített funkcionalitás kiszedése a hostból és külön pluginokká alakítása. A host "kernelje" marad, minden domain logika plugin.

## Jelenlegi beépített funkcionalitások (hostban)
| Funkció | Fájl | Cél plugin |
|---------|------|------------|
| Logs panel (szűrés, export) | `main.rs` `show_logs` | `log_viewer` |
| Process Monitor | `main.rs` `show_process_monitor` | `process_explorer` |
| Message Bus UI | `main.rs` `show_message_bus` | `bus_inspector` |
| Plugin Manager UI | `main.rs` `show_plugin_manager` | `plugin_manager_ui` |
| WebView2 hosting | `main.rs` `show_webview` | `webview_host` (belső) |
| Bus Graph | `bus_graph.rs` | `bus_graph` (belső) |

## Cél állapot
Minden UI panel külön plugin:
```
plugins/
├── log_viewer/          # Logs panel
├── process_explorer/    # Process Monitor
├── bus_inspector/       # Message Bus UI
├── plugin_manager_ui/   # Plugin Manager UI
├── webview_host/        # WebView2 hosting (Rust plugin)
├── bus_graph/           # Bus Graph visualization
├── settings_ui/         # Settings panel (új)
├── command_palette/     # Ctrl+P palette (új)
├── keybinds_ui/         # Keybind editor (új)
├── project_manager/     # Project save/load (új)
├── terminal/            # Terminal/REPL (új)
├── file_explorer/       # File tree (új)
└── git_tool/            # Git integration (új)
```

## Fogadási Kritériumok

### AC-1: Plugin struktúra
- [x] Minden plugin külön `plugins/<name>/` mappában
- [x] Minden plugin saját `Cargo.toml` + `plugin.toml` manifest
- [x] `plugin_api` dependency (a `ui_kit` szándékosan NEM plugin dependency:
      a ui_kit a hostban fut, a pluginek deklaratív `UiNode` fát küldenek)
- [x] `plugin_runner` kompatibilis (1.1.0: wildcard dispatch + új UiNode node-ok)

### AC-2: Funkcionális ekvivalencia
- [x] `log_viewer`: szűrés, export, clear, tail - működik
- [x] `process_explorer`: tree view (parent oszlop), filter, kill, CPU/RAM - működik
- [x] `bus_inspector`: publish, log (wildcard `*` feliratkozás), replay (Resend), use/resend - működik
- [x] `plugin_manager_ui`: load/unload, autostart list - működik
- [x] `webview_host`: WebView2 panel nyitás - működik (panel UI + `webview.open` topic)
- [x] `bus_graph`: 3 oszlopos gráf, crossing minimization - működik (a rajz a ui_kit-ben)

### AC-3: Host kernel tisztítás
- [x] `host/src/main.rs` 75 sor (≤ 2000)
- [x] Nincs `show_logs`, `show_process_monitor`, `show_message_bus`,
      `show_plugin_manager`, `bus_graph::show` a hostban. A `show_webview`
      marad: a WebView2 natív gyerekablak-kezelés (bounds/visibility sync)
      kernel-infrastruktúra, a webview_host plugin csak a frontend.
- [x] Plugin-ok `plugin_api::UiNode` JSON-nal kommunikálnak

### AC-4: Tesztelés
- [x] `cargo test --workspace` 19/19 átmegy (host 15, plugin_api 2, ui_kit 2,
      plugin_runner 1 - az eredeti 14/14-et is includes)
- [x] Host elindul, összes plugin betöltődik (élő teszt: 6/6 + demo pluginek)
- [x] Plugin-ok unload/load működik (élő teszt: process_explorer → Unload,
      plugin_manager_ui → Load)
- [x] Layout/session restore működik (régi layout fájl biztonságosan defaults-re esik)

## Plugin Struktúra (Template)

```
plugins/<name>/
├── Cargo.toml
├── plugin.toml
├── src/
│   ├── lib.rs          # Rust plugin entry point
│   ├── ui.rs           # UI rendering (UiNode tree)
│   ├── bus.rs          # Bus event handlers
│   └── state.rs        # Plugin state
├── plugin.toml
└── README.md
```

### plugin.toml (Manifest)
```toml
name = "log_viewer"
version = "1.0.0"
description = "Log viewer with filtering and export"
author = "Chart Team"
license = "MIT"

[capabilities]
bus_publish = ["ui.event.*", "log.*"]
bus_subscribe = ["log.*", "ui.event.*"]
webview = false
process_spawn = false
filesystem = ["read:logs"]
network = []

[ui]
default_workspace = "Overview"
default_panel = "Logs"

[dependencies]
plugin_api = "1.0"
ui_kit = "1.0"
```

## Fogadási Kritériumok (Acceptance Criteria)

### AC-1: Plugin áttelepítés
- [x] `log_viewer` plugin működik (szűrés, export, clear, tail)
- [x] `process_explorer` plugin működik (tree, filter, kill, CPU/RAM)
- [x] `bus_inspector` plugin működik (publish, log, replay, Use/Resend)
- [x] `plugin_manager_ui` plugin működik (load/unload, autostart)
- [x] `webview_host` plugin működik (WebView2 panel)
- [x] `bus_graph` plugin működik (3 oszlop, crossing minimization)

### AC-2: Host kernel tisztítás
- [x] `host/src/main.rs` 75 sor (≤ 2000)
- [x] Nincs `show_logs`, `show_process_monitor`, `show_message_bus`, `show_plugin_manager`, `bus_graph::show` a hostban (`show_webview` a WebView2 gyerekablak-infra maradt)
- [x] Plugin-ok `plugin_api::UiNode` JSON-nal kommunikálnak

### AC-3: Tesztelés
- [x] `cargo test --workspace` 19/19 átmegy
- [x] Host elindul, minden plugin betöltődik
- [x] Plugin unload/load működik
- [x] Layout/session restore működik

## Megvalósítási jegyzetek (2026-12-08)

- **SDK 1.1.0 (additív)**: új `UiNode` node-ok: `RichTable` (soronkénti
  action gombok + stabil sor-kulcs), `LogView` (virtualizált log), `BusGraph`
  (graf-rajz a ui_kitbe költözött). C-ABI változatlan.
- **`support` modul** a plugin_api-ban: a pluginek nem kézzel írnak FFI-t
  (`init/publish/subscribe/render/register_menu/open_webview/render_loop`).
- **Host service-ök buszon** (`kernel/services.rs`): kernel publikálja
  `log.line`, `process.snapshot`, `plugin.registry`, `bus.snapshot`,
  `host.status`; kiszolgálja `process.kill`, `plugin.load`,
  `plugin.unload`, `plugin.refresh` kéréseket. Snapshotok 1 másodpercenként,
  csak ha van feliratkozó.
- **Wildcard bus topic** (`"*"`): bus.rs és a runner dispatch is kezeli.
- **Log-feed loop védelem**: logpublikálás alatt a LogBridge nem táplálja a
  csatornát; a RenderPanel parancs log trace szintre ment le.
- **Első indítás**: nincs session fájl → minden megtalált plugin autostart.
- **`scripts/sync_plugins.ps1`**: a build után a plugin DLL-eket +
  plugin.toml manifesteket a host melletti `plugins\` mappába teszi.
- TabContentből a beépített panelek kikerültek: a régi `workspaces.bin`
  biztonságosan defaults-re esik.

## Feladatok

| ID | Feladat | Prioritás | Becslés | Állapot |
|----|---------|-----------|---------|---------|
| PM-1 | `plugins/log_viewer` scaffold + `Cargo.toml` + `plugin.toml` | P0 | 2h | kész |
| PM-2 | `log_viewer` UI + bus handlers | P0 | 3h | kész |
| PM-3 | `process_explorer` scaffold + UI | P0 | 3h | kész |
| PM-4 | `bus_inspector` scaffold + UI | P0 | 3h | kész |
| PM-5 | `plugin_manager_ui` scaffold + UI | P0 | 2h | kész |
| PM-6 | `webview_host` Rust plugin | P0 | 2h | kész |
| PM-7 | `bus_graph` plugin (extract from `bus_graph.rs`) | P0 | 2h | kész |
| PM-8 | Host `main.rs` tisztítás - UI függvények törlése | P0 | 2h | kész |
| PM-9 | Plugin registration / discovery mechanizmus | P0 | 1h | kész (service topicok + sync script) |
| PM-10 | Tesztelés: `cargo test`, host indítás, plugin load/unload | P0 | 1h | kész |

**Összes becslés: ~18h**

---

## Plugin Template (Cookiecutter / cargo-generate)

```bash
# Használat:
cargo generate --git https://github.com/Kroner-bit/chart-plugin-template --name my_plugin
```

### Template struktúra
```
plugin-template/
├── Cargo.toml.template
├── plugin.toml.template
├── src/
│   ├── lib.rs.template
│   ├── ui.rs.template
│   ├── bus.rs.template
│   └── state.rs.template
├── plugin.toml.template
└── README.md.template
```

### lib.rs.template
```rust
use plugin_api::{HostApi, UiNode, UiEvent, ButtonVariant, TextStyle, Tone, UiEvent, UiNode, plugin_api::ui_event_topic};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicPtr, Ordering};

static HOST_API: AtomicPtr<HostApi> = AtomicPtr::new(std::ptr::null_mut());

const PANEL_ID: &str = "{{plugin_name}}_panel";
const MENU_ITEM_ID: &str = "{{menu_item_id}}";

fn render_panel() -> UiNode {
    UiNode::column(vec![
        UiNode::heading("{{plugin_name}}"),
        UiNode::card("Status", vec![
            UiNode::label("Ready"),
        ]),
        UiNode::card("Actions", vec![
            UiNode::row(vec![
                UiNode::button("action1".into(), "Action".into(), ButtonVariant::Primary),
            ]),
        ]),
    ])
}

fn handle_event(ev: &UiEvent) {
    if ev.topic == ui_event_topic("{{plugin_name}}_panel") {
        if let Some(widget_id) = ev.payload.get("widget_id").and_then(|v| v.as_str()) {
            if widget_id == "action1" && ev.kind == "click" {
                // Handle action
            }
        }
    }
}

extern "C" fn on_bus_event(
    _user_data: *mut c_void,
    _sender: *const c_char,
    topic: *const c_char,
    payload: *const u8,
    payload_len: usize,
) {
    let api_ptr = HOST_API.load(Ordering::SeqCst);
    if api_ptr.is_null() || topic.is_null() { return; }
    let topic = unsafe { CStr::from_ptr(topic) }.to_string_lossy();
    let is_menu = topic == plugin_api::MENU_TOPIC;
    if !is_menu { return; }
    // Handle menu click
}

#[no_mangle]
pub unsafe extern "C" fn plugin_init(api: *const HostApi) -> i32 {
    if api.is_null() { return -1; }
    HOST_API.store(api as *mut HostApi, Ordering::SeqCst);
    let host = &*api;

    // Register menu item
    if let (Ok(id), Ok(label)) = (CString::new("{{menu_item_id}}"), CString::new("{{Plugin Name}}")) {
        (host.register_menu_item)(host.host_ctx, id.as_ptr(), label.as_ptr(), std::ptr::null());
    }

    // Subscribe to own panel events
    if let Ok(topic) = CString::new(plugin_api::ui_event_topic(PANEL_ID)) {
        (host.subscribe)(host.host_ctx, topic.as_ptr(), on_bus_event, std::ptr::null_mut());
    }

    // Open initial panel
    host.render_panel(
        host.host_ctx,
        CString::new(PANEL_ID).unwrap().as_ptr(),
        CString::new("{{Plugin Name}}").unwrap().as_ptr(),
        CString::new(serde_json::to_string(&render_panel()).unwrap()).unwrap().as_ptr(),
    );

    0
}
```