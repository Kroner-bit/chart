# Plugin tesztelése

## Fejlesztési ciklus

1. A plugin crate a workspace-en belül (vagy önállóan) buildelhető:
   `cargo build --release`.
2. A host futása közben a **Hot Reload** automatikusan buildel és
   újrabetölt — nem kell újraindítani a hostot.
3. A **Logs** panelen (`debug / trace` bekapcsolva) látod a betöltés,
   capability-döntések (`EPERM`) és busz-események részleteit.
4. A **Message Bus** panelen kézzel publikálhatsz a plugin topicjaira,
   és láthatod a plugin válaszait.

## Unit teszt

A plugin maga is tesztelhető a protocol típusaival — a
`kroner_plugin_api` re-exportálja a `serde_json`-t:

```rust
#[cfg(test)]
mod tests {
    use kroner_plugin_api::{ButtonVariant, UiNode};

    #[test]
    fn panel_json_round_trip() {
        let ui = UiNode::button("btn", "Ping", ButtonVariant::Primary);
        let json = kroner_plugin_api::serde_json::to_string(&ui).unwrap();
        let back: UiNode = kroner_plugin_api::serde_json::from_str(&json).unwrap();
        assert_eq!(back, ui);
    }
}
```

## Protokoll-szintű teszt

A `RunnerMessage` / `PythonIpcMessage` üzenetek sorosíthatóságát a
séma-kontrakciók (és az OpenAPI spec) rögzítik:

```rust
use kroner_plugin_api::RunnerMessage;

#[test]
fn load_message_carries_capabilities() {
    let msg = RunnerMessage::Load {
        path: "demo.dll".into(),
        capabilities: vec!["bus.publish".parse().unwrap()],
    };
    let json = kroner_plugin_api::serde_json::to_string(&msg).unwrap();
    assert!(json.contains("\"type\":\"load\""));
    assert!(json.contains("bus.publish"));
}
```

## Kézi E2E ellenőrzőlista

* [ ] A plugin betölt (**Load** gomb vagy autostart) és a panel megnyílik.
* [ ] A capability-k meg vannak adva a manifestben; nincs `EPERM` a logban
      a szándékos hívásoknál.
* [ ] A busz-kommunikáció le tesztelhető (publish/subscribe).
* [ ] Unload után nincs bezavaró folyamat a Processes panelen.
* [ ] Hot reload: a fájl módosítása után `Reloaded` badge, panel megmarad.
* [ ] Build hiba szimulálása: hibás kód → piros badge, plugin fut tovább.
