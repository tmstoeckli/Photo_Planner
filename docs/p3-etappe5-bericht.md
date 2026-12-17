# P3 Etappe 5 – Bericht (Gebäude und Bewuchs, TER-004)

Auftrag: «Starte P3 Etappe 5» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md).
Methode: [ADR-0022](adr/0022-gebaeude-vegetation.md) (akzeptiert, Freigabe 2026-12-17).

Entscheide des Auftraggebers vom 2026-12-17:

- **Download freigegeben («Nur Ausschnitt»):** ETH Global Canopy Height 2020 v1, Kachel N45E006 (407 025 206 Byte,
  Stand 2022-01-20) auf libdrive.ethz.ch. Per Range-Anfragen wurde nur das Gebiet 46,55–46,85° N, 7,70–8,00° O
  gelesen (5 505 024 Byte geladen) und als `data/canopy/canopy-interlaken.bin` abgelegt (git-ignoriert,
  12 960 056 Byte, 3600 × 3600 Zellen). Lizenz CC BY 4.0 mit Zitierpflicht.
- **Gebäude aus der Grundkarte** (OSM über Protomaps, Zoom 14); keine swisstopo-Oberfläche.
- **Vegetation als Paket per Download** (Download-Manager mit Prognose und Bestätigung).
- **Reichweite:** Gebäude 2 km, Bewuchs 1 km.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| TER-004 | Getrennte Ebenen Gebäude und Bewuchs | `pp-geo::obstacles`: Kante je Azimut und Sichtlinienprüfung, je Ebene getrennt; Schalter je Ebene | `building_edge_matches_exact_ellipsoid_geometry` (gegen ECEF→ENU: Höhenwinkel und Azimut < 0,001°, Distanz < 0,5 m), `vegetation_edge_and_coverage` |
| TER-004 | Nur wenn geeignete Daten vorhanden | Gebäude aus installierten Grundkarten (Zoom ≥ 14), Bewuchs aus Paketen `eth.canopy.*` | `obstacles_local` (Echtdaten Interlaken), `canopy_package` (Prognose, Auszug über die Kachelgrenze 9° O, Prüfsumme, «installiert») |
| TER-004 | Unbekannte Abdeckung ausdrücklich anzeigen | Abdeckung je Ebene «keine Daten / teilweise erfasst / erfasst» mit Anteil und Hinweis; Lücken der ETH-Daten (255) zählen als unbekannt | `vegetation_edge_and_coverage` (halbes Raster: 0,5 ± 0,03, «teilweise») |
| TER-004 | Ohne Ebene keine Behauptung freier Sicht | Aussage nie «garantiert frei»; fehlt oder lückt eine Ebene: «… Freie Sicht nicht garantiert.» | `building_edge_…` (ohne Bewuchs «nicht garantiert»), `vegetation_edge_…` (beide vollständig: «soweit die Daten reichen», nie «garantiert»), `line_of_sight_through_wall_and_forest` |
| TER-004 | Sichtlinie und Sucher | Sichtlinie: erster Treffer je Ebene mit Höhe über der Linie; Sucher: Silhouetten, Sonne/Mond verdeckt durch Gebäude/Bewuchs | `line_of_sight_…` (Mauer 302 m ± 2 m, Höhe über der Linie < 0,05 m), `near_vegetation_is_marked_uncertain`, `obstacles_in_viewfinder` (Sonne hinter Gebäude, Kante < 0,01°) |

## Festlegungen in der Rechnung

- Gebäude ohne Höhenangabe: **10 m**, gekennzeichnet «geschätzt». In Interlaken betrifft das 1 849 von 1 961 Gebäuden.
- Bewuchs zählt ab **10 m**. Die ETH-Daten zeigen auf der offenen Höhematte flächig 5–8 m; Baumreihen am Rand
  11–22 m. Mit 5 m galt jede Wiese als bewachsen. Hecken und junge Bäume unter 10 m fehlen dadurch.
- Bewuchs näher als **15 m** bleibt aus (Standort im 10-m-Raster nicht auflösbar), näher als **50 m** heisst
  «Lage unsicher».
- Die Sichtlinie zählt Hindernisse in den letzten 15 m vor dem Ziel nicht.

## Oberfläche

- **Unter dem Sucher:** Zeile «Hindernisse» mit Schaltern «Gebäude (OSM, 2 km)» und «Bewuchs (ETH 2020, 1 km)»
  (gespeichert, Vorgabe ein), Abdeckung je Ebene und die Aussage; darunter die Hinweise der Ebenen.
- **Sucher:** Silhouetten vor dem Gelände, grau (Gebäude) und grün (Bewuchs).
- **Tabelle Sonne/Mond:** neue Spalte «Hindernis» (Kante in Richtung des Körpers mit Entfernung); «Sicht» nennt den
  Verursacher, z. B. «verdeckt (Gebäude)».
- **360°-Horizont:** Silhouetten grau/grün über dem Gelände; beim Überfahren «Gebäude 8,8° (163 m, 20 m hoch)» und
  «Bewuchs …», mit «geschätzt» bzw. «Lage unsicher».
- **Sichtlinie:** Zeile «Gebäude/Bewuchs: …» mit Treffer oder Aussage.
- **Offline-Pakete:** Option «Vegetationshöhe (ETH Global Canopy Height 2020, 10 m; Gebiet höchstens 0,5° × 0,5°)».

## Geänderte und neue Dateien

- Neu: `crates/geo/src/obstacles.rs`, `crates/geo/tests/obstacles_reference.rs`, `crates/offline/src/canopy.rs`,
  `crates/offline/examples/canopy_extract.rs`, `crates/offline/tests/canopy_package.rs`, `crates/places/src/buildings.rs`,
  `crates/places/tests/obstacles_local.rs`, `crates/viewfinder/src/obstacles.rs`,
  `crates/viewfinder/tests/obstacles_in_viewfinder.rs`, `apps/desktop/src-tauri/src/obstacles.rs`,
  `apps/desktop/src/ObstaclePanel.tsx`, `apps/desktop/src/obstacles.ts`, `apps/desktop/src/obstacles.test.ts`,
  `tests/contracts/valid/data-package.canopy.json`, `docs/adr/0022-gebaeude-vegetation.md`, dieser Bericht.
- Geändert: `pp-geo` (`geotiff.rs`: UInt8-Raster, `window_bytes`; `lib.rs`), `pp-offline` (`fetch.rs`: `RangeReader`;
  `jobs.rs`: Option `canopy`; `lib.rs`), `pp-places` (`mvt.rs`: Polygone; `lib.rs`; `Cargo.toml`: `pp-geo`),
  `pp-viewfinder` (`lib.rs`: `Scene.obstacles`), Tauri (`main.rs`, `offline.rs`), Oberfläche (`App.tsx`,
  `Viewfinder.tsx`, `HorizonPanorama.tsx`, `OfflinePanel.tsx`, `api.ts`, `offline.ts`, `style.css`), Register,
  THIRD_PARTY_NOTICES, HANDOVER, P3-Übersicht, ADR-Verzeichnis.
- Keine neue Bibliothek. Vertrag: Schema unverändert, neue Fixture für das Bewuchspaket.

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün. Rust 258 von 258 Tests (vorher 244), Verträge 78 von 78 (neue Fixture),
  Oberfläche 68 von 68 (vorher 64), Clippy und npm audit ohne Befund.
- App gebaut: `target\p2\debug\photoplanner-desktop.exe` (17.12. 12:46).
- Echtdaten Interlaken (Höhematte): 1 961 Gebäude, 28 527 Bewuchszellen, Rechenzeit rund 20 ms (Release-Build).

## Handtest

Voraussetzungen: Höhenkacheln N46E007 und Grundkarte Interlaken (Zoom 14) installiert wie bisher. Standort
**Höhematte Interlaken 46,6855° N, 7,8590° O**, Kamerahöhe **1,6 m**, Refraktion Standard. Werte mit Dezimalpunkt
stehen wie in der App; Abweichungen von ±0,1° sind beim Überfahren je nach Mausposition normal.

1. **Ohne Bewuchspaket:** Standort setzen. Unter dem Sucher: «Hindernisse · Gebäude: erfasst · Bewuchs: keine Daten»,
   Aussage «Bewuchs: keine Daten. Freie Sicht nicht garantiert.» Hinweis «1961 Gebäude im Umkreis von 2 km, davon
   1849 mit angenommener Höhe (10 m).» und der Hinweis, die Vegetationshöhe unter «Offline-Pakete» zu laden.
2. **Beide Ebenen aus:** Schalter «Gebäude» und «Bewuchs» aus → Aussage «Gebäude und Bewuchs: keine Daten. Freie Sicht
   nicht garantiert – nur das Gelände ist geprüft.»; keine Silhouetten. Schalter wieder ein; sie bleiben nach einem
   Neustart so, wie sie zuletzt standen.
3. **Gebiet zu gross:** Offline-Pakete, Süd **46**, Nord **47**, West **7.5**, Ost **8**, nur «Vegetationshöhe»
   ankreuzen, «Prognose abrufen» → Meldung
   «Vegetationshöhe: Gebiet höchstens 0,5° × 0,5° (10-m-Raster). Bitte ein kleineres Gebiet wählen.»
4. **Bewuchspaket laden:** Gebiet Süd **46.55**, Nord **46.85**, West **7.70**, Ost **8.00**, Name «Interlaken», nur
   «Vegetationshöhe» ankreuzen. Die Hostliste nennt «libdrive.ethz.ch». Prognose: ein Eintrag «Vegetationshöhe
   46,55–46,85° N, 7,70–8,00° O (ETH 2020, 10 m)», Download rund **5,7 MB**, auf der Platte rund **13,0 MB**.
   Herunterladen bestätigen; geladen werden rund 5,5 MB. Danach ist das Paket in der Liste, «Prüfen» ergibt ok.
   Eine zweite Prognose für dasselbe Gebiet meldet «installiert».
5. **Mit beiden Ebenen:** zurück zur Höhematte. Erwartet: «Gebäude: erfasst · Bewuchs: teilweise erfasst», Aussage
   «Bewuchs nur teilweise erfasst. Freie Sicht nicht garantiert.» Hinweis «37 % der Zellen im Umkreis ohne Wert
   (in den ETH-Daten u. a. Seen und Ortskerne) oder ausserhalb des Pakets. 28527 Rasterzellen mit Bewuchs ab 10 m im
   Umkreis von 1 km, davon 0 näher als 50 m (Lage unsicher); …».
6. **360°-Horizont, Überfahren:** grau Gebäude, grün Bewuchs. Sollwerte:
   - Azimut **315°**: «Gebäude 8.8° (163 m, 20 m hoch)», «Bewuchs 20.5° (973 m, 29 m hoch)».
   - Azimut **200°**: «Gebäude 10.3° (156 m, 20 m hoch)», «Bewuchs 5.8° (193 m, 11 m hoch)».
   - Azimut **180°**: «Gebäude 5.1° (162 m, 10 m hoch, geschätzt)», «Bewuchs 10.2° (977 m, 29 m hoch)».
   - Azimut **90°**: «Gebäude 2.7° (289 m, 10 m hoch, geschätzt)», «Bewuchs: keine Kante».
7. **Sucher:** Blick nach Süden (180°), 24 mm. Graue Gebäudesilhouette und grüne Bewuchssilhouette stehen vor dem
   Gelände; Maus darüber zeigt «Gebäude» bzw. «Bewuchs».
8. **Sichtlinie frei, aber nicht garantiert:** Ziel **Jungfrau 46,5367° N, 7,9625° O**. Die Sichtlinie meldet für das
   Gelände wie bisher; darunter «Gebäude/Bewuchs: Bewuchs nur teilweise erfasst. Freie Sicht nicht garantiert.»
9. **Sichtlinie verdeckt:** Ziel **46,6885° N, 7,8590° O** (330 m nördlich, hinter dem Höheweg) →
   «Gebäude/Bewuchs: Verdeckt durch Gebäude in 178 m Entfernung (9 m über der Sichtlinie, Höhe geschätzt) und
   Bewuchs in 93 m Entfernung (7 m über der Sichtlinie).»
10. **Unsicherer naher Bewuchs:** Standort **46,6862° N, 7,8570° O**, Ziel Jungfrau → «Verdeckt durch Bewuchs in 37 m
    Entfernung (2 m über der Sichtlinie, Lage unsicher).»
11. **Beide Ebenen vollständig:** Standort **Harder Kulm 46,6973° N, 7,8516° O**. Erwartet: «Gebäude: erfasst ·
    Bewuchs: erfasst», Aussage «Gebäude und Bewuchs sind im Umkreis erfasst. Die Sicht ist frei, soweit die Daten
    reichen (OSM-Gebäude können fehlen, Vegetationsstand 2020).» Der Wald um den Standort steht im 360°-Horizont
    hoch (bis rund 55°, «Lage unsicher»).
12. **Sonne und Mond:** in der Tabelle unter dem Sucher zeigt die Spalte «Hindernis» die Kante in Richtung des
    Körpers (gleich wie im 360°-Horizont bei dessen Azimut). Steht der Körper unter dieser Kante, aber über dem
    Gelände, heisst die Sicht «verdeckt (Gebäude)» bzw. «verdeckt (Bewuchs)».
13. **Ausserhalb des Pakets:** Standort **46,90° N, 7,80° O** (nördlich des Pakets, falls dort Höhendaten und Grundkarte
    vorhanden) → «Bewuchs: keine Daten».
14. **Herkunft:** «Details» des Sucherergebnisses nennt die Quellen `eth-canopy-height` und `openstreetmap`.

## Bekannte Einschränkungen

- OSM-Höhen fehlen meist; 10 m ist für Hotels und Kirchen zu tief, die Kante dort zu niedrig.
- ETH-Daten: Stand 2020, Fehler von einigen Metern, Lücken (Seen, Ortskerne). Bewuchs unter 10 m fehlt.
- Copernicus ist ein Oberflächenmodell: Wald und grosse Gebäude können schon im Gelände stecken; die Aussage geht
  dann eher zu «verdeckt».
- Die Rechnung nimmt die Gebäudehöhe über dem Gelände am Schwerpunkt; an steilen Hängen ungenau.

## Offene Punkte für den Auftraggeber

1. **Handtest** gemäss obiger Liste: bestanden (2026-12-17).
2. **ADR-0022** freigeben (Ebenen, angenommene Gebäudehöhe 10 m, Bewuchs ab 10 m, Abdeckung, Aussagen): freigegeben (2026-12-17).
3. **Lizenz bestätigen:** ETH Global Canopy Height CC BY 4.0, als Paket heruntergeladen, nicht mitgeliefert
   (Register `eth-canopy-height`, Status `cleared` nach Entscheid vom 2026-12-15): vom Auftraggeber bestätigt (2026-12-17).
4. **Protomaps-Lizenzentscheid** (offen aus P2, betrifft auch die OSM-Gebäude): Grundkarte und Schriften vom Auftraggeber bestätigt (2026-12-17); Register `protomaps-basemap` und `protomaps-fonts` auf `cleared`.
5. **Commit und Push:** auf Anweisung vom 2026-12-17 erledigt.
