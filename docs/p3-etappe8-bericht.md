# P3 Etappe 8 – Bericht (Komposition und Export, VIS-007)

Auftrag: «Etappe 8 starten» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md),
Abschnitt 5. Methode: [ADR-0025](adr/0025-komposition-export.md) (akzeptiert, Freigabe 2026-12-17).

Entscheid des Auftraggebers vom 2026-12-17: Export als **PNG und JPEG mit Infozeile** (optional) und Angaben als
Metadaten in der Datei. Kein Download, keine neue Bibliothek (das `png`-Crate ist schon im Projekt und dient in
`pp-photo` nur als Prüfwerkzeug im Test); Datenverträge unverändert.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| VIS-007 | Drittelregel, Goldener Schnitt, Hilfslinien | Drittel, Goldener Schnitt, Diagonalen, Mitte, Waage (mathematischer Horizont aus dem Kern) | Vitest «Drittel, Goldener Schnitt, Diagonalen, Mitte»; `level_line_is_the_mathematical_horizon` |
| VIS-007 | Zielpositionen | Ziel (bzw. Himmelsobjekt oder Mond) auf Mitte, Drittel- oder Goldener-Schnitt-Punkt legen; Ausrichtung rechnet der Kern | `target_lands_on_requested_image_point` (10⁻⁹), Vitest «Bildpunkte liegen auf den Linien», «Ziel vor Himmelsobjekt vor Mond» |
| VIS-007 | Vorlagen, Hoch-/Querformat | 5 mitgelieferte und eigene Vorlagen (Linien, Bildpunkt, Format); Format direkt unter dem Sucher | Vitest «eigene Vorlagen lesen, Ungültiges fällt weg» |
| VIS-007 | Vorschau mit optionalen Metadaten | Export PNG/JPEG 320–10 000 px, Infozeile, XMP und Texte in der Datei | `png_keeps_image_and_carries_metadata`, `jpeg_keeps_image_and_carries_metadata`, `invalid_input_is_rejected`, `base64_round_trip`, Vitest «Infozeile», «Metadaten und Dateiname» |
| VIS-007 | **Abnahme:** PNG/JPEG-Ausgabe stimmt mit Sucherframing überein | Export rastert das Sucher-SVG unverändert | Vitest «gleiches Seitenverhältnis, jeder Punkt höchstens 0,5 px neben dem skalierten Sucherpunkt»; Rasterprüfung im Browser (unten) |

## Rasterprüfung (Entwicklung)

Mit dem echten Exportcode (`exportImage.ts`) im Browser gerastert, 3000 × 2000 px, Sucher 720 × 480 mit Mond im
Drittelpunkt oben links, Horizont bei v = −0,2 und Rahmen:

| Prüfung | Soll | PNG | JPEG |
|---|---|---|---|
| Mittelpunkt Mond [px] | 1000,0 / 666,7 | 1000,0 / 666,6 | 1000,0 / 666,6 |
| Horizontstrich (1 Einheit = 4,2 px breit) | Mitte auf Zeile 1200 | 1197,9 – 1202,1 | 1197,9 – 1202,1 |
| Rahmen, Farben aus den Sucher-Stilen, Infozeile | vorhanden | ja | ja |

## Was neu ist

- **Kern:** `CameraPointing::unproject`, `aim_for_image_point` (pp-photo); `Scene.levelLine` (pp-viewfinder);
  `pp_photo::export` (XMP, PNG-`iTXt`, JPEG-APP1/COM, Prüfung der Struktur).
- **Tauri:** `aim_image_point`, `export_image`; Fehlercode `E_EXPORT` in [fehlercodes.md](fehlercodes.md).
- **Oberfläche:** neues Feld «Drehung (Roll) [°]» neben Schwenk und Neigung (Roll gab es bisher nur intern im
  Kameraprofil); Bereich unter dem Sucher mit Hilfslinien, Format, «… legen auf» + «Ausrichten», Vorlagen und
  Export (Format, Breite, JPEG-Qualität, «Infozeile im Bild», «Angaben in der Datei», «Exportieren …»).

## Handtest

Ausgangslage wie im Handtest von Etappe 6: Standort **Kleine Scheidegg 46,5850° N, 7,9614° O**, Ziel **Eiger
46,5776° N, 8,0053° O** als Sucherziel, Zeit **24.12.2026 17:10**, Kamera-Kombination mit **600 mm**, Querformat,
Roll 0°. Projekttitel «Mond über dem Eiger».

1. **Hilfslinien:** unter dem Sucher nacheinander Drittel, Goldener Schnitt (gestrichelt, gelblich), Diagonalen,
   Mitte (kleines Kreuz) und Waage (blau gestrichelt) ein- und ausschalten. Drittellinien bei 1/3 und 2/3, Goldener
   Schnitt bei 38,2 % und 61,8 % der Breite und Höhe.
2. **Waage:** eine blaue Linie durch die Bildmitte, rechts daneben «Roll 0.0° · Neigung …°» (Neigung = Höhe der
   Achse, hier rund 28°). Mit Roll 0° liegt sie waagrecht. Unter dem Sucher (neben «Schwenk Azimut» und
   «Neigung») «Drehung (Roll) [°]» = **5**: die Linie ist um 5° geneigt, rechts höher, Beschriftung «Roll 5.0°»; die
   Infozeile eines Exports nennt jetzt «Roll 5.0°». Wieder auf 0. Der mathematische Horizont (gestrichelt) liegt
   hier weit unter dem Bild; er erscheint erst, wenn die Achse fast waagrecht steht (z. B. «Neigung» so wählen, dass
   «Blick …° / 0.5°» angezeigt wird: gestrichelte Linie knapp unter der Mitte).
3. **Ziel auf Bildpunkt:** «Eiger legen auf» = «Drittel oben links», «Ausrichten». Das Zielkreuz liegt genau im
   Schnittpunkt der linken und der oberen Drittellinie; Meldung «Eiger liegt jetzt auf «Drittel oben links».».
   Danach «Mitte»: Kreuz in der Bildmitte.
4. **Ohne Zielpunkt:** im Bereich «Ziele» «Sucher auf den Mond ausrichten» wählen. Der Bereich nennt jetzt «Mond
   legen auf …»; «Goldener Schnitt unten rechts» legt den Mond auf diesen Punkt (er kann hinter dem Gelände
   stehen; die Lage gilt trotzdem). Danach wieder den Eiger als Ziel wählen.
5. **Format:** «Format» = Hoch: der Sucher wird hochformatig. Zurück auf Quer.
6. **Vorlage:** «Hochformat, Ziel oben rechts, Diagonalen», «Anwenden»: Hochformat, Drittel + Diagonalen + Waage,
   Eiger im Drittelpunkt oben rechts.
7. **Eigene Vorlage:** Goldener Schnitt an, Drittel aus, Bildpunkt «Goldener Schnitt oben links», «Als Vorlage
   speichern …» mit Namen «Test GS». Nach einem Neustart der App ist «Test GS (eigene)» in der Liste; «Anwenden»
   stellt sie wieder her; «Vorlage löschen» entfernt sie.
8. **Export PNG:** Querformat, Vorlage «Ziel im oberen Drittel links, Querformat» anwenden. Export PNG, Breite
   3000 → «→ 3000 × 2000 px». «Exportieren …», Vorschlag «photoplanner-2026-12-24-1710.png», speichern. Meldung
   «Gespeichert: … (3000 × 2000 px, … MB)».
9. **Bild prüfen:** die Datei in einem Bildprogramm mit Pixelanzeige öffnen (z. B. Paint). Das Zielkreuz liegt bei
   **x = 1000, y = 667** (±1 px), die Drittellinien bei x = 1000 und 2000 bzw. y = 667 und 1333. Bildinhalt wie im
   Sucher. Unten der Balken mit «Mond über dem Eiger · 24.12.2026, 17:10 MEZ · 46.58500° N 7.96140° O · … · 600 mm
   · Az …° · Höhe …°» (Az und Höhe wie die Ausrichtung des Suchers).
10. **Angaben in der Datei:** die PNG-Datei in einem Texteditor (z. B. Notepad) öffnen und nach «pp:utc» suchen:
    «<pp:utc>2026-12-24T16:10:00Z</pp:utc>», dazu «pp:latitudeDeg», «pp:focalLengthMm» (600) und
    «PhotoPlanner Pro».
11. **Export JPEG hoch:** Format Hoch, dann «Eiger legen auf» = «Drittel oben links», «Ausrichten». JPEG,
    Qualität 92 %, Breite 3000 → «→ 3000 × 4500 px». Exportieren; im Bild liegt das Zielkreuz bei **x = 1000,
    y = 1500** (±1 px). Im Texteditor findet sich «<pp:orientation>PORTRAIT</pp:orientation>».
12. **Ohne Infozeile und Angaben:** beide Haken weg, PNG exportieren: kein Balken; im Texteditor kein «pp:utc».
13. **Eingabegrenzen:** Breite 100 → 320, 50 000 → 10 000.
## Abnahme

- Handtest durch den Auftraggeber: **bestanden** (2026-12-17). Dabei ergänzt: Feld «Drehung (Roll)» unter dem Sucher und
  Waage durch die Bildmitte (der Horizont allein lag bei steiler Achse ausserhalb des Bildes).
- [ADR-0025](adr/0025-komposition-export.md) freigegeben (2026-12-17).
- Committet und gepusht auf Anweisung (2026-12-17).
