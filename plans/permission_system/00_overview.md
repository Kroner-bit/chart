# Permission System Terv

> **Állapot: Phase 4 KÉSZ (2026-12-08).** Implementálva: `plugin_api/src/capability.rs`
> (`Capability` + `HostApi::has_capability`), `host/src/kernel/permissions.rs`
> (manifest parsing, kényszerítés), `plugin_runner/src/main.rs` (runner oldali
> gate + `has_capability`), `session.rs`/`plugin_host.rs` (session mentés/betöltés).
> A scope-szintű kényszerítés (topic/sandbox elérési út/host szűrés) a következő fázis.

## Cél
Capability-alapú jogosultság rendszer a pluginokhoz. A host ellenőrzi minden `HostApi` hívás előtt, hogy a pluginnak van-e a szükséges capability.

## Jelenlegi állapot
- Nincs jogosultság rendszer
- Bármely plugin bármely `HostApi` hívást meghívhat
- Nincs resource limit, network policy, filesystem sandbox

## Cél állapot

### Capability típusok
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Capability {
    // Bus
    BusPublish,      // bus.publish()
    BusSubscribe,    // bus.subscribe()

    // UI
    WebView,         // open_webview_panel, render_panel
    MenuItem,        // register_menu_item
    Notification,    // toast/notification API (jövőben)

    // Process
    ProcessSpawn,    // register_process, process spawning
    ProcessKill,     // kill_process

    // Filesystem
    FsRead,          // read files (sandboxed)
    FsWrite,         // write files (sandboxed)

    // Network
    NetworkConnect,  // outbound connections
    NetworkListen,   // inbound listeners

    // System
    SystemInfo,      // system info access
    Clipboard,       // clipboard read/write
}

impl Capability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Capability::BusPublish => "bus.publish",
            Capability::BusSubscribe => "bus.subscribe",
            Capability::WebView => "webview",
            Capability::MenuItem => "menu.item",
            Capability::Notification => "notification",
            Capability::ProcessSpawn => "process.spawn",
            Capability::ProcessKill => "process.kill",
            Capability::FsRead => "fs.read",
            Capability::FsWrite => "fs.write",
            Capability::NetworkConnect => "network.connect",
            Capability::NetworkListen => "network.listen",
            Capability::SystemInfo => "system.info",
            Capability::Clipboard => "clipboard",
        }
    }
}
```

### Plugin Manifestban (plugin.toml)
```toml
[capabilities]
bus_publish = ["ui.event.*", "log.*", "custom.*"]
bus_subscribe = ["demo.topic", "ui.event.*"]
webview = true
menu_item = true
process_spawn = false
fs_read = ["logs", "config"]
fs_write = ["data"]
network_connect = ["api.github.com", "api.githubusercontent.com"]
network_listen = []
```

### HostApi változtatások
```rust
#[repr(C)]
pub struct HostApi {
    // ... meglévő mezők ...
    
    /// Ellenőrzi, hogy a pluginnak van-e a capability-je.
    /// Ha nincs, a hívás `EPERM` hibakóddal sikertelen.
    pub has_capability: extern "C" fn(ctx: *mut c_void, capability: *const c_char) -> bool,
    
    // Meglévő metódusok belsőleg ellenőrzik a capability-t
    // pl. open_webview_panel -> WebView capability szükséges
}
```

## Fogadási Kritériumok

### AC-1: Capability ellenőrzés
- [x] `HostApi::has_capability` implementálva
- [x] Minden `HostApi` metódus belsőleg ellenőrzi a szükséges capability-t
- [x] Nincs capability -> `EPERM` hiba, hibaüzenet logolva (plugin névvel)

### AC-2: Manifest támogatás
- [x] `plugin.toml` `[capabilities]` szekció parsolt (`host/src/kernel/permissions.rs`)
- [x] Plugin betöltéskor capability-k betöltése `LoadedPlugin`-be
- [x] Alapértelmezett: nincsenek capability-k (minimum jogok)

### AC-3: Plugin sessionben capability-k mentése
- [x] `plugins.session.json` kiterjesztve capability-kkal
- [x] Autostart esetén capability-k visszaállítása

### AC-4: Tesztelés
- [x] Nincs capability -> `open_webview_panel` -> `EPERM`
- [x] `webview` capability -> `open_webview_panel` működik
- [x] `bus_publish` capability nélkül -> `bus.publish` -> `EPERM`

## Feladatok

| ID | Feladat | Prioritás | Becslés |
|----|---------|-----------|---------|
| P-1 | `Capability` enum + `HostApi::has_capability` | P0 | 2h |
| P-2 | `HostApi` metódusok capability check beszúrása | P0 | 3h |
| P-3 | `plugin.toml` `[capabilities]` parsing | P0 | 2h |
| P-4 | `LoadedPlugin` capability-k tárolása | P0 | 1h |
| P-5 | `session.rs` capability mentés/betöltés | P1 | 1h |
| P-6 | Teszt: capability nélkül sikertelen hívás | P0 | 1h |
| P-7 | Teszt: capability-val sikeres hívás | P0 | 1h |

**Összes becslés: ~10h**

---

## Implementációs részletek

### HostApi bővítés
```rust
#[repr(C)]
pub struct HostApi {
    // ... meglévő mezők ...
    
    pub has_capability: extern "C" fn(ctx: *mut c_void, capability: *const c_char) -> bool,
}

impl HostApi {
    fn check_capability(&self, ctx: *mut c_void, cap: Capability) -> Result<(), i32> {
        let cap_str = cap.as_str();
        let c_str = CString::new(cap_str).unwrap();
        let has = (self.has_capability)(self.host_ctx, c_str.as_ptr());
        if !has {
            tracing::warn!(plugin = ?self.plugin_name, capability = %cap_str, "Capability denied");
            return Err(libc::EPERM);
        }
        Ok(())
    }
    
    // Példa metódus capability checkkel
    pub fn open_webview_panel_safe(&self, ctx, panel_id, title, url, is_html) -> i32 {
        self.check_capability(ctx, Capability::WebView)?;
        // eredeti implementáció
    }
}
```

### Plugin.toml séma
```toml
[capabilities]
bus_publish = ["ui.event.*", "log.*"]  # glob minta
bus_subscribe = ["demo.topic", "ui.event.*"]
webview = true
menu_item = true
process_spawn = false
process_kill = false
fs_read = ["logs", "config", "data"]
fs_write = ["data", "cache"]
network_connect = ["api.github.com", "api.githubusercontent.com"]
network_listen = []
system_info = false
clipboard = false
```

### PluginManager módosítások
```rust
impl PluginManager {
    fn load_rust_plugin(&mut self, path: &str) -> Result<(), String> {
        // ...
        let caps = parse_capabilities(&path); // plugin.toml-ból
        let plugin = LoadedPlugin {
            // ...
            capabilities: caps,
        };
        // ...
    }
}
```

### PluginContext (host_ctx) bővítés
```rust
struct PluginCtx {
    name: String,
    host: HostContext,
    subs: Mutex<Vec<(String, usize)>>,
    capabilities: HashSet<Capability>,  // ÚJ
}
```

---

## Tesztesetek

```rust
#[test]
fn webview_without_capability_denied() {
    let bus = MessageBus::new();
    let processes = ProcessRegistry::new();
    let (ui_tx, _) = unbounded();
    let mut pm = PluginManager::new(bus, processes, ui_tx);
    
    // Plugin webview capability nélkül
    let entry = PluginEntry {
        name: "test".into(),
        path: PathBuf::from("test.dll"),
        is_python: false,
    };
    // Mock: capability nélkül betöltés
    // ...
    
    // open_webview_panel hívás -> EPERM
}

#[test]
fn webview_with_capability_works() {
    // capability: webview -> sikeres
}

#[test]
fn bus_publish_without_capability_denied() {
    // ...
}
```