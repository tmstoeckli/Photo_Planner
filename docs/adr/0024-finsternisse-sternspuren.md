# ADR-0024: Finsternisse und Sternspuren – selbst gerechnet, Darstellung ohne Einfluss auf Koordinaten

Status: **Akzeptiert** (P3 Etappe 7, Freigabe durch den Auftraggeber 2026-12-17)

Bezug: VIS-004 (Himmelsprojektion), Abnahme «Umschalten der Visualisierung verändert keine berechneten Koordinaten».
Baut auf der Ephemeride ([ADR-0007](0007-astronomiebibliothek.md), SOFA `moon98`/`epv00`), dem Sucher
([ADR-0019](0019-sternhimmel.md)) und dem Astro-Rechner ([ADR-0018](0018-fotorechner.md)) auf.

## Kontext

VIS-004 verlangt Sternspuren und Finsternisse im Sucher. Entscheid des Auftraggebers vom 2026-12-17: Finsternisse
**selbst berechnen**, keine neue Datenquelle; veröffentlichte Werte der NASA (Espenak) dienen nur als Sollwerte in
Tests.

## Entscheidung

### Sonnenfinsternisse (am Standort)

1. **Geometrie:** topozentrischer, scheinbarer Abstand der Mittelpunkte von Sonne und Mond gegen die Halbmesser.
   Mondradius wie bei der NASA: k = 0,2724880 Erdradien für die äusseren Kontakte (C1, C4), k = 0,272281 für die
   inneren (C2, C3); Sonnenradius 695 700 km (IAU 2015 B3).
2. **Ergebnis:** Art (partiell, ringförmig, total), C1–C4, Maximum, Grösse (Anteil des Sonnendurchmessers),
   Bedeckungsgrad (Anteil der Fläche), Dauer der Totalität bzw. Ringförmigkeit am Standort; zu jedem Kontakt
   Azimut und Höhe der Sonne ohne und mit Refraktion.
3. Gefunden wird jede Überdeckung der Scheiben am Standort, auch wenn die Sonne unter dem Horizont steht; diese
   Finsternisse tragen «nicht sichtbar».

### Mondfinsternisse (geozentrisch)

4. **Erdschatten nach Danjon:** Erdradius um 1/85 vergrössert (Atmosphäre), Abplattung 0,99834 (mittlerer Radius
   in Richtung des Mondes). Kernschatten = 1,01 · 0,99834 · π_Mond + π_Sonne − s_Sonne, Halbschatten mit + s_Sonne.
   Die Schattenachse zeigt von der **scheinbaren** Sonne weg (Lichtlaufzeit und jährliche Aberration, ≈ 20″);
   ohne Aberration lagen die Kontakte bis 80 s daneben.
5. **Ergebnis:** P1, U1, U2, Maximum, U3, U4, P4, Grösse im Kern- und Halbschatten; am Standort Azimut und Höhe des
   Mondes zu jedem Kontakt.
6. Die Ränder des Schattens sind unscharf. Die Veröffentlichungen unterscheiden sich darum um bis zu 40 s (der
   NASA-Katalog mit dem Modell oben, die Einzelseiten von eclipsewise mit grösserem Schatten). Gewählt ist das Modell
   des NASA-Katalogs: Grössen auf 0,001, Dauern auf 0,3 min; Kontakte gegen eclipsewise auf 45 s.

### Suche

7. Neu- und Vollmonde: mittlere Phase nach Meeus als Startwert, dann Minimum des geometrischen Winkels Mond–Sonne
   bzw. Mond–Gegensonne (±24 h abtasten, Goldener Schnitt). Vorfilter mit der Grenze für eine Finsternis, dann
   Minimum und Kontakte (Abtasten ±4 h, Goldener Schnitt, Bisektion auf 0,2 s).
8. Zeitraum höchstens 30 Jahre (`E_OUT_OF_RANGE`), Ephemeride 1900–2100. 10 Jahre dauern rund 5 s.
9. **Sichtbarkeit:** «ganz sichtbar», «teilweise sichtbar» oder «nicht sichtbar» nach der beobachteten Höhe
   (mit Refraktion) an den Kontakten und alle 10 min (Sonne) bzw. 15 min (Mond) dazwischen, über dem
   **mathematischen** Horizont. Berge und Hindernisse zeigt der Sucher.

### Sucher

10. **Sonnenfinsternis:** Überdecken sich die Scheiben im Bild, wird der Mond dunkel gezeichnet. Lagen und Radien
    sind die berechneten; nichts wird für die Darstellung verschoben.
11. **Mondfinsternis:** Die Szene enthält während einer Finsternis den Erdschatten am Ort des Mondes
    (`lunarShadow`: Mitte, Radien von Kern- und Halbschatten im Bild, Grössen). Die Mitte wird topozentrisch
    gerechnet: Richtung des Mondes am Standort plus Versatz Mond–Achse aus der geozentrischen Rechnung. Der Sucher
    zeichnet beide Schatten, auf die Mondscheibe beschnitten.

### Sternspuren

12. Spur = Drehung um den Himmelspol im Horizontsystem mit der siderischen Rate (7,292115·10⁻⁵ rad/s), ab der
    eingestellten Zeit über die gewählte Dauer (0–720 min), 8–64 Punkte, Refraktion je Punkt. Präzession,
    Nutation, Aberration und Eigenbewegung über die Dauer bleiben unberücksichtigt (unter 1″ in 12 h). Nur für die
    bis zu 1500 hellsten Sterne im Bild.
13. **Dauer aus dem Astro-Rechner:** ein Knopf übernimmt die Dauer der Sequenz (erste Aufnahme bis Ende der
    letzten). Mit Startracker gibt es keine Spuren (0 min).

### Darstellung ändert keine Koordinaten (Abnahme VIS-004)

14. Alle Darstellungsschalter (Sterne, Grenzhelligkeit, Linien, Grenzen, Namen, Milchstrasse, Deep-Sky, Spuren)
    wirken nur auf die Auswahl, was gezeichnet wird. Die Lagen werden unabhängig davon gerechnet. Ein Test legt alle
    Schalter um und verlangt bitgleiche Lagen und Bildpunkte gemeinsamer Sterne, Deep-Sky-Objekte, Milchstrasse und
    der Szene.

## Nachweise

- `crates/astro/tests/eclipses_reference.rs`:
  - Mondfinsternisse 2025-03-14, 2025-09-07, 2026-03-03, 2026-08-28 gegen NASA-Katalog und eclipsewise.
  - Sonnenfinsternis 2026-08-12 in Bern, Burgos und Oviedo gegen eine unabhängige Rechnung mit den Bessel-Elementen
    im Test (Kontakte ±15 s, Grösse ±0,002).
  - Alle 23 Mondfinsternisse 2026–2035 gefunden; Zeitraumgrenze.
- `crates/viewfinder/tests/eclipse_trails_in_viewfinder.rs`:
  - Endpunkt der Spur gleich der Lage des Sterns zur Endzeit (volle Reduktion, < 0,002 mm bei 24 mm).
  - Drehung hält den Polabstand und schliesst nach einem Sterntag.
  - Darstellungsschalter ändern keine Lage.
  - Erdschatten im Bild passt zur Grösse der Finsternis (< 15″).
  - Totale Sonnenfinsternis in Burgos: Mondscheibe deckt die Sonnenscheibe im Bild.

## Folgen

- Keine neuen Daten, keine neue Bibliothek, Datenverträge unverändert. Neuer Tauri-Befehl `eclipses`.
- Genauigkeit begrenzt durch `moon98` (≈ 5″, Kontakte ≈ 10 s) und durch das Schattenmodell (Mondfinsternis-Kontakte
  bis rund 40 s je nach Veröffentlichung). UT1 = UTC angenommen (|UT1 − UTC| < 0,9 s).
- Die Sichtbarkeit berücksichtigt das Gelände nicht; dafür ist der Sucher da.
