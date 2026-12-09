# Prompt-ok az egyes tervek elindításához

> Minden promptot **új chat ablakban** (új context window) indíts el!

---

# 1. Kernel Refactor (Első!)

> **Goal**: Extract `host/src/main.rs` (~7000 lines) into modular `kernel/` modules, reducing `main.rs` to ~200 lines bootstrap.

**Working Directory**: `C:\Users\KESELYU\.t3\projects\chart`

**Plan Reference**: `plans/kernel_refactor/00_overview.md` and `plans/kernel_refactor/01_tasks.md`

**Current State**: 
- Host builds, 14/14 tests pass
- Recent fixes: crash on workspace switch (fixed), WebView menu overlay (fixed)
- Plans committed in `plans/kernel_refactor/`

**Your Task**: Execute tasks K-1 through K-10 in order:

### K-1: Create `host/src/kernel/` module structure
```bash
mkdir -p host/src/kernel
```
Create `host/src/kernel/mod.rs` with all public exports (see 01_tasks.md K-1)

### K-2: `app.rs` - App lifecycle, event loop, on_exit
Move `HostApp` struct and `impl eframe::App` from `main.rs` to `kernel/app.rs`

### K-3: `dock.rs` - Workspace/Dock abstraction
- Move `Workspace`, `TabContent`, `PanelTab`, `default_workspaces`, `workspace()` 
- **Critical**: Fix `add_tab` to use node index traversal instead of traversal position (crash fix)
- Move `add_tab`, `add_tab_in_background`, `ensure_tab`, `open_or_focus`, `find_tab_by`, `switch_workspace`

### K-4: `plugin_host.rs` - PluginManager export
Move `PluginManager`, `PluginEntry`, `LoadedPlugin`, `UiCommand`, all methods

### K-5: `bus.rs` - MessageBus (move existing, ensure exports)

### K-6: `layout.rs` - workspaces.bin IO (move existing)

### K-7: `session.rs` - plugins.session.json IO (move existing)

### K-6: `logging.rs` - tracing setup (move existing)

### K-7: `process.rs` - ProcessRegistry wrapper (new thin wrapper)

### K-8: `main.rs` rewrite to ~200 line bootstrap
```rust
// ~200 lines: only bootstrap
mod kernel;
mod layout;
mod session;
mod ui_kit;

fn main() -> eframe::Result<()> {
    let logging = kernel::logging::init_logging();
    let (workspaces, active_ws) = layout::apply(default_workspaces());
    let options = eframe::NativeOptions { ... };
    eframe::run_native("Modular Host", options, Box::new(|cc| {
        ui_kit::apply_theme(&cc.egui_ctx);
        let dock_style = kernel::dock_style(&cc.egui_ctx.style());
        kernel::HostApp::spawn_ui_watchdog(cc.egui_ctx.clone());
        tracing::info!("Watchdog started");
        Ok(Box::new(kernel::HostApp::new(logging.ui_rx, logging.log_path, dock_style)))
    }))
}
```

### K-9: Update `host/Cargo.toml` with kernel module

### K-10: Tests & Verification
- `cargo test --workspace` → 14/14 pass
- `cargo build --workspace` → warning-free
- Host starts, plugins load, layout/session restore works
- `host/src/main.rs` ≤ 300 lines

## Acceptance Criteria
- [ ] `host/src/main.rs` ≤ 300 lines
- [ ] `host/src/kernel/` modules compile
- [ ] `cargo test --workspace` 14/14 pass
- [ ] `cargo build --workspace` warning-free
- [ ] Host starts, plugins load, layout/session restore works
- [ ] Plugin load/unload works
- [ ] Bus messaging works
- [ ] WebView hiding works (menu open)
- [ ] Workspace rename works (F2/F3/F4/Rename)
- [ ] WebView menu overlay fix (Foreground layer)
- [ ] Crash fix: add_tab index error eliminated

## Instructions
1. Work in `host/src/kernel/` directory
2. Follow K-1 through K-10 in order
3. Run `cargo check` after each module
4. Run full test suite after completion
7. Commit when all ACs met

**Current Branch**: `master` (commit 772c56f)
**Create branch**: `git checkout -b kernel-refactor`

Start with K-1: Create `host/src/kernel/` and `mod.rs` with exports.

---

# 2. SDK Publish (Kernel Refactor után)

## SDK Publish - Phase 2

**Goal**: Publish 3 crates to crates.io as v1.0.0: `plugin_api`, `ui_kit`, `plugin_runner`

**Working Directory**: `C:\Users\KESELYU\.t3\projects\chart`

**Plan Reference**: `plans/sdk_publish/00_overview.md`

**Prerequisites**: Kernel Refactor complete, all tests pass

**Tasks**:
1. S-1: `plugin_api/Cargo.toml` metadata + `publish = true`
2. S-2: `ui_kit/Cargo.toml` metadata + `publish = true`  
3. S-3: `plugin_runner/Cargo.toml` + `build.rs`
4. S-4: `CHANGELOG.md` all three crates
5. S-5: `README.md` all three crates
5. S-6: `cargo publish --dry-run` all three
6. S-7: `cargo publish` (CRATES_IO_TOKEN env var)
7. S-8: Git tag `v1.0.0-sdk` + push
8. S-9: GitHub Release `v1.0.0-sdk` with binaries

**Acceptance Criteria**:
- [ ] `cargo test --workspace` 14/14 pass
- [ ] `cargo publish --dry-run` all three succeed
- [ ] `cargo publish` succeeds (CRATES_IO_TOKEN set)
- [ ] `cargo search plugin_api` → 1.0.0 visible
- [ ] `cargo search ui_kit` → 1.0.0 visible
- [ ] `cargo search plugin_runner` → 1.0.0 visible
- [ ] Git tag `v1.0.0-sdk` pushed
- [ ] GitHub Release `v1.0.0-sdk` with binaries

---

## 3. Plugin Migration (SDK Publish után)

## Plugin Migration - Phase 3

**Goal**: Extract 6 built-in features from host into separate plugins

**Working Directory**: `C:\Users\KESELYU\.t3\projects\chart`

**Plan Reference**: `plans/plugin_migration/00_overview.md`

**Prerequisites**: SDK published (v1.0.0 available on crates.io)

**Plugins to Create**:
1. `log_viewer` - Logs panel (filter, export, clear, tail)
2. `process_explorer` - Process Monitor (tree, filter, kill, CPU/RAM)
4. `bus_inspector` - Message Bus UI (publish, log, replay, Use/Resend)
4. `plugin_manager_ui` - Plugin Manager UI (load/unload, autostart)
5. `webview_host` - WebView2 hosting (Rust plugin)
6. `bus_graph` - Bus Graph visualization (extract from bus_graph.rs)

**Plugin Structure**:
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

**Acceptance Criteria**:
- [ ] All 6 plugins build and load
- [ ] Host kernel cleaned: no `show_logs`, `show_process_monitor`, etc. in main.rs
- [ ] Host main.rs ≤ 2000 lines
- [ ] All plugins load/unload work
- [ ] Layout/session restore works
- [ ] 14/14 tests pass

---

## 4. Permission System (Plugin Migration után)

## Permission System - Phase 4

**Goal**: Capability-based sandbox for plugins

**Plan Reference**: `plans/permission_system/00_overview.md`

**Capabilities to Implement**:
- Bus: `bus.publish`, `bus.subscribe`
- UI: `webview`, `menu_item`, `notification`
- Process: `process.spawn`, `process.kill`
- Filesystem: `fs.read`, `fs.write` (sandboxed)
- Network: `network.connect`, `network.listen`
- System: `system.info`, `clipboard`

**Key Changes**:
1. `Capability` enum + `HostApi::has_capability`
2. Every `HostApi` method checks required capability
3. `plugin.toml` `[capabilities]` section parsing
4. `LoadedPlugin` stores capabilities
5. Session save/load includes capabilities
6. Default: NO capabilities (deny by default)

**Acceptance Criteria**:
- [ ] No capability → `open_webview_panel` returns EPERM
- [ ] `webview` capability → `open_webview_panel` works
- [ ] Capability check logged with plugin name
- [ ] Session save/load preserves capabilities

---

## 5. Hot Reload (Permission System után)

## Hot Reload - Phase 5

**Goal**: Auto reload plugins on code change

**Plan Reference**: `plans/hot_reload/00_overview.md`

**Key Features**:
- `notify` crate file watcher with debounce (500ms default)
- Config via `plugin.toml` `[hot_reload]` section
- Rust: `cargo build --release` in plugin dir
- Python: `python -m py_compile` syntax check
- Build failure → rollback, error in log/UI, plugin NOT unloaded
- Success → unload → load, panel tab preserved, "Reloaded" badge 3s
- UI: "Auto Reload" checkbox + "Reload" button in Plugin Manager

**Acceptance Criteria**:
- [ ] Rust plugin edit → auto rebuild + reload
- [ ] Python plugin edit → syntax check → reload
- [ ] Build error → rollback, error in log/UI
- [ ] Panel tab preserved, content refreshes
- [ ] "Reloaded" badge 3s in plugin menu
- [ ] Auto reload toggle works

---

## 6. Documentation (Utolsó)

## Documentation - Phase 6

**Plan Reference**: `plans/docs/00_overview.md`

**Deliverables**:
1. **mdBook** - Online book (mdbook)
   - Architecture, Plugin Dev Guide, User Guide, API Reference
2. **OpenAPI/Swagger** - REST/Bus API reference
   - `utoipa` annotations in `plugin_api`
   - Swagger UI embedded in host at `/docs/api`
3. **Plugin Template Docs** - Cookiecutter template docs
4. **CI/CD** - GitHub Actions: mdBook build + deploy Pages
5. **PDF Export** - `mdbook-pdf` for offline

**Key Files**:
- `docs/book.toml` + `SUMMARY.md`
- `plugin_api` with `utoipa` annotations
- Swagger UI embedded at `/docs/api`
- GitHub Actions: mdBook build + deploy Pages
- Link checker (lychee) in CI
- PDF export (`mdbook-pdf`)