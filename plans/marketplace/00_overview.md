# Plugin Marketplace Terv

## Cél
Központi plugin katalógus, ahonnan a felhasználók böngészhetnek, telepíthetnek, frissíthetnek plugineket. Aláírás-alapú biztonság.

## Jelenlegi állapot
- Nincs marketplace
- Plugin-ok manuális másolás `plugins/` mappába
- Nincs verziókezelés, függőségkezelés, aláírás-ellenőrzés

## Cél állapot

### Marketplace Architektúra
```
┌─────────────────┐     HTTPS/TLS      ┌──────────────────┐
│   Host App      │ ◄─────────────────► │  Index Server    │
│                 │   index.json +      │  (index.json +   │
│  Plugin Manager │   plugin.crate      │   .crate files)  │
└─────────────────┘                     └──────────────────┘
        │
        │ plugin.crate (signed)
        ▼
┌─────────────────┐
│  Plugin Runner  │
│  (verify sig)   │
└─────────────────┘
```

### Index Formátum (index.json)
```json
{
  "version": 1,
  "updated": "2026-12-08T12:00:00Z",
  "plugins": [
    {
      "name": "log_viewer",
      "version": "1.2.0",
      "description": "Advanced log viewer with filtering",
      "author": "Chart Team",
      "license": "MIT",
      "repository": "https://github.com/Kroner-bit/chart/plugins/log_viewer",
      "homepage": "https://github.com/Kroner-bit/chart/plugins/log_viewer",
      "license_file": "LICENSE",
      "keywords": ["log", "viewer", "filter"],
      "categories": ["development", "debugging"],
      "crate": {
        "name": "log_viewer",
        "version": "1.2.0",
        "download_url": "https://github.com/Kroner-bit/chart/releases/download/plugins/log_viewer-1.2.0.crate",
        "checksum": "sha256:abc123...",
        "size": 123456
      },
      "signature": "base64_ed25519_signature",
      "public_key": "base64_ed25519_public_key",
      "requirements": {
        "host_api_version": ">=1.0.0",
        "capabilities": ["bus.subscribe", "bus.publish", "ui.render"]
      },
      "compatibility": {
        "min_host_version": "1.0.0",
        "max_host_version": null
      }
    }
  ]
}
```

### Plugin Crate Formátum (`.crate` = tar.gz)
```
plugin_name-version.crate (tar.gz)
├── Cargo.toml
├── plugin.toml
├── src/
│   └── lib.rs
├── plugin.toml
├── README.md
├── LICENSE
└── .cargo/
    └── config.toml  (opcionális)
```

### Aláírás (Ed25519)
```bash
# Aláírás
signify -S -s private.key -m plugin.crate -x plugin.crate.sig

# Ellenőrzés
signify -V -p public.key -m plugin.crate -x plugin.crate.sig
```

### Host-oldali ellenőrzés
```rust
fn verify_plugin_crate(crate_bytes: &[u8], sig_bytes: &[u8], pubkey: &[u8]) -> Result<(), VerifyError> {
    // Ed25519 verify
}
```

## Fogadási Kritériumok

### AC-1: Index Server
- [ ] `index.json` kiszolgálása HTTPS-en
- [ ] `.crate` fájlok letöltése (resumable)
- [ ] Aláírás-ellenőrzés letöltéskor

### AC-2: Plugin Manager UI
- [ ] "Marketplace" tab a Plugin Managerben
- [ ] Keresés (név, leírás, kategória, szerző)
- [ ] Szűrés: kategória, licenc, kompatibilitás
- [ ] Plugin részletek: leírás, verzió, changelog, kép(ek)
- [ ] "Install" gomb -> letöltés + ellenőrzés + telepítés
- [ ] "Update" gomb (ha régebbi verzió telepítve)
- [ ] "Uninstall" gomb

### AC-3: Telepítési folyamat
- [ ] Letöltés `.crate` + `.sig`
- [ ] Aláírás ellenőrzése (Ed25519)
- [ ] Checksum ellenőrzés (SHA256)
- [ ] Kicsomagolás `plugins/<name>/`
- [ ] `plugin.toml` validálás
- [ ] Capability-k regisztrálása
- [ ] Automatikus betöltés (opcionális)

### AC-3: Aláírási rendszer
- [ ] Ed25519 kulcspár generálás (fejlesztői)
- [ ] Host-ban beágyazott publikus kulcs(ok)
- [ ] Aláírás ellenőrzése telepítéskor
- [ ] Lejárt/évsoros kulcs kezelés (key rotation)

### AC-4: Biztonság
- [ ] HTTPS only (TLS 1.3)
- [ ] Pinning (opcionális)
- [ ] Sandbox: plugin nem fér hozzá host fs/hálózat nélkül capability
- [ ] Aláírás utanázása: letiltott kulcsok listája (CRL/OCSP)

### AC-5: Offline támogatás
- [ ] Lokális `.crate` fájl telepítés (drag & drop)
- [ ] Offline mód: cache-elt index használata

## Feladatok

| ID | Feladat | Prioritás | Becslés |
|----|---------|-----------|---------|
| M-1 | Index server spec + mock server | P1 | 3h |
| M-2 | Plugin Manager UI: Marketplace tab | P1 | 4h |
| M-3 | Plugin downloader + signature verify | P0 | 4h |
| M-4 | Crate unpack + plugin.toml validate | P0 | 2h |
| M-5 | Ed25519 signature verify (host) | P0 | 2h |
| M-6 | Plugin installation flow (UI + backend) | P0 | 4h |
| M-7 | Update check + notification | P1 | 2h |
| M-8 | Offline install (drag & drop .crate) | P1 | 2h |
| M-9 | Key rotation / revocation handling | P2 | 2h |
| M-10 | Security audit + threat modeling | P1 | 3h |

**Összes becslés: ~22h**

---

## Implementációs részletek

### Index.json séma
```json
{
  "version": 1,
  "updated": "2026-12-08T12:00:00Z",
  "plugins": [
    {
      "name": "string",
      "version": "semver",
      "description": "string",
      "author": "string",
      "license": "SPDX",
      "repository": "url",
      "homepage": "url",
      "license_file": "string",
      "keywords": ["string"],
      "categories": ["string"],
      "crate": {
        "name": "string",
        "version": "semver",
        "download_url": "url",
        "checksum": "sha256:hex",
        "size": "u64"
      },
      "signature": "base64",
      "public_key": "base64",
      "requirements": {
        "host_api_version": "semver",
        "capabilities": ["string"]
      },
      "compatibility": {
        "min_host_version": "semver",
        "max_host_version": "semver|null"
      }
    }
  ]
}
```

### Plugin Crate Struktúra
```
my_plugin-1.0.0.crate (tar.gz)
├── Cargo.toml
├── plugin.toml
├── src/
│   └── lib.rs
├── README.md
├── LICENSE
└── .cargo/config.toml (optional)
```

### Aláírás ellenőrzés (host)
```rust
use ed25519_dalek::{Verifier, VerifyingKey, Signature};

fn verify_crate(crate_bytes: &[u8], sig_b64: &str, pubkey_b64: &str) -> Result<(), String> {
    let sig_bytes = base64::decode(sig_b64).map_err(|e| format!("bad sig b64: {e}"))?;
    let pubkey_bytes = base64::decode(pubkey_b64).map_err(|e| format!("bad pubkey b64: {e}"))?;
    let verifying_key = VerifyingKey::from_bytes(&pubkey_bytes).map_err(|e| format!("bad pubkey: {e}"))?;
    let signature = Signature::from_slice(&sig_bytes).map_err(|e| format!("bad sig: {e}"))?;
    verifying_key.verify(crate_bytes, &signature).map_err(|e| format!("verify failed: {e}"))
}
```

### Index frissítés
```rust
async fn fetch_index(client: &reqwest::Client, url: &str) -> Result<Index, Error> {
    let resp = client.get(url).send().await?;
    let text = resp.text().await?;
    let index: Index = serde_json::from_str(&text)?;
    // Verify signature of index itself (optional)
    Ok(index)
}
```

---

## Tesztelési terv

| Teszt | Leírás |
|-------|--------|
| Valid crate install | Telepítés index-ből -> plugin betöltődik |
| Invalid signature | Hibás aláírás -> telepítés sikertelen |
| Checksum mismatch | Sérült crate -> sikertelen |
| Version conflict | Régebbi verzió -> update gomb |
| Dependency conflict | Hiányzó capability -> figyelmeztetés |
| Offline install | Drag&drop .crate fájl -> telepítés |
| Update flow | Régebbi verzió -> Update gomb -> új verzió |

---

## Kockázatok és Mitigáció

| Kockázat | Mitigáció |
|----------|-----------|
| Rosszindulatú plugin | Aláírás + capability sandbox + user consent |
| Man-in-the-middle | HTTPS + pinning + signature verify |
| Compromised signing key | Key rotation + revocation list |
| Dependency hell | Semver + compatibility matrix |
| Supply chain attack | Reproducible builds + SBOM |

---

## Prioritás és Időbecslés

| Sprint | Feladatok |
|--------|-----------|
| 1 | Index server mock + Plugin Manager UI tab |
| 2 | Downloader + signature verify + install flow |
| 3 | Update check + offline install + security audit |
| 4 | Polish + documentation + release |

**Összes becslés: ~22h**