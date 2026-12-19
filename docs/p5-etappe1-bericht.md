# P5 Etappe 1 – Bericht (Foto-Overlay und Kalibrierung, VIS-005)

Auftrag: P5 Etappe 1 (2026-12-19). Plan und Entscheide: [p5-uebersicht.md](p5-uebersicht.md). Methode: [ADR-0037](adr/0037-foto-kalibrierung.md) (**akzeptiert**).

Keine Downloads, kein neuer Datenanbieter, kein Netzwerkzugriff, keine neue Bibliothek.

## Was die Etappe kann

Ein eigenes Foto (JPEG, PNG oder WebP) laden, im Foto mindestens drei bekannte Punkte anklicken und ihnen eine Position geben (Ziel der Planung, Ortssuche in den
Kartenpaketen oder Koordinaten). Die App berechnet daraus Azimut, Elevation und Roll der Blickrichtung (auf Wunsch auch die Brennweite) und weist je Punkt
den Fehler in Pixeln und Grad aus. Danach zeigt die Ansicht «Overlay» das Foto mit Horizont, Sonne und Mond des Suchers darüber. Der Bericht lässt sich kopieren.
Bereich: Arbeitsbereich **Projekt**, Abschnitt «Foto-Overlay und Kalibrierung».

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| VIS-005 Import eigener Bilder, EXIF | Dateidialog, `photo_image` (nur lesen, bis 120 MB), EXIF-Brennweite und Modell aus `photo_read` | Handtest 1; Test `photo_image` nur für jpg/jpeg/png/webp |
| VIS-005 Zuordnung von Landmarken | Klick im Foto, Pixel von Hand korrigierbar, Position aus Planung, Kartenpaketen oder Koordinaten | `photoCalibration.test.ts` (Pixelumrechnung, Vollständigkeit); Handtest 2–3 |
| VIS-005 perspektivische Registrierung | Ausgleichung von Azimut, Elevation, Roll (Brennweite optional) auf dem Kameramodell des Suchers | `calibration_vis005.rs` (9 Tests: Handrechnung, Roundtrips mit Roll, Verzeichnung, Weitwinkel) |
| VIS-005 Overlay | Sucher-Szene mit dem Foto als Hintergrund | Handtest 4 |
| VIS-005 Abweichungen in Pixeln/Grad | Tabelle je Landmarke, Mittel, Maximum, Überbestimmung, Qualitätswort | `calibration_t12.rs`; Handtest 3 |
| VIS-005 Abnahme «≥ 3 nicht kollineare Punkte, Fehler wird angezeigt» | weniger als 3 und fast kollineare Punkte werden abgewiesen | `refuses_fewer_than_three…`, `refuses_collinear…`; Handtest 5 |
| T-12 Reprojektionsfehler in px/° | Referenz aus den unabhängig berechneten Bildlagen von T-05 (Männlichen → Eiger/Mönch/Jungfrau) | `t12_*` in `crates/viewfinder/tests/calibration_t12.rs` |

Prüfstand: `npm run verify` siehe unten (Ergebnis am Ende des Berichts).

## Handtest

Testbild: [`T12_maennlichen_24mm.png`](../tests/reference/golden/P5-01_calibration/T12_maennlichen_24mm.png), künstlich, 1500 × 1000 px, drei Markierungen
(rot Eiger, grün Mönch, blau Jungfrau); Koordinaten und Pixellagen in der [JSON-Datei](../tests/reference/golden/P5-01_calibration/T12_maennlichen_24mm.json).
Standort: Männlichen, 46.6122 / 7.9416. Die Sollwerte sind mit dem Code gerechnet für eine **absolute Kamerahöhe von 2231.6 m** (Standard-Kamerasatz, 35,9 mm Breite).
Die App addiert die Kamerahöhe über Grund zur Geländehöhe des Höhenmodells; die Ergebnisanzeige nennt die verwendete Kamerahöhe. Weicht sie ab, ändert sich vor allem die
Elevation: je 15 m Höhe etwa −0.118° (Rechnung: 2216.6 m → 14.496°, 2246.6 m → 14.260°). Die Gipfelhöhen sind von Hand einzutragen (Eiger 3967 m, Mönch 4107 m, Jungfrau 4158 m).

| Nr. | Schritt | Erwartung |
|---|---|---|
| 1 | Standort Männlichen setzen, Foto öffnen, Brennweite auf 24 mm | Bild erscheint, «1500 × 1000 px» |
| 2 | Drei Landmarken auf den Markierungsmitten setzen (Pixelwerte von Hand: Eiger 475/469, Mönch 750/500, Jungfrau 1202/509) mit den Koordinaten aus der JSON-Datei (Höhe eintragen) | «Kalibrieren» wird freigegeben |
| 3 | Kalibrieren | Azimut **144.272°**, Elevation **14.378°** (bei Kamerahöhe 2231.6 m), Roll **−0.019°**; mittlerer Fehler **0.82 px = 0.047°**, grösster **1.05 px**; Fehler je Punkt **0.9 / 0.3 / 1.1 px**; Überbestimmung 3. (Mit 36 mm Sensorbreite statt 35,9 mm wäre der Fehler 0.06 px.) |
| 3b | Mit «Brennweite mitbestimmen» | Brennweite **23.93 mm**, mittlerer Fehler 0.06 px, Überbestimmung 2 |
| 4 | Ansicht «Overlay» | Foto mit Horizont/Sonne/Mond des Suchers darüber; Blickrichtung wie in 3 |
| 5 | Eiger-Pixel um 40 px nach rechts verschieben, neu kalibrieren | Fehler wird deutlich sichtbar: mittel 19.7 px = 1.12°, grösster 28.2 px |
| 5b | Alle drei Landmarken auf dieselbe Bildzeile (y = 500) setzen | Meldung «fast auf einer Geraden», Code `E_CALIBRATION_COLLINEAR` |
| 5c | Nur zwei Landmarken | «Kalibrieren» gesperrt, Hinweis «Mindestens 3 … (jetzt 2)» |
| 6 | Bericht kopieren | Text mit Foto, Standort, Ausrichtung, Fehlertabelle in die Zwischenablage |

## Grenzen und offene Punkte (ehrlich)

- **Kein Speichern**: Landmarken und Ergebnis werden nicht im Projekt abgelegt; der kopierte Bericht ist der Nachweis. Es gibt noch kein «Ausrichtung in die Planung übernehmen».
- **Systematische Fehler bleiben unsichtbar**: falscher Standort, falsche Brennweite, ungenaue Gipfelkoordinaten oder zu niedrige Gipfelhöhen im Geländemodell (30 m Raster)
  ergeben nur einen mittleren Fehler. Der Fehler zeigt die innere Stimmigkeit, nicht die Wahrheit.
- **Drei Gipfel in einer Reihe**: Eiger, Mönch und Jungfrau liegen im Bild fast auf einer Linie; der Roll ist damit schlecht bestimmt, und eine Verschiebung quer zur Linie
  wird als «fast kollinear» abgewiesen statt als Fehler gezeigt. Punkte mit Abstand in der Höhe (Vordergrund) verbessern das.
- Nur **JPEG, PNG, WebP** werden angezeigt (Browser-Dekoder); RAW/TIFF/HEIC nicht. Das Overlay verwirft die Verzeichnungskorrektur, wenn das Bildformat vom Kamerasatz abweicht.
- Pixel sind quadratisch angenommen; Hauptpunkt in der Bildmitte; kein Beschnitt ausser dem des Kamerasatzes.
- Browser-Vorschau (ohne Tauri): Oberfläche geprüft (Foto laden, Landmarken setzen, Ergebnisansicht) mit nachgebildeten Befehlen; die echten Befehle prüft der Handtest.

## Neue und geänderte Teile

- `crates/photo/src/calibration.rs`: Ausgleichung; `crates/viewfinder/src/calibration.rs`: Geo-Anbindung (Richtungen mit Refraktion).
- `apps/desktop/src-tauri/src/photo_calibration.rs`: Befehle `photo_image`, `photo_calibrate`.
- `apps/desktop/src/PhotoCalibrationPanel.tsx`, `photoCalibration.ts`, Overlay-Hintergrund in `Viewfinder.tsx`.
- Fehlercodes: [fehlercodes.md](fehlercodes.md).
