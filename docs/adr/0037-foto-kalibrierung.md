# ADR-0037: Foto-Overlay und Kalibrierung aus Landmarken (VIS-005)

Status: **Akzeptiert** (Freigabe 2026-12-19, P5 Etappe 1)

Bezug: VIS-005 «Foto-Overlay und Kalibrierung: Import eigener Bilder, EXIF-Auswertung, Zuordnung von Landmarken, perspektivische Registrierung,
Overlay und Dokumentation von Pixel-/Winkelabweichungen», Abnahme «Mindestens drei nicht kollineare Referenzpunkte erlauben prüfbare Kalibrierung;
Fehler wird angezeigt»; Test T-12 des Pflichtenhefts «Kalibrierung mit Landmarken: Reprojektionsfehler in Pixeln/Grad ausgewiesen»;
Konzept §8 «Kamerapose optimieren und Reprojektionsfehler ausgeben»; [ADR-0009](0009-sucher-2d.md) (2D-Sucher), [ADR-0026](0026-optische-profile-foto-kalibrierung.md)
(optische Profile, EXIF).

## Kontext

Entscheide des Auftraggebers vom 2026-12-19 (Beginn von P5):

| Frage | Entscheid |
|---|---|
| Reihenfolge in P5 | **Foto-Overlay zuerst** (kein neuer Anbieter, keine neue Bibliothek, keine Plattformfreigabe nötig) |
| Landmarken | **Im Foto anklicken, Gipfel aus den Kartenpaketen wählen** (oder Koordinaten, oder ein Ziel der Planung) |
| Mobile AR | zuletzt, Android zuerst; iOS bis ein Mac verfügbar ist |

## Entscheidung

1. **Modell.** Das Foto füllt das aktive Aufnahmefenster über die lange Seite; die kurze Seite folgt dem Bildformat des Fotos. Pixel werden über
   Fensterbreite / Bildbreite in mm umgerechnet (quadratische Pixel). Dieselbe Projektion wie im Sucher (`pp_photo::projection`, mit Verzeichnung, wenn
   sie im Kamerasatz eingeschaltet ist), damit Kalibrierung und Sucher nicht auseinanderlaufen.
2. **Ausgleichung.** Unbekannt sind Azimut, Elevation, Roll der optischen Achse und auf Wunsch die Brennweite. Minimiert wird die Summe der
   quadrierten Bildabweichungen in Pixeln (Levenberg–Marquardt, numerische Jacobi-Matrix, Startwerte aus der Lage der Landmarken, sieben Roll-Startwerte,
   der beste Ausgang zählt). Standard ist **Brennweite fest** (aus den EXIF-Daten, sonst aus dem Kamerasatz); «Brennweite mitbestimmen» ist eine Option.
   Die Richtungen der Landmarken kommen aus `pp_viewfinder::direction_to` (Erdkrümmung und terrestrische Refraktion wie im Sucher).
3. **Prüfbarkeit.** Mindestens drei Landmarken; im Bild nicht (fast) auf einer Geraden (Verhältnis der Standardabweichungen quer zu längs unter 2 %
   wird abgewiesen, `E_CALIBRATION_COLLINEAR`). Ausgewiesen werden je Landmarke dx, dy, Fehler in Pixeln und Grad, dazu Mittel und Maximum und die
   **Überbestimmung** (2 × Punkte − Unbekannte). Bei drei Punkten und Brennweite fest sind es 3, mit Brennweite 2: Der Fehler wird dann ausdrücklich als
   «nur knapp überbestimmt» gekennzeichnet.
4. **Grenzen, die angezeigt werden.** Der Fehler zeigt nur, wie gut die Punkte zusammenpassen; ein systematischer Fehler (Standort, Brennweite,
   Gipfelkoordinate, Geländemodell von 30 m Rasterweite) bleibt darin verborgen. Das steht im Bericht. Landmarken näher als 100 m werden abgewiesen;
   eng beieinanderliegende Punkte (unter einem Viertel der Bildbreite) lösen einen Hinweis aus.
5. **Overlay.** Mit der gefundenen Ausrichtung rechnet der bestehende Sucher (`scene`) Horizont, Sonne und Mond; die Oberfläche legt das Foto als
   Hintergrund darunter (Himmel und Geländefläche durchsichtig, Horizontlinie gelb). Es gibt keine eigene Rechnung nur für das Overlay; Präzisions- und
   Fotoansicht verwenden dieselben Koordinaten.
6. **Bildzugriff.** Ein neuer Befehl `photo_image` liest JPEG, PNG oder WebP (höchstens 120 MB, nur lesen, nichts kopieren) und gibt die Bytes als
   Binärantwort zurück; die Oberfläche zeigt sie als Blob. Die Bildgrösse stammt aus dem geladenen Bild (nach Drehung durch die EXIF-Ausrichtung).
   RAW, TIFF und HEIC werden nicht angezeigt (Meldung mit Hinweis).
7. **Dokumentation.** Der Bericht (Text zum Kopieren) enthält Foto, Standort, Ausrichtung, Brennweite, Fehler je Landmarke, Hinweise und Verfahren.

## Folgen

- Keine neue Bibliothek, kein neuer Datenanbieter, kein Download. Neue Fehlercodes `E_CALIBRATION_POINTS`, `E_CALIBRATION_COLLINEAR`,
  `E_CALIBRATION_INPUT`, `E_CALIBRATION_FAILED`.
- Die Kalibrierung wird nicht im Projekt gespeichert (Etappe 1); der Bericht ist der Nachweis. Die Übernahme der Ausrichtung in den Sucher und das
  Speichern am Foto eines Einsatzes bleiben ein möglicher Ausbau.
- Prüfung: Handrechnung (`hand_computed_case_recovers_north_level`), Roundtrips mit bekannter Ausrichtung (auch mit Roll bis 170°, Verzeichnung und Weitwinkel),
  Fehler sichtbar bei verschobenen Punkten, Referenz T-12 mit den unabhängig berechneten Bildlagen aus T-05 (Eiger, Mönch, Jungfrau vom Männlichen).
- Verworfen: Homographie (braucht ebene Szene), vollständige Kamerakalibrierung mit Hauptpunkt und mehreren Verzeichnungskoeffizienten (braucht viele Punkte und
  ein Kalibriermuster), RANSAC (zu wenige Punkte für Ausreisser-Entfernung; Ausreisser zeigt der Fehler je Punkt).
