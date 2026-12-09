# Message Bus panel

A Message Bus panel (`bus_inspector` plugin) a busz kézi kezelőfelülete.

## Publish kártya

* **Topic mező:** Enter-rel is küldhető; legördülő listája az ismert
  topicokat mutatja a feliratkozók számával (pl. `browser.open (1 sub)`).
* **Gyorsválasztó gombok:** a 10 legfontosabb topicra.
* **Payload:** élő formátum-jelvény (`JSON` / `Invalid JSON` / `Text`),
  `{}` gyorsbeillesztés, `Clear` gomb.
* Minden kézi küldés `HostUI` küldőként történik — a Bus Graphon így
  látszik a kézi forgalom is.

## Recent messages

* A legutóbbi max `300` üzenet, fordított időrendben.
* **Szűrés:** topic szerint (legördülő) és szabad szóval (küldő, topic,
  payload). A service-forgalmat (kernel snapshotok) külön kapcsolóval
  lehet halkítani.
* A topic nevére kattintva a Publish mezőbe kerül;
  **Use** — topic + payload visszatöltés szerkesztésre;
  **Resend** — azonnali újraküldés.

## Mire jó?

* Pluginok kézi tesztelése: publikálj a plugin által várt topicra.
* `browser.open` topicra való publikálással újra megnyitható a Demo
  Browser WebView (a Window menü csak a natív paneleket listázza).
* Busz-események megfigyelése wildcard-feliratkozással (`"*"` topic),
  payload formátum-ellenőrzéssel.
