# Biztonsági jelentés

## Mit jelent biztonsági hibának?

* **Capability bypass** — védett `HostApi` hívás a megfelelő capability
  nélkül (host vagy runner oldalon).
* **Sandbox escape** — plugin-folyamat a host memóriaterébe vagy
  fájlrendszerébe jussol az engedélyezett határon túl.
* **Protokoll-elfogadás** — manifest/session fájl manipuláció, amivel
  jogosultságot lehet szerezni.
* **DoS a hoston** — payload/process/account, ami fagyasztja a UI szálat
  (a watchdog mint diagnózis, nem mint védővonal).

## Hogyan jelents?

**Ne nyilvános GitHub issue-ban.** Írj a projekt e-mail-címére
(lásd a `Cargo.toml` `repository`/`homepage` mezőjében), ahol a
gondozók aszimmetrikus kommunikációt tartanak fenn.

A jelentésben:

1. Érintett komponens (`host`, `plugin_runner`, `plugin_api`, plugin).
2. Reprodukciós lépések (manifest, payload, plugin forrása).
3. Hatás (mit lehet a fix nélkül).
4. Javasolt mitigáció (ha van).

## Kötelezettségvállalás

* **Nyugtázás** 48 órán belül; **státuszfrissítés** hetente.
* Koordinált kiadás: a javítás release-ig a jelentés nem kerül nyilvánra.
* Kredit a jelentőnek (ha kéri) a release notes-ban.

## Jelenlegi biztonsági modell röviden

* Deny by default capability-k (13), kétszintű kényszerítés
  (host + runner).
* Folyamat-izoláció: minden plugin saját OS folyamat; Windows job
  object a hosthoz köti a gyerekeket.
* A docs szerver csak `127.0.0.1`-en hallgat.
* A manifest/session fájlok nem hitelesítettek (nincs aláírás) — a
  marketplace-fázis vezeti be a csomagaláírást; addig a plugin mappa
  a felhasználó felelőssége.
