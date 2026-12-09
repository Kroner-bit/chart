# PythonIpcMessage protokoll

Host ↔ Python plugin: JSON sorok a `python -u` folyamat
`stdin`/`stdout` csövén. A host két dedikált szállal dolgozik
pluginonként (író: busz-események → stdin; olvasó: stdout → parancsok).

## Üzenettábla

| Irány | `type` | Mezők |
|---|---|---|
| Python → Host | `bus_publish` | `topic: string`, `payload: any (JSON)` |
| Python → Host | `bus_subscribe` | `topic: string` |
| Python → Host | `register_process` | `pid: u32`, `name: string` |
| Python → Host | `unregister_process` | `pid: u32` |
| Python → Host | `open_webview` | `panel_id`, `title`, `url_or_html`, `is_html: bool` |
| Python → Host | `ui_render` | `panel_id`, `title`, `root: UiNode` |
| Python → Host | `close_panel` | `panel_id` |
| Python → Host | `menu_item` | `item_id`, `label`, `panel_id` (üres is lehet) |
| Python → Host | `ui_text` | `panel_id`, `text` *(legacy)* |
| Host → Python | `bus_event` | `sender: string`, `topic: string`, `payload: any (JSON)` |

## Példa

Python → Host (egy sor egy JSON):

```json
{"type":"ui_render","panel_id":"hello_panel","title":"Hello",
 "root":{"type":"column","children":[
   {"type":"heading","text":"Állapot"},
   {"type":"button","id":"btn","text":"Ping","variant":"primary"}]}}
```

Host → Python:

```json
{"type":"bus_event","sender":"HostUI","topic":"ui.event.hello_panel",
 "payload":{"panel_id":"hello_panel","widget_id":"btn","kind":"click","value":null}}
```

## Szabályok

* **stdout:** minden sor pontosan egy érvényes JSON objektum; a
  pufferelés kikerülendő `-u` (vagy minden sor után `flush()`).
  Nem-JSON sor `WARN` naplót kap.
* **stderr:** szabad debug kimenet — a protokollt nem érinti.
* **Capability:** a védett üzenetek (`bus_publish`, `bus_subscribe`,
  `open_webview`, `ui_render`, `menu_item`, `register_process`) a host
  oldalon kapuzottak (`required_capability_ipc`) — deny by default.
* **Kilépés:** ha a Python folyamat magától kilép, a host automatikusan
  leiratkoztatja és bezárja a paneljeit; a session bejegyzés megmarad
  (a következő indításkor újra indul).

## Python értelmező-felderítés

A host induláskor sorrendben `python`, `py -3`, `python3` értelmezőt
próbál, egy `print('probe_ok')` próbafuttatással — így a Windows Store
üres `python.exe` stub (9009-es kilépéskód) kiszűrődik.

A gépi séma: `PythonIpcMessage` az OpenAPI specben
(`/docs/api/openapi.json`).
