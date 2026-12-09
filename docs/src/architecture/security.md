# Biztonság és capability-k

A host **capability-alapú jogosultságrendszert** használ: minden megvédett
`HostApi` hívás (és a hozzá tartozó runner/IPC üzenet) előtt a host
ellenőrzi, hogy a plugin birtokában van-e a szükséges capability.

> **Deny by default.** Manifest nélküli plugin egyetlen védett hívást sem
> tehet: a hiányzó vagy hibás manifest minden jogosultságot megtagad.

## Capability-k

| Capability | Manifest kulcs | Mit engedélyez |
|---|---|---|
| `bus.publish` | `bus_publish` (topiklista) | `publish` |
| `bus.subscribe` | `bus_subscribe` (topiklista) | `subscribe` |
| `webview` | `webview = true` | `open_webview_panel`, `render_panel` |
| `menu.item` | `menu_item = true` | `register_menu_item` |
| `process.spawn` | `process_spawn = true` | `register_process`, `unregister_process` |
| `process.kill` | `process_kill = true` | (foglalt: későbbi kill API) |
| `fs.read` / `fs.write` | `fs_read` / `fs_write` (gyökerek) | (foglalt: későbbi fájl API) |
| `network.connect` / `network.listen` | `network_connect` / `network_listen` | (foglalt: későbbi hálózati API) |
| `notification` | `notification = true` | (foglalt: későbbi toast API) |
| `system.info` / `clipboard` | `system_info` / `clipboard` | (foglalt) |

* Listás capability-k (topicok/útvonalak) akkor engedélyezettek, ha a
  lista **nem üres**; a `["*"]` wildcard minden topikot enged. A
  scope-szintű (topik/útvonal) ellenőrzés egy későbbi fázis.
* A megtagadt hívás `EPERM` naplót kap: a plugin nevével és a hiányzó
  capability-vel. A plugin `has_capability`-vel előre lekérdezheti, így
  szépen lefokozhatja a működését.

## Kényszerítés három helyen

1. **Host (`permissions.rs`):** a `RunnerMessage` és `PythonIpcMessage`
   üzenetek capability-leképezésen mennek át
   (`required_capability` / `required_capability_ipc`).
2. **Runner (`plugin_runner`):** a `Load` üzenetben kapott capability-lista
   alapján a runner *is* eldobja a nem engedélyezett hívásokat — két
   független réteg.
3. **Session:** a betöltött pluginek capability-jei a
   `plugins.session.json`-ba kerülnek, így autostartkor pontosan a
   korábban engedélyezett jogosultságokkal indulnak újra.

## Manifest példa

```toml
name = "bus_inspector"
version = "1.0.0"

[capabilities]
bus_publish = ["*"]
bus_subscribe = ["*", "ui.event.bus_inspector_panel"]
webview = true
menu_item = true
```

## Folyamat-izoláció mint utolsó védővonal

A capability-k API-hívásokat korlátoznak; a folyamat-izoláció a következő
szint: egy plugin sosem fut a host memóriaterében (Rust: külön
`plugin_runner.exe`, Python: külön `python` folyamat), Windows-on a
plugin-folyamatok a host **job object**-jéhez vannak kötve, így a host
bezárásakor egyikük sem marad futva.

## Hibabejelentés

Biztonsági hibát (pl. sandbox escape, capability bypass) ne nyilvános
issue-ban jelents — lásd
[Biztonsági jelentés](../contributing/security.md).
