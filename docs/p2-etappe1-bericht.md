# P2 Etappe 1 – Bericht (Gelände und Refraktion)

Auftrag: «Phase P2 beginnen» (2026-12-15). Übersicht, Backlog und Etappenplan: [p2-uebersicht.md](p2-uebersicht.md).
Freigegebener Umfang Etappe 1 (Entscheid 2026-12-15): **TER-003** Geländehorizont, **TER-005** Refraktion,
**eigene Sonnenhöhen im Projekt** (Backlog AST-002). Kein Geoid-Download, keine neuen Anbieter.

**Stand: abgeschlossen.** Handtest vom Auftraggeber am 2026-12-15 bestanden; Bandbreite des Refraktionsbands (ADR-0013) freigegeben; Commit freigegeben.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis |
|---|---|---|---|
| TER-003 | «Referenzgipfel und synthetische Profile bestehen Winkel- und Kontakttests.» | 360°-Horizontmaske (`pp_geo::horizon_mask`, Schritt 0,05°–10°, bis 300 km), Panel «Horizont 360°» mit Sonnen-/Mondbahn, Zielen und Bildfeld; Kontakte mit Zeitspanne aus dem Refraktionsband | **Winkel synthetisch:** `mask_finds_synthetic_peak_direction_and_angle` (Kegelberg, Richtung ±0,06°, Höhe ±0,03° gegen ECEF-Geometrie). **Winkel Referenzgipfel:** `horizon_mask_shows_reference_peaks_from_maennlichen` (Eiger, Mönch, Jungfrau, Copernicus lokal). **Kontakte:** `contacts_follow_limb_order_and_lie_on_the_ring` (P1), `band_times_match_full_recomputation_on_ring` (neu), `moon_rises_over_the_eiger_from_maennlichen` (P1, Copernicus) |
| TER-005 | «Modellwechsel und Eingabewerte ändern Ergebnisse reproduzierbar.» | Refraktionsmodell geometrisch / Standardatmosphäre / eigene Werte (Druck, Temperatur, k) für Sichtlinie, Vergleich, Horizont, Sucher, Kontakte, Bahnen; Vergleichstabelle geometrisch ↔ Modell ↔ Band; Unsicherheitsband für aussergewöhnliche Refraktion ([ADR-0013](adr/0013-refraktionsmodell.md)) | `variants_equal_full_recomputation` (Sichtlinie: geometrisch verdeckt, Standard frei, Band verdeckt/frei; identisch mit Neuberechnung), `mask_band_and_model_switch`, `refraction_model_switch_in_scene`, `timeline_and_viewfinder_show_the_same_position_at_the_same_utc` (jetzt für 3 Modelle), `pp_core::atmosphere` (7 Tests) |
| AST-002 (Backlog) | eigene Sonnenhöhen im Projekt speichern | Vertrag `Scenario.sunElevationsDeg` (additiv), Laden/Speichern | `project.test.ts` (Roundtrip, ältere Projekte), Fixtures |

### Referenzgipfel (Copernicus GLO-30, lokal, 2026-12-15)

Kamera Männlichen 46,6122° N / 7,9416° E, 1,6 m über Grund, Standardatmosphäre, Maske 0,05°.

| Gipfel | Maske (Azimut / Höhe) | amtlich (Azimut / Höhe) | Distanz | DEM-Gipfel |
|---|---|---|---|---|
| Eiger | 128,60° / 15,633° | 128,29° / 15,720° | 6,2 km | 3953,8 m (amtlich 3967 m) |
| Mönch | 144,45° / 14,383° | 144,26° / 14,519° | 7,3 km | 4095,6 m (4107 m) |
| Jungfrau | 168,70° / 12,618° | 169,23° / 12,742° | 8,6 km | 4091,7 m (4158 m) |

Das 30-m-Oberflächenmodell schneidet scharfe Gipfel ab (Jungfrau −66 m) und verschiebt sie seitlich um
bis zu ≈ 70 m. Toleranz des Tests daher distanzabhängig: seitlich 80 m, Höhe −80 m/+15 m (in Winkel
umgerechnet). Unabhängig davon prüft der Test, dass kein DEM-Punkt am Gipfel über der Maske liegt.
Die Abweichung kommt vom Höhenmodell, nicht vom Verfahren (Kegeltest exakt).

## Refraktionsmodell (TER-005)

| Modell | Gelände/Ziele | Sonne/Mond | Band |
|---|---|---|---|
| Geometrisch | k = 0 (Gerade) | keine Refraktion | – (Vergleichsfall) |
| Standardatmosphäre | k = 0,13 | Sæmundsson, 1010 hPa, 10 °C | k ± 0,1; astronomisch ± 20 % |
| Eigene Werte | k frei (−0,5…1) | Sæmundsson × (P/1010)·(283/T), P 500–1100 hPa, T −50…50 °C | wie oben |

- Standardatmosphäre = P1 (alle P1-Ergebnisse unverändert).
- Das **Band** kombiniert die Grenzfälle gegensinnig (Körper tief + Gelände hoch bzw. umgekehrt) und ist damit
  konservativ. Die Bandbreiten sind eine **Annahme** ([ADR-0013](adr/0013-refraktionsmodell.md), Freigabe offen).
- Almanach-Auf-/Untergang (34′) und Dämmerung bleiben per Definition unabhängig vom Modell.
- Kontaktzeiten im Band: lineare Schätzung Δt = −δ/f′; gegen vollständige Neuberechnung in beiden Grenzfällen
  < 5 s (Ringwall). Streifende Kontakte (Band verschiebt um > 30 min) werden als «streifend» gekennzeichnet.

## Oberfläche

- Seitenleiste **«Refraktion»**: Auswahl Standardatmosphäre / eigene Werte / geometrisch; bei eigenen Werten
  Druck, Temperatur und k mit Bereichsprüfung. Wirkt sofort auf alle Panels und wird im Projekt gespeichert.
- Neues Panel **«Horizont 360°»** (zwischen Zeitleiste und Sucher):
  - Geländekante rund um den aktiven Standort (Schritt 0,25°, bis 60 km), gelber Saum = Refraktionsband;
  - Tagesbahnen von Sonne (orange) und Mond (blau), durchgezogen vor, gestrichelt hinter dem Gelände,
    Punkte mit Stundenzahl (Ortszeit);
  - Ziele als rote Marken, Sonne/Mond zum gewählten Zeitpunkt, Bildfeld des Suchers als Rechteck;
  - Maus zeigt Azimut, Höhe und Entfernung der Geländekante und das Band; **Klick richtet den Sucher aus**;
  - rote Marken unten: Höhendaten reichen in dieser Richtung nicht bis 60 km.
- **Sichtlinie**: Tabelle geometrisch / gewähltes Modell / Band k klein / Band k gross mit Höhenwinkel, kleinster
  Freiheit und Sicht.
- **Sucher**: neue Spalte «Refraktionsband» (sicher oder «unsicher: … »).
- **Sonne und Mond**: neue Spalte «Refraktionsband» bei den Kontakten am Gelände (früheste/späteste Abweichung).
- **Eigene Sonnenhöhen** werden im Projekt gespeichert und beim Öffnen wiederhergestellt.

## Technik

- `crates/core/src/atmosphere.rs` (neu): `RefractionModel`, `Atmosphere`, `RefractionBand`, Sæmundsson.
  `pp_astro::refraction` delegiert dorthin; `RefractionMode::Model(Atmosphere)` neu.
- `crates/geo/src/horizon.rs`: ein Strahl wertet mehrere k gleichzeitig aus; `horizon_mask` (neu).
- `crates/geo/src/line_of_sight.rs`: `refraction_variants` (exakt, ohne neue Geländeabfragen).
- `crates/viewfinder`: `SceneInput.refraction`, `BodyView.visibilityBand`, `Scene.refraction`;
  `day_events(…, refraction)`, `TerrainContact` (Kontakt + `earliestUtc`/`latestUtc`/`grazing`), `DayEvents.refraction`.
- Tauri: `line_of_sight` liefert `variants` und `refraction`; `compare`, `scene`, `sky_events` nehmen
  `refraction`; neuer Command `horizon_mask`. Fehlt `refraction`, gilt die Standardatmosphäre.
- Vertrag `Scenario` (additiv, Schemaversion bleibt 1): `refraction`, `sunElevationsDeg`; JSON-Schemas neu erzeugt;
  gemeinsame Fixtures (1 gültig, 2 ungültig) von Zod **und** Rust geprüft.

## Geänderte und neue Dateien

- Neu: `crates/core/src/atmosphere.rs`, `apps/desktop/src/HorizonPanorama.tsx`, `apps/desktop/src/HorizonPanorama.test.ts`,
  `docs/adr/0013-refraktionsmodell.md`, `docs/p2-uebersicht.md`, dieser Bericht,
  `tests/contracts/valid/scenario.with-refraction.v1.json`, `tests/contracts/invalid/scenario.refraction-pressure-out-of-range.json`,
  `tests/contracts/invalid/scenario.sun-elevations-unsorted.json`
- Geändert (Rust): `crates/core/src/lib.rs`, `crates/core/tests/contracts.rs`, `crates/astro/src/refraction.rs`, `crates/astro/src/events.rs`,
  `crates/geo/src/{lib,horizon,line_of_sight}.rs`, `crates/geo/tests/{copernicus_local,reference_04_line_of_sight}.rs`,
  `crates/viewfinder/src/{lib,events}.rs`, `crates/viewfinder/tests/{copernicus_events,timeline_agrees_with_viewfinder}.rs`,
  `apps/desktop/src-tauri/src/main.rs`
- Geändert (TypeScript): `packages/contracts/src/scenario.ts`, `packages/contracts/schemas/{scenario,project}.v1.schema.json`,
  `apps/desktop/src/{App.tsx,api.ts,project.ts,project.test.ts,SkyEvents.tsx,style.css}`
- Doku: `docs/adr/README.md`, `docs/konflikte.md` (K-8 gelöst), `HANDOVER.md`

## Prüfungen

Lokal am 2026-12-15 über den Endstand:

- `npm run verify`: **alle 6 Schritte grün** (Oberfläche bauen, Rust-Format, Clippy, Rust-Tests, Typprüfung/Vitest/
  Schema-Drift/Lizenzregister, `npm audit` 0 Schwachstellen).
- Rust: **140 bestanden, 0 fehlgeschlagen** (P1: 126), inkl. Copernicus-Tests mit den lokalen Kacheln.
  Neu: 7 × `pp_core::atmosphere`, `refraction_model_fixtures`, `mask_finds_synthetic_peak_direction_and_angle`,
  `mask_band_and_model_switch`, `variants_equal_full_recomputation`, `horizon_mask_shows_reference_peaks_from_maennlichen`,
  `band_times_match_full_recomputation_on_ring`, `refraction_model_switch_in_scene`; erweitert:
  `timeline_and_viewfinder_show_the_same_position_at_the_same_utc` (3 Modelle).
- Verträge: Vitest **33/33** (P1: 30; 3 neue Fixtures). Desktop: Vitest **21/21** (P1: 14; neu `HorizonPanorama.test.ts`
  4 Tests, `project.test.ts` +3).
- Alle P1-Referenzfälle (T-01 … T-06b) unverändert grün; das Standardmodell rechnet wie P1.
- App gebaut: `target/p2/debug/photoplanner-desktop.exe` (`tauri build --debug --no-bundle`).

**Handtest:** vom Auftraggeber am 2026-12-15 bestanden gemeldet (Schritte unten).

## Handtest

1. Laufende App schliessen, dann `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.
2. Projekt mit Standort **Männlichen** (46.6122 / 7.9416) und Ziel **Eiger** (46.5775 / 8.0053) öffnen oder anlegen;
   Zeit **24.06.2027 01:45** (Europe/Zurich).
3. Panel **«Horizont 360°»**:
   - Erwartung: Geländekante rundum, im Südosten Eiger (≈ 128,6°), Mönch (≈ 144,5°), Jungfrau (≈ 168,7°) als Spitzen um 12–16°.
   - Mondbahn (blau) steigt im Südosten hinter dem Eiger auf: gestrichelt hinter, durchgezogen über dem Gelände; Stundenpunkte «01», «02».
   - Rote Marke «Eiger» am Gipfel; Rechteck = Bildfeld des Suchers.
   - Maus über die Kante: Azimut, Höhe, Entfernung und Band erscheinen unter dem Bild.
   - Klick auf eine andere Richtung (z. B. Jungfrau): Sucher schwenkt dorthin (Feld «Schwenk Azimut» ändert sich).
4. Seitenleiste **«Refraktion»** auf **«Geometrisch»** stellen.
   - Erwartung: gelber Saum verschwindet; Mond im Sucher tiefer (Tabelle «Höhe (scheinbar)» = ohne Refraktion);
     Kontakte in «Sonne und Mond» kommen später, z. B. «Oberrand erscheint» 01:45:36 statt 01:45:13 MESZ;
     Spalte «Refraktionsband» zeigt «–».
5. **«Eigene Werte»**: Druck 780, Temperatur −10, k 0,20.
   - Erwartung: Werte bleiben stehen, alle Panels rechnen neu; Druck 2000 → rote Bereichsmeldung, keine Rechnung mit dem falschen Wert.
6. Zurück auf **«Standardatmosphäre»**: Werte wie in P1 (Kontakt «Oberrand erscheint» 01:45:13 MESZ am Eiger).
   - Spalte «Refraktionsband» bei den Kontakten zeigt eine Spanne, hier «−7 s / +7 s»; beim flach steigenden
     Unterrand 01:28:54 bis ± 31 s.
7. **Sichtlinie** Männlichen → Eiger: Tabelle mit vier Zeilen (geometrisch, gewähltes Modell, Band k klein/gross).
8. Eigene Sonnenhöhen «3; 10» eintragen, Projekt **speichern**, «Neu», Projekt wieder **öffnen**.
   - Erwartung: Sonnenhöhen und das gewählte Refraktionsmodell sind wiederhergestellt.

## Bekannte Einschränkungen

- **Bandbreite des Refraktionsbands** (k ± 0,1; astronomisch ± 20 %) ist eine Annahme, keine Messung (ADR-0013, vom Auftraggeber am 2026-12-15 freigegeben).
  Inversionen und Föhn können mehr ausmachen; die Warnung sagt das.
- Kein Geoidmodell (Entscheid: später): Höhen EGM2008 werden weiter als ellipsoidisch behandelt (Warnung `HEIGHT_NOT_TRANSFORMED`).
- Die Horizontmaske nutzt ein **Oberflächenmodell** (Wald, Gebäude inkl.); scharfe Gipfel liegen bis ≈ 70 m zu tief.
- Im Panorama wird «vor/hinter dem Gelände» zwischen Maskenpunkten (0,25°) interpoliert – massgebend sind die Kontaktzeiten im Panel «Sonne und Mond».
- Kontaktspanne linear geschätzt; bei fast streifenden Kontakten nur die Kennzeichnung «streifend».
- Rechenzeit (Kern-Crates im Debug-Build optimiert, gemessen 2026-12-15 mit Copernicus): Maske 1440 Strahlen bis 60 km
  0,46 s; Tagesereignisse mit Band 1,5 s (ohne Band ebenso, die Zusatzstrahlen fallen nicht ins Gewicht).
- Das Band ist linear und daher symmetrisch (früheste = −späteste Abweichung); die vollständige Neuberechnung weicht
  am Ringwall < 5 s davon ab.

## Nächster Schritt

Etappe 2 (CAM-001 Objektivprofile)
gemäss [Etappenplan](p2-uebersicht.md#3-vorgeschlagene-etappen).
