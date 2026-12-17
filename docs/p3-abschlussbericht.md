# P3 – Abschlussbericht und Abnahmeprotokoll

Auftrag: «Abschluss P3» (2026-12-17). P3 laut Pflichtenheft: **Astrofotografie und Fotorechner**, alle Anforderungen
der Zielphase P3 als MUSS. Ausgangskriterium: **UC-02 und UC-03 abgenommen**. Etappenplan und Entscheide:
[p3-uebersicht.md](p3-uebersicht.md).

**Stand: P3 abgenommen am 2026-12-17** (Entscheide des Auftraggebers in Abschnitt 6). Alle zehn Etappen abgenommen
(Handtests bestanden, ADR-0018 bis ADR-0027 freigegeben, committet und gepusht); UC-03 mit Etappe 4, UC-02 mit
Etappe 10.

## 1. Abnahmematrix der P3-Anforderungen

| ID | Abnahmekriterium (Pflichtenheft) | Erfüllt durch | Nachweis | Status |
|---|---|---|---|---|
| CAL-001 | Formeln, Einheiten, Grenzfälle und Annahmen dokumentiert | Schärfentiefe, Hyperfokaldistanz, Fokus-Stacking (Etappe 1) | [ADR-0018](adr/0018-fotorechner.md) §3; `dof::tests` | erfüllt |
| CAL-002 | 1/125 s mit ND 10 Stops ergibt 8,192 s | Belichtung, ND einzeln und kombiniert, Bulb, HDR (Etappe 1) | `cal002_nd10_turns_1_125_into_8_192_s` | erfüllt |
| CAL-003 | Vergleich von Sensoren und Brennweiten reproduzierbar | NPF vollständig, 500er-Regel, Sternspur, Startracker, Bildfeldrotation (Etappe 1); Kamera-Spalte bei UC-02 (Etappe 10) | `cal003_sensor_and_focal_comparison_is_reproducible` (4 Kombinationen gegen Python) | erfüllt |
| CAL-004 | Unmögliche Intervalle und fehlende Kameradaten werden geprüft | Panorama, Zeitraffer, Speicher (Etappe 1); Panorama-Raster am Himmel (Etappe 10) | `cal004_impossible_interval_and_missing_camera_data_are_reported`; `sky_grid_uc02` (lückenlose Abdeckung) | erfüllt |
| CAL-005 | Objektivwechsel aktualisiert Bildwinkel, Panorama und Astrozeit gemeinsam | ein Kern-Aufruf `photo_calc` für alle Rechner (Etappe 1) | `cal005_lens_change_updates_fov_panorama_and_astro_consistently` | erfüllt |
| CAM-002 | Mehrere Kamera-Objektiv-Kombinationen im selben Projekt vergleichbar | Zubehör, Aufnahmeprofile, Kombinationen mit Vergleichstabelle (Etappe 1) | `project.test.ts`, `photoCalc.test.ts`, `cam002_load_check_and_lens_aperture` | erfüllt |
| AST-005 | Katalogobjekte nach ID suchbar und korrekt im Sucher projiziert | Hipparcos-Paket, Sternbilder d3-celestial, IAU-Namen (Etappe 2) | [Etappe 2](p3-etappe2-bericht.md); Projektion gegen unabhängige Referenz | erfüllt |
| AST-004 | Referenzdaten ergeben eine stimmige galaktische Ausrichtung | Band ±10° und Zentrum im Sucher (Etappe 3); Bogenlage im 360°-Horizont (Etappe 10) | `uc02_milky_way.rs`: 3 Orte gegen `make_milkyway_uc02.py`, 0,02° | erfüllt |
| AST-008 | Schätzungen gekennzeichnet, Einzelkriterien sichtbar | Dunkelheit, Mondstörung, Atlas-Import, Bortle als Schätzung (Etappe 3) | [Etappe 3](p3-etappe3-bericht.md) | erfüllt, **mit Abweichung** (Abschnitt 3) |
| AST-006 | UC-03 liefert Objektposition und Bildausschnitt aus dem Kameraprofil | OpenNGC-Auszug, Ellipse, Sichtbarkeitsfenster (Etappe 4) | [Etappe 4](p3-etappe4-bericht.md) | erfüllt |
| TER-004 | Ohne Ebene keine Behauptung freier Sicht | Gebäude (OSM) und Bewuchs (ETH) als getrennte Ebenen, «Abdeckung unbekannt» (Etappe 5) | [Etappe 5](p3-etappe5-bericht.md) | erfüllt |
| PRJ-001 | Checkliste, Varianten und EXIF-Daten bleiben pro Einsatz zugeordnet | Ordner, Tags, Favoriten, Varianten, Einsätze, Checklisten (Etappe 6) | [Etappe 6](p3-etappe6-bericht.md); Roundtrip-Tests | erfüllt |
| VIS-004 | Umschalten der Visualisierung verändert keine berechneten Koordinaten | Sternspuren und Finsternisse im Sucher (Etappe 7) | `switching_the_display_changes_no_coordinates` | erfüllt |
| VIS-007 | PNG/JPEG-Ausgabe stimmt mit dem Sucherframing überein | Hilfslinien, Vorlagen, Export (Etappe 8) | [Etappe 8](p3-etappe8-bericht.md), Rasterprüfung | erfüllt |
| VIS-002 | Profil ein/aus zeigt erwartete, reproduzierbare Projektion | Verzeichnung je Brennweite, interpoliert und gekennzeichnet (Etappe 9) | [Etappe 9](p3-etappe9-bericht.md) | erfüllt |
| CAM-003 | Importiertes Foto erstellt eine bearbeitbare Planung ohne stilles Überschreiben | EXIF-Import (Etappe 6), Korrekturprofile und «Variante aus Foto» (Etappe 9) | `exif_read`; [Etappe 9](p3-etappe9-bericht.md) | erfüllt |

### Use Cases (Ausgangskriterium)

| Use Case | Abnahmefall | Etappe | Status |
|---|---|---|---|
| UC-03 Deep-Sky | Objektposition und Bildausschnitt aus dem Kameraprofil | 4 | abgenommen 2026-12-17 |
| UC-02 Milchstrassenbogen | Kleine Scheidegg, Nacht 6./7. April 2027, 04:30 MESZ | 10 | abgenommen 2026-12-17 |

## 2. Etappen und Commits

| Etappe | Inhalt | ADR | Commit |
|---|---|---|---|
| 1 | Fotorechner und Zubehör | [0018](adr/0018-fotorechner.md) | `ee97cc5`, `c260db4` |
| 2 | Sterne und Sternbilder im Sucher | [0019](adr/0019-sternhimmel.md) | `a4663db`, `e88523c`, `a68f2ca` |
| 3 | Milchstrasse und Himmelsqualität | [0020](adr/0020-milchstrasse-himmelsqualitaet.md) | `0dab555`, `de8c69a` |
| 4 | Deep-Sky (UC-03) | [0021](adr/0021-deep-sky.md) | `0a49fcc`, `f6a906d` |
| 5 | Gebäude und Bewuchs | [0022](adr/0022-gebaeude-vegetation.md) | `1855263`, `5cf3f64` |
| 6 | Projektorganisation und Einsätze | [0023](adr/0023-projektorganisation-einsaetze.md) | `79c29d8` |
| 7 | Sternspuren und Finsternisse | [0024](adr/0024-finsternisse-sternspuren.md) | `903d8e8` |
| 8 | Komposition und Export | [0025](adr/0025-komposition-export.md) | `4eb3677` |
| 9 | Optische Profile und Foto-Kalibrierung | [0026](adr/0026-optische-profile-foto-kalibrierung.md) | `401e972` |
| 10 | UC-02 Milchstrassenbogen | [0027](adr/0027-milchstrassenbogen-panorama-raster.md) | `8f238c7` |

Neue Daten in P3 (alle nach Freigabe, im Lizenzregister): Hipparcos (CC BY-NC 3.0 IGO, als Paket mit Kennzeichnung
«NC»), d3-celestial (BSD-3), IAU-Sternnamen (CC BY), OpenNGC (CC BY-SA 4.0), ETH Canopy Height 2020 (CC BY 4.0,
Ausschnitt). Neue Bibliotheken: kamadak-exif 0.6.2 und mutate_once 0.1.2 (BSD-2-Clause).

## 3. Abweichungen und bekannte Einschränkungen

Die Abnahmekriterien sind erfüllt. Folgende Punkte gehen über die Kriterien hinaus oder sind bewusst vereinfacht;
Einzelheiten in den Etappenberichten.

| ID | Nicht umgesetzt oder vereinfacht | Grund | Vorschlag |
|---|---|---|---|
| AST-008 | Falchi-Atlas nicht mit der echten Datei geprüft | GFZ gibt den Atlas nur auf Anfrage frei; Anfrage durch den Auftraggeber | Import prüfen, sobald die Datei da ist |
| AST-005 | Sterne schwächer als Hipparcos (≈ 9–12 mag); «Objekt folgen» im Sucher | Gaia-Auszug wäre ein neuer Download | P4-Backlog |
| AST-006 | Echte Umrisse unregelmässiger Nebel (nur Ellipse); Objekt nicht im Projekt gespeichert | Umrisse aus OpenNGC sind ein Ausbau | P4-Backlog |
| AST-004 | Milchstrasse schematisch (Band ±10°), keine Bilddaten | Entscheid 2026-12-15 | belassen |
| CAL-001/004 | Pupillenmassstab, Fisheye, gesonderte Zenit-/Nadir-Aufnahmen; Bildfeldrotation mit Startrate | Faustregeln, Pflichtenheft verlangt sie nicht | belassen |
| TER-004 | OSM-Gebäudehöhen meist geschätzt (10 m); Bewuchs Stand 2020; swisstopo-Gebäude nicht integriert | Daten; swisstopo braucht eine eigene Download-Freigabe | P4-Backlog |
| PRJ-001 | Keine Bildvorschau der Fotos; keine Unterprojekte; Vergleich ohne zwei Sucher nebeneinander | Entscheide 2026-12-17 | belassen |
| VIS-002 | Tangentiale Verzeichnung, Vignettierung, Kalibrierung aus Fotos; Verzeichnung und Fokus-Breathing nur aus eigenen Profilwerten | Keine freien Objektivdaten; nichts ungekennzeichnet geschätzt | belassen |

## 4. Offene Punkte (aus P2 und P3)

1. ~~HTTPS-Bibliotheken (P2 Etappe 4)~~: transitive Lizenzen ISC, BSD-3-Clause, Zlib, CDLA-Permissive-2.0 und
   Unicode-3.0 vom Auftraggeber am 2026-12-17 bestätigt (Register-Notiz).
2. **Lizenzregister:** `sony-equipment-specs` und `iers-eop-user-supplied` stehen auf «open» (Sony-Werte werden
   später mit weiteren Daten geprüft).
3. **Geoidgitter:** Entscheid «später».
4. **Zurückgestellt aus P2:** Sichtkegel und Kartenrotation, zweite Karte als eigenes Fenster, GPS.
5. **Allgemein (HANDOVER):** Schaltsekundentabelle nach 2026-06-28, LV95 gegen amtliche Kontrollpunkte,
   `cargo audit` und Secret-Scanning in `npm run verify`, Zeitplan für die Datensicherung.

## 5. Prüfungen (lokal, 2026-12-17)

- `npm run verify`: alle 6 Prüfungen grün (Format, Clippy `-D warnings`, `cargo test`, `npm run check` mit Schema-Drift
  und Lizenzregister, `npm audit`).
- Rust: 306 Tests bestanden, 0 fehlgeschlagen; Vitest Verträge 94/94, Desktop 108/108.
- App gebaut: `target/p2/debug/photoplanner-desktop.exe`; alle zehn Handtests vom Auftraggeber bestanden.

## 6. Entscheide des Auftraggebers zur Abnahme

| Punkt | Entscheid |
|---|---|
| Abnahme P3 | **abgenommen** (2026-12-17) |
| Abweichungen (Abschnitt 3) | **P4-Backlog** für Punkte mit Vorschlag «P4-Backlog»; «belassen» bleibt dokumentiert; Falchi-Import wird geprüft, sobald die Datei da ist |
| HTTPS-Lizenzen (Abschnitt 4, Punkt 1) | **bestätigt** |

Damit ist P3 abgenommen.

## Nächster Schritt

P4 erst nach ausdrücklichem Auftrag; der P4-Backlog besteht aus den Abweichungen mit Vorschlag «P4-Backlog»
(Abschnitt 3) und den offenen Punkten 2–5 (Abschnitt 4).
