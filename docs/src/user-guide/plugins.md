# Pluginek kezelése

A Plugins panel (`plugin_manager_ui` plugin) a plugin életciklus vezérlője;
a `plugin.registry` és `host.status` topicokból él.

## Elérhető és betöltött pluginok

* **Available:** a `plugins/` mappa (a futó `host.exe` mellett) — az
  első induláskor automatikusan létrejön. Támogatott típusok: `.dll`
  (Windows), `.so` (Linux), `.py` (Python).
* **Loaded:** a futó pluginok, PID-del, capability-ikkel, feliratkozott
  topicokkal; **Unload** gombbal.
* A Rust pluginek **háttérben** indulnak: betöltés alatt `Starting`,
  sikeres indítás után `Loaded` jelzés; a hibaüzenet a státuszsoron
  jelenik meg, néhány másodperc után eltűnik.
* A típusjelzés (`RUST` / `PYTHON`) egységes színes chip.

## Auto Reload

* A fejléc **Auto Reload** jelölőnégyzete kapcsolja az automatikus
  újratöltést (alapból **be**): forráskód-változtatás után a plugin maga
  buildel és újratölt.
* A betöltett plugin sorában a **Reload** gomb manuális újratöltést indít.
* Sikeres reload után a sor 3 másodpercig **Reloaded** jelvényt mutat; a
  build hiba a panel tetején piros badge-ként jelenik meg (a plugin ilyenkor
  is fut).
* Részletek: [Hot Reload](../plugin-development/hot-reload.md).

## Session és autostart

* A betöltött pluginek listája — capability-ikkel együtt — a
  `plugins.session.json` fájlba kerül (a `host.exe` mellé), és a következő
  indításkor automatikusan újratöltődik.
* **Unload** eltávolítja a plugin a sessionből; ha a plugin maga áll le
  (összeomlás, kilépés), a listában **marad**, és a következő indításkor
  újra elindul.
* Régi, csak útvonalakat tartalmazó session fájl is olvasható; ilyenkor a
  capability-k a manifestből jönnek.
* Az autostart kikapcsolása: a session fájl törlése.

## Kézi betöltés

A **Load** gombbal a `plugins/` mappán kívüli plugin is betölthető
(pl. egy debug buildből); a session bejegyzés szintén létrejön.
