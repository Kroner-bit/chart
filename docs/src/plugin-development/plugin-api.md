# plugin_api áttekintés

A **`kroner_plugin_api`** crate ([crates.io](https://crates.io/crates/kroner_plugin_api),
[docs.rs](https://docs.rs/kroner_plugin_api)) a host és a pluginek közös
nyelve: C-ABI, IPC protokollok, UI-készlet típusok és capability-modell.

```bash
cargo add kroner_plugin_api
```

## Modulok

| Egység | Tartalom |
|---|---|
| `HostApi` | C-ABI vtable (`#[repr(C)]`), minden host szolgáltatás belépési pontja |
| `PluginInitFn` / `PluginShutdownFn` | belépési pont szignatúrák (`plugin_init` / `plugin_shutdown`) |
| `UiNode` | deklaratív UI-fa (18 csomóponttípus) |
| `UiEvent` | panelinterakció (`panel_id`, `widget_id`, `kind`, `value`) |
| `MenuItem` / `MenuEvent` | Window menü bejegyzés és kattintás |
| `RunnerMessage` | host ↔ `plugin_runner` TCP protokoll (JSON sorok) |
| `PythonIpcMessage` | host ↔ Python plugin stdin/stdout protokoll |
| `Capability` | a 13 jogosultság és manifest-leképezésük |
| `support` | plugin-oldali safe wrapperek (ajánlott) |
| `openapi` *(feature `openapi`)* | OpenAPI 3.0 séma a wire típusokhoz |
| `serde_json` | re-export (nincs extra függőség a pluginben) |
| `encode_payload` / `decode_payload` | base64 a runner protokollhoz |
| `ui_event_topic(panel_id)` | a panel esemény-topicjának neve |
| `UI_EVENT_TOPIC_PREFIX`, `MENU_TOPIC` | topic konstansok |

## Verziózás

* A crate **SemVer** szerint követi a protokollt; a manifest
  `[dependencies] plugin_api = "1.1"` mező tájékoztató.
* A C-ABI (vtable mezők sorrendje és szignatúrái) additív módon változik:
  új függvény csak a struktúra végére kerül, régi plugin régi hosttal is
  fut (a runner a `plugin_init`-ben leadott pointerből dolgozik).
* `CHANGELOG.md` a crate gyökerében követi a változásokat.

## `support` — ajánlott plugin-oldali réteg

```rust
use kroner_plugin_api::{support, UiNode};

support::init(api)?;                                   // pointer tárolás
support::publish("demo.topic", &payload)?;             // JSON publish
support::publish_text("raw.topic", "hello");           // text publish
support::subscribe("demo.topic", callback, user_data); // C callback
support::render("panel", "Cím", &UiNode::heading("Hi")); // panel render
support::register_menu("open", "Open panel", Some("panel"));
support::open_webview("web", "Web", "https://example.com", false);
support::register_process(pid, "worker");              // alfolyamat
support::has_capability("webview");                    // képesség-lekérdezés
support::decode_event(&bytes);                         // UiEvent dekódolás
support::render_loop(Duration::from_millis(500), || {  // háttér re-render
    // true = folytatás, false = leállás
});
```

## OpenAPI séma (feature `openapi`)

```rust
use kroner_plugin_api::{openapi_json, ApiDoc};

// OpenAPI 3.0 spec a wire típusokról (UiNode, UiEvent, RunnerMessage, ...):
let spec = openapi_json();
```

A host a specet `http://127.0.0.1:7741/docs/api/openapi.json` címen
szolgálja ki Swagger UI-val — lásd
[OpenAPI / Swagger](../api-reference/openapi.md).
