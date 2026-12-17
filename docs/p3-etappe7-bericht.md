# P3 Etappe 7 – Bericht (Sternspuren und Finsternisse, VIS-004)

Auftrag: «Etappe 7 starten» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md),
Abschnitt 5. Methode: [ADR-0024](adr/0024-finsternisse-sternspuren.md) (akzeptiert, Freigabe 2026-12-17).

Entscheid des Auftraggebers vom 2026-12-17: Finsternisse **selbst berechnen** aus der vorhandenen Ephemeride.
Kein Download, keine neue Bibliothek, kein neuer Datenanbieter; Datenverträge unverändert.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| VIS-004 | Sternspuren | Spur je Stern über 0–720 min ab der eingestellten Zeit (Drehung um den Himmelspol, Refraktion je Punkt); Dauer von Hand oder aus dem Astro-Rechner, mit Startracker 0 | `star_trail_ends_where_the_star_is_later`, `rotation_keeps_distance_to_celestial_pole_and_turns_a_full_circle`, Vitest «Sternspuren aus dem Astro-Rechner», «Dauer und Sternspur-Eingabe» |
| VIS-004 | Finsternisse | Sonnenfinsternisse am Standort (C1–C4, Grösse, Bedeckungsgrad, Totalität), Mondfinsternisse (P1–P4, U1–U4, Grössen), jeweils mit Höhe und Azimut am Standort; Panel «Finsternisse»; Sucher mit dunkler Mondscheibe bzw. Erdschatten | `lunar_eclipses_match_espenak`, `solar_eclipse_2026_partial_in_bern`, `solar_eclipse_2026_total_in_spain`, `search_range_and_invisible_eclipses`, `ten_years_run_quickly`, `lunar_eclipse_shadow_in_viewfinder`, `solar_eclipse_discs_overlap_in_viewfinder`, Vitest «Zeilen nach Zeit, Bezeichnung, Grösse, Dauer» |
| VIS-004 | **Abnahme:** Umschalten der Visualisierung verändert keine berechneten Koordinaten | Darstellungsschalter wählen nur aus, was gezeichnet wird | `switching_the_display_changes_no_coordinates` (alle Schalter umgelegt, Lagen und Bildpunkte bitgleich) |

## Genauigkeit (gegen unabhängige Referenzen)

| Prüfung | Referenz | Abweichung |
|---|---|---|
| Sonnenfinsternis 12.08.2026, Kontakte (Bern, Burgos, Oviedo) | eigene Rechnung mit den Bessel-Elementen (Espenak) im Test | −9 bis −11 s (Ephemeride `moon98`), Grösse ±0,001 |
| Dauer der Totalität Burgos / Oviedo | dieselbe | 105,2 s / 109,9 s gegen 103,5 s / 108,2 s |
| Mondfinsternisse 2025-03-14 bis 2026-08-28, Maximum | NASA-Katalog (Espenak) | höchstens 8 s |
| dieselben, Kontakte | eclipsewise (Espenak, Einzelseiten) | höchstens 37 s (dort grösserer Schatten) |
| dieselben, Grössen und Dauern | NASA-Katalog | Grösse ±0,001, Dauer ±0,3 min |
| Anzahl Mondfinsternisse 2026–2035 | NASA-Katalog | alle 23 gefunden |
| Endpunkt der Sternspur | volle Reduktion des Sterns zur Endzeit | unter 0,000 01 mm (Test verlangt < 0,002 mm) |
| Erdschatten im Bild | Definition der Grösse | 0,6″ (Test verlangt < 15″) |

## Was neu ist

- **Kern (`pp-astro::eclipses`):** Suche, Kontakte, Grössen, Sichtbarkeit; `lunar_shadow` für den Sucher.
- **Sucher (`pp-viewfinder`):** `SkyOptions.trailMinutes`, `StarView.trail`, `Scene.lunarShadow`.
- **Tauri:** Befehl `eclipses` (Standort, Beginn, 1–30 Jahre); ohne Höhendaten am Standort gilt 0 m mit Hinweis.
- **Oberfläche:**
  - Panel «Finsternisse»: Beginn, Zeitraum, «nur sichtbare», Liste mit aufklappbaren Kontakten; jede Zeit
    stellt die App-Zeit.
  - Himmelseinstellungen: «Sternspuren [min]» und «aus Astro-Rechner».
  - Sucher: Spuren als Bögen in Sternfarbe, dunkle Mondscheibe vor der Sonne, Kern- und Halbschatten auf dem Mond.
- Fehlercode `E_INTERNAL` in [fehlercodes.md](fehlercodes.md) nachgetragen (Hintergrundrechnung abgebrochen).

## Handtest

Standort **Höhematte Interlaken**, 46,6855° N, 7,8590° O, Kamera 1,6 m über Grund, Höhenkachel geladen. Zeiten in
der App in Schweizer Zeit (MEZ/MESZ). Abweichungen bis ±2 s sind normal (Höhe des Geländes). Die Sichtbarkeit
bezieht sich auf den mathematischen Horizont; ob Berge die Sicht nehmen, zeigt der Sucher.

1. **Liste 10 Jahre:** App-Zeit 17.12.2026. Panel «Finsternisse», Zeitraum «10 Jahre», «nur sichtbare»
   angehakt: **22 Zeilen** (5 Sonnen-, 17 Mondfinsternisse). Ohne Haken: **32 Zeilen** (9 und 23). Erste Zeile
   mit Haken: 21.02.2027, Halbschatten-Mondfinsternis, ganz sichtbar.
2. **Jahr 2026:** «ab» auf 01.01.2026, Zeitraum «1 Jahr», ohne Haken. Drei Zeilen:

   | Datum (Maximum) | Finsternis | Grösse | Sichtbarkeit |
   |---|---|---|---|
   | 03.03.2026 12:33:46 | Totale Mondfinsternis | Kernschatten 1.151 | nicht sichtbar |
   | 12.08.2026 20:19:09 | Partielle Sonnenfinsternis | 0.927 (bedeckt 91.6 %) | teilweise sichtbar |
   | 28.08.2026 06:13:02 | Partielle Mondfinsternis | Kernschatten 0.930 | teilweise sichtbar |

3. **Sonnenfinsternis 12.08.2026 aufklappen:** C1 19:25:41 (Az 278.9°, Höhe 12.1°), Max. 20:19:09 (Az 288.3°,
   Höhe 3.4°), C4 21:09:51 (Höhe −4.9°, «unter dem Horizont»). Keine Zeilen C2/C3.
4. **Sonnenfinsternis im Sucher:** kein Sucherziel gesetzt (der Sucher richtet sich dann auf den Mond; sonst
   «Sucher auf den Mond ausrichten»), Brennweite 600 mm. Auf **C1** klicken: Zeit 12.08.2026 19:25:41, die
   dunkle Mondscheibe berührt die Sonnenscheibe am Rand. Auf **Max.** klicken: die Mondscheibe deckt die Sonne fast
   ganz, ein schmaler Rand bleibt. Steht die Sonne hinter dem Gelände, ist sie verdeckt; das ist richtig.
5. **Mondfinsternis 28.08.2026 aufklappen:** P1 03:24:08 (Höhe 26.5°), U1 04:34:00 (Az 230.0°, Höhe 19.0°),
   Max. 06:13:02 (Az 249.7°, Höhe 5.1°), U4 07:52:09 (Höhe −10.8°, «unter dem Horizont»), P4 09:01:53. Keine
   Zeilen U2/U3 (partiell).
6. **Erdschatten im Sucher:** 600 mm, auf **U1** klicken: am Rand der Mondscheibe beginnt der dunkelrote
   Kernschatten, die ganze Scheibe liegt im grauen Halbschatten. Auf **Max.** klicken: der Kernschatten bedeckt
   rund 93 % des Monddurchmessers (wenn der Mond nicht hinter dem Gelände steht). Ausserhalb der Finsternis (z. B.
   29.08.2026 04:00) ist kein Schatten zu sehen.
7. **Totale Mondfinsternis 03.03.2026 aufklappen:** Max. 12:33:46, Mond in Höhe −37.6°, alle Kontakte «unter dem
   Horizont»; Hinweis «Totalität: 58 min 23 s (überall gleich).»
8. **Totale Sonnenfinsternis (optional):** Standort auf Burgos (42,3440° N, 3,6969° W) setzen, «ab» 01.01.2026,
   1 Jahr. Zeile 12.08.2026 «Totale Sonnenfinsternis», Grösse 1.014 (bedeckt 100.0 %). Aufgeklappt: C2 20:28:15,
   C3 20:30:01, Hinweis «Totalität am Standort: 1 min 45 s.» (±3 s, ohne Höhenkachel gilt 0 m).
9. **Sternspuren:** Standort Höhematte, Zeit 20.12.2026 22:00, Brennweite 24 mm. In der Sternsuche «Beteigeuze»,
   «Sucher ausrichten». «Sternspuren [min]» = 60. Jeder Stern zieht einen Bogen nach rechts oben (Westen); im
   Hinweis steht «Sternspuren für 60 min ab der eingestellten Zeit …».
10. **Spur endet am späteren Stern:** Maus auf Beteigeuze; der Tooltip nennt Az/Höhe jetzt und «Spur endet bei
    Az … · Höhe …». Zeit auf 20.12.2026 23:00 stellen (ggf. «Sucher ausrichten» erneut): Az und Höhe von
    Beteigeuze stimmen jetzt mit dem notierten Spurende überein (auf 0,01°).
11. **Spuren um den Pol:** Sucher auf Norden (Azimut 0°, Höhe 47°), 24 mm, Spuren 60 min: Bögen um den
    Polarstern, je 15° Drehwinkel; der Polarstern selbst zieht einen sehr kurzen Bogen.
12. **Aus dem Astro-Rechner:** im Fotorechner Abschnitt Astro «Sequenz: Aufnahmen» 20, Belichtung 30 s,
    «Pause» 1 s. In den Himmelseinstellungen erscheint der Knopf «aus Astro-Rechner (10 min)» (20 × 30 s + 19 × 1 s
    = 619 s). Klick setzt die Spuren auf 10 min. Mit einem Startracker als Zubehör zeigt der Knopf «(0 min)».
13. **Eingabegrenzen:** «Sternspuren [min]» = 1000 → 720; = −5 → 0; leer → 0.
14. **Abnahme VIS-004 (Darstellung ändert keine Koordinaten):** Maus auf Beteigeuze, Azimut und Höhe im
    Tooltip notieren. Nacheinander Sternbildlinien, Namen, Milchstrasse, Deep-Sky und Spuren aus- und wieder
    einschalten, Grenzhelligkeit auf 3 und zurück auf 6: Azimut, Höhe und Lage im Bild bleiben unverändert.

## Abnahme

- Handtest durch den Auftraggeber: **bestanden** (2026-12-17).
- [ADR-0024](adr/0024-finsternisse-sternspuren.md) freigegeben (2026-12-17).
- Committet und gepusht auf Anweisung (2026-12-17).
