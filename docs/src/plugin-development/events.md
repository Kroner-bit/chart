# Események (UiEvent)

Minden felhasználói művelet egy plugin paneljén a
**`ui.event.<panel_id>`** topicra kerül publikálásra, `HostUI` küldővel.

```json
{
  "panel_id": "py_demo_panel",
  "widget_id": "ping",
  "kind": "click",
  "value": null
}
```

## `kind` értékek widgettípus szerint

| Widget | `kind` | `value` |
|---|---|---|
| `button`, `rich_table` akció | `click` | a sor `key`-je (vagy index) a RichTable akcióknál, egyébként `null` |
| `text_input` | `change` (fókuszvesztés) / `submit` (Enter) | `string` |
| `checkbox` | `toggle` | `bool` |
| `select` | `select` | `string` (a választott opció) |
| `slider` | `change` | `number` (elengedéskor) |

## Menü események

A plugin menü kattintások a **`ui.menu`** topicra kerülnek
(`MenuEvent { owner, item_id }`), függetlenül attól, hogy a bejegyzéshez
tartozik-e panel — ha tartozik, a host a panelt is fókuszba teszi.

## Folyamat

```mermaid
sequenceDiagram
    participant U as Felhasználó
    participant H as Host UI (ui_kit.rs)
    participant B as Message Bus
    participant P as Plugin (Python / Rust)

    U->>H: Kattintás / Szövegbevitel / Slider
    H->>B: publish("HostUI", "ui.event.<panel_id>", UiEvent JSON)
    B->>P: BusEvent { topic, payload }
    P->>P: Állapot frissítése
    P->>H: ui_render / render_panel (új UiNode fa)
    H->>U: Frissített panel kirajzolása
```

## Fogadás Rustból

```rust
use kroner_plugin_api::{support, UiEvent};

extern "C" fn on_event(_ud: *mut std::ffi::c_void, _sender: *const std::ffi::c_char,
                       _topic: *const std::ffi::c_char, payload: *const u8, len: usize) {
    if let Some(ev) = support::decode_event(support::event_payload(payload, len).as_slice()) {
        match (ev.kind.as_str(), ev.widget_id.as_str()) {
            ("click", "send_btn") => { /* ... */ }
            ("submit", "search") => { /* ev.value = szöveg */ }
            ("toggle", "autosave") => { /* ev.value = bool */ }
            _ => {}
        }
    }
}
```

## Fogadás Pythonból

```python
for line in sys.stdin:
    ev = json.loads(line)
    if ev.get("type") != "bus_event":
        continue
    p = ev.get("payload", {})
    if p.get("kind") == "click" and p.get("widget_id") == "send_btn":
        ...
```

## Fontos viselkedések

* **Fókuszvédelem:** az esemény soha nem váltja az aktív fület; a plugin
  re-renderje abba a tabba kerül, amelyik már megvan.
* **Bezárt panel:** ha a felhasználó bezárta a tabot, a plugin továbbra is
  kapja az eseményeket (még nincsenek widgetek, így praktikusan csak a
  saját topicjaira érkező üzenetek maradnak érvényesek); a tab a Window
  menüből visszanyitható.
* **Sorrend:** az események a buszon sorban érkeznek; a re-render
  válaszüzenet (ui_render / render_panel) teljes fát cserél, nincs
  diff/patch.
