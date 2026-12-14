# Bericht P1, Etappe 2 (2026-12-14)

Auftrag: «Etappe 2 freigeben» – Europakarte, Höhenmodell, Sonne/Mond, Sucher und Projektspeicherung
in der Oberfläche (P1-Umfang laut Masterprompt §14). Grundlage: [Etappe 1](p1-etappe1-bericht.md).

## 1. Zusammenfassung
Mit Etappe 2 sind alle P1-Punkte des Masterprompts in einer ersten Fassung vorhanden:

| P1-Punkt | Umsetzung |
|---|---|
| Europakarte | MapLibre GL mit OSM-Vektorkacheln (OpenFreeMap), erst nach Zustimmung (K-11) |
| Fotostandort, Zielpunkt | Kartenklick oder Koordinaten; Höhe aus dem Höhenmodell, Kamerahöhe über Grund |
| Sonnen- und Mondposition | `pp-astro` (T-03-geprüft) + Refraktionsnäherung; Azimutlinien auf der Karte, Tabelle mit Verdeckung |
| Einfaches Höhenmodell | Copernicus DEM GLO-30 als GeoTIFF importieren (`pp_geo::read_geotiff`, `DemSet`), Höhenbezug EGM2008 |
| Sichtlinie | Etappe 1 + Zielzone; Profil mit Strahl, Gelände und Abschattungspunkt |
| Bildwinkel | Etappe 1; Sensor, Brennweite, Hoch-/Querformat in der Oberfläche |
| Einfacher virtueller Sucher | `crates/viewfinder` + SVG: Bildfeld, Geländehorizont, Sonne/Mond massstabsgetreu, Ziel, Schwenk/Neigung |
| Lokale Projektspeicherung | Speichern/Öffnen/Löschen aus der Oberfläche; Zod prüft das ganze Projekt vor dem Speichern |

## 2. Anforderungen

| ID | Stand |
|---|---|
| GEO-001 | teilweise: eine Kartenart (Strassen/Topo-Stil), Quellenangabe; weitere Layer/Kartentypen offen |
| GEO-002 | teilweise: Standort per Karte/Koordinaten, ein Standort und ein Ziel pro Projekt (Abnahme verlangt 2 + 3) |
| GEO-003 | teilweise: Distanz, Azimut, Höhenwinkel, Profil; unabhängige geodätische Referenzfälle offen |
| GEO-005 | teilweise: ohne Höhendaten Fehler `E_DEM_NO_DATA` bzw. Hinweis «Horizont unvollständig»; Qualitätsauswahl offen |
| TER-001 | teilweise: DEM-Kacheln offline nutzbar, Quelle sichtbar; Höhenlinien, Schummerung, Versionierung offen |
| TER-002 | umgesetzt (synthetisch + echte Daten geprüft) |
| VIS-001 | teilweise: perspektivisch korrekter 2D-Sucher mit Geländeokklusion; Vergleich mit Referenzlandmarken offen |
| FR-001 | teilweise: Projekt verlustfrei speichern/öffnen; Kartenausschnitt und Sucherschwenk werden nicht gespeichert |
| AST-001 | teilweise: scheinbare Höhe mit Refraktionsnäherung für den Sucher (K-8) |

## 3. Dateien
Neu: `crates/geo/src/{dem_set,geotiff,horizon}.rs`, `crates/geo/tests/copernicus_local.rs`,
`crates/astro/src/refraction.rs`, `crates/viewfinder/`, `apps/desktop/src-tauri/src/dem_store.rs`,
`apps/desktop/src/{MapView,Viewfinder,Profile}.tsx`, `apps/desktop/src/project.ts` (+ Test), dieser Bericht.

Geändert: Höhenbezug `EGM2008` und Warnung `INCOMPLETE_DATA` (Rust, Zod, JSON-Schemas),
`crates/geo/src/{dem,line_of_sight}.rs` (f32-Raster, Kachelränder, Zielzone), Tauri-Commands und CSP,
Oberfläche, ADR-0009/0010, Konflikte K-8/K-10/K-11, Register, Fehlercodes, Hinweise, README, Übergabe.

## 4. Tests (lokal, Windows 11, 2026-12-14)

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets -D warnings` | grün |
| `cargo test --workspace` | grün: 98 Tests (Etappe 1: 83) |
| `npm run check` | grün: Verträge 27/27, Desktop 5/5, Schemas aktuell, Register ok |

Neue Prüfungen:
- **GeoTIFF:** synthetische Dateien (PixelIsPoint/PixelIsArea, Zeilenreihenfolge, NoData, ungültige Datei).
- **Echte Copernicus-Kacheln** (N46 E007/E008, lokal in `data/dem/`, nicht im Repository; Test wird ohne
  Dateien übersprungen): höchster DEM-Wert am Eiger 3953,2 m (amtlich 3967 m; 30-m-Oberflächenmodell
  glättet Gipfel), Kachelgrenze ohne Lücke, Sicht Männlichen → Eiger frei (6,45 km, Azimut 128,2°,
  Höhenwinkel 15,5°), Horizont in dieser Richtung 0,035° über dem Gipfel.
- **Horizont:** Ring-Gelände mit analytischem Höhenwinkel, Refraktionsanhebung.
- **Refraktion (Sæmundsson):** Formelwerte bei 0°, 10°, 45°, 90°.
- **Sucher-Szene:** Ziel in Bildmitte, Mondscheibe massstabsgetreu (≈ 2,6 mm Radius bei 600 mm), Sonne unter dem Horizont verdeckt.
- **Zielzone:** Gelände unmittelbar vor dem Ziel zählt nicht als Abschattung.
- **Projekt ↔ Oberfläche:** Roundtrip, leeres Projekt, Zod lehnt ungültige Kamera ab, Zeitanzeige inkl. Sommerzeit.

Ein Fehler wurde durch den Test mit echten Daten gefunden: Ein Gipfelziel war «sich selbst im Weg»,
weil das Raster neben dem Zielpunkt höher liegt. Gelöst mit der Zielzone (Standard zwei Rasterweiten).
Zwei Sollwerte meiner neuen Tests waren zuerst falsch (Refraktionswerte aus dem Gedächtnis, Rundung am
Rasterrand); korrigiert wurden die Tests bzw. die Randtoleranz, die Sollwerte stammen aus unabhängiger Rechnung.

### Desktop-App
- Gebaut mit `tauri build --debug --no-bundle` (Oberfläche eingebettet) und gestartet: Oberfläche lädt,
  zwei importierte Kacheln werden beim Start geladen, die Karte zeigt nach Zustimmung Europa mit Kacheln
  von OpenFreeMap (CSP erlaubt nur diesen Host).
- **Nicht von mir geprüft:** Eingaben in der Oberfläche (Standort/Ziel setzen, Sucher, Sichtlinie,
  Speichern/Öffnen). Der Mauszeiger der Bildschirmsteuerung blieb nicht an der
  Zielposition, Tastatureingaben landeten im falschen Feld. Ein manueller Durchgang steht aus.

### Nachtrag nach dem ersten Handtest (2026-12-14)
- **Karte weiss (behoben):** MapLibre 6 lädt seinen Web-Worker aus `maplibre-gl-worker.mjs`; Vite lieferte
  die Datei nicht mit. Ohne Worker blieben Vektorkacheln, Marker und Linien leer, nur die Schummerung erschien.
  Behoben mit `setWorkerUrl` (Datei als Asset) und `worker-src 'self'` in der CSP; in der App geprüft.
- **Mond-Termine:** Die App sucht noch keine Termine (P2, Terminsuche). Für den Test Männlichen → Eiger
  (Azimut 128,2°, Höhe 15,5°) wurden die nächsten Termine einmalig mit `pp-astro` berechnet (siehe Abschlussmeldung).

## 5. Bekannte Einschränkungen
1. **Lizenzen offen:** Copernicus DEM, OSM/OpenFreeMap – Status `open`; nichts davon wird ausgeliefert.
2. **Höhenbezug:** EGM2008-Höhen werden ohne Geoidmodell als ellipsoidisch gerechnet; Fehler in Richtung
   und Sichtlinie gering, aber nicht quantifiziert.
3. **Oberflächenmodell:** Copernicus ist ein DSM (inkl. Wald, Gebäude); Gipfel werden um Meter bis Dekameter geglättet.
4. **Refraktion:** terrestrisch k = 0,13, astronomisch Standardatmosphäre; in Horizontnähe Abweichungen
   von mehreren Bogenminuten möglich (TER-005 folgt in P2).
5. **Kachelränder:** Lücken bis eine Rasterzelle werden über den nächsten Kachelrand geschlossen (keine Interpolation über die Grenze).
6. **Leistung:** Szene im Debug-Build einige Sekunden; Release deutlich schneller (nicht gemessen).
7. **Karte** nur online; keine Offline-Kartenpakete (P2).
8. **Projekt:** ein Standort, ein Ziel, eine Variante in der Oberfläche; Kartenausschnitt/Sucherschwenk nicht gespeichert.
9. **CI:** ersetzt durch die lokale Prüfung `npm run verify` (ADR-0012).

## 6. Nächster sinnvoller Schritt
1. Manueller Abnahmedurchgang «Mond hinter Eiger» in der App und Rückmeldung.
2. Lizenzen Copernicus/OSM/OpenFreeMap bestätigen (Gate D).
3. Repository auf GitHub pushen, damit die CI erstmals läuft.
4. Danach P2 (Geländehorizont, Terminsuche, Offline-Pakete) oder Ausbau von P1 nach Abnahme
   (mehrere Standorte/Ziele, Kartenlayer, Geoidmodell).
