# UiEvent

Minden panelinterakció `UiEvent` JSON-ként kerül a
`ui.event.<panel_id>` topicra, `HostUI` küldővel.

```json
{
  "panel_id": "py_demo_panel",
  "widget_id": "ping",
  "kind": "click",
  "value": null
}
```

| Mező | Típus | Jelentés |
|---|---|---|
| `panel_id` | `string` | a panel, amelyen az esemény történt |
| `widget_id` | `string` | az interaktív csomópont `id`-ja (RichTable akciónál az akció `id`-ja) |
| `kind` | `string` | `click` / `change` / `submit` / `toggle` / `select` |
| `value` | JSON érték | widgettípus szerint (lásd alább) |

## `value` map

| Widget | `kind` | `value` |
|---|---|---|
| `button` | `click` | `null` |
| `rich_table` akció | `click` | a sor `key`-je (string) vagy a sorindex (szám) |
| `text_input` | `change` / `submit` | `string` |
| `checkbox` | `toggle` | `bool` |
| `select` | `select` | `string` |
| `slider` | `change` | `number` |

## Kapcsolódó üzenetek

* `MenuItem { item_id, label, panel_id? }` — a Window menü bejegyzés.
* `MenuEvent { owner, item_id }` — menü kattintás a `ui.menu` topicra
  (`owner` = a regisztráló plugin neve).
* `ui_event_topic(panel_id) -> String` — a topic név kiszámítása.

## Gépi séma

Az OpenAPI spec `UiEvent`, `MenuItem`, `MenuEvent` sémákat
`http://127.0.0.1:7741/docs/api/openapi.json` címen szolgálja ki.
