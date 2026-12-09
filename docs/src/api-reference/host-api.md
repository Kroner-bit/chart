# Host API (C-ABI vtable)

A `HostApi` egy `#[repr(C)]` struktúra *függvénypointerekből* — nem Rust
trait. A host minden pluginnak saját példányt ad át a `plugin_init`-ben;
a `host_ctx` attribuálja a hívásokat a pluginhoz.

## Vtable mezők

| Mező | Szignatúra | Szerep |
|---|---|---|
| `host_ctx` | `*mut c_void` | attribúció — ne módosítsd |
| `publish` | `(ctx, sender, topic, payload_ptr, payload_len)` | üzenet a buszra (tetszőleges bájtsorozat) |
| `subscribe` | `(ctx, topic, callback, user_data)` | callback regisztrálása topicra |
| `register_process` | `(ctx, pid, name, parent_plugin)` | alfolyamat a Processes panelbe |
| `unregister_process` | `(ctx, pid)` | alfolyamat eltávolítása |
| `open_webview_panel` | `(ctx, panel_id, title, url_or_html, is_html)` | WebView2 panel URL-lel (`false`) vagy HTML-lel (`true`) |
| `render_panel` | `(ctx, panel_id, title, ui_json)` | natív `UiNode` panel JSON-ból |
| `close_panel` | `(ctx, panel_id)` | saját natív vagy WebView panel bezárása |
| `register_menu_item` | `(ctx, item_id, label, panel_id)` | bejegyzés a **Window** menübe; `panel_id` lehet `NULL` |
| `has_capability` | `(ctx, capability) -> bool` | képesség-lekérdezés (pl. `"webview"`) |

A callback szignatúra:

```c
extern "C" fn cb(user_data: *mut c_void,
                 sender: *const c_char,
                 topic: *const c_char,
                 payload: *const u8,
                 payload_len: usize);
```

## Kapcsolódó konstansok és segédfüggvények

* `UI_EVENT_TOPIC_PREFIX = "ui.event."` — panel esemény-topicok prefixe.
* `MENU_TOPIC = "ui.menu"` — menü kattintások payloadja:
  `{"owner": .., "item_id": ..}`.
* `ui_event_topic(panel_id) -> String` — a teljes esemény-topic.
* `encode_payload(&[u8]) -> String` / `decode_payload(&str) -> Vec<u8>` —
  base64 a runner protokollhoz.
* `PluginInitFn = unsafe extern "C" fn(api: *const HostApi) -> i32` —
  exportálva mint `plugin_init` (`0` = siker).
* `PluginShutdownFn = unsafe extern "C" fn()` — exportálva mint
  `plugin_shutdown` (opcionális).

## Capability-követelmények

| Hívás | Capability |
|---|---|
| `publish` | `bus.publish` |
| `subscribe` | `bus.subscribe` |
| `render_panel`, `open_webview_panel` | `webview` |
| `register_menu_item` | `menu.item` |
| `register_process` / `unregister_process` | `process.spawn` |
| `close_panel`, `has_capability` | — |

## Biztonsági szabályok

* A vtable pointerek **csak a host szálából** hívhatók — a plugin saját
  szálaiból ugyanúgy hívhatók (a runner sorosítja), de a callback-ek
  egymást nem hívhatják rekurzívan.
* A callback belsejéből `publish`/`subscribe` biztonságos (a runner
  lemásolja a feliratkozói listát).
* A `payload` pointer csak a callback alatt él — másolj ki belőle
  (`support::event_payload`).
* A `HostApi` pointert soha ne szabadítsd fel, és ne tárold el
  érvénytelenül (host unloadnál a folyamat leáll, így nincs use-after-free).
