# Python plugin (JSON IPC)

A Python plugin egy közönséges `.py` fájl a `plugins/` mappában. Nem igényel
külső SDK csomagot: a standard `json`, `sys`, `threading` modulokkal
működik `stdin`/`stdout`-on keresztül.

* **Indítás:** `python -u <script.py>` (`-u` = pufferelés nélküli
  stdout/stderr). A host induláskor megkeresi az első működő Python
  értelmezőt (`python`, `py -3`, `python3`) egy `print('probe_ok')`
  próbafuttatással — így kiszűri a Windows Store üres stubját.
* **Kimenet (`stdout`):** minden sor pontosan **egy** érvényes JSON
  objektum, `\n` lezárással és `flush()`-sal. Nem-JSON sorok `WARN` naplót
  kapnak.
* **Bemenet (`stdin`):** a feliratkozott topicok üzenetei soronkénti JSON
  objektumként (`type: "bus_event"`) érkeznek.
* **Létezés:** ha a folyamat magától kilép, a host automatikusan leiratkoztatja
  a pluginot és bezárja a paneljeit.

## Üzenettípusok (Python → Host)

| `type` | Mezők |
|---|---|
| `bus_publish` | `topic`, `payload` (tetszőleges JSON) |
| `bus_subscribe` | `topic` |
| `register_process` | `pid: u32`, `name` |
| `unregister_process` | `pid: u32` |
| `open_webview` | `panel_id`, `title`, `url_or_html`, `is_html: bool` |
| `ui_render` | `panel_id`, `title`, `root` (UiNode fa) |
| `close_panel` | `panel_id` |
| `menu_item` | `item_id`, `label`, `panel_id` (üres is lehet) |
| `ui_text` | `panel_id`, `text` *(legacy)* |

## Teljes minimális sablon (interaktív UI + busz)

```python
import json
import sys
import threading
import time

PANEL_ID = "my_py_panel"
EVENT_TOPIC = f"ui.event.{PANEL_ID}"

def send(msg: dict):
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()

def render(status_text: str):
    send({
        "type": "ui_render",
        "panel_id": PANEL_ID,
        "title": "Python Modul",
        "root": {
            "type": "column",
            "children": [
                {"type": "heading", "text": "Állapot"},
                {"type": "label", "text": status_text},
                {"type": "button", "id": "refresh_btn", "text": "Frissítés", "variant": "primary"},
            ],
        },
    })

def listen():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        ev = json.loads(line)
        if ev.get("type") != "bus_event":
            continue
        if ev.get("topic") == EVENT_TOPIC:
            payload = ev.get("payload", {})
            if payload.get("widget_id") == "refresh_btn" and payload.get("kind") == "click":
                send({"type": "bus_publish", "topic": "demo.topic", "payload": {"manual": True}})
        else:
            render(f"Utolsó üzenet: {ev.get('sender')} -> {ev.get('payload')}")

def main():
    send({"type": "bus_subscribe", "topic": "demo.topic"})
    send({"type": "bus_subscribe", "topic": EVENT_TOPIC})
    render("Elindult")
    threading.Thread(target=listen, daemon=True).start()
    while True:
        time.sleep(5)

if __name__ == "__main__":
    main()
```

A manifest (`my_py_panel.plugin.toml` vagy `plugin.toml`) — a `ui.event.*`
feliratkozás kötelező a panel saját eseményeihez:

```toml
name = "my_py_plugin"
version = "0.1.0"

[capabilities]
bus_publish = ["demo.topic"]
bus_subscribe = ["demo.topic", "ui.event.my_py_panel"]
```

## Hibakeresés

* Nem-JSON `stdout` sor → `WARN` a logban: tedd a debug kimenetet
  `sys.stderr`-re, a protokoll csak `stdout`-on él.
* A plugin leállása után a host automatikusan kitakarít — ha újra kell
  indítani, **Load** a Plugins panelen.
* Szintaxis hiba hot reloadnál: a futó plugin érintetlen marad, a hiba
  badge-ként jelenik meg.
