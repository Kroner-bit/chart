"""Demo Python plugin.

Talks to the host over stdin/stdout, one JSON object per line. Its panel is
built from the host's shared UI kit (ui_render), so it looks like the
host's own panels. Button clicks arrive as bus events on
`ui.event.<panel_id>`.
"""
import json
import sys
import threading
import time

PANEL = "py_demo_panel"
EVENT_TOPIC = f"ui.event.{PANEL}"

state = {"ticks": 0, "last": "-", "note": ""}
state_lock = threading.Lock()


def send(msg: dict):
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()


def render():
    with state_lock:
        ticks, last, note = state["ticks"], state["last"], state["note"]
    send({
        "type": "ui_render",
        "panel_id": PANEL,
        "title": "Python demo",
        "root": {
            "type": "column",
            "children": [
                {"type": "heading", "text": "Python plugin"},
                {"type": "card", "title": "Status", "children": [
                    {"type": "key_value", "items": [
                        ["Ticks sent", str(ticks)],
                        ["Last bus event", last],
                    ]},
                    {"type": "progress", "value": (ticks % 10) / 10.0, "text": f"{ticks % 10}/10"},
                ]},
                {"type": "card", "title": "Actions", "children": [
                    {"type": "row", "children": [
                        {"type": "button", "id": "ping", "text": "Send ping", "variant": "primary"},
                        {"type": "button", "id": "reset", "text": "Reset", "variant": "ghost"},
                    ]},
                    {"type": "text_input", "id": "note", "value": note, "hint": "Note sent on Enter"},
                ]},
            ],
        },
    })


def handle_event(ev: dict):
    """Interaction from the panel, delivered as a bus event on EVENT_TOPIC."""
    payload = ev.get("payload", {})
    widget, kind = payload.get("widget_id"), payload.get("kind")
    with state_lock:
        if widget == "ping" and kind == "click":
            send({"type": "bus_publish", "topic": "demo.topic",
                  "payload": {"from": "py_plugin", "event": "ping"}})
        elif widget == "reset" and kind == "click":
            state["ticks"] = 0
        elif widget == "note" and kind in ("submit", "change"):
            state["note"] = payload.get("value", "")
    render()


def handle_menu(ev: dict):
    """Click on our Window-menu entry: re-render our panel (reopens it)."""
    payload = ev.get("payload", {})
    if payload.get("item_id") == "show_panel":
        render()


def listen_host():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            ev = json.loads(line)
        except json.JSONDecodeError:
            continue
        if ev.get("type") != "bus_event":
            continue
        if ev.get("topic") == EVENT_TOPIC:
            handle_event(ev)
        elif ev.get("topic") == "ui.menu":
            handle_menu(ev)
        else:
            with state_lock:
                state["last"] = f"{ev.get('sender')} on {ev.get('topic')}"
            render()


def main():
    send({"type": "bus_subscribe", "topic": "demo.topic"})
    send({"type": "bus_subscribe", "topic": EVENT_TOPIC})
    send({"type": "bus_subscribe", "topic": "ui.menu"})
    # Add "Python demo panel" to the host's Window menu.
    send({"type": "menu_item", "item_id": "show_panel", "label": "Python demo panel", "panel_id": PANEL})
    render()

    threading.Thread(target=listen_host, daemon=True).start()

    while True:
        time.sleep(5)
        with state_lock:
            state["ticks"] += 1
            tick = state["ticks"]
        send({"type": "bus_publish", "topic": "demo.topic",
              "payload": {"from": "py_plugin", "tick": tick}})
        render()


if __name__ == "__main__":
    main()
