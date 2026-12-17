# P3 Etappe 10 – Bericht (UC-02 Milchstrassenbogen, AST-004, CAL-003, CAL-004)

Auftrag: «Starte Etappe 10» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md),
Abschnitt 5. Methode: [ADR-0027](adr/0027-milchstrassenbogen-panorama-raster.md) (akzeptiert, Freigabe 2026-12-17).

Entscheide des Auftraggebers vom 2026-12-17: Planung **im 360°-Horizont** mit Panorama-Raster; Ausschnitt des
Rasters als **Vorschlag aus der Bogenlage, von Hand änderbar**; Abnahmefall **Kleine Scheidegg, mondlose Nacht im
April 2027** (Neumond 7.4.2027; gewählt: Nacht vom 6. auf 7. April, 04:30 MESZ). Kein Download, keine neue
Bibliothek, keine Vertragsänderung, kein neuer Fehlercode.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| UC-02 | Dunkelheitsfenster | astronomische Nacht und Zentrum ohne Mond neben dem Horizont (aus der Himmelsqualität) | `uc02_kleine_scheidegg_night_of_6_april_2027`: Beginn/Ende gegen Meeus (±5 min, Schrittweite) |
| UC-02 / AST-004 | Bogenlage, Bogenneigung | Scheitel, Neigung, Fusspunkte (Horizont, Gelände), Zentrum, Verlauf der Nacht (`pp_skyquality::arch`) | `galactic_orientation_matches_the_independent_reference` (3 Orte, 0,02°), `terrain_feet_lie_on_the_edge` |
| AST-004 | **Abnahme:** ausgewählte Referenzdaten und Standorte ergeben konsistente galaktische Ausrichtung | Band, Äquator, Zentrum im 360°-Horizont aus derselben Kette wie der Sucher | Kleine Scheidegg, Kapstadt, Reykjavík gegen `tests/reference/tools/make_milkyway_uc02.py` |
| UC-02 / CAL-004 | Panorama-Raster mit Überlappung und Reihenfolge | Raster am Himmel mit Umrissen, Spalten je Zeile, Reihenfolge, Aufnahmedauer (`pp_calc::sky_grid`) | `sky_grid_uc02` (Formel, geneigte Zeilen, Umriss, **lückenlose Abdeckung**, Grenzen) |
| UC-02 / CAL-003 | Kameraeinstellungen | NPF und 500er-Regel am Himmelsäquator (strengste Stelle) für die aktive Kombination, Warnung bei zu langer Zeit | Rechner aus Etappe 1 (`cal_acceptance`), hier mit δ = 0° |
| UC-02 | **Abnahme an festem Standort mit Sollwerten** | Abnahmefall Kleine Scheidegg 7.4.2027 | alle drei Tests in `uc02_milky_way.rs`; Handtest unten |

Prüfstand 2026-12-17: `npm run verify` alle 6 Prüfungen grün (Rust 306 Tests, Vitest 94 + 107), App gebaut
(`target/p2/debug/photoplanner-desktop.exe`). Die Oberfläche habe ich nicht selbst am Bildschirm angesehen; das
leistet der Handtest.

## Referenz und Genauigkeit

Unabhängige Rechnung `tests/reference/tools/make_milkyway_uc02.py` (nur Python-Standardbibliothek: Sternzeit
IAU 2006, Präzession IAU 1976, galaktisches System nach Hipparcos, Sonne nach Meeus; ohne Nutation und Aberration,
zusammen < 0,01°):

| Kleine Scheidegg, 7.4.2027 02:30 UTC | Referenz | Kern (ohne Refraktion) |
|---|---|---|
| Galaktischer Nordpol Az / Höhe | 259,112° / 48,073° | innerhalb 0,02° |
| Scheitel Az / Höhe = Neigung | 79,112° / 41,928° | 79,109° / 41,927° |
| Fusspunkte am Horizont (Seite Zentrum zuerst) | Az 169,112° (l 343,7°), 349,112° (l 163,7°) | 169,107°, 349,111° |
| Zentrum Sgr A* Az / Höhe | 156,822° / 10,761° | 156,821° / 10,76° (beobachtet 10,84°) |
| Astronomische Nacht (Sonne −18°) | 19:50:55 – 03:09:28 UTC | 19:55 – 03:05 UTC (5-min-Schritte) |

Kapstadt (15.7.2027 20:00 UTC, Scheitel 82,4° fast senkrecht) und Reykjavík (1.9.2027 23:00 UTC, Zentrum unter dem
Horizont) liegen ebenfalls innerhalb 0,02° bzw. 0,05° (galaktische Länge). Das Band ±10° ist schematisch.

## Was neu ist

- **Kern:** `pp_skyquality::arch` (Bogen, Fusspunkte am Gelände, Vorschlag für den Ausschnitt, Verlauf);
  `pp_calc::sky_grid` (Raster am Himmel, Aufnahmedauer).
- **Tauri:** `milky_way` (Bogen und Verlauf der Nacht mit der Geländekante der Horizontmaske), `sky_grid`.
- **Oberfläche:** im Bereich «Horizont 360°» zwei Schalter «Milchstrasse (Band, Zentrum, Bogen)» und
  «Panorama-Raster»; der Horizont wird dann höher und zeigt Band (violett), Äquator (gestrichelt), Zentrum,
  Scheitel, Fusspunkte am Gelände (Quadrate) und die nummerierten Kacheln als gerade Rahmen (nach dem ersten
  Handtest: Schrift war verzerrt, schräge Trapeze schwer lesbar). Daneben drei Spalten: Bogen, Raster
  (Ausschnitt, Überlappung, Zeilen, Aufnahmedauer), Dunkelheit und Kamera mit dem Verlauf der Nacht.

## Handtest

Sollwerte mit dem Kern gerechnet. Zahlen erscheinen mit Dezimalpunkt. Vorher eine laufende App schliessen und
`C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.

**Ausgangslage:** Standort **Kleine Scheidegg 46,5850° N, 7,9614° O** (Höhenkachel geladen), Zeit **07.04.2027
04:30** (MESZ), Refraktion Standard. Kamera-Kombination **Sony α7R V** + **Objektiv generisch (1–5000 mm)** bei
**35 mm**, **Hochformat**. Im Fotorechner unter «Aufnahme»: ISO **3200**, Zeit **2.5** s, Blende **2.8**; unter
Astro «Pause [s]» **2**; Panorama-Überlappung 30 % (Vorgabe).

**A. Bogen und Dunkelheit**

1. Bereich «Horizont 360°»: unter dem Horizont «Milchstrasse (Band, Zentrum, Bogen)» anhaken. Der Horizont wird
   höher; ein violettes Band zieht sich von Süd-Südost über Ost bis Nord, darüber eine gestrichelte Linie (Äquator),
   Marke «Scheitel» bei Az ≈ 79° und gut 40° Höhe, Kreis «Zentrum» bei Az ≈ 157°, knapp 11° hoch. Das Gelände liegt
   vor dem Band.
2. Spalte «Bogen um 04:30»:
   - Scheitel **Az 79.1° (O), Höhe 41.9°**; Neigung **41.9°** gegen den Horizont (**schräg**);
   - Fusspunkte am Horizont **Az 169.1° (Seite Zentrum) und 349.1°**;
   - am Gelände: zwei Werte (Az, Höhe), jeweils etwas näher am Scheitel als die Fusspunkte am Horizont und auf der
     Geländekante (Mauszeiger im Horizont zeigt die Kante beim selben Azimut);
   - Zentrum **Az 156.8° (SO), Höhe 10.8°**, dazu die Geländekante dort; «sichtbar», wenn 10.8° über der Kante liegt,
     sonst rot «hinter dem Gelände» (Kreis gestrichelt).
3. Spalte «Dunkelheit und Kamera»: astronomische Nacht **21:55–05:05**; Zentrum über 10°, ohne Mond **04:20–05:05**;
   Mond **0 %** beleuchtet. Klick auf «21:55» stellt die Zeit um; zurück auf 04:30.
4. «Verlauf in der Nacht» (alle 30 min von 22:00 bis 05:00): Zeile **02:00** Scheitel **25° / 21°**, Neigung **21°**,
   Zentrum **128° / −5°** (verdeckt); Zeile **04:00** Scheitel **72° / 37°**, Neigung **37°**, Zentrum **151° / 9°**;
   Zeile **05:00** Scheitel **85° / 47°**, Neigung **47°**, Zentrum **163° / 13°**. Der Bogen richtet sich gegen Morgen
   auf. Klick auf «04:00» setzt die Zeit; Band und Kennzahlen folgen. Zurück auf 04:30.
5. **Kamera:** «… 35 mm · f/2.8 · ISO 3200 · 2.5 s»; «NPF **2.92 s** · 500er-Regel **14.2 s** (Himmelsäquator,
   strengste Stelle)». Zeit im Fotorechner auf **20** s: die Zeile wird rot «– eingestellte Zeit ist länger». Zurück
   auf 2.5 s.

**B. Panorama-Raster**

6. «Panorama-Raster» anhaken. Im Raster-Ausschnitt steht der **Vorschlag**: Azimut von **334.1** bis **184.1**,
   Höhe bis **53.9**; «Höhe von» = 2° unter der tiefsten Geländekante zwischen 334° und 184° (über Nord). Text
   «Vorschlag aus dem Bogen (folgt der Zeit).», Breite **209.9°**. Im Horizont erscheinen nummerierte blaue Rahmen
   über dem Bogen.
7. **Eigener Ausschnitt:** Azimut von **330**, bis **190**, Höhe von **0**, bis **90** (jeweils Feld verlassen).
   Erwartung: **17 Aufnahmen in 2 Zeilen** · Bild **37.6° × 54.0°** · Zeilenschritt **36.0°** (**33 %** Überlappung)
   · Aufnahmedauer **1 min 15 s** ohne Schwenken. Tabelle (oben die obere Zeile):
   - Zeile 2: Höhe **63.0°**, **8** Spalten, Schritt **25.6°**, Überlappung **38 %**;
   - Zeile 1: Höhe **27.0°**, **9** Spalten, Schritt **23.3°**, Überlappung **31 %**.
   Text «Eigener Ausschnitt.» mit dem Knopf «Vorschlag übernehmen».
8. Im Horizont: gerade Rahmen 1 bis 9 in der unteren Reihe (Rahmen **1** links bei Az ≈ 347°, links vom
   Nordsprung), 10 bis 17 oben bis an den oberen Rand (Zenit); benachbarte Rahmen überlappen sich. Mauszeiger auf
   Rahmen 1: «Aufnahme 1 (Zeile 1, Spalte 1) · Achse Az 346.9°, Höhe 27.0° · Rahmen 33.7° × 54.0° (schmalste
   Stelle); tatsächlicher Bildrand trapezförmig, Höhe …». Die Schrift im Horizont (Kompass, «Scheitel»,
   «Zentrum», Nummern) ist unverzerrt lesbar.
9. Zeit im Fotorechner **20** s: Aufnahmedauer **6 min 12 s**. Überlappung im Raster auf **20** %: weniger Aufnahmen,
   Überlappungen der Zeilen um 20 % und darüber; zurück auf **30** %.
10. «Vorschlag übernehmen»: wieder 334.1 bis 184.1. Zeit auf **02:00**: der Vorschlag folgt dem Scheitel
    (Az 25.0°, Neigung 21.1°): Azimut von **267.2** bis **142.8**, Höhe bis **33.1**, Breite **235.6°** (Rand
    10°/sin 21.08° = 27.8°).
    Ein eigener Ausschnitt bliebe dagegen stehen.
11. **Ausschalten:** beide Haken weg: der Horizont hat wieder die frühere Höhe ohne Band und Rahmen.

## Abnahme

- Handtest durch den Auftraggeber: **bestanden** (2026-12-17), nach Korrektur von Schrift und Rahmen im Horizont.
- [ADR-0027](adr/0027-milchstrassenbogen-panorama-raster.md) freigegeben (2026-12-17).
- Committet und gepusht auf Anweisung (2026-12-17). UC-02 und UC-03 sind abgenommen; offen ist der Abschluss von P3.
