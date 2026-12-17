# P3 Etappe 3 – Bericht (Milchstrasse und Himmelsqualität)

Auftrag: «Starte P3 Etappe 3» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md).
Methode: [ADR-0020](adr/0020-milchstrasse-himmelsqualitaet.md) (akzeptiert, Freigabe 2026-12-17).

Entscheide des Auftraggebers vom 2026-12-17:

- **Falchi-Atlas:** Die GFZ gibt die Datei (GeoTIFF, 2,9 GB, CC BY-NC 4.0) nur über ein Anfrageformular mit
  Personendaten frei. Der Auftraggeber stellt die Anfrage selbst; die App importiert Gebiete aus seiner Datei.
  Bis dahin ist der Import mit synthetischen Daten gleicher Struktur geprüft.
- **Milchstrasse im Sucher:** Band ±10° und galaktisches Zentrum.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| AST-004 | Referenzdaten ergeben eine stimmige galaktische Ausrichtung | Galaktische Koordinaten über SOFA `g2icrs`; Zentrum Sgr A\*; Band, Äquator und Zentrum im Sucher mit derselben Refraktion und Projektion wie die Sterne | `galactic_pole_and_origin_match_hipparcos_definition` (Pol und Ursprung nach Hipparcos-Katalog), `sgr_a_star_lies_near_the_galactic_centre`; `milky_way_centre_matches_sofa_and_band_is_drawn` (Zentrum gegen SOFA `atco13` < 2″, Ausrichten zentriert es, Äquator durch die Bildmitte) |
| AST-004 | Fenster des Zentrums | Astronomische Nacht, Zentrum über 10° bei Nacht, dasselbe ohne Mond, Höchststand | `summer_night_windows_are_consistent` (Fenster in der Nacht, Höchststand ≤ 14,2° bei 47° N), `winter_night_has_no_galactic_centre_and_light_counts` |
| AST-008 | Schätzungen gekennzeichnet | Lichtverschmutzung und Gesamtbewertung tragen «Schätzung» (Feld `estimate`, Warnung im Ergebnis, Kennzeichnung in der Oberfläche) | `summer_night_windows_are_consistent` |
| AST-008 | Einzelkriterien sichtbar | Dunkelheit, Mond, Lichtverschmutzung, galaktisches Zentrum mit Bewertung und Wert; Gesamt = schlechtestes Kriterium | `ratings`, `winter_night_…` (Stadtlicht bestimmt die Gesamtbewertung) |
| AST-008 | Lichtverschmutzung, Bortle | Falchi-Wert → mag/″² → Bortle-Näherung | `natural_sky_is_22_mag_and_bortle_scale` |
| – | Import des Atlas | Nur die Streifen des Gebiets lesen, Paket mit Prüfsummen, Nachschlagen am Ort | `window_reads_only_the_requested_cells`, `window_outside_or_empty_is_rejected`, `lightpollution_package.rs` |

## Oberfläche

- **Sucher:** Milchstrassenband (hell, halbtransparent), galaktischer Äquator (gestrichelt) und galaktisches
  Zentrum (violettes Kreuz mit Beschriftung). Das Gelände überdeckt das Band.
- **Unter dem Sucher:** Schalter «Milchstrasse»; Zeile «Galaktisches Zentrum: Az … · Höhe …» mit
  «Sucher ausrichten» und dem Zeichen «schematisch».
- **Neues Panel «Himmelsqualität und Milchstrasse»** (nach «Sonne und Mond»):
  - Gesamtbewertung mit Kennzeichnung «Schätzung».
  - Tabelle der Einzelkriterien mit Bewertung (grün/gelb/rot/grau) und Wert.
  - Fenster der Nacht: astronomische Nacht, Zentrum über 10°, ohne störenden Mond, Höchststand. Ein Klick auf eine
    Zeit stellt Sucher, Karte und Zeitleiste darauf.
  - Die Nacht wechselt um 12 Uhr: Ein Zeitpunkt um 02 Uhr gehört zur Nacht des Vortags.
- **Offline-Pakete:** Abschnitt «Lichtverschmutzung (Falchi-Atlas)» mit «Gebiet aus Atlas importieren …».
  Importiert wird das Gebiet aus den Feldern Nord/Süd/West/Ost; die Paketliste zeigt die Art «Lichtverschmutzung».

## Geänderte und neue Dateien

- Neu: `crates/astro/src/galactic.rs`, `crates/skyquality/` (Crate `pp-skyquality`), `crates/offline/src/lightpollution.rs`,
  `crates/offline/tests/lightpollution_package.rs`, `apps/desktop/src-tauri/src/skyquality.rs`,
  `apps/desktop/src/SkyQualityPanel.tsx`, `tests/contracts/valid/data-package.lightpollution.json`,
  `docs/adr/0020-milchstrasse-himmelsqualitaet.md`, dieser Bericht.
- Geändert: `crates/geo/src/geotiff.rs` (Kopf gemeinsam, Ausschnitt-Leser), `crates/viewfinder` (Milchstrasse in
  `compose_sky`, Test), Tauri (`main.rs`, `Cargo.toml`), Oberfläche (`App.tsx`, `Viewfinder.tsx`, `SkyControls.tsx`,
  `OfflinePanel.tsx`, `api.ts`, `sky.ts`, `sky.test.ts`, `style.css`), `Cargo.toml`/`Cargo.lock`, Register,
  THIRD_PARTY_NOTICES, HANDOVER, P3-Übersicht, ADR-Verzeichnis.
- Keine neue Bibliothek (das Testpaket `tiff` war schon im Projekt). Keine Downloads.

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün. Rust 232 von 232 Tests (vorher 218), Verträge 77 von 77,
  Oberfläche 60 von 60, Clippy ohne Befund, npm audit ohne Befund.
- App gebaut: `target\p2\debug\photoplanner-desktop.exe` (17.12. 08:07).

## Handtest

Standort **46,60° N, 7,90° O** (wie in Etappe 2), Refraktion Standard. Uhrzeiten in Schweizer Zeit; die Fenster sind
auf ±5 min genau. Die Sollwerte gelten für 800 m Höhe; je nach Gelände sind Abweichungen bis etwa 0,1° normal.

1. **Panel sichtbar:** Unter «Sonne und Mond» steht das Panel **«Himmelsqualität und Milchstrasse · <Standort>»**.
2. **Sommernacht mit Mond:** Zeit **10.08.2027, 23:00 MESZ**. Erwartet:
   - Dunkelheit **gut**, «Sonne −19,0° (astronomische Nacht)».
   - Mond **schlecht**, «8,8° hoch, 66 % beleuchtet, 20° vom galaktischen Zentrum».
   - Lichtverschmutzung **unbekannt**, «nicht verfügbar …», mit «Schätzung».
   - Galaktisches Zentrum **mittel**, «Azimut 193,6°, Höhe 13,2°».
   - Gesamt **schlecht** · Schätzung · (ohne Lichtverschmutzung); Hinweis «Ohne Lichtverschmutzung bewertet …».
   - Nacht vom 10.08.2027: astronomische Nacht **22:55–04:15**; Zentrum über 10° **22:55–23:55**;
     ohne störenden Mond **keines**; Höchststand **22:55**, Az 192,5°, Höhe 13,4°.
3. **Zeit anklicken:** Auf «23:55» klicken → Zeit springt, Sucher und Zeitleiste folgen.
4. **Sommernacht ohne Mond:** Zeit **07.07.2027, 23:30 MESZ**. Erwartet: Dunkelheit **mittel** (Sonne −15,5°,
   astronomische Dämmerung), Mond **gut** («unter dem Horizont (−1,2°), 20 % beleuchtet»), Zentrum Az 170,3°,
   Höhe 13,8°; Gesamt **mittel**. Fenster: Nacht **00:05–03:00**, Zentrum **00:05–02:05**, ohne Mond **00:05–02:05**,
   Höchststand **00:15**, Az 180,4°, Höhe 14,4°.
5. **Nacht über Mitternacht:** Zeit auf **08.07.2027, 02:00 MESZ** stellen → das Panel zeigt weiterhin die
   «Nacht vom 07.07.2027».
6. **Winter:** Zeit **20.12.2026, 22:00 MEZ**. Erwartet: Dunkelheit gut (−52,7°), Mond schlecht (62,2° hoch, 85 %),
   Zentrum **schlecht** (Höhe −58,0°). Fenster: Nacht **18:35–06:15**, Zentrum «nicht sichtbar», Höchststand mit
   «(die ganze Nacht unter dem Horizont)».
7. **Milchstrasse im Sucher:** Zeit wie in Schritt 4. Unter dem Sucher «Galaktisches Zentrum: Az 170,3° · Höhe 13,8°»
   → «Sucher ausrichten». Das violette Kreuz «Galaktisches Zentrum» steht in der Bildmitte, das helle Band und die
   gestrichelte Linie laufen schräg durch das Bild; Bergkanten überdecken das Band.
8. **Schalter:** «Milchstrasse» aus → Band, Linie, Kreuz und die Zeile zum Zentrum verschwinden. Nach einem Neustart
   bleibt die Einstellung erhalten.
9. **Atlas-Import ohne Atlas (Fehlerfall):** Offline-Pakete → «Gebiet aus Atlas importieren …» → eine
   Copernicus-Höhenkachel (`.tif`) wählen → Meldung «Zellgrösse 1.00″ – der Falchi-Atlas hat 30″-Zellen. Ist das die
   Atlasdatei?»; es entsteht kein Paket.
10. **Atlas-Import (sobald die GFZ-Datei vorliegt):** Gebiet um den Standort (z. B. Felder 46,3–46,9° N,
    7,5–8,3° O, Name «Berner Oberland») → «Gebiet aus Atlas importieren …» → Atlasdatei wählen. Erwartet: Meldung
    «… Zellen übernommen (Paket … KB; … mcd/m²)», in der Paketliste «Lichtverschmutzung Falchi-Atlas (Berner
    Oberland, NC)», Art «Lichtverschmutzung». Im Panel erscheint die Lichtverschmutzung mit Bortle-Schätzung und
    Zenithelligkeit; die Gesamtbewertung berücksichtigt sie. Zum Vergleich: lightpollutionmap.info (Ebene «World
    Atlas 2015») zeigt für denselben Ort ähnliche Werte.

## Bekannte Einschränkungen

- Der echte Falchi-Atlas ist noch nicht geprüft (Datei fehlt). Abweichende Georeferenz-Schlüssel würden beim
  Import gemeldet und erfordern eine kleine Anpassung.
- Atlaswerte: VIIRS 2014, Zenit, klarer Himmel; ohne Horizontaufhellung und spätere LED-Umstellungen.
- Bortle-Klasse aus der Zenithelligkeit ist eine Näherung (Skala ist visuell definiert).
- Das Milchstrassenband ±10° ist schematisch.
- Fenster in 5-Minuten-Schritten.

## Offene Punkte für den Auftraggeber

1. **Handtest** gemäss obiger Liste: bestanden (2026-12-17); Schritt 10 folgt mit der Atlasdatei.
2. **Anfrage bei der GFZ** für den Falchi-Atlas (Formular auf der Datensatzseite
   https://doi.org/10.5880/GFZ.1.4.2016.001); die Datei danach unter `data\lightpollution\` ablegen, damit ich den
   Import mit echten Daten prüfe.
3. **ADR-0020** freigeben (Kriterien, Bortle-Näherung, Paketformat): freigegeben (2026-12-17).
4. **Commit und Push:** auf Anweisung vom 2026-12-17 erledigt (Commit `0dab555`).
