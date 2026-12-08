# Kernel Refactor - Részletes Feladatlista

## K-1: `kernel/` mappa létrehozása, `mod.rs` exports
**Prioritás**: P0 | **Becslés**: 0.5h

### Feladat
```bash
mkdir -p host/src/kernel
```

**host/src/kernel/mod.rs** tartalma:
```rust
//! Kernel modulok - Host magja
pub mod app;
pub mod dock;
pub mod plugin_host;
pub mod bus;
pub mod layout;
pub mod session;
pub mod logging;
pub mod process;

// Re-exportok a host számára
pub use app::HostApp;
pub use dock::{Workspace, TabContent, PanelTab, default_workspaces, add_tab};
pub use plugin_host::{PluginManager, PluginEntry, LoadedPlugin, UiCommand};
pub use bus::{MessageBus, BusEvent, BusSnapshot, EdgeView, HOST_SENDER, HOST_EDGE_IDLE_TTL};
pub use layout::{apply, to_bytes, layout_path, SavedLayout, apply_bytes};
pub use session::{load_default, save as save_session, session_path};
pub use logging::{init_logging, Logging};
pub use process::{ProcessRegistry, ManagedProcess};
```

**Fogadási kritérium:**
- [ ] `host/src/kernel/mod.rs` létrejön
- [ ] `cargo check` lefut warning nélkül
- [ ] `use crate::kernel::*` működik `main.rs`-ben

---

## K-2: `app.rs` - App lifecycle, event loop
**Prioritás**: P0 | **Becslés**: 1h

### Tartalom
```rust
// host/src/kernel/app.rs
use crate::{dock, plugin_host, bus, layout, session, logging, process, ...};

pub struct HostApp {
    workspaces: Vec<Workspace>,
    active_ws: usize,
    dock_style: egui_dock::Style,
    bus: MessageBus,
    processes: ProcessRegistry,
    plugin_manager: PluginManager,
    ui_rx: Receiver<UiCommand>,
    log_rx: Receiver<String>,
    log_path: PathBuf,
    log_lines: Vec<String>,
    bus_logs: Vec<BusEvent>,
    plugin_panels: HashMap<String, PluginPanel>,
    panel_states: HashMap<String, PanelState>,
    dismissed_panels: HashSet<String>,
    webviews: HashMap<String, WebView>,
    webview_owners: HashMap<String, String>,
    webview_visible: HashMap<String, bool>,
    last_window_pos: Option<egui::Pos2>,
    last_update_start: Option<Instant>,
    pending_webviews: Vec<(String, String, String, bool)>,
    webview_rects: HashMap<String, [f64; 4]>,
    webview_bounds_last: HashMap<String, Instant>,
    window_had_focus: bool,
    available_plugins: Vec<PluginEntry>,
    bus_topic_input: String,
    bus_payload_input: String,
    bus_filter_topic: String,
    bus_filter_text: String,
    status_msg: String,
    status_seen: String,
    status_at: Instant,
    last_layout_bytes: Vec<u8>,
    last_layout_check: Instant,
    plugin_menu_items: Vec<(String, plugin_api::MenuItem)>,
    last_session_json: String,
    pending_menu_click: Option<plugin_api::MenuItem>,
    overlay_open: bool,
    rename_open: bool,
    rename_draft: String,
}

impl HostApp {
    fn new(log_rx: Receiver<String>, log_path: PathBuf, dock_style: egui_dock::Style) -> Self { ... }
    fn switch_workspace(&mut self, ws: usize) { ... }
    fn save_layouts(&mut self) { ... }
    fn close_panels(&mut self, owner: &str, only: Option<&str>) { ... }
    fn sync_webview_visibility(&mut self, window_moving: bool) { ... }
    fn cleanup_closed_tabs(&mut self) { ... }
    fn publish_ui_events(&mut self, events: Vec<UiEvent>) { ... }
    fn menu_bar(&mut self, ctx: &egui::Context) { ... }
    fn status_bar(&self, ctx: &egui::Context) { ... }
    fn rename_dialog(&mut self, ctx: &egui::Context) { ... }
}

impl eframe::App for HostApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) { ... }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_layouts();
        self.plugin_manager.shutdown_all();
    }
}
```

**Fogadási kritérium:**
- [ ] `cargo check` lefut warning nélkül
- [ ] Host elindul, plugin-ok betöltődnek
- [ ] `cargo test` - 14/14 teszt átmegy

---

## K-3: `dock.rs` - Workspace/Dock abstraction
**Prioritás**: P0 | **Becslés**: 1.5h

### Tartalom
```rust
use egui_dock::{DockState, Node, NodeIndex, SurfaceIndex, TabIndex, TabViewer, Style};
use crate::{TabContent, PanelTab, Workspace};

pub const NODE_W: f32 = 168.0;
pub const NODE_H: f32 = 24.0;
pub const HEADER_H: f32 = 22.0;
pub const MAX_SPACING: f32 = 46.0;

pub fn default_workspaces() -> Vec<Workspace> { ... }
pub fn workspace(name: &str, key: egui::Key, left: Vec<TabContent>, right: Vec<TabContent>) -> Workspace { ... }

fn add_tab(dock: &mut DockState<PanelTab>, content: TabContent) {
    // Fix: tree index traversal helyett node index keresés
    let main = SurfaceIndex::main();
    let target = match dock.focused_leaf() {
        Some((s, n)) if s == SurfaceIndex::main() => Some(n),
        _ => {
            let tree = dock.main_surface();
            (0..tree.len())
                .map(NodeIndex)
                .find(|&n| dock.main_surface()[n].is_leaf())
        }
    };
    if let Some(n) = target {
        if let Node::Leaf { tabs, .. } = &mut dock.main_surface_mut()[n] {
            tabs.push(PanelTab::new(content));
            return;
        }
    }
    dock.main_surface_mut().push_to_first_leaf(PanelTab::new(content));
}

fn add_tab_in_background(&mut self, content: TabContent) {
    add_tab(self.dock_mut(), content);
}

fn ensure_tab(&mut self, content: TabContent, pred: impl Fn(&TabContent) -> bool) { ... }
fn open_or_focus(&mut self, content: TabContent) { ... }
fn find_tab_by<F: Fn(&TabContent) -> bool>(&self, pred: F) -> Option<(usize, SurfaceIndex, NodeIndex, TabIndex)> { ... }

fn switch_workspace(&mut self, ws: usize) { ... }
```

**Fogadási kritérium:**
- [ ] `add_tab` nem panikol üres/restored layout-on
- [ ] `cargo test` - `add_tab_works_without_a_focused_leaf` és `add_tab_works_on_a_restored_layout` átmegy
- [ ] `cargo test` - `order_columns_eliminates_avoidable_crossings` átmegy

---

## K-4: `plugin_host.rs` - PluginManager export
**Prioritás**: P0 | **Becslés**: 1h

### Tartalom
```rust
// host/src/kernel/plugin_host.rs
use crate::{bus, process, session, ...};

pub struct PluginManager { ... }
pub struct LoadedPlugin { ... }
pub struct PluginEntry { ... }
pub enum UiCommand { ... }

impl PluginManager {
    pub fn new(bus, processes, ui_tx) -> Self { ... }
    pub fn is_loaded(&self, path: &Path) -> bool { ... }
    pub fn is_pending(&self, path: &Path) -> bool { ... }
    pub fn autostart_paths(&self) -> Vec<PathBuf> { ... }
    pub fn set_autostart(&mut self, paths: Vec<PathBuf>) { ... }
    pub fn autostart(&mut self) -> usize { ... }
    pub fn load(&mut self, entry: &PluginEntry) -> Result<(), String> { ... }
    pub fn unload_plugin(&mut self, path: &Path) -> Result<(), String> { ... }
    pub fn forget(&mut self, owner: &str, pid: u32) -> bool { ... }
    pub fn poll(&mut self) -> Vec<String> { ... }
    pub fn shutdown_all(&mut self) { ... }
    pub fn rust_topics(&self, key: &str) -> Vec<String> { ... }
}

// Rust plugin runner indítása
fn start_runner(...) -> Result<LoadedPlugin, String> { ... }
fn runner_reader(...) { ... }
fn find_runner() -> Result<PathBuf, String> { ... }
fn send_to(control: &Arc<Mutex<TcpStream>>, msg: &RunnerMessage) -> io::Result<()> { ... }
fn forward_output(...) { ... }
fn start_runner(...) -> Result<LoadedPlugin, String> { ... }
fn runner_reader(...) { ... }

// Python plugin
fn find_python() -> Option<(String, Vec<String>)> { ... }
fn load_python_plugin(&mut self, script_path: &str) -> Result<(), String> { ... }
```

**Fogadási kritérium:**
- [ ] `cargo check` warning nélkül
- [ ] `cargo test` - plugin manager tesztek átmennek

---

## K-5: `bus.rs` - MessageBus (marad, csak export)
**Prioritás**: P0 | **Becslés**: 0.5h

**Fogadási kritérium:**
- [ ] `cargo check` warning nélkül
- [ ] `cargo test` - bus tesztek átmennek (4 teszt)

---

## K-5: `layout.rs` - workspaces.bin IO (marad)
**Prioritás**: P0 | **Becslés**: 0.5h

**Fogadási kritérium:**
- [ ] `cargo test` - layout tesztek (4 teszt) átmennek

---

## K-5: `session.rs` - plugins.session.json IO (marad)
**Prioritás**: P0 | **Becslés**: 0.5h

**Fogadási kritérium:**
- [ ] `cargo test` - session tesztek (2 teszt) átmennek

---

## K-6: `logging.rs` - tracing setup (marad)
**Prioritás**: P0 | **Becslés**: 0.5h

**Fogadási kritérium:**
- [ ] `cargo check` warning nélkül

---

## K-7: `process.rs` - ProcessRegistry wrapper
**Prioritás**: P0 | **Becslés**: 0.5h

### Tartalom
```rust
pub use process_monitor::{ProcessRegistry, ManagedProcess};
```

**Fogadási kritérium:**
- [ ] `cargo check` warning nélkül

---

## K-8: `main.rs` átírás - bootstrap
**Prioritás**: P0 | **Becslés**: 1h

### Cél: ~200 sor
```rust
// host/src/main.rs
mod kernel;
mod layout;
mod session;
mod ui_kit;

use kernel::{HostApp, Logging, default_workspaces, apply_theme, dock_style, ...};
use session::init_logging;

fn main() -> eframe::Result<()> {
    let logging = init_logging();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Modular Host")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Modular Host",
        options,
        Box::new(|cc| {
            let (workspaces, active_ws) = layout::apply(default_workspaces());
            ui_kit::apply_theme(&cc.egui_ctx);
            let dock_style = dock_style(&cc.egui_ctx.style());
            let log_path = logging.log_path.clone();
            let log_rx = logging.ui_rx.clone();
            tracing::info!("Watchdog started");
            let app = HostApp::new(log_rx, log_path, dock_style);
            Ok(Box::new(app))
        })
    }
```

**Fogadási kritérium:**
- [ ] `host/src/main.rs` ≤ 300 sor
- [ ] `cargo build --workspace` sikeres
- [ ] Host elindul, plugin-ok betöltődnek

---

## K-9: `Cargo.toml` frissítés
**Prioritás**: P0 | **Becslés**: 0.25h

```toml
# host/Cargo.toml
[package]
name = "host"
version = "0.1.0"
edition = "2021"

[dependencies]
kernel = { path = "." }  # vagy path = "src/kernel"
plugin_api = { path = "../plugin_api" }
ui_kit = { path = "../ui_kit" }
eframe = { version = "0.30", default-features = false, features = ["default_fonts", "glow"] }
egui_dock = "0.15"
egui_extras = { version = "0.30", default-features = false }
crossbeam-channel = "0.5"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
bincode = "1.3"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tracing-appender = "0.2"
wry = "0.50"
sysinfo = "0.33"
libloading = "0.8"
windows-sys = { version = "0.59", features = ["Win32_System_Console", "Win32_Foundation", "Win32_System_JobObjects", "Win32_System_Threading"] }
```

---

## K-10: Tesztlefedettség ellenőrzése
**Prioritás**: P0 | **Becslés**: 1h

### Új tesztek
```rust
// host/src/kernel/dock.rs - #[cfg(test)] mod tests
#[test]
fn add_tab_works_without_a_focused_leaf() { ... }

#[test]
fn add_tab_works_on_a_restored_layout() { ... }

#[test]
fn renamed_workspace_keeps_its_name() {
    let mut workspaces = default_workspaces();
    workspaces[2].name = "Trading".to_string();
    let bytes = to_bytes(&workspaces, 0).expect("serialise");
    let (restored, _) = apply_bytes(default_workspaces(), &bytes);
    assert_eq!(restored[2].name, "Trading");
    assert_eq!(restored[0].name, "Overview");
}
```

### Minden teszt lefut
```bash
cargo test --workspace
# 14 passed; 0 failed
```

---

## Futtatási sorrend

```bash
# 1. Kernel modulok létrehozása
mkdir -p host/src/kernel
# K-1: mod.rs
# K-2: app.rs
# K-3: dock.rs
# K-4: plugin_host.rs
# K-5: bus.rs (move)
# K-6: layout.rs (move)
# K-7: session.rs (move)
# K-6: logging.rs (move)
# K-7: process.rs (new)

# 2. Cargo.toml update
# K-8: main.rs rewrite

# 3. Build & Test
cargo check
cargo test --workspace
cargo build --workspace
```

---

## Commit Stratégia

```bash
git add -A
git commit -m "kernel refactor: extract kernel/ modules, reduce main.rs to bootstrap"
git push origin master
```

---

## Ellenőrzési Lista (Final Checklist)

- [ ] `host/src/main.rs` ≤ 300 sor
- [ ] `host/src/kernel/` modulok fordulnak
- [ ] `cargo test --workspace` 14/14 átmegy
- [ ] `cargo build --workspace` warning nélkül
- [ ] Host elindul, plugin-ok betöltődnek
- [ ] Layout mentés/visszaállítás működik
- [ ] Session mentés/visszaállítás működik
- [ ] Plugin load/unload működik
- [ ] Bus üzenetküldés működik
- [ ] WebView takarás működik (menü nyitáskor elrejtés)
- [ ] Munkaterület átnevezés működik (F2/F3/F4/Rename)
- [ ] WebView menü fedés fixálva (Foreground layer)
- [ ] Crash fix: add_tab index hiba eliminated