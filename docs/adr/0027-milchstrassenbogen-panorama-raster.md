# ADR-0027: Milchstrassenbogen im 360°-Horizont und Panorama-Raster am Himmel (UC-02)

Status: **Akzeptiert** (Freigabe durch den Auftraggeber 2026-12-17; P3 Etappe 10)

Bezug: UC-02 «Milchstrassenbogen über Berglandschaft» (Dunkelheitsfenster, Bogenlage, Panorama-Raster,
Kameraeinstellungen), AST-004 (Lage, Bogenneigung, Dunkelheitsfenster; konsistente galaktische Ausrichtung),
CAL-003 (Astrobelichtung), CAL-004 (Panorama-Raster mit Überlappung und Reihenfolge). Baut auf der schematischen
Milchstrasse im Sucher und den Nachtfenstern ([ADR-0020](0020-milchstrasse-himmelsqualitaet.md)), dem Fotorechner
([ADR-0018](0018-fotorechner.md)), dem 360°-Horizont (TER-003) und dem Kameramodell samt Verzeichnung
([ADR-0026](0026-optische-profile-foto-kalibrierung.md)) auf.

## Kontext

Band, Zentrum und Fenster gab es bisher nur im Sucher und als Liste. Für UC-02 braucht es die Lage des ganzen
Bogens über dem Gelände, ein Panorama-Raster, das am Himmel liegt, und daneben Dunkelheit und Belichtung.
Entscheide des Auftraggebers vom 2026-12-17: Planung **im 360°-Horizont** mit Panorama-Raster; Ausschnitt als
**Vorschlag aus der Bogenlage, von Hand änderbar**; Abnahme an der **Kleinen Scheidegg in einer mondlosen Nacht
im April 2027** (Neumond 7.4.2027, Bogen am Morgen). Keine neuen Daten, keine neue Bibliothek.

## Entscheidung

1. **Bogenlage im Kern** (`pp_skyquality::arch`): galaktischer Äquator und Bandränder (b = ±10°, schematisch) im
   Schritt 1° als scheinbare Örter (gleiche Kette wie der Sucher: SOFA `g2icrs`, `StarFrame`), beobachtete Höhe im
   gewählten Refraktionsmodell. Kennzahlen:
   * **Scheitel** = höchster Punkt des Äquators (Raster 1°, dann goldener Schnitt); geometrisch 90° − |h_P| bei
     Azimut A_P + 180° (galaktischer Nordpol P). Die Aberration verformt den Kreis um höchstens 20″; massgebend ist
     der Punkt auf dem gezeichneten Äquator, die Polformel steht als `poleTiltDeg` daneben.
   * **Neigung** gegen den Horizont = Scheitelhöhe ohne Refraktion (Winkel zwischen Bogen und Horizont an den
     Fusspunkten; 90° = senkrecht).
   * **Fusspunkte** am mathematischen Horizont (Höhe 0° geometrisch, Bisektion), Seite des Zentrums zuerst; an der
     Geländekante als Schnitt der beobachteten Äquatorhöhe mit der Horizontmaske, vom Scheitel aus gesucht.
   * **Zentrum** (Sgr A*) mit Geländekante und «sichtbar / hinter dem Gelände».
   * **Verlauf** der Nacht im Schritt 15 min (Scheitel, Neigung, Zentrum), Befehl `milky_way`.
2. **Vorschlag für den Ausschnitt:** von Scheitel − 90° − r bis Scheitel + 90° + r mit r = 10° / sin(Neigung)
   (halbe Bandbreite längs des Horizonts, höchstens 30°); unten 2° unter der tiefsten Geländekante in diesem
   Bereich (ohne Gelände −2°, nicht unter −10°), oben Bandrand über dem Scheitel + 2° (höchstens 90°). Der
   Vorschlag folgt der Zeit, bis eigene Werte eingegeben sind; «Vorschlag übernehmen» kehrt zurück.
3. **Raster am Himmel** (`pp_calc::sky_grid`, Befehl `sky_grid`): Zeilen wie der Panorama-Rechner
   (`grid_axis` mit dem tatsächlichen vertikalen Bildwinkel und der Überlappung des Rechners). Ein nach oben
   geneigtes Bild ist unten schmaler; die **Spalten werden je Zeile** aus der schmalsten Azimutbreite zwischen
   linkem und rechtem Bildrand bestimmt (9 Punkte je Rand, über die Kameraprojektion samt Verzeichnung), damit die
   Überlappung über die ganze Bildhöhe hält. Jede Aufnahme kommt mit Achse und **tatsächlichem Umriss** (32 Punkte
   auf dem Bildrand). Reihenfolge: Zeile für Zeile von unten, in der Zeile im Uhrzeigersinn; Roll 0°. Aufnahmedauer
   = n·t + (n − 1)·Pause (Belichtung und Pause aus dem Fotorechner, ohne Schwenkzeit).
4. **Darstellung:** Der 360°-Horizont zeigt auf Wunsch Band, Äquator, Zentrum, Scheitel, Fusspunkte und die
   Kacheln; die Höhenachse reicht dann bis über den Bogen, das Gelände liegt davor, die Zeichnung wird höher
   (420 statt 230 px). Kacheln als **gerade Rahmen** (Entscheid des Auftraggebers vom 2026-12-17 nach dem ersten
   Handtest): Breite = schmalste Azimutbreite des Bildes in seiner Zeile, Höhe = vertikaler Bildwinkel; der
   tatsächliche, trapezförmige Bildrand bleibt im Ergebnis und steht im Mauszeiger-Hinweis. Daneben: Bogenlage,
   Raster-Ausschnitt und Zeilen, Dunkelheitsfenster und Zentrum ohne Mond (aus der Himmelsqualität),
   Kameraeinstellungen mit NPF und 500er-Regel **am Himmelsäquator** (δ = 0°, strengste Stelle des Bogens) für die
   aktive Kombination, Verlauf der Nacht (alle 30 min, Klick setzt die Zeit).

## Nachweise

- `crates/skyquality/tests/uc02_milky_way.rs` (**Abnahme UC-02**, AST-004): Pol, Scheitel, Neigung, Fusspunkte und
  Zentrum an drei Orten (Kleine Scheidegg 7.4.2027 02:30 UTC, Kapstadt, Reykjavík) gegen die unabhängige Rechnung
  `tests/reference/tools/make_milkyway_uc02.py` (eigene Sternzeit, Präzession IAU 1976, galaktisches System nach
  Hipparcos; Toleranz 0,02°, galaktische Länge 0,05°); Fusspunkte an einer Geländekante; Dunkelheitsfenster gegen
  die Sonnenformel nach Meeus (±5 min, Schrittweite der Fenster); Verlauf gleich dem Einzelzeitpunkt.
- `crates/calc/tests/sky_grid_uc02.rs`: waagrechte Zeile gleich der Rechnerformel, geneigte Zeilen mit der
  geschlossenen Breite 2·atan(b / (f·cos e + h·sin|e|)), Umriss auf dem Bildrand (auch mit Verzeichnung),
  **lückenlose Abdeckung** des Ausschnitts im 0,5°-Raster (über den Nordsprung, als Ring, über den Zenit),
  Aufnahmedauer, Grenzen.
- Vitest `milkyWay.test.ts` (Nordsprung, Flächen, Verlauf, Ausschnitt).

## Folgen

- Keine Vertragsänderung: Ein- und Ausblenden der Ebenen und ein eigener Ausschnitt gelten für die Sitzung; die
  Überlappung ist die des Fotorechners und wird mit dem Projekt gespeichert.
- Das Band ist schematisch (±10°); die tatsächliche Helligkeitsverteilung der Milchstrasse ist nicht abgebildet.
- Der Panorama-Rechner (CAL-004) bleibt bei seinem gleichmässigen Raster; das Raster am Himmel ist die genauere
  Fassung für einen konkreten Ausschnitt und kann je Zeile mehr Spalten haben.

## Verworfen

- **Gleich viele Spalten in jeder Zeile** (wie der Rechner): lässt bei geneigten Zeilen unten Lücken zwischen den
  Bildern.
- **Ausschnitt nur automatisch oder nur von Hand:** vom Auftraggeber nicht gewählt.
- **Tatsächlicher Bildrand als Rahmen in der Karte:** in der Azimut-Höhen-Karte schräge Trapeze, schwer lesbar
  (Handtest); die Rechnung (Spalten, Abdeckung) nutzt ihn weiterhin.
