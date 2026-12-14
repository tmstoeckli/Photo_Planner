# Bericht: ADR-02 Astronomiebibliothek und Referenzfall T-03

Datum: 2026-12-14 · Auftrag: «ADR-02 Astronomiebibliothek auswählen und T-03 umsetzen»

**Status: abgeschlossen.** Fachliche Freigabe von ADR-0007 durch den Auftraggeber ausstehend.

## 1. Zusammenfassung
- Kandidaten an den Primärquellen geprüft (crates.io, Quellcode, Lizenztexte): sofars, ANISE + DE440,
  erfars/erfa-sys, Astronomy Engine.
- 103 unabhängige Referenzfälle aus **JPL Horizons (DE441)** erzeugt: 6 Orte in Europa
  (35°–70° N), 2001–2035, darunter 7 horizontnahe Mondfälle.
- Neuer Crate **`crates/astro`**: Ephemeriden-Port `Ephemeris`, Adapter `SofaEphemeris`,
  Funktion `apparent_topocentric` (Azimut/Elevation, RA/Dec des Datums, Distanz, Winkeldurchmesser),
  jeweils mit Provenienz, Unsicherheit und Warnungen.
- **Entscheidung (ADR-0007): sofars 0.6.3** – Mond 4,2″ max. gegen DE441, Sonne 0,05″.
  JPL DE440 über ANISE bleibt Ausbauoption hinter demselben Port.

## 2. Erstellte und geänderte Dateien
| Art | Dateien |
|---|---|
| neu | `crates/astro/{Cargo.toml,src/lib.rs,src/ephemeris.rs,src/topocentric.rs,src/vector.rs,tests/reference_t03_sun_moon.rs}` |
| neu | `tests/reference/golden/T-03_sun_moon_horizons.json`, `tests/reference/tools/fetch_horizons_t03.py` |
| neu | `docs/adr/0007-astronomiebibliothek.md`, `THIRD_PARTY_NOTICES.md`, dieser Bericht |
| geändert | `Cargo.toml` (Workspace), `crates/core/src/error.rs` (`E_EPHEMERIS_UNAVAILABLE`), `crates/core/src/provenance.rs` (Warnungscodes, Hilfsfunktionen öffentlich) |
| geändert | `packages/contracts/src/calculation-result.ts` + Schema (Warnungscodes) |
| geändert | `docs/register/data-sources.json`, `scripts/check-data-register.mjs`, `docs/adr/{README,0001}.md`, `docs/{toleranzmatrix,fehlercodes,konflikte}.md`, `README.md` |

## 3. Anforderungs-IDs
AST-001 (Teil: topozentrische Sonne/Mond, scheinbar, Entfernung, Durchmesser), FR-003/NFR-08
(Provenienz), Gate B (≥ 20 Referenzfälle je Körper), T-03/GC-03, EXT-002 (Registereinträge).

## 4. Testergebnisse (ausgeführt am 2026-12-14)
Siehe Abschnitt «Prüflauf» unten sowie die Messwerte in [ADR-0007](adr/0007-astronomiebibliothek.md)
und der [Toleranzmatrix](toleranzmatrix.md).

## 5. Bekannte Einschränkungen
1. Keine Refraktion – Elevation ist «airless» (TER-005, P2). Am Horizont macht das rund 0,5° aus.
2. UT1−UTC und Polbewegung werden nur verwendet, wenn übergeben; sonst Warnung und +13,6″ Azimut-Unsicherheit.
3. Genauigkeit nur für 2000–2040 belegt; 1900–2100 berechenbar (mit Warnung), sonst Fehler.
4. Auf- und Untergänge, Mondphase, Dämmerung und Kulmination (restliche Teile von AST-001/AST-002) sind noch nicht umgesetzt (P1).
5. Die Horizons-Referenz hängt bei künftigen Daten von deren EOP-Vorhersage ab. Das ist im
   Az/El-Vergleich in der UT1-Toleranz enthalten.

## 6. Nächster sinnvoller Schritt
Gate A (Tauri-2-Spike unter Windows) und Gate D (Lizenzen der swisstopo-/europäischen Geodaten).
Danach P1 mit Auf-/Untergang, Mondphase und Dämmerung auf Basis von `apparent_topocentric`.

## Prüflauf (2026-12-14, Windows 11, Rust 1.100.1, Node 26.13.0)
| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | ✔ |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | ✔ 0 Warnungen |
| `cargo test --workspace --locked` | ✔ 59/59 (davon neu: 8 Unit-Tests astro, 1 Referenztest T-03 mit 103 Fällen) |
| `npm run check` (tsc, Vitest 27/27, Schema-Drift, Lizenzregister) | ✔ |
| CI auf GitHub | nicht ausgeführt (kein Remote) |
