# Munkaterületek

Négy előre beállított elrendezés, **F1–F4** vagy a **Workspace** menü
segítségével:

| Billentyű | Név | Tartalom |
|---|---|---|
| `F1` | Overview | Bus Graph, Processes, Message Bus, Logs; jobb oldalon Plugins |
| `F2` | Plugins | Plugins; jobb oldalon Processes és Logs |
| `F3` | Bus | Bus Graph; jobb oldalon Message Bus |
| `F4` | Logs | Logs; jobb oldalon Processes |

Az állapotsor mutatja az aktuális munkaterületet.

## Átnevezés

**Workspace → Rename current…** — Enter vagy **OK** menti, Esc vagy
**Cancel** elveti. Az üres név nem menthető. Az új név a mentett
elrendezéssel együtt megmarad; a sorszám (`F1`–`F4`) nem változik.

## Tabok

* A fülek **áthúzhatók** és **feloszthatók** (split); a natív egui panelek
  lebegő ablakba is kihúzhatók.
* A bezárt natív plugin-panelek a *Window* menüből visszanyithatók és
  fókuszálhatók; a plugin továbbra is frissíti a tartalmukat.
* Amikor egy plugin a háttérből új panelt hoz létre, a tab a fókuszált
  levélbe kerül, de az aktív fül **soha nem vált át**.

## Mentés és visszaállítás

* Az elrendezés a `workspaces.bin` fájlba kerül (max. 2 másodperces
  késleltetéssel, illetve kilépéskor). Újraindításkor visszaáll, a
  plugin-panelek helyeivel együtt; a még nem indult plugin tabja
  „Waiting for plugin…” feliratot mutat.
* A WebView panelek csak az aktív munkaterületen láthatók; váltáskor a
  többi elrejtődik.
* Alapértelmezett elrendezés: törlés → `workspaces.bin`.
