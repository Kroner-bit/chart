# Pluginek terjesztése

## Csomag tartalma

Egy plugin terjesztési csomagja:

```text
my_plugin/
├── my_plugin.dll            # vagy .so (Linux) — a cdylib artifact
└── plugin.toml              # manifest (vagy my_plugin.plugin.toml a DLL mellett)
```

Python pluginnál csak a `.py` fájl + manifest. A manifest **kötelező**
a capability-k miatt; manifest nélküli plugin minden védett hívást elveszít
(deny by default).

## SDK crate-ek

A pluginek a crates.io-ról veszik a protokollt — nincs workspace-függőség:

```toml
[dependencies]
kroner_plugin_api = "1.2"   # protokoll + UiNode + support réteg
kroner_ui_kit = "1.1"       # (csak ha egui komponenseket közvetlenül rajzolsz)
```

A `kroner_plugin_runner` (runner bináris) a host része, a plugin fejlesztő
nem buildeli.

## Verziózás és kompatibilitás

* A `plugin_api` crate **SemVer** szerint változik; a protokoll (C-ABI és
  üzenet-formátumok) additív bővül, az elavult mezők nem törlődnek.
* A manifest `[dependencies] plugin_api = "1.1"` mező tájékoztató: a host
  nem kényszeríti, de a felhasználó láthatja, melyik protokollhoz íródott
  a plugin.
* A capability-kről pontos lista: [Capability-k](capabilities.md).

## Terjesztési célpontok

| Cél | Mód |
|---|---|
| **ZIP / GitHub Release** | plugin mappa zipelve; a felhasználó kicsomagolja a `plugins/` mappába |
| **Git clone** | a plugin crate clone + `cargo build --release` (hot reload így is él) |
| **Plugin mappa megosztása** | csapatoknál: közös deploy-mappa a host mellett |

* A **marketplace** (jövőbeli fázis) aláírt csomagokat és auditot
  vár — a terjesztés addig manuális.
* A plugin forráskódja a hot reloadhoz **kell** (Rust: crate könyvtár;
  Python: maga a fájl), különben a reload figyelmeztetést logol és a
  plugin nincs watcholva.

## Minőségi elvárások

1. A manifest `[capabilities]` szekciója **minimális** — csak az igényelt
   jogosultságok.
2. A `plugin_init` **nem blokkol** (hosszú inicializálás háttérszálon).
3. A plugin `plugin_shutdown`-ben leállít minden alfolyamatot és szálat.
4. A panelid-k stabilak (reload után ugyanabba a tabba kerül vissza a
   tartalom).
5. Hibás működésnél ne panikolj: logold és lefokozz.
