# Hot Reload Terv

## Cél
Plugin kód módosítása után automatikus unload/reload anélkül, hogy a hostot újra kellene indítani.

## Jelenlegi állapot
- Plugin unload/load manuális (UI gombbal)
- Kód módosítás után manuális rebuild + reload kell
- Nincs file watcher

## Cél állapot

### Hot Reload Folyamat
```
1. File watcher (notify) detektál .rs/.py változtatást
2. Plugin unload (shutdown message + process kill)
2. Cargo build / python syntax check
3. Plugin load (új folyamat)
4. UI automatikusan frissül (panel menüben "Reloaded" badge)
```

### Konfiguráció (plugin.toml)
```toml
[hot_reload]
enabled = true
debounce_ms = 500          # file watcher debounce
cargo_args = ["--release"] # vagy --debug
pre_build_cmd = ""         # opcionális előtti parancs
post_load_cmd = ""         # opcionális utáni parancs
watch_paths = ["src", "Cargo.toml", "plugin.toml"]
ignore_paths = ["target", ".git"]
```

## Fogadási Kritériumok

### AC-1: File Watcher
- [x] `notify` crate-al file watcher
- [x] Debounce (alap 500ms)
- [x] Csak `watch_paths` alatt változás triggerel
- [x] `ignore_paths` kizárva

### AC-2: Build Pipeline
- [x] Rust: `cargo build --release` (vagy config szerint) a plugin mappában
- [x] Python: syntax check (`python -m py_compile`)
- [x] Build hiba -> hibaüzenet logba + UI-ban, plugin nem unloadolódik (rollbacak)

### AC-3: Reload Flow
- [x] Build sikeres -> `PluginManager::reload(path)` 
- [x] Unload (shutdown + kill) -> Load
- [x] Plugin panel tab megmarad (UID megmarad), tartalom frissül
- [x] "Reloaded" badge 3 mp-ig a plugin menüben

### AC-4: UI Integráció
- [x] Plugin Manager panelben "Auto Reload" checkbox
- [x] "Reload" gomb manuális triggerhez
- [ ] Build log ablak (opcionális, kattintásra)

### AC-5: Python Támogatás
- [x] Python plugin syntax check + restart
- [ ] Python plugin state persistence (opcionális)

## Fogadási Kritériumok

### AC-1: File Watcher
- [x] `notify` crate file watcher működik
- [x] Debounce működik (500ms default)
- [x] `watch_paths` / `ignore_paths` config működik

### AC-2: Build Pipeline
- [x] Rust build `cargo build` plugin mappában
- [x] Python syntax check
- [x] Build hiba -> rollback, hiba log/UI

### AC-3: Reload Flow
- [x] Unload -> Build -> Load automatizált
- [x] Panel tab megmarad, tartalom frissül
- [x] "Reloaded" badge 3mp

### AC-4: UI
- [x] Plugin Manager: "Auto Reload" checkbox
- [x] "Reload" gomb manuális

## Feladatok

| ID | Feladat | Prioritás | Becslés | Állapot |
|----|---------|-----------|---------|---------|
| HR-1 | `notify` dependency + `FileWatcher` struct | P0 | 2h | ✅ kész (`kernel/hot_reload.rs`) |
| HR-2 | `PluginManager::reload_plugin(path)` implementáció | P0 | 3h | ✅ kész (`poll_hot_reload` állapotgép) |
| HR-3 | `PluginManager::start_file_watcher()` + debounce | P0 | 2h | ✅ kész (`HotReloadManager::sync/take_ready`) |
| HR-4 | Build pipeline (Rust + Python) | P0 | 3h | ✅ kész (`build_rust` / `check_python` + staging) |
| HR-5 | UI: "Auto Reload" checkbox + "Reload" gomb | P1 | 2h | ✅ kész (`plugin_manager_ui` + `plugin.autoreload`/`plugin.reload` topicok) |
| HR-6 | Plugin panel "Reloaded" badge (3mp) | P1 | 1h | ✅ kész (`host.status` = `Reloaded <név>`) |
| HR-7 | Build log ablak (opcionális) | P2 | 2h | ⏭️ elhalasztva (opcionális) |
| HR-8 | Teszt: Rust plugin módosítás -> auto reload | P0 | 1h | ✅ lefutott (cargo build --release + reload 10.6s) |
| HR-9 | Teszt: Python plugin módosítás -> auto reload | P1 | 1h | ✅ lefutott (py_compile + reload 2.2s, rollback is) |

**Összes becslés: ~13h**

---

## Implementációs részletek

### File Watcher
```rust
use notify::{RecommendedWatcher, Watcher, RecursiveMode, Event, EventKind};

struct FileWatcher {
    watcher: RecommendedWatcher,
    tx: crossbeam_channel::Sender<Vec<PathBuf>>,
    debounce: Duration,
    pending: HashMap<PathBuf, Instant>,
}

impl FileWatcher {
    fn new(debounce: Duration) -> Result<Self, notify::Error> {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut watcher = RecommendedWatcher::new(
            move |res| {
                if let Ok(event) = res {
                    if matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_)) {
                        for path in event.paths {
                            let _ = tx.send(vec![path]);
                        }
                    }
                }
            },
            notify::Config::default(),
        )?;
        Ok(Self { watcher, tx, debounce, pending: HashMap::new() })
    }

    fn watch(&mut self, path: &Path, recursive: bool) -> Result<(), notify::Error> {
        self.watcher.watch(path, if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive })
    }

    fn poll(&mut self) -> Vec<PathBuf> {
        let mut changed = Vec::new();
        let now = Instant::now();
        while let Ok(paths) = self.rx.try_recv() {
            for path in paths {
                self.pending.insert(path, Instant::now());
            }
        }
        // Debounce: only return paths older than debounce
        self.pending.retain(|path, time| {
            if now.duration_since(*time) >= self.debounce {
                changed.push(path.clone());
                false
            } else {
                true
            }
        });
        changed
    }
}
```

### PluginManager::reload_plugin
```rust
impl PluginManager {
    pub fn reload_plugin(&mut self, path: &Path) -> Result<(), String> {
        let key = path_key(path);
        
        // 1. Unload current
        self.unload_plugin(path)?;
        
        // 2. Build
        self.build_plugin(path)?;
        
        // 3. Load
        let entry = entry_for(path).ok_or("Not a valid plugin")?;
        self.load(&entry)?;
        
        tracing::info!(path = %path.display(), "Plugin reloaded");
        Ok(())
    }
    
    fn build_plugin(&self, path: &Path) -> Result<(), String> {
        if path.extension().and_then(|s| s.to_str()) == Some("dll") {
            // Rust plugin - cargo build
            let output = Command::new("cargo")
                .arg("build")
                .arg("--release")
                .current_dir(path.parent().unwrap())
                .output()
                .map_err(|e| format!("cargo build failed: {e}"))?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned());
            }
        } else if path.extension().and_then(|s| s.to_str()) == Some("py") {
            // Python syntax check
            let output = Command::new("python")
                .arg("-m")
                .arg("py_compile")
                .arg(path)
                .output()
                .map_err(|e| format!("python check failed: {e}"))?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned());
            }
        }
        Ok(())
    }
}
```

### UI Integráció
```rust
// Plugin Manager panel
ui.checkbox(&mut plugin.auto_reload, "Auto Reload");
if ui.button("Reload").clicked() {
    self.reload_plugin(&plugin.path)?;
}
```

---

## Tesztelési terv

| Teszt | Leírás |
|-------|--------|
| Rust plugin módosítás -> auto reload | .rs fájl módosítás -> build -> reload |
| Python plugin módosítás -> auto reload | .py fájl módosítás -> syntax check -> reload |
| Build hiba -> rollback | Szintaktikai hiba -> plugin nem unloadolódik, hiba log |
| Auto reload toggle | Checkbox kikapcsolva -> nem reloadol automatikusan |
| Manual reload gomb | Gomb -> 즉시 reload |

---

## Kockázatok és Mitigáció

| Kockázat | Mitigáció |
|----------|-----------|
| Build közben plugin crash | Unload előbb, ha build fail -> nem loadolunk vissza |
| File watcher spam | Debounce 500ms + batch processing |
| Cargo build lassú | `--release` default, opcionális `--debug` |
| Python syntax error | `py_compile` check előtt |