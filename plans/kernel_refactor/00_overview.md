# Kernel Refactor Terv

## Cél
A `host/src/main.rs` (~7000 sor) átalakítása moduláris `kernel/` architektúrára, hogy a host "kernelje" ~2000 sorra csökken, és a pluginok függetlenül fejleszthetők legyenek.

## Jelenlegi állapot
- `host/src/main.rs`: ~7000 sor, mindent tartalmaz (dock, bus, layout, session, plugin_manager, UI, logging, stb.)
- `host/src/plugin_manager.rs`: ~2500 sor
- `host/src/bus.rs`, `layout.rs`, `session.rs`, `logging.rs`, `ui_kit.rs`, `bus_graph.rs` - külön fájlok de紧耦合

## Célállapot
```
host/
├── src/
│   ├── kernel/
│   │   ├── mod.rs           # Public exports
│   │   ├── app.rs           # App lifecycle, event loop
│   │   ├── dock.rs          # Workspace/Dock abstraction
│   │   ├── plugin_host.rs   # PluginManager + runner spawning
│   │   ├── bus.rs           # MessageBus + known_topics
│   │   ├── layout.rs        # workspaces.bin IO
│   │   ├── session.rs       # plugins.session.json IO
│   │   ├── logging.rs       # tracing setup
│   │   └── process.rs       # ProcessRegistry wrapper
│   ├── plugin_api/          # published crate
│   ├── ui_kit/              # published crate
│   └── main.rs              # ~200 sor: bootstrap
├── plugin_runner/           # published binary crate
└── Cargo.toml (workspace)
```

## Fogadási Kritériumok (Acceptance Criteria)

### AC-1: Modulstrukturális követelmények
- [ ] `host/src/kernel/` mappa létezik a fenti struktúrával
- [ ] `host/src/main.rs` ≤ 300 sor (csak bootstrap)
- [ ] `host/src/kernel/mod.rs` exportálja az összes public API-t
- [ ] Nincs cirkuláris dependencia a kernel modulok között

### AC-2: Funkcionális ekvivalencia
- [ ] `cargo test --workspace` - minden meglévő teszt átmegy (14/14)
- [ ] Host elindul, betölti a plugineket, elrendezés mentés/visszaállítás működik
- [ ] Plugin-ok betöltése/unloadolása működik (Rust + Python)
- [ ] Bus üzenetküldés/fogadás működik
- [ ] Layout mentés/visszaállítás működik (workspaces.bin)
- [ ] Session mentés/visszaállítás működik (plugins.session.json)

### AC-3: Kódmetrikák
- [ ] `host/src/main.rs` ≤ 300 sor
- [ ] `host/src/kernel/` összesen ≤ 2500 sor
- [ ] Nincs `unsafe` a kernel modulokban (kivéve FFI határ)

### AC-4: Tesztelési követelmények
- [ ] `cargo test --workspace` - 14/14 teszt átmegy
- [ ] Új teszt: `kernel::dock::add_tab_works_without_focused_leaf`
- [ ] Új teszt: `kernel::dock::restored_layout_can_add_tabs`

## Feladatok (Tasks)

| ID | Feladat | Prioritás | Becslés |
|----|---------|-----------|---------|
| K-1 | `kernel/` mappa létrehozása, `mod.rs` exports | P0 | 0.5h |
| K-2 | `app.rs`: App lifecycle, event loop, `on_exit` | P0 | 1h |
| K-3 | `dock.rs`: Workspace/Dock abstraction, `add_tab` fix | P0 | 1.5h |
| K-4 | `plugin_host.rs`: PluginManager export | P0 | 1h |
| K-4 | `bus.rs`: MessageBus export (marad) | P0 | 0.5h |
| K-5 | `layout.rs`: workspaces.bin IO (marad) | P0 | 0.5h |
| K-5 | `session.rs`: plugins.session.json IO (marad) | P0 | 0.5h |
| K-6 | `logging.rs`: tracing setup (marad) | P0 | 0.5h |
| K-7 | `process.rs`: ProcessRegistry wrapper | P0 | 0.5h |
| K-8 | `main.rs` átírás: ~200 sor bootstrap | P0 | 1h |
| K-9 | `Cargo.toml` frissítés: kernel modul hozzáadása | P0 | 0.25h |
| K-10 | Tesztlefedettség ellenőrzése, új tesztek | P0 | 1h |

**Összes becslés: ~9.25h**

## Kockázatok és Mitigáció

| Kockázat | Mitigáció |
|----------|-----------|
| Cirkuláris dependencia `dock.rs` ↔ `plugin_host.rs` | `dock.rs` ne importáljon `plugin_host`-ot; `PluginTab` definiálása `dock.rs`-ben |
| `add_tab` panic újraindítás után | Unit teszt `add_tab_works_without_focused_leaf` és `restored_layout` |
| Layout mentés/betöltés regresszió | `layout::tests` 4 teszt lefutása |

## Done Definíció (Definition of Done)
- [ ] Minden AC teljesül
- [ ] `cargo test --workspace` 14/14 teszt átmegy
- [ ] `cargo build --workspace` warning nélkül lefordul
- [ ] Host elindul, plugin-ok betöltődnek, layout/session restore működik
- [ ] `host/src/main.rs` ≤ 300 sor
- [ ] `host/src/kernel/` modulok fordulnak, nincsenek warning-ok