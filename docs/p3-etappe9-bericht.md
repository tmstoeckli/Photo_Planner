# P3 Etappe 9 – Bericht (Optische Profile und Foto-Kalibrierung, VIS-002, CAM-003)

Auftrag: «Etappe 9 starten» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md),
Abschnitt 5. Methode: [ADR-0026](adr/0026-optische-profile-foto-kalibrierung.md) (akzeptiert, Freigabe 2026-12-17).

Entscheide des Auftraggebers vom 2026-12-17: Verzeichnung als **k1–k3 oder «% in der Sensorecke»** je Brennweite;
zwischen Brennweiten **linear interpoliert** (gekennzeichnet), ausserhalb «keine Angabe»; Planung aus dem Foto als
**neue Variante** im Projekt; **Korrekturprofile in der App**. Kein Download, keine neue Bibliothek. Verträge nur
mit optionalen Feldern erweitert (ältere Projekte laden unverändert); neuer Vertrag `CorrectionProfile` v1;
Datenbankversion 4.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| VIS-002 | Verzeichnung über optionale Profile, eigene Werte | Objektivprofil: je Brennweite «f k1 k2 k3» oder «f −1,5 %»; Prüfung auf Umkehrbarkeit und doppelte Brennweiten | `distortion_vis002::contract_rejects_non_invertible_values`, Fixtures gültig/ungültig, Vitest «Eingabe in %» |
| VIS-002 | Fehlende Daten nicht ohne Kennzeichnung schätzen | ohne Werte: «Verzeichnung: keine Angabe (Lochkamera)»; zwischen zwei Brennweiten linear mit Warnung «… linear interpoliert»; ausserhalb keine Angabe | Vitest «Interpolation, ausserhalb keine Angabe» |
| VIS-002 | Tatsächlicher Bildwinkel | Bildrand und -ecke auf die Lochkamera zurückgerechnet | `field_of_view_is_the_true_angle` (gegen geschlossene Lösung, 10⁻¹⁰) |
| VIS-002 | **Abnahme:** Profil ein/aus zeigt erwartete, reproduzierbare Projektion | eine Projektion im Kern für alle Ebenen; Schalter «Objektivprofil (Verzeichnung) anwenden» | `distortion_in_viewfinder::every_layer_uses_the_distorted_projection` (Gelände, Sonne, Mond, Bahnen, Ziel, Sterne, Spuren an der Formelstelle, 10⁻⁹ mm), `switching_off_gives_the_pinhole_scene_and_is_reproducible`; VIS-004 `switching_the_display_changes_no_coordinates` weiter grün |
| CAM-003 | Objektivkonflikte erkennen | EXIF-Kamera/-Objektiv gegen die Profile der Variante, Brennweite gegen den Zoombereich (mit Konverter) | Vitest «Konflikte» |
| CAM-003 | Eigene Korrekturprofile | Profile in der Datenbank (Name, Kameramodell, Uhrgang, Richtungskorrektur, Missweisung); Kopie im Einsatz; EXIF bleibt | `project_store::correction_profiles`, Vitest «Zeit/Richtung», «magnetisch», «Abweichung mit korrigierten Werten» |
| CAM-003 | **Abnahme:** importiertes Foto erstellt bearbeitbare Planung ohne stilles Überschreiben | «Variante aus Foto»: Dialog mit Herkunft jedes Felds, neue Variante; Grundlage, Standorte, Kombinationen, Ziele, EXIF unverändert | Vitest «Foto A erzeugt eine neue, aktive Variante …», «fehlende Felder …», «ohne Variante: Fehlermeldung» |

Prüfstand 2026-12-17: `npm run verify` alle 6 Prüfungen grün (Rust 295 Tests, Vitest 94 + 101), App gebaut
(`target/p2/debug/photoplanner-desktop.exe`).

## Genauigkeit

- Verzeichnung vorwärts exakt nach Formel; Umkehrung (Newton/Bisektion) gegen die geschlossene Lösung der Kubik
  besser als 10⁻¹³ (normiert), `unproject∘project` besser als 10⁻¹¹.
- Das Modell gilt so gut wie die eingegebenen Werte. Radiale Verzeichnung bis etwa ±14 % in der Sensorecke (reines
  k1, Tonne); stärkere Werte (Fischauge) werden abgewiesen.
- Scheibengrössen von Sonne und Mond gelten mit dem Massstab der Bildmitte; am Bildrand weichen sie bei starker
  Verzeichnung um einige Prozent ab (Lage stimmt).
- Richtung aus dem Foto: Kugelformel wie bei den Abweichungen (Etappe 6), unabhängig in Python geprüft
  (Richtung Kleine Scheidegg → Eiger 103,794203°).

## Was neu ist

- **Kern:** `pp_photo::distortion` (Modell, Prüfung, Umkehrung); `CameraRig.distortion`, `ActiveFrame.distortion`;
  `project`/`unproject` mit Verzeichnung; `Scene.levelHorizon` (gebogener mathematischer Horizont); verdichtete
  Sternbildlinien. Speicher: Tabelle `correction_profiles` (Datenbankversion 4).
- **Tauri:** `list_correction_profiles`, `save_correction_profile`, `delete_correction_profile`. Kein neuer
  Fehlercode (ungültige Werte: `E_INVALID_CONTRACT`/`E_OUT_OF_RANGE`).
- **Oberfläche:** Objektivprofil mit neuer Eingabehilfe; unter dem Sucher «Objektivprofil (Verzeichnung) anwenden»
  mit Kurztext; im Einsatz «Korrektur der Fotos» (Profil wählen, eigene Werte, als Profil speichern); in der
  Fototabelle korrigierte Zeit und Richtung (grün), Konflikte (⚠ rot) und «Variante aus Foto».

## Handtest

Ausgangslage wie im Handtest von Etappe 8: Projekt «Mond über dem Eiger», Standort **Kleine Scheidegg 46,5850° N,
7,9614° O**, Sucherziel **Eiger**, Zeit **24.12.2026 17:10**, Kombination **Sony α7R V + FE 200–600 mm bei 600 mm**,
Querformat, und ein Einsatz mit den Testfotos aus `data/testfotos` (A bis E, wie in Etappe 6 eingelesen).
Die Bildwinkel unten sind mit dem Kern gerechnet (Sensor 35,7 × 23,8 mm, ganzer Sensor, Querformat).

**A. Verzeichnung (VIS-002)**

1. **Profil anlegen:** Kamera- und Objektivprofile → «+ Objektiv»: Name «Test 16–35», Zoom 16 bis 35 mm, Feld
   «Verzeichnung» drei Zeilen: `16 -4 %`, `24 -2 %`, `35 1 %`. Speichern. Eine Zeile `16 -20 %` wird abgewiesen
   («Verzeichnung zu stark oder nicht umkehrbar …»), ebenso zweimal `16`.
2. **Ohne Werte:** Kombination mit dem mitgelieferten FE 200–600 bei 600 mm: unter dem Sucher ist der Haken
   «Objektivprofil (Verzeichnung) anwenden» grau, Text «Verzeichnung: keine Angabe (Lochkamera)».
3. **Interpoliert:** Kombination α7R V + «Test 16–35» bei **20 mm**. Text «Verzeichnung -3 % in der Sensorecke
   (Tonne) bei 20 mm, interpoliert»; im Kamera-Bereich die Warnung «Verzeichnung zwischen zwei Brennweiten des
   Objektivprofils linear interpoliert.». Bildwinkel mit Profil **84.748° × 61.982°**.
4. **Aus/ein:** Haken weg → Bildwinkel **83.498° × 61.505°** (Lochkamera), Sucher wie ohne Profil. Haken wieder an
   → wieder 84.748° × 61.982°. Mehrmals umschalten: jedes Mal dieselben Werte und dasselbe Bild (reproduzierbar).
5. **Sucherbild:** bei 20 mm Neigung so wählen, dass der Gelände-Horizont nahe der Bildmitte liegt. Mit Profil
   rücken Punkte am Bildrand zur Mitte hin (Tonne: mehr Bildinhalt), die Bildmitte bleibt; ein Punkt, der ohne
   Profil bei 2/3 des Wegs von der Mitte zur Ecke liegt, liegt mit Profil bei **0.6578** statt 0.6667 dieses Wegs.
   Gerade Geländelinien und Sternbildlinien am Rand erscheinen leicht gebogen; die Waage (blau) bleibt gerade.
   Bei Neigung nahe 0° (Horizont nicht durch die Bildmitte) ist der gestrichelte mathematische Horizont mit Profil
   leicht gebogen, ohne Profil gerade.
6. **Weitere Brennweiten:** 24 mm → «-2 %», ohne «interpoliert», Bildwinkel **74.069° × 53.033°** (aus: 73.280° ×
   52.747°). 35 mm → «1 %» (Kissen), **53.728° × 37.45°** (aus: 54.043° × 37.556°). 14 mm ist ausserhalb des
   Zoombereichs; bei Werten nur ab 16 mm gilt unterhalb «keine Angabe».
7. **Gespeichert:** Projekt speichern, App neu starten, Projekt öffnen: Haken und Text wie vorher.

**B. Korrekturprofil und Konflikte (CAM-003)**

8. Ausgangskombination wieder **FE 200–600 bei 600 mm**. Im Einsatz «Korrektur der Fotos» → «Eigene Werte»: Name
   «α7R V», Kameramodell `ILCE-7RM5`, «Kamerauhr geht vor [s]» **120**, «Richtungskorrektur [°]» **2.5**, ohne
   «enthält Missweisung». «Als Profil speichern», dann «Im Einsatz anwenden».
9. **Foto A** in der Tabelle: EXIF-Zeit unverändert **17:12:30**, darunter grün **17:10:30** (korrigiert);
   Richtung EXIF **105.2°**, korrigiert **107.7°**. Abweichung zur Variante: Zeit **+0.5 min** (vorher 2.5 min),
   Richtung 2.5° mehr als ohne Korrektur. Foto B (ohne GPS) erhält nur die Zeitkorrektur
   (17:40:00 → 17:38:00); Foto E (ohne EXIF) bleibt ohne Korrektur. Eine GPS-Zeit oder eine von Hand gesetzte
   Zeit wird nie korrigiert.
10. Feld «Kameramodell» auf `ILCE-1` ändern und anwenden: keine Korrektur mehr bei A (Anzahl betroffener Fotos 0).
    Wieder auf `ILCE-7RM5`.
11. **Konflikt:** in der Variante von Foto A die Kombination auf «Test 16–35» bei 35 mm umstellen: bei Foto A
    erscheint rot «⚠ Objektiv laut EXIF «FE 200-600mm F5.6-6.3 G OSS», Profil «Test 16–35»» und «⚠ Brennweite
    laut EXIF 560 mm ausserhalb von «Test 16–35» (16–35 mm)». Zurück auf FE 200–600: kein ⚠. Mit «Objektiv
    generisch»: kein Vergleich, kein ⚠.
12. App neu starten: Profil «α7R V» ist in der Liste; «Profil löschen» entfernt es aus der Liste, der Einsatz behält
    seine Kopie der Werte.

**C. Variante aus Foto (CAM-003, Abnahme)**

13. Bei **Foto A** «Variante aus Foto». Dialog «Variante aus Foto erzeugen?» mit acht Zeilen: Standort (EXIF),
    Zeit **2026-12-24 17:10:30 (Europe/Zurich)** (korrigiert), Kamera und Objektiv (Profil), Brennweite **560 mm**
    (EXIF), Format (aus der Variante übernommen), Richtung (korrigiert), Neigung (aus der Variante übernommen –
    bitte von Hand prüfen). «Abbrechen» ändert nichts.
14. «Variante erzeugen»: neue, aktive Variante **«Aus Foto A_versatz_gps.jpg»**, Standort «Foto A_versatz_gps.jpg»
    **46,585017° N 7,9614° O** (aus EXIF), Zeit 17:10:30, Kombination mit 560 mm; der Sucher zeigt auf den Eiger mit Schwenk
    **3.905797°** (Blick-Azimut **107.7°**). Die Variante steht im Einsatz, Foto A gehört zu ihr, in den Notizen der
    Variante «Aus Foto A_versatz_gps.jpg: …».
15. **Nichts überschrieben:** Variante 1 wählen: Standort Kleine Scheidegg, 17:10, 600 mm, Schwenk wie vorher. In der
    Fototabelle sind EXIF-Zeit und -Richtung von A unverändert (17:12:30, 105.2°).
16. **Bearbeitbar:** in der neuen Variante Zeit auf 17:20, Brennweite 400 mm, speichern, neu öffnen: Werte bleiben.
17. **Ohne Korrektur:** Korrektur im Einsatz entfernen, nochmals «Variante aus Foto» bei A: Zeit **17:12:30** (EXIF),
    Schwenk **1.405797°** (Blick 105.2°).
18. **Foto E (ohne EXIF):** alle Felder «aus der Variante übernommen – bitte von Hand prüfen», es entsteht kein neuer
    Standort und keine neue Kombination.

## Abnahme

- Handtest durch den Auftraggeber: **bestanden** (2026-12-17).
- [ADR-0026](adr/0026-optische-profile-foto-kalibrierung.md) freigegeben (2026-12-17).
- Committet und gepusht auf Anweisung (2026-12-17).
