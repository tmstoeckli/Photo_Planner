# Plugin-Schnittstelle, Version 1 (SEC-002)

Stand 2026-12-19. Gilt für Plugins der Arten `catalog` (Katalog) und `weather` (Wetter). Methode und Entscheide: [ADR-0039](adr/0039-plugins-webassembly.md).

## Aufbau eines Plugins

Ein Ordner mit zwei Dateien:

- `plugin.json` (Manifest, höchstens 64 kB)
- das WebAssembly-Modul (Name im Manifest, Endung `.wasm`, höchstens 16 MB)

```json
{
  "schemaVersion": 1,
  "id": "mein.katalog",
  "name": "Mein Katalog",
  "version": "1.0.0",
  "apiVersion": 1,
  "kind": "catalog",
  "description": "Kurze Beschreibung",
  "author": "Name",
  "licence": "MIT",
  "permissions": { "network": ["api.example.org"] },
  "wasm": "plugin.wasm",
  "wasmSha256": "<64 Hexzeichen, Kleinbuchstaben>"
}
```

| Feld | Regel |
|---|---|
| `id` | 2–64 Zeichen: Kleinbuchstaben, Ziffern, `.` und `-` |
| `version` | `Zahl.Zahl.Zahl` |
| `apiVersion` | muss 1 sein |
| `kind` | `catalog` oder `weather` |
| `permissions.network` | höchstens 8 Hostnamen, kleingeschrieben, mit Punkt, ohne Muster (`*`) und ohne Zahlenadressen; andere Schlüssel sind ungültig |
| `wasm` | einfacher Dateiname, keine Ordner |
| `wasmSha256` | SHA-256 des Moduls |

Unbekannte Felder im Manifest sind ungültig. Ein Recht ist nur eine *Anfrage*: Gilt erst, wenn der Benutzer es freigibt.

## Binäre Schnittstelle (ABI)

Exporte des Moduls:

| Export | Signatur | Zweck |
|---|---|---|
| `memory` | Speicher | Austausch der Daten |
| `alloc` | `(len: i32) -> i32` | Platz für `len` Bytes; der Host schreibt dort die Anfrage (und Netzantworten) hin |
| `pp_api_version` | `() -> i32` | muss 1 liefern |
| `pp_call` | `(ptr: i32, len: i32) -> i64` | bekommt die Anfrage (UTF-8-JSON) und liefert die Antwort als `(ptr << 32) \| len` |

Importe (Modul `pp`, andere Importe werden abgewiesen):

| Import | Signatur | Zweck |
|---|---|---|
| `log` | `(ptr: i32, len: i32)` | Protokollzeile (höchstens 20 Zeilen zu je 400 Byte je Aufruf) |
| `http_get` | `(url_ptr: i32, url_len: i32) -> i64` | HTTPS-GET; Antwort als `(ptr << 32) \| len` im Speicher des Plugins, `-1` = nicht erlaubt (Host nicht freigegeben, kein HTTPS, Zugangsdaten in der Adresse, Port ausser 443, mehr als 3 Anfragen), `-2` = Abruf fehlgeschlagen |

Grenzen je Aufruf: 300 Mio. Anweisungen, 32 MB Speicher, Anfrage 64 kB, Antwort 2 MB, Netzantwort 2 MB. Jeder Aufruf startet eine frische Instanz; Zustand bleibt nicht erhalten.

## Anfrage und Antwort

Anfrage: `{"api":1,"method":"…","params":{…}}`. Antwort: `{"ok":true,"result":{…}}` oder `{"ok":false,"error":{"code":"…","message":"…"}}` (der Fehlertext wird dem Benutzer gezeigt).

### `catalog.search` (Art `catalog`)

`params`: `{"query": "Text (1–80 Zeichen)", "limit": 1–200}`. `result`: `{"objects": [ … ]}` mit höchstens `limit` Einträgen:

| Feld | Bedeutung |
|---|---|
| `id`, `name`, `kind` | Pflicht; höchstens 64, 120, 16 Zeichen |
| `raDeg` | Rektaszension J2000, 0 ≤ x < 360 |
| `decDeg` | Deklination J2000, −90 … 90 |
| `vmag` | optional, −30 … 40 mag |
| `sizeArcmin` | optional, 0 … 100000 |
| `note` | optional, höchstens 200 Zeichen |

### `weather.forecast` (Art `weather`)

`params`: `{"latitudeDeg": …, "longitudeDeg": …}`. `result`:

| Feld | Bedeutung |
|---|---|
| `model` | Name des Modells oder der Quelle |
| `issuedUnix`, `validToUnix` | Zeitpunkt der Prognose und Ende der Gültigkeit [s seit 1970 UTC]; Ende > Beginn |
| `points` | 1–500 Punkte, Zeiten streng aufsteigend und innerhalb `issuedUnix … validToUnix` |
| Punkt | `timeUnix` (Pflicht), dazu mindestens einer von `temperatureC` (−90 … 60), `cloudCoverPct` (0 … 100), `precipitationMm` (0 … 500), `windSpeedMs` (0 … 120); fehlende Werte weglassen, nie erfinden |

Der Host weist jede Antwort ab, die von diesen Regeln abweicht (`E_PLUGIN_RESPONSE`); er korrigiert nichts.

## Beispiele

`tests/reference/plugins/` enthält zwei lauffähige Beispiele (`beispiel.katalog`, `beispiel.wetter`) und drei Fehlerbeispiele (`fehler.absturz`, `fehler.endlos`, `fehler.unsinn`). Erzeugt werden sie von
`crates/plugin/examples/make_example_plugins.rs`; die Module sind dort als WebAssembly-Text zu lesen. Eigene Plugins lassen sich in jeder Sprache bauen, die WebAssembly ohne Systemschnittstelle (WASI) erzeugt,
z. B. Rust für `wasm32-unknown-unknown` mit `#[no_mangle] extern "C"`-Funktionen für die Exporte.
