# P0-Bericht – Technische Grundlagen

Datum: 2026-12-14 · Grundlage: Masterprompt v1.0 §18, Pflichtenheft v1.0, Entwicklungskonzept v1.0

> Nachtrag 2026-12-14: T-03 und ADR-02 wurden nachgeholt, siehe [bericht-adr02-t03.md](bericht-adr02-t03.md).

**Gesamtstatus: P0 technisch umgesetzt, Abnahmekriterien erfüllt. Zwei im Pflichtenheft für P0
genannte Punkte sind bewusst offen (T-03 Mondposition, Plattform-Spikes), siehe
[konflikte.md](konflikte.md) K-3/K-5.** Die fachliche und technische Freigabe durch den Auftraggeber steht aus.

## 1. Zusammenfassung

- Monorepo mit Rust-Workspace (`crates/core`) und npm-Workspaces (`packages/contracts`).
- **Domain Core (Rust):** Einheiten (Radiant/Meter, DMS nur an Schnittstellen), Fehlertypen mit
  stabilen Codes, Ergebnis-Hülle `CalculationResult` mit Methode, Quelle, Version, Unsicherheit und
  Warnungen.
- **Zeitbasis:** UTC-Zeitpunkte, IANA-Zeitzonen mit ausdrücklicher Behandlung von Lücke und Doppelung
  bei der Zeitumstellung, Julianisches Datum, TAI/TT/TDB, UT1 nur mit übergebenen Daten.
- **Koordinatenbasis:** WGS84/GRS80/Bessel, geodätisch ↔ ECEF ↔ ENU, Azimut/Elevation, strenge
  LV95-Transformation in beide Richtungen, explizite Höhenbezüge.
- **Datenverträge:** Project, Scenario, Observer, Target, CameraRig, SearchJob, CalculationResult,
  DataPackage, ProviderCredential – versioniert, strikt validiert, mit Migrationsrahmen und daraus
  erzeugten JSON-Schemas. Gemeinsame Fixtures sichern Rust und TypeScript gegen Drift ab.
- **CI** für Windows/macOS/Linux, **ADR-Register**, **Daten- und Lizenzregister** mit Prüfskript.

## 2. Erstellte Dateien

| Bereich | Dateien |
|---|---|
| Wurzel | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `package.json`, `package-lock.json`, `tsconfig.base.json`, `.nvmrc`, `.editorconfig`, `.gitattributes`, `.gitignore`, `.env.example`, `README.md` |
| Rust-Kern | `crates/core/Cargo.toml`, `src/{lib,error,units,provenance,contracts}.rs`, `src/time/{mod,instant,julian,leap_seconds,local,scales}.rs`, `src/coords/{mod,ellipsoid,geodetic,ecef,enu,lv95}.rs` |
| Rust-Tests | `crates/core/tests/{contracts,reference_t01_lv95,reference_t02_time}.rs`, `tests/common/mod.rs` |
| Verträge | `packages/contracts/{package.json,tsconfig.json}`, `src/*.ts` (11 Dateien), `scripts/generate-schemas.ts`, `schemas/*.v1.schema.json` (9), `test/{contracts,fixtures}.test.ts` |
| Referenzdaten | `tests/reference/golden/{T-01_lv95,T-02_dst_europe_zurich,time_scales}.json`, `tests/contracts/{valid,invalid}/*.json` (9 gültig, 8 ungültig) |
| CI / Skripte | `.github/workflows/ci.yml`, `scripts/check-data-register.mjs` |
| Dokumentation | `docs/adr/{README,0001…0006}.md`, `docs/register/data-sources.json`, `docs/{toleranzmatrix,fehlercodes,konflikte,p0-bericht}.md` |

Verschoben: die drei Anforderungsdokumente nach `docs/requirements/`.

## 3. Umgesetzte Anforderungs-IDs

| ID | Umfang in P0 |
|---|---|
| FR-001 | Projektvertrag mit allen Teilobjekten, Referenzprüfung, Migration, verlustfreier JSON-Roundtrip (Persistenz folgt in P1) |
| FR-002 | vollständig für P0: WGS84 intern, Dezimalgrad/DMS/LV95, UTC, Zeitzonen mit DST, JD, Höhenbezüge |
| FR-003 / NFR-08 | `CalculationResult` mit Provenienz und Unsicherheit (Vertrag und Rust-Typ) |
| EXT-002 | Daten- und Lizenzregister, CI blockiert ungeklärte Weitergabe |
| SEC-001 | teilweise: Kern ohne Netzwerk, Freigabe-Flag im Vertrag, keine Schlüssel in Verträgen |
| EXT-001 | Vertragsseite: nur Schlüsselbund-Verweise, `apiKey`-Felder werden abgewiesen |
| NFR-02/07/10 | Toolchain-Pinning, Lockfiles, clippy/fmt/audit in CI, Modulgrenzen, Versionierung |
| T-01, T-02 | Referenzfälle umgesetzt und bestanden |

## 4. Testergebnisse (tatsächlich ausgeführt am 2026-12-14, Windows 11, Rust 1.100.1, Node 26.13.0)

| Prüfung | Ergebnis |
|---|---|
| `cargo build --workspace --locked` (sauberer Build) | ✔ |
| `cargo fmt --all --check` | ✔ |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | ✔ 0 Warnungen |
| `cargo test --workspace --locked` | ✔ **50/50** (35 Unit, 3 Vertrag, 8 T-01, 4 T-02/Zeit) |
| `tsc` (Typprüfung Verträge) | ✔ |
| `vitest run` | ✔ **27/27** |
| JSON-Schema-Drift | ✔ aktuell |
| Daten-/Lizenzregister | ✔ 9 Quellen; 4 offen, aber nicht ausgeliefert |
| `npm audit --audit-level=high` | ✔ 0 Schwachstellen |
| CI auf GitHub (macOS/Linux) | **nicht ausgeführt** – es gibt noch kein Remote-Repository |

Gemessene Referenzwerte: siehe [toleranzmatrix.md](toleranzmatrix.md) (z. B. LV95 vs. swisstopo-Beispiel 0,26 m;
Roundtrip 6·10⁻⁹ m).

## 5. Verbindliche Referenzfälle (Masterprompt §13)

| Nr. | Fall | Status |
|---|---|---|
| 1 | WGS84/LV95 | ✔ umgesetzt (Toleranz an Näherungsformeln, amtliche Fixpunkte offen) |
| 2 | Sommerzeitumstellung | ✔ umgesetzt |
| 3 | Mondposition | ✘ offen – benötigt ADR-02 (Astronomiebibliothek) |
| 4 | Sichtlinie künstliches Gelände | P1 (TER-002) |
| 5 | Mondscheibe an Geländekante | P2 (TER-003) |
| 6 | FOV Vollformat 600 mm | P1 (VIS-001); Vertrag `CameraRig` vorhanden |
| 7 | ND-Filter | P3 (CAL-002) |
| 8 | Suche ohne Treffer | P2; Datenmodell `SearchJob` vorhanden |
| 9 | Offline-Neustart | P2 |
| 10 | Projekt-Export/Import | teilweise: JSON-Roundtrip und Migration; Assets/Datei ab P1/P4 |

## 6. Bekannte Einschränkungen

1. **Schaltsekundentabelle** nur bis 2026-06-28 als bestätigt hinterlegt; ab dann (auch heute) Warnung
   `LEAP_SECOND_TABLE_EXPIRED`. Aktuelles IERS Bulletin C prüfen und Tabelle nachführen.
2. **LV95:** Unsicherheit 1 m wegen WGS84 ≈ ETRS89; keine Geoidhöhen (LHN95/LN02 werden nur
   durchgereicht); Kernbereich-Warnung ist ein Rechteck.
3. **TDB** nur als Näherung (≈ 10 µs); **UT1** nur mit extern übergebenem Wert.
4. Zeitzonen: Rust nutzt die in chrono-tz eingebettete tzdb, TypeScript die der Laufzeit – Versionen können abweichen.
5. JSON-Schemas enthalten die Zod-Querprüfungen (z. B. Referenzen im Projekt) nicht.
6. Kein Secret-Scanning und keine Rust-Abhängigkeitsprüfung in der CI (ADR-0006).
7. Die CI-Datei ist nur lokal geprüft, nicht auf GitHub ausgeführt.

## 7. Nächster sinnvoller Schritt

Vor P1 die offenen Gates angehen, die P1 blockieren:
1. **Gate B / ADR-02:** Astronomiebibliothek auswählen und T-03 (Mondposition, ≥ 20 Referenzfälle) umsetzen.
2. **Gate A / ADR-01:** Tauri-2-Spike unter Windows (zwei synchronisierte Fenster, Offline-Start).
3. **Gate D / ADR-04:** Lizenzen von swisstopo- und europäischen DEM-/Kartendaten klären und im Register erfassen.
4. Schaltsekundentabelle mit aktuellem IERS Bulletin C nachführen.
