# RunnerMessage protokoll

Host ↔ `plugin_runner.exe`: JSON sorok localhost TCP-n. A host
`TcpListener::bind("127.0.0.1:0")`-dal fogad, a portot a runner
parancssori argumentumként kapja.

## Üzenettábla

| Irány | `type` | Mezők |
|---|---|---|
| Host → Runner | `load` | `path: string`, `capabilities: [string]` (dotted nevek, pl. `"bus.publish"`) |
| Host → Runner | `bus_event` | `sender: string`, `topic: string`, `payload: string` (**base64**) |
| Host → Runner | `shutdown` | — |
| Runner → Host | `loaded` | `code: i32` (`0` = siker) |
| Runner → Host | `publish` | `topic: string`, `payload: string` (base64) |
| Runner → Host | `subscribe` | `topic: string` |
| Runner → Host | `register_process` | `pid: u32`, `name: string` |
| Runner → Host | `unregister_process` | `pid: u32` |
| Runner → Host | `open_webview` | `panel_id`, `title`, `url_or_html`, `is_html: bool` |
| Runner → Host | `render_panel` | `panel_id`, `title`, `root: UiNode` |
| Runner → Host | `close_panel` | `panel_id` |
| Runner → Host | `menu_item` | `item_id`, `label`, `panel_id: string` |

## Példa sorok

```json
{"type":"load","path":"C:/app/plugins/log_viewer.dll","capabilities":["bus.publish","bus.subscribe"]}
{"type":"loaded","code":0}
{"type":"subscribe","topic":"log.line"}
{"type":"bus_event","sender":"Host Kernel","topic":"log.line","payload":"eyJ0ZXh0IjoiaGkifQ=="}
{"type":"publish","topic":"demo.topic","payload":"eyJtc2ciOiJoZXkifQ=="}
{"type":"shutdown"}
```

## Kapcsolat élete

1. **Connect:** a runner `10 s` timeouttal csatlakozik; a host timeoutnál
   megszakítja a betöltést.
2. **Load előtti üzenetek:** a `Load` előtt a runner *nincs* capability-je —
   a runner minden védett hívást eldobja (`EPERM` log).
3. **BusEvent route:** a runner csak arra a topicra küldi a payloadot,
   amire a plugin feliratkozott; a `"*"` wildcard működik.
4. **Shutdown:** `plugin_shutdown()` (ha exportálva van), majd
   `exit(0)`. Ha a plugin `1500 ms` után is él, a host killeli a
   folyamatot.
5. **Timeoutok:** `loaded` válaszra `10 s` timeout.

## Capability kényszerítés (runner oldalon)

A runner a `Load.capabilities` listából statikus setet épít; minden
kapuzott hívás `guard(capability, f)`-on megy át. Deny esetén a hívás
**nem kerül tovább** a DLL-nek és `EPERM: plugin '<név>' lacks capability
'<cap>' - call denied` kerül a logba. A `close_panel` nem kapuzott
(csak saját panelek). A host önállóan is kényszerít — két réteg, hogy a
megkerülhető runner ne legyen egyetlen pont.

A gépi séma: `RunnerMessage` az OpenAPI specben
(`/docs/api/openapi.json`).
