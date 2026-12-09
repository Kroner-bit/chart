# UiNode referencia

A `UiNode` egy deklaratív UI-fa, amit mind a Rust (`render_panel`), mind a
Python (`ui_render`) ugyanúgy JSON-ként küld a hostnak. A host a saját
`ui_kit` komponenseivel rajzolja ki — minden plugin felülete ezért egységes.

A JSON formátum: minden csomópont objektum, `"type"` taggel
(`#[serde(tag = "type")]`, snake_case). Például:

```json
{
  "type": "column",
  "children": [
    {"type": "heading", "text": "Állapot"},
    {"type": "badge", "text": "OK", "tone": "success"},
    {"type": "button", "id": "refresh", "text": "Frissítés", "variant": "primary"}
  ]
}
```

## Csomóponttípusok

| `type` | Mezők | Leírás / emittált `UiEvent` |
|---|---|---|
| `column` | `children` | függőleges elrendezés |
| `row` | `children` | vízszintes, tördelődő elrendezés |
| `card` | `title?`, `children` | keretezett kártya opcionális címmel |
| `heading` | `text` | szekciócím |
| `label` | `text`, `style?` (`normal\|muted\|strong\|mono\|small`) | szöveg (túlhossz `…`, hoverre teljes) |
| `badge` | `text`, `tone?` (`neutral\|accent\|success\|warning\|danger`) | színes jelvény |
| `button` | `id`, `text`, `variant?` (`primary\|secondary\|danger\|ghost`) | esemény: `click` |
| `text_input` | `id`, `value?`, `hint?` | esemény: `change` (fókuszvesztés) / `submit` (Enter), `value: string` |
| `checkbox` | `id`, `label`, `checked?` | esemény: `toggle`, `value: bool` |
| `select` | `id`, `options: [string]`, `selected?` | esemény: `select`, `value: string` |
| `slider` | `id`, `min`, `max`, `value` | esemény: `change`, `value: number` (elengedéskor) |
| `progress` | `value` (0.0–1.0), `text?` | folyamatjelző sáv |
| `key_value` | `items: [[key, value]]` | kétoszlopos kulcs-érték lista |
| `table` | `columns: [string]`, `rows: [[string]]` | átméretezhető oszlopos táblázat |
| `rich_table` | `columns`, `rows: RichRow[]` | interaktív táblázat: sora akciógombokat is hordozhat |
| `log_view` | `lines: LogLine[]` | virtualizált, színezett naplónézet (alulra ragad) |
| `bus_graph` | `edges: BusEdge[]`, `subscriptions` | háromoszlopos busz-topológia gráf |
| `code` | `text` | monospace szövegblokk |
| `separator` | — | vízszintes elválasztó |
| `spacer` | `size?: f32` | üres térköz |

### RichRow és RichAction

```json
{
  "type": "rich_table",
  "columns": ["PID", "NAME", ""],
  "rows": [
    {"cells": ["123", "Rust: demo"],
     "actions": [{"id": "kill", "label": "Kill", "variant": "danger"}],
     "key": "123"}
  ]
}
```

Az akciógomb kattintás `click` eseményt bocsát ki: `widget_id` az akció
`id`-ja, `value` a sor `key`-je (vagy a sorindex, ha nincs key).

### LogLine és BusEdge

* `LogLine { text, tone }` — a `log_view` egy sora.
* `BusEdge { sender, topic, messages, bytes, msgs_per_sec, bytes_per_sec }` —
  a `bus_graph` egy éle.

## Rust konstruktörök

```rust
UiNode::column(vec![...]);
UiNode::row(vec![...]);
UiNode::card("Cím", vec![...]);
UiNode::heading("Cím");
UiNode::label("szöveg");              // TextStyle::Normal
UiNode::muted("halvány szöveg");       // TextStyle::Muted
UiNode::styled("szöveg", TextStyle::Mono);
UiNode::badge("OK", Tone::Success);
UiNode::button("id", "Felirat", ButtonVariant::Primary);
UiNode::text_input("id", "érték", "hint");
UiNode::key_value(vec![("kulcs".into(), "érték".into())]);
UiNode::code("println!(\"hi\");");
UiNode::rich_table(columns, rows);
UiNode::log_view(lines);
UiNode::bus_graph(edges, subscriptions);
```

## Megszorítások

* A fa mélysége gyakorlati szempontból korlátlan, de a `column`/`row`
  `children`-e ne üres (renderelési hiba nélkül is üres marad).
* A `slider` esetén `min <= value <= max`.
* Interaktív csomópont (`button`, `text_input`, `checkbox`, `select`,
  `slider`) `id`-ja egyedi legyen a panelen belül — az események ezt a
  `widget_id`-t hordozzák.
