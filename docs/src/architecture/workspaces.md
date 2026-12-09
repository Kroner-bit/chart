# Munkaterületek (dock)

A dock rendszer `egui_dock`-ra épül: négy előre beállított munkaterület,
amelyek között **F1–F4**-del (vagy a **Workspace** menüből) lehet váltani.

| Billentyű | Név | Tartalom |
|---|---|---|
| `F1` | Overview | Bus Graph, Processes, Message Bus, Logs; jobb oldalon Plugins |
| `F2` | Plugins | Plugins; jobb oldalon Processes és Logs |
| `F3` | Bus | Bus Graph; jobb oldalon Message Bus |
| `F4` | Logs | Logs; jobb oldalon Processes |

## Viselkedés

* **Átnevezés:** *Workspace → Rename current…* — Enter/OK menti, Esc/Cancel
  elveti; üres név nem menthető. A sorszám (`F1`–`F4`) nem változik.
* **Egy panel egy munkaterületen:** a Window menü és a háttérből érkező
  frissítések a megfelelő munkaterületre viszik. Új, háttérből érkező panel
  az **aktív** munkaterületre kerül, az aktív fül nem vált át.
* **Fókuszvédelem:** a plugin által háttérből létrehozott fül a fókuszált
  levélbe kerül, de soha nem váltja az épp nézett fület.
* **WebView:** a WebView2 panelek csak az aktív munkaterületen láthatók;
  váltáskor a többi elrejtődik. Húzáskor/átméretezéskor a gyermek WebView
  villódzásgátlóképp elrejtőzik. A WebView-ek `allowed_in_windows = false`,
  azaz nem kerülnek lebegő ablakba.
* **Bezárt panelek megőrzése:** a bezárt natív plugin-panel a
  `dismissed_panels` halmazba kerül; a *Window* menüből visszanyitható.
  A plugin továbbra is frissítheti a tartalmát, a tab nem ugrik vissza.

## Perzisztencia

* Az elrendezés (fülsorrend, felosztások, aktív munkaterület, átnevezések)
  a `workspaces.bin` fájlba kerül (bincode) — a módosítások legfeljebb
  2 másodpercen belül, illetve kilépéskor mentődnek, és újraindításkor
  visszaállnak.
* A plugin-panelek és a WebView-ek tabjai is a mentés részei: amíg a plugin
  újra nem indult, a tab „Waiting for plugin…” feliratot mutat.
* **Alapértelmezett visszaállítás:** töröld a `workspaces.bin` fájlt;
  az automatikus plugin-indítást a `plugins.session.json` törlése kapcsolja
  ki.

## Állapotsor

A dock alatt az állapotsor folyamatosan mutatja a betöltött pluginok és az
aktív folyamatok számát.
