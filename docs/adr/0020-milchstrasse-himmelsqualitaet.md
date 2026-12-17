# ADR-0020: Milchstrasse schematisch, Himmelsqualität mit Einzelkriterien, Falchi-Atlas als importierter Ausschnitt

Status: **Vorgeschlagen** (P3 Etappe 3, 2026-12-17; Freigabe durch den Auftraggeber ausstehend)

Bezug: AST-004, AST-008; baut auf [ADR-0016](0016-offline-pakete.md) (Pakete) und
[ADR-0019](0019-sternhimmel.md) (Sternörter im Sucher) auf.

## Kontext

- AST-004: Milchstrasse und galaktisches Zentrum. Abnahme: «Referenzdaten ergeben eine stimmige galaktische
  Ausrichtung».
- AST-008: Himmelsqualität (Dunkelheit, Mondstörung, Lichtverschmutzung, Bortle-Klasse). Abnahme: «Schätzungen
  gekennzeichnet, Einzelkriterien sichtbar».

Entscheide des Auftraggebers:

- 2026-12-15: Milchstrasse **schematisch** ohne Bilddaten; Himmelsqualität mit dem **Falchi-Atlas**
  (CC BY-NC 4.0) als regionale Ausschnitte, Bortle-Klasse als Schätzung mit Einzelkriterien.
- 2026-12-17: Die GFZ gibt den Atlas (GeoTIFF, 2,9 GB) nur über ein Anfrageformular mit Personendaten frei.
  Der Auftraggeber stellt die Anfrage selbst; die App **importiert aus der Datei des Benutzers** («Import, Datei
  folgt»). Darstellung im Sucher: **Band und Zentrum**.

## Entscheidung

1. **Galaktische Koordinaten** (`pp-astro::galactic`): IAU 1958 in der Hipparcos-Realisierung über SOFA
   `g2icrs`/`icrs2g`. Galaktisches Zentrum = **Sgr A\*** (ICRS 266,416 837°, −29,007 811°). Nachweis: Pol und
   Ursprung nach Hipparcos-Katalog (< 0,4″), Sgr A\* bei l = 359,944°, b = −0,046°.
2. **Milchstrasse im Sucher** (`compose_sky`, Schalter `milkyWay`, Vorgabe an): Band ±10° galaktischer Breite
   als Vierecke in 2°-Schritten, galaktischer Äquator als gestrichelte Linie, Zentrum als Kreuz mit Beschriftung.
   Gleiche Örter, Refraktion und Projektion wie die Sterne; das Gelände überdeckt das Band. Abnahmetest: Zentrum
   gegen SOFA `atco13` (< 2″), Ausrichten zentriert es, der Äquator läuft durch die Bildmitte.
3. **Himmelsqualität** (neuer Crate `pp-skyquality`), Einzelkriterien mit Bewertung gut/mittel/schlecht/unbekannt:

   | Kriterium | Grösse | gut | mittel | schlecht |
   |---|---|---|---|---|
   | Dunkelheit | Sonnenhöhe (Mitte, ohne Refraktion) | < −18° | −18° … −12° | darüber |
   | Mond | Höhe, beleuchteter Anteil | unter dem Horizont (< −0,833°) oder ≤ 10 % | ≤ 40 % | > 40 % |
   | Lichtverschmutzung (**Schätzung**) | Bortle-Näherung | 1–3 | 4–5 | 6–9 |
   | Galaktisches Zentrum | beobachtete Höhe | ≥ 20° | ≥ Mindesthöhe (10°) | darunter |

   Gesamtbewertung (**Schätzung**) = schlechtestes der Kriterien Dunkelheit, Mond, Lichtverschmutzung; ohne Atlas
   nur Dunkelheit und Mond, mit Hinweis. Fenster der Nacht (12 Uhr bis 12 Uhr lokal, 5-min-Schritte):
   astronomische Nacht, Zentrum über der Mindesthöhe bei Nacht, dasselbe ohne störenden Mond, Höchststand.
4. **Lichtverschmutzung**: Atlaswert = künstliche Zenit-Leuchtdichte L [mcd/m²]. Natürlicher Himmel 0,171 mcd/m²
   (22,0 mag/″², wie im Atlas). Himmelshelligkeit m = −2,5 · log₁₀((L + 0,171) / 108 000 000).
   Bortle-Näherung aus m: ≥ 21,99 → 1; ≥ 21,89 → 2; ≥ 21,69 → 3; ≥ 20,49 → 4; ≥ 19,50 → 5; ≥ 18,94 → 6;
   ≥ 18,38 → 7; ≥ 17,80 → 8; sonst 9. Die Bortle-Skala ist visuell definiert; diese Zuordnung ist eine
   verbreitete Näherung und wird überall als Schätzung gekennzeichnet.
5. **Import des Atlas** (`pp-geo::read_geotiff_window`, `pp-offline::lightpollution`): Aus dem GeoTIFF werden nur
   die Streifen bzw. Kacheln des gewählten Gebiets gelesen (Float32/Int16/UInt16, WGS 84, PixelIsArea oder
   PixelIsPoint, NoData → fehlend). Paket `falchi.lightpollution.<Hash des Gebiets>` mit `lightpollution.bin`
   (Kennung `PPLPA001`, Kopf mit Rastergeometrie, Werte f32 Süd→Nord), Ebene `lightpollution`,
   Register `falchi-atlas`, höchstens 1,5 Mio. Zellen (≈ 10° × 10°). Raster ohne 30″-Zellen werden als «nicht der
   Atlas» abgewiesen. Abfrage: Zelle, in der der Ort liegt
   (keine Interpolation, Atlaszellen sind Flächenwerte); bei mehreren Paketen das kleinste Gebiet.
6. **Tauri**: `sky_quality` (Standort, Zeitpunkt, Datum der Nacht, Refraktion) → `CalculationResult` mit
   Quellen (SOFA; Falchi nur wenn verwendet) und Warnung «Schätzung»; `lightpollution_import` (Datei, Gebiet, Name).
7. **Oberfläche**: Panel «Himmelsqualität und Milchstrasse» (Kriterien, Gesamtbewertung mit Kennzeichnung
   «Schätzung», Fenster mit anklickbaren Zeiten), Schalter «Milchstrasse» und «Sucher ausrichten» auf das Zentrum
   unter dem Sucher, Abschnitt «Lichtverschmutzung (Falchi-Atlas)» bei den Offline-Paketen.

## Konsequenzen

- Bis die Atlasdatei vorliegt, ist der Import nur mit synthetischen Daten geprüft (gleiche Struktur: 30″,
  Float32, Streifen, PixelIsArea, WGS 84). Weicht die echte Datei ab (z. B. andere Georeferenz-Schlüssel), meldet
  der Import den Grund; dann ist eine Anpassung nötig.
- Die Atlaswerte stammen aus VIIRS 2014 und gelten für den Zenit bei klarem Himmel; Horizontaufhellung,
  LED-Umstellungen seit 2014, Wolken und Luftfeuchte sind nicht enthalten.
- Das Band ±10° ist ein Schema: Die sichtbare Milchstrasse ist ungleichmässig breit und hell.
- Fenstergrenzen sind auf ±5 min genau; für die Planung genügt das.
