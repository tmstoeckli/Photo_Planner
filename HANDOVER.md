# Übergabe – PhotoPlanner Pro

Stand: 2026-12-15 · Branch `main`

## Wo das Projekt steht
- **P0 (technische Grundlagen): abgeschlossen.** Rust-Kern (`crates/core`) mit Einheiten,
  Zeitbasis (UTC, Sommerzeit, TAI/TT/TDB), Koordinaten (WGS84, ECEF/ENU, LV95) und Provenienz;
  versionierte Datenverträge (`packages/contracts`, Zod → JSON Schema); Prüfskripte; ADR- und Lizenzregister.
- **Gate B Astronomie (Konzept ADR-02): abgeschlossen.** ADR-0007 wählt `sofars` (IAU SOFA).
  `crates/astro` berechnet Sonne/Mond topozentrisch. T-03 gegen JPL Horizons DE441
  (103 Fälle): Mond max. 4,2″, Sonne max. 0,05″.
- **P1 gestartet (Auftrag 2026-12-14), Etappe 1 umgesetzt:** Bildwinkel (`crates/photo`), Sichtlinie
  (`crates/geo`), SQLite-Projektspeicher (`crates/storage`), Tauri-2-Spike (`apps/desktop`).
  Entscheide: ADR-0008 (Tauri 2), ADR-0009 (2D-Sucher), ADR-0010 (OSM + Copernicus DEM), ADR-0011 (SQLite).
  Bericht: [docs/p1-etappe1-bericht.md](docs/p1-etappe1-bericht.md).
- **P1 Etappe 2 umgesetzt (Freigabe 2026-12-14):** Europakarte (MapLibre/OpenFreeMap, nur nach Zustimmung),
  Copernicus-DEM-Import (GeoTIFF, EGM2008), Geländehorizont, Refraktionsnäherung, Sucher-Szene
  (`crates/viewfinder`), Oberfläche mit Sucher, Sichtlinienprofil und Projekten.
  Bericht: [docs/p1-etappe2-bericht.md](docs/p1-etappe2-bericht.md). **Manueller Abnahmedurchgang ausstehend.**
- **P1 Etappe 3 umgesetzt (Auftrag «P1 abschliessen», 2026-12-14):** Geodäten-Messung mit Referenz T-04
  (GeographicLib), Sucher-Landmarken T-05 und Copernicus-Gipfeltest, mehrere Standorte/Ziele mit Vergleich,
  Ansichtszustand im Projekt (Vertrag additiv, K-12), schaltbare Ebenen mit Legende, DEM-Quelle/Rasterweite,
  Datengrenze. Bericht: [docs/p1-etappe3-bericht.md](docs/p1-etappe3-bericht.md). Handtest bestanden, Commit `b25bf7c`;
  AST-001 (Auf-/Untergang, Scheibenkontakte) offen.
- **P1 Etappe 4 umgesetzt (AST-001, 2026-12-14):** Auf-/Untergang, Kulmination, Scheibenkontakte am
  Geländehorizont, Mondphase/Beleuchtung, Perigäum/Apogäum, Bahnen im Sucher; Referenz T-06 gegen JPL Horizons.
  Bericht: [docs/p1-etappe4-bericht.md](docs/p1-etappe4-bericht.md). Commit vom Auftraggeber freigegeben (2026-12-14); Ergebnis des Handtests nicht gemeldet.
- **P1 Etappe 5 umgesetzt (AST-002, 2026-12-14):** Dämmerung (bürgerlich/nautisch/astronomisch), blaue und goldene
  Stunde, eigene Sonnenhöhen, Höchststand, interaktive Zeitleiste (1 s bis 1 Jahr, Vor-/Rücklauf); Referenz T-06b gegen
  JPL Horizons, Abnahmetest Zeitleiste = Sucher. Bericht: [docs/p1-etappe5-bericht.md](docs/p1-etappe5-bericht.md).
  Handtest vom Auftraggeber bestanden (2026-12-15), Commit freigegeben.
- **P1 abgeschlossen und abgenommen (2026-12-15):** Abnahmematrix aller P1-Anforderungen, Ergebnisdetails (FR-003),
  Toleranzmatrix mit Referenzhardware. Bericht: [docs/p1-abschlussbericht.md](docs/p1-abschlussbericht.md).
  Auftraggeber: Handtest Mond hinter Eiger i. O., Abweichungen → P2-Backlog, K-13 belassen.
  Lizenzen OSM/OpenFreeMap/Copernicus/GeographicLib bestätigt (Gate D), Toleranzmatrix freigegeben (ADR-05).
- **P2 begonnen (Auftrag 2026-12-15).** Übersicht, Backlog, Etappenplan und Entscheide: [docs/p2-uebersicht.md](docs/p2-uebersicht.md)
  (Geoid-Download, Geocoding und weitere Kartenanbieter: «später entscheiden»).
- **P2 Etappe 1 umgesetzt (Gelände und Refraktion):** TER-003 360°-Horizontmaske mit Referenzgipfel- und Kontakttests,
  TER-005 wählbares Refraktionsmodell (geometrisch/Standard/eigene Werte) mit Unsicherheitsband ([ADR-0013](docs/adr/0013-refraktionsmodell.md),
  Bandbreite freigegeben), eigene Sonnenhöhen und Refraktion im Projekt (`Scenario`, additiv).
  Bericht: [docs/p2-etappe1-bericht.md](docs/p2-etappe1-bericht.md). Handtest bestanden (2026-12-15), committet.
- **P2 Etappe 2 umgesetzt (Kamera- und Objektivprofile, CAM-001):** Profile für Kamera/Objektiv/Konverter, lokale Bibliothek
  (Datenbank v2), Kopie im Projekt, Import/Export (JSON), Fokus-Breathing und Bildformat im Bildwinkel, 10 mitgelieferte
  Profile (Sony-Werte ungeprüft, Register `open`) – [ADR-0014](docs/adr/0014-kamera-objektivprofile.md),
  Bericht: [docs/p2-etappe2-bericht.md](docs/p2-etappe2-bericht.md). Handtest bestanden (2026-12-15), committet. Offen: Sony-Werte prüfen/freigeben.
- **P2 Etappe 3 umgesetzt (Rückwärtssuche UC-01, SRCH-001/002/003):** neuer Crate `pp-search` (Termin- und Standortsuche,
  grob-zu-fein, Ausweis aller Verwerfungen, transparenter Score), Vertrag `SearchQuery` v1 (`SearchJob.query`),
  Tauri-Befehle `search`/`search_progress`/`search_cancel`, Panel «Rückwärtssuche» mit Suchgebiet auf der Karte.
  Bericht: [docs/p2-etappe3-bericht.md](docs/p2-etappe3-bericht.md), Methode [ADR-0015](docs/adr/0015-rueckwaertssuche.md)
  (akzeptiert). Handtest bestanden (2026-12-15), committet und gepusht. Sony-Werte werden später mit weiteren Daten
  geprüft.
- **P2 Etappe 4 umgesetzt (Offline-Pakete und Karten, OFF-001/002, Backlog GEO-001/TER-001):** neuer Crate `pp-offline`
  (Paketspeicher mit atomarer Übernahme, Protomaps-Auszug per Range-Anfragen, Copernicus-Download über AWS, Schummerung
  und Höhenlinien aus dem DEM), Protokoll `pptiles`, Panel «Offline-Pakete», Grundkarte online/offline,
  `DataPackage` additiv erweitert. Testpakete in `data/offline-test/` (git-ignoriert, neu laden mit
  `cargo run -p pp-offline --example offline_testdata -- run`). Bericht: [docs/p2-etappe4-bericht.md](docs/p2-etappe4-bericht.md),
  [ADR-0016](docs/adr/0016-offline-pakete.md) (akzeptiert). Handtest bestanden (2026-12-15), committet und gepusht.
  Offen: Lizenzentscheid `protomaps-basemap`/`protomaps-fonts` (Register **open**, nicht ausgeliefert). **Nächste Etappe nur auf Auftrag**
  (Vorschlag: Etappe 5 Oberfläche, braucht Geocoding-Entscheid).
- **P2 Etappe 5 umgesetzt (Ortssuche offline, Nachtmodus, Layouts; GEO-002, UX-001/002):** neuer Crate `pp-places`
  (Namensindex aus den Grundkarten-Paketen, Koordinatenparser WGS84/Grad-Minuten-Sekunden/LV95/LV03), Befehl
  `place_search`, Suchfeld unter «Standorte und Ziele»; Ansicht System/Hell/Dunkel/Rotlicht (SVG-Farbfilter am
  Wurzelelement), eigener Bestätigungsdialog statt `window.confirm`, einklappbare Seitenleiste und Abschnitte
  (`localStorage`), einspaltig unter 760 px. Bericht: [docs/p2-etappe5-bericht.md](docs/p2-etappe5-bericht.md),
  [ADR-0017](docs/adr/0017-ortssuche-offline-und-ansicht.md) (vorgeschlagen, Freigabe offen). Handtest bestanden (2026-12-15), committet. GPS später.

## Arbeitsweise
Entwickelt wird **nur auf diesem Rechner** (ADR-0012). Massgebend ist `main` im lokalen Repository;
keine Pull Requests, keine GitHub-CI. Vor jedem Commit `npm run verify` (alle Prüfungen am Stück).
GitHub (`origin`) dient nur als Sicherungskopie (`git push origin main`). P1 Etappe 1+2 liegen auf `main`
(Commit `2d6dbda`); PR #1 wurde ohne Merge geschlossen.

## Prüfstand (zuletzt lokal ausgeführt 2026-12-15)
`npm run verify`: Format, Clippy, `cargo test` (188/188), `npm run check`
(Vitest 60/60 + 45/45, Schema-Drift, Lizenzregister), `npm audit` – alles grün. P2 Etappe 1 vom Auftraggeber von Hand geprüft;
Etappen 2 bis 5 ebenfalls (App `target/p2/debug/photoplanner-desktop.exe`). Copernicus-Testkacheln liegen lokal in `data/dem/` (git-ignoriert).

## Offene Punkte
1. **Gate A:** Windows-Spike erledigt (ADR-0008); zwei synchronisierte Fenster und Mobile offen.
2. **Gate D:** Lizenzen OSM/OpenFreeMap/Copernicus am 2026-12-15 bestätigt; swisstopo vor Integration zu prüfen (Status `open`).
3. **Schaltsekundentabelle** nur bis 2026-06-28 bestätigt → aktuelles IERS Bulletin C nachtragen.
4. Refraktion (TER-005) und eigene Sonnenhöhen im Projekt: P2 Etappe 1 umgesetzt. Geoidgitter: Entscheid «später» (mit Etappe 4).
5. LV95 gegen amtliche Kontrollpunkte (mm-Niveau) prüfen; bisher nur gegen Näherungsformeln (≈ 1 m).
6. `npm run verify`: Secret-Scanning und Rust-Abhängigkeitsprüfung (`cargo audit`) fehlen noch.
7. Datensicherung: FreeFileSync-Job nach `F:\Backup\PhotoPlanner` eingerichtet und am 2026-12-14 erfolgreich gelaufen
   (siehe README, Abschnitt Datensicherung). Startet bisher nur von Hand; kein Zeitplan.
8. **P2-Backlog aus dem P1-Abschluss:** Topo-/Satelliten-/Reliefkarte, Orts-/Gipfelsuche, GPS, Favoriten, Höhenlinien/Schummerung,
   wählbare Refraktion, swisstopo-Daten, eigene Sonnenhöhen im Projekt, Geoidmodell (Liste im Abschlussbericht).

## Einstieg
- Überblick: [README.md](README.md) · Entscheidungen: [docs/adr](docs/adr/README.md)
- Berichte: [docs/p0-bericht.md](docs/p0-bericht.md), [docs/bericht-adr02-t03.md](docs/bericht-adr02-t03.md)
- Konflikte zwischen den Anforderungsdokumenten: [docs/konflikte.md](docs/konflikte.md)
- Voraussetzungen: rustup (Version aus `rust-toolchain.toml`), MSVC Build Tools, Node ≥ 22, WebView2.
  Vor dem Rust-Build einmal `npm run build -w @photoplanner/desktop` (Tauri bettet `dist/` ein).
