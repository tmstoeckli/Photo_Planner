# Bericht P1, Etappe 1 (2026-12-14)

Auftrag: «Starte P1». Entscheide des Auftraggebers vom 2026-12-14: Tauri 2 (Gate A), 2D-Sucher in P1
(Gate C), OSM-Karte und Copernicus DEM (Gate D), Vorgehen in Etappen mit Bericht.

## 1. Zusammenfassung
Etappe 1 liefert die Grundlagen, die Karte und Sucher in Etappe 2 brauchen:
- **Bildwinkel** und Projektion ins Bildfeld (`crates/photo`).
- **Sichtlinie** über einem Höhenmodell mit Erdkrümmung und Refraktion (`crates/geo`).
- **Lokale Projektspeicherung** in SQLite (`crates/storage`).
- **Tauri-2-Spike** unter Windows (`apps/desktop`): Fenster, Aufruf des Rust-Kerns, Speichern und Auflisten von Projekten.
- Entscheide festgehalten in ADR-0008 bis ADR-0011.

## 2. Anforderungen

| ID | Umfang in Etappe 1 | Status |
|---|---|---|
| VIS-001 | Bildwinkel (Lochkamera), Crop, Hoch-/Querformat, Projektion mit Azimut/Elevation/Roll, Objektgrösse auf dem Sensor | teilweise – Sucher-Darstellung und Geländeokklusion folgen (Etappe 2) |
| TER-002 | Sichtlinie: Kamerahöhe, DEM-Abtastung, Erdkrümmung, Refraktionskoeffizient, Profil, erste Abschattung, Höhenwinkel, freie Abschnitte | umgesetzt (auf synthetischem Gelände geprüft) |
| TER-001 | Port `ElevationModel`, Rastermodell mit bilinearer Interpolation und NoData | teilweise – echte DEM-Kacheln, Offline-Pakete, Darstellung folgen |
| GEO-005 | Kein erfundenes Gelände: fehlende Höhendaten → Fehler `E_DEM_NO_DATA` | teilweise – Anzeige in der Oberfläche folgt |
| FR-001 | Speichern, Schliessen, erneut Öffnen byte-genau (SQLite, Migrationen) | teilweise – Wiederherstellen der Ansichten folgt mit der Oberfläche |
| GEO-003 | Azimut, Höhenwinkel, Schrägdistanz zwischen zwei Punkten (als Teil der Sichtlinie) | teilweise |

## 3. Erstellte und geänderte Dateien
Neu:
- `crates/photo/` – `camera.rs` (Vertrag `CameraRig`, Bildwinkel), `projection.rs`, Test `reference_gc06_fov.rs`
- `crates/geo/` – `dem.rs`, `line_of_sight.rs`, Test `reference_04_line_of_sight.rs`
- `crates/storage/` – `lib.rs`, Test `project_store.rs`
- `apps/desktop/` – React/Vite-Oberfläche (`src/`), Tauri-Shell (`src-tauri/`), App-Symbol
- `docs/adr/0008` bis `0011`, dieser Bericht

Geändert: `Cargo.toml`, `package.json` (Workspaces), `crates/core/src/error.rs` (Fehler `E_DEM_NO_DATA`),
`.github/workflows/ci.yml` (Tauri-Abhängigkeiten unter Linux, Oberfläche vor dem Rust-Build bauen), `.gitignore`,
`docs/adr/README.md`, `docs/fehlercodes.md`, `docs/konflikte.md` (K-3, K-4, neu K-9),
`docs/register/data-sources.json`, `THIRD_PARTY_NOTICES.md`, `README.md`, `HANDOVER.md`.

## 4. Tests (lokal, Windows 11, 2026-12-14)

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets -D warnings` | grün (inkl. Tauri-Crate) |
| `cargo test --workspace` | grün: 83/83 (bisher 59, neu 24) |
| `npm run check` | grün: Verträge 27/27, Desktop 1/1, Schemas aktuell, Register ok |
| Desktop-App starten | siehe Abschnitt 4.2 |

Referenzfälle:
- **Fall 6 / GC-06** Vollformat 600 mm: 3,436716° × 2,291526° (diagonal 4,129868°), Abweichung < 10⁻⁶°
  gegen unabhängig berechnete Sollwerte; gerundet «3,44° × 2,29°» wie im Konzept.
- **Fall 4** Sichtlinie durch künstliches Gelände: Erdkrümmung (Grenzabstand ≈ 10,1 km bei 2 m Höhe,
  mit k = 0,13 ≈ 10,8 km), Wand blockiert/frei, zwei Wände → drei freie Abschnitte, Höhenwinkel,
  fehlende Daten → `E_DEM_NO_DATA`, gemischte Höhenbezüge → Fehler, Grat im Rastermodell.

Zwei Sollwerte in den neuen Tests waren zuerst falsch (ein von Hand übertragener Bildwinkel und die
Annahme, die kleinste Freiheit liege an der Wand statt direkt vor der Kamera). Korrigiert wurden die
Tests, nicht der Code; die Sollwerte stammen jetzt aus einer unabhängigen Rechnung.

### 4.1 Rust-Tests
Neu: `pp-photo` 10 (5 Unit, 5 Referenz GC-06), `pp-geo` 10 (3 Unit, 7 Referenzfall 4),
`pp-storage` 4 (Speichern/Schliessen/Öffnen byte-genau, Ändern/Liste/Löschen, ungültige Dokumente,
neuere Datenbank wird abgelehnt). Bestehende 59 Tests unverändert grün.

### 4.2 Desktop-Spike
- `cargo build -p photoplanner-desktop` (Windows, MSVC) erfolgreich; Oberfläche mit Vite gebaut und eingebettet
  (kein Netzwerkzugriff beim Start, CSP nur `self`).
- Gestartet: Fenster «PhotoPlanner Pro» erscheint, WebView2 läuft, die SQLite-Datenbank wird im
  App-Datenordner (`%APPDATA%\ch.photoplanner.pro\projekte.sqlite`) angelegt und migriert.
- **Korrektur (Etappe 2):** Mit `cargo build` gebaut lädt die App die Oberfläche vom Entwicklungsserver
  (`localhost:1420`); ohne laufenden Server blieb das Fenster in Etappe 1 leer. Richtig ist
  `npm run tauri -w @photoplanner/desktop -- build --debug --no-bundle` (Oberfläche eingebettet) oder `-- dev`.
- **Nicht automatisiert geprüft:** Klicks in der Oberfläche (Bildwinkel berechnen, Testprojekt speichern).
  Das Werkzeug zur Bildschirmsteuerung konnte die nicht installierte App nicht freigeben. Ein manueller Test steht aus.
- Kein Installationspaket (NSIS) gebaut.

## 5. Bekannte Einschränkungen
1. **Höhenbezug:** Die Sichtlinie behandelt orthometrische Höhen ohne Geoidmodell wie ellipsoidische
   (Warnung `HEIGHT_NOT_TRANSFORMED`). Copernicus DEM nutzt EGM2008; dieser Bezug fehlt noch im Vertrag
   `VerticalReference` und wird mit der DEM-Integration ergänzt.
2. **Sichtlinie:** Hindernisse schmaler als der Abtastabstand (Standard: halbe Rasterweite) können fehlen.
   Unsicherheit ist als «unbekannt» ausgewiesen, bis echte DEM-Daten geprüft sind.
3. **Refraktion:** konstanter Koeffizient (Standard 0,13); keine Atmosphärenprofile (TER-005, P2).
4. **Bildwinkel:** Nennbrennweite, keine Verzeichnung oder Fokus-Breathing. `APS_C` = Faktor 1,5 (K-9).
5. **Speicherung:** Der Kern prüft nur die Hülle des Projekts; die vollständige Prüfung macht Zod in der Oberfläche.
6. **Desktop:** nur ein Fenster, nur Windows getestet. Zwei synchronisierte Fenster und Mobile sind offen.
7. **CI:** Die Workflow-Datei ist ergänzt, aber weiterhin nie auf GitHub gelaufen (Linux-Schritte ungetestet).
8. **Geodaten-Lizenzen** (OSM, Copernicus, swisstopo): Status `open`, Prüfung durch den Auftraggeber.

## 6. Nächster Schritt (Etappe 2, nach Freigabe)
Europakarte (MapLibre, OSM-Vektorkacheln) mit Fotostandort und Zielpunkt, Copernicus-DEM-Kacheln
hinter `ElevationModel`, Sonne/Mond aus `pp-astro` in der Oberfläche, 2D-Sucher mit Horizontprofil
und Projektspeicherung aus der Oberfläche heraus.
