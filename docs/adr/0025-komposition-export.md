# ADR-0025: Komposition und Export – Hilfslinien, Ziel auf Bildpunkt, Vorlagen, PNG/JPEG aus dem Sucher

Status: **Akzeptiert** (P3 Etappe 8, Freigabe durch den Auftraggeber 2026-12-17)

Bezug: VIS-007 (Komposition und Export), Abnahme «PNG/JPEG-Ausgabe stimmt mit Sucherframing überein». Baut auf
dem Sucher ([ADR-0009](0009-sucher-2d.md)) und der Projektion in `pp-photo` auf.

## Kontext

VIS-007: «Drittelregel, Goldener Schnitt, Hilfslinien, Zielpositionen, Vorlagen, Hoch-/Querformat, hochwertige
Vorschau mit optionalen Metadaten.» Entscheid des Auftraggebers vom 2026-12-17: Export als **PNG und JPEG mit
Infozeile** (optional) und Metadaten in der Datei. Keine neuen Daten, keine neue Bibliothek.

## Entscheidung

1. **Hilfslinien** in normierten Bildkoordinaten: Drittel (±1/3), Goldener Schnitt (1/φ² = 38,2 % von jedem Rand,
   ±0,236), Diagonalen, Mitte (Kreuz), **Waage**. Der Kern projiziert zwei Punkte des mathematischen Horizonts (Höhe 0°,
   Azimut ±45° um die Blickrichtung, `Scene.levelLine`); da das Objektiv geradlinig abbildet, ist der Horizont im
   Bild eine Gerade, mit Roll geneigt. Die Waage zeigt wie in der Kamera eine Linie **durch die Bildmitte parallel
   dazu** mit Roll und Neigung der Achse, und gestrichelt den Horizont selbst, wenn er im Bild liegt (bei langer
   Brennweite und steiler Achse liegt er weit ausserhalb). Auswahl lokal gespeichert.
2. **Ziel auf Bildpunkt legen:** Das Objekt (Zielpunkt, sonst gewähltes Himmelsobjekt, sonst Mond) wird aus seiner
   jetzigen Lage im Bild zurückgerechnet (`CameraPointing::unproject`) und dann die Ausrichtung gesucht, bei der es
   auf dem gewählten Punkt liegt (`aim_for_image_point`, Newton auf die Bildlage, Genauigkeit 10⁻⁹ mm, Roll bleibt).
   Die App speichert die Ausrichtung wie bisher als Versatz zum Ziel, auf 10⁻⁶° genau. Punkte: Mitte, vier
   Drittelpunkte, vier Punkte des Goldenen Schnitts. Steiler als ±89° → Fehler `E_OUT_OF_RANGE`.
3. **Hoch-/Querformat** direkt unter dem Sucher; es ändert das Kameraprofil der Variante wie im Kamerapanel. Dazu
   das Feld «Drehung (Roll)» neben Schwenk und Neigung (−180° bis 180°, positiv = im Uhrzeigersinn von hinten);
   der Wert gehört zum Kameraprofil der Variante und war bisher nur intern vorhanden.
4. **Vorlagen:** Hilfslinien, Bildpunkt und Format. Fünf mitgeliefert, eigene lokal gespeichert (Ungültiges fällt
   beim Lesen weg). Anwenden mit Formatwechsel legt das Ziel im neuen Format (ein Befehl, `targetRig`).
5. **Export:** Das Sucher-SVG wird unverändert (gleiche `viewBox`, gleiche Elemente, Stile der Sucher-Klassen
   eingebettet) in der gewählten Breite gerastert (320–10 000 px, Höhe im Seitenverhältnis des Aufnahmefensters).
   Damit liegt jeder Punkt im Export an der skalierten Stelle des Suchers; Abweichung durch das Runden der Höhe
   höchstens 0,5 px.
6. **Infozeile** (optional) als halbtransparenter Balken am unteren Bildrand, 2,2 % der Bildhöhe: Titel, Zeit mit
   Zeitzone, Standort, Kamera/Brennweite, Azimut und Höhe der Achse, Roll. Sie überdeckt den Bildinhalt dort; ohne
   Infozeile ist das Bild vollständig.
7. **Angaben in der Datei** (optional), ohne die Bilddaten anzufassen:
   - PNG: `iTXt` «Title», «Description», «Software» und XMP vor dem ersten `IDAT`.
   - JPEG: APP1 mit XMP und ein Kommentar (COM) nach SOI bzw. JFIF.
   - XMP: `dc:title`, `dc:description`, `xmp:CreatorTool` und die Werte als `pp:…` (UTC, Breite, Länge, Kamera,
     Brennweite, Format, Azimut, Höhe, Roll), Namensraum `https://photoplanner.app/ns/plan/1.0/`.
   - Prüfsummen und Struktur werden vor dem Schreiben geprüft (`E_EXPORT`).

## Nachweise

- `crates/photo/tests/composition_export.rs`: Ziel landet auf dem Bildpunkt (Drittel, Goldener Schnitt, Mitte,
  Ecke; 14–200 mm, Roll, Hochformat) auf 10⁻⁹; Umkehrung; PNG weiter lesbar (Prüfung mit dem `png`-Crate), Texte
  und XMP lesbar; JPEG Byte für Byte erhalten bis auf die neuen Segmente; ungültige Eingaben.
- `crates/viewfinder/tests/eclipse_trails_in_viewfinder.rs`: Waage bei y = −f·tan(Höhe).
- Vitest `composition.test.ts`: Linien, Punkte, Grösse; **Abnahme:** jeder Punkt im Export höchstens 0,5 px neben
  dem skalierten Sucherpunkt (vier Formate, fünf Breiten).
- Entwicklerprüfung im Browser (echtes Rastern mit `exportImage.ts`, 3000 × 2000 px, PNG und JPEG): Mond im
  Drittelpunkt gefunden bei (1000,0 / 666,6) px, Soll (1000,0 / 666,7); Horizontstrich mittig auf Zeile 1200.

## Folgen

- Kein neuer Datenvertrag; Vorlagen und Exporteinstellungen bleiben auf dem Rechner (nicht im Projekt).
- Die Infozeile ist Teil des Bildes; wer das volle Bild braucht, schaltet sie aus. Die Angaben stehen dann in der
  Datei.
- Das gerasterte Bild zeigt genau den Sucher (Schrift und Strichstärken skaliert); eine Druckvorschau oder
  Mehrseiten-PDF gehört nicht dazu.
