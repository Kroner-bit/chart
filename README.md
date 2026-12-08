<img src="assets/icon.svg" width="64" height="64" alt="">

# chart — Modular Rust Host

> Részletes, diagramokkal ellátott rendszer-, üzemeltetési és plugin-fejlesztői dokumentáció: **[DOCUMENTATION.md](DOCUMENTATION.md)**

Egy moduláris, plugin-alapú Rust alkalmazás. A fő program (`host`) egy egui/eframe
ablak dockolt panelekkel, amelybe különálló modulok (pluginek) tölthetők be:
Rust DLL-ek és Python szkriptek egyaránt.

## Felépítés

```
chart/
├── plugin_api/           # Közös ABI + IPC protokoll (Rust és Python pluginek is ezt használják)
├── host/                 # A fő alkalmazás
│   └── src/
│       ├── main.rs             # egui dock UI, panelek, WebView2-kezelés
│       ├── bus.rs              # Központi message bus (Rust callback + Python channel)
│       ├── plugin_manager.rs   # DLL-betöltés + Python folyamatkezelés (stdin/stdout IPC)
│       └── process_monitor.rs  # Folyamatfigyelő (PID, CPU, RAM, kill)
└── examples/
    ├── rust_plugin/      # Példa Rust plugin (CDYLIB, plugin_init entry point)
    └── py_plugin/        # Példa Python plugin (JSON sorok stdin/stdout-on)
```

## Fő funkciók

- **Dock rendszer (egui_dock)** — minden plugin saját panelt/ablakot kaphat a
  fő ablakon belül (natív egui szövegpanel vagy WebView2 panel HTML-lel/URL-lel).
- **Message Bus** — pub/sub topicokon; Rust pluginek C-ABI callbackkel,
  Python pluginek JSON IPC-vel közlekednek rajta.
- **Process Monitor** — minden plugin által indított folyamat megjelenik
  (PID, név, szülő plugin, CPU%, RAM), és leállítható.
- **Webview2 panelek** — a pluginek saját frontendet nyithatnak (HTML vagy URL).
- **Részletes logolás** — a host minden fontos eseményt naplóz: plugin betöltés,
  bus-üzenetek, folyamat-események, WebView2 létrehozás, panic-ek backtrace-szel.

## Logolás

A log egyszerre három helyre megy:

1. **Fájl**: `logs\chart-host.log` a `host.exe` mellett (törlés nélkül, futás
   szerint fűzve) — bővíthető diagnosztikához.
2. **Konzol**: terminálból indítva látható.
3. **Beépített Logs panel**: valós idejű, színezett nézet a felületen
   (Window menü → Logs), DEBUG/TRACE szűrővel és „Open log file” gombbal.

Részletesség szabályozása a `RUST_LOG` környezeti változóval:

```sh
# alap (info a külső crate-ektől, debug a hosttól)
host.exe
# maximális részletesség
RUST_LOG=trace host.exe
# csak a host debug, a webview-lib csendes
RUST_LOG="debug,wry=warn,webview2=warn" host.exe
```

## Plugin API

### Rust plugin

A plugin egy `cdylib`-ként épül, és exportálja a `plugin_init` függvényt:

```rust
use kroner_plugin_api::HostApi;

#[no_mangle]
pub unsafe extern "C" fn plugin_init(api: *const HostApi) -> i32 {
    let host = &*api;
    // publish / subscribe / register_process / open_webview_panel ...
    0 // 0 = siker
}
```

A `kroner_plugin_api` crate (crates.io-n közzétéve) C-ABI-kompatibilis `HostApi` struktúrát ad, így a plugin
tiszta C-kötéssel is írható, nem csak Rustban.

**Folyamat-modell:** minden Rust DLL-plugin a `plugin_runner.exe` nevű külön
folyamatban fut, nem a hostban. A runner tölti be a DLL-t, a host localhoston
JSON-üzenetekkel beszél vele. Ezért minden pluginnak saját PID-je és valódi
CPU/RAM-értéke van a Processes táblában, és egy hibás DLL nem viszi magával a
hostot. A `plugin_runner.exe`-nek a host mellett kell lennie
(`cargo build --workspace` mindkettőt elkészíti).

### Python plugin

A Python plugin egy külön processz; a host `python -u plugin.py`-ként indítja,
és stdin/stdout-on JSON sorokat (`PythonIpcMessage`) vált vele:

```json
{"type": "bus_publish", "topic": "demo.topic", "payload": {"tick": 1}}
{"type": "bus_subscribe", "topic": "demo.topic"}
{"type": "ui_text", "panel_id": "py_panel", "text": "Hello"}
{"type": "open_webview", "panel_id": "pv", "title": "Demo", "url_or_html": "<html>...", "is_html": true}
{"type": "register_process", "pid": 1234, "name": "worker"}
```

**Fontos:** egy Rust pluginen belüli Python alplugin kizárólag a szülő Rust
plugin lokális API-ját kapja meg, soha a host `HostApi` pointerét.

### Közös UI-készlet (plugin panelek)

A host minden panelt ugyanazzal a témával és komponensekkel rajzol, a pluginek
ugyanezeket kapják meg. Egy plugin egy `UiNode` fát küld (JSON), a host
kirajzolja:

```json
{"type": "ui_render", "panel_id": "my_panel", "title": "My panel", "root": {
  "type": "column", "children": [
    {"type": "heading", "text": "Hello"},
    {"type": "card", "title": "Actions", "children": [
      {"type": "button", "id": "go", "text": "Go", "variant": "primary"}
    ]}
  ]}}
```

Elemek: `column`, `row`, `card`, `heading`, `label`, `badge`, `button`,
`text_input`, `checkbox`, `select`, `slider`, `progress`, `key_value`, `table`,
`code`, `separator`, `spacer`. A szövegek levágódnak `…`-tal (hoverre teljes
szöveg), a táblázatok oszlopai átméretezhetők.

Interakciók a `ui.event.<panel_id>` buszon érkeznek, a payloadban `widget_id`,
`kind` (`click`, `change`, `submit`, `toggle`, `select`) és `value`.
Rust pluginből a `render_panel` és `close_panel` C-API hívások ugyanezt adják.

Az ablakok nem váltanak maguktól fókuszt: háttérből érkező panel a dockba
kerül, de az aktív tab nem változik. Fókuszt csak a Window menü vagy a
felhasználó kattintása ad.

## SDK crates (crates.io)

A moduláris host SDK-ja három közzétett crate-ból áll (v1.0.0):

| Crate | Leírás |
|-------|--------|
| [`kroner_plugin_api`](https://crates.io/crates/kroner_plugin_api) | Közös protokoll: C-ABI `HostApi`, `UiNode`/`UiEvent`, `RunnerMessage` |
| [`kroner_ui_kit`](https://crates.io/crates/kroner_ui_kit) | Közös egui téma és komponensek (kártyák, táblák, badge-ek, panel-renderelő) |
| [`kroner_plugin_runner`](https://crates.io/crates/kroner_plugin_runner) | Folyamat-izolált Rust plugin futtató bináris (`plugin_runner`) |

```sh
cargo add kroner_plugin_api
cargo add kroner_ui_kit
cargo install kroner_plugin_runner
```

## Build és futtatás

```sh
cargo build --workspace
# Fő alkalmazás:
target\debug\host.exe
# Példa Rust plugin DLL (a Plugin Managerben betölthető):
target\debug\rust_plugin.dll
# Példa Python plugin: examples/py_plugin/plugin.py
```

## Használat

1. Indítsd el a `host.exe`-t — indításkor létrejön a fix plugin mappa:
   `plugins\` közvetlenül az exe mellett (pl. `target\debug\plugins\`).
2. Tedd a betölteni kívánt plugineket ebbe a mappába (`.dll`, `.so` vagy `.py`).
3. A **Plugin Manager** panelen a mappa tartalma listaként jelenik meg —
   a **Load** gombbal tölthető be bármelyik, a **Refresh list** frissíti a listát.
   Ugyanaz a plugin egyszerre csak egyszer tölthető be (a listán
   „(loaded)” jelzés látszik); a betöltött pluginek a lista alján
   **Unload** gombbal eltávolíthatók — a Python plugin folyamata leáll,
   a Rust plugin busz-feliratkozásai törlődnek, mielőtt a DLL felszabadul.
4. A **Message Bus** panelen publikálhatsz a `demo.topic`-ra — mindkét példa
   plugin feliratkozik rá.
5. A **Process Monitor** panelen látod és kezelheted az aktív folyamatokat.

A fejlesztés során a build után másold át a plugineket a mappába:

```sh
cargo build --workspace
copy target\debug\rust_plugin.dll target\debug\plugins\
copy examples\py_plugin\plugin.py target\debug\plugins\
```
(Debug exehez `target\debug\plugins\`, release exehez `target\release\plugins\`.)

### Demo Browser (rust_plugin)

A `rust_plugin.dll` betöltésekor azonnal megnyílik egy **Demo Browser** nevű
WebView2 panel, amely a google.com-ot tölti be. Ha bezárod az ablakot, a
**Message Bus** panelen a topic `browser.open`, payload `{"open": true}`
publikálásával újra megnyitható.

A rendszer teljesen felhasználás-független: nincs beépített domain-logika,
csak busz, panelkezelés és folyamatmonitorozás.
