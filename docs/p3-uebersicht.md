# P3 – Übersicht: Astrofotografie und Fotorechner

Stand: 2026-12-15. P2 ist abgeschlossen (Etappen 1–5, Commit `64b1753`, gepusht). Quelle der Anforderungen:
Pflichtenheft (Zielphase P3, alle MUSS). Lizenzgrundlage: [p3-lizenzvergleich.md](p3-lizenzvergleich.md).

## 1. Anforderungen in P3

| ID | Thema | Abnahmekriterium (Pflichtenheft) |
|---|---|---|
| CAL-001 | Schärfentiefe und Fokus: Schärfentiefe, Hyperfokaldistanz, Nah- und Fernpunkt, Zerstreuungskreis, Positionen fürs Fokus-Stacking, Darstellung der Tiefe | Formeln, Einheiten, Grenzfälle und Annahmen dokumentiert |
| CAL-002 | Belichtung und ND: EV, ND-Filter einzeln und kombiniert, Bulb, HDR-Reihen, Dynamikumfang | 1/125 s mit ND 10 Stops ergibt 8,192 s |
| CAL-003 | Astrobelichtung: 500er- und NPF-Regel, Sternpunkt-Toleranz, Länge der Sternenspuren, Sequenzen, Startracker, Bildfeldrotation | Vergleich von Sensoren und Brennweiten reproduzierbar |
| CAL-004 | Panorama, Zeitraffer, Speicher: Raster mit Überlappung, Intervall, Videodauer, Speicherbedarf | unmögliche Intervalle und fehlende Kameradaten werden geprüft |
| CAL-005 | Gemeinsame Rechenbasis: Alle Rechner lesen Projekt, Kamera, Standort und Zeit; Ergebnisse als Varianten | Objektivwechsel aktualisiert Bildwinkel, Panorama und Astrozeit gemeinsam |
| CAM-002 | Zubehör und Aufnahmeprofile | mehrere Kamera-Objektiv-Kombinationen im selben Projekt vergleichbar |
| AST-005 | Sternhimmel und Kataloge, Sternbilder, Grenzhelligkeit | Katalogobjekte nach ID suchbar und korrekt im Sucher projiziert |
| AST-004 | Milchstrasse und galaktisches Zentrum | Referenzdaten ergeben eine stimmige galaktische Ausrichtung |
| AST-008 | Himmelsqualität: Dunkelheit, Mondstörung, Lichtverschmutzung, Bortle-Klasse | Schätzungen gekennzeichnet, Einzelkriterien sichtbar |
| AST-006 | Deep-Sky: Messier, NGC/IC, Bildfeld, Sichtbarkeitsfenster | UC-03 liefert Objektposition und Bildausschnitt aus dem Kameraprofil |
| TER-004 | Gebäude und Vegetation als getrennte Hindernis-Ebenen | ohne Ebene keine Behauptung freier Sicht |
| PRJ-001 | Projektorganisation: Ordner, Tags, Favoriten, Varianten, Notizen, Checklisten, Einsätze | Checkliste, Varianten und EXIF-Daten bleiben pro Einsatz zugeordnet |

## 2. Etappenplan

| Etappe | Inhalt | Anforderungen | Neue Daten |
|---|---|---|---|
| 1 | Fotorechner und Zubehör | CAL-001…005, CAM-002 | keine |
| 2 | Sterne und Sternbilder im Sucher | AST-005 | Hipparcos, d3-celestial |
| 3 | Milchstrasse und Himmelsqualität | AST-004, AST-008 | Falchi-Atlas (Ausschnitt) |
| 4 | Deep-Sky (UC-03) | AST-006 | OpenNGC |
| 5 | Gebäude und Vegetation | TER-004 | OSM (vorhanden); optional swisstopo, ETH Canopy Height |
| 6 | Projektorganisation und Einsätze | PRJ-001 | keine (EXIF aus eigenen Fotos) |

Jeder Download wird zu Beginn der jeweiligen Etappe einzeln beim Auftraggeber angefragt.

### Stand der Etappen

| Etappe | Stand | Bericht |
|---|---|---|
| 1 Fotorechner und Zubehör | **abgenommen** (Handtest bestanden 2026-12-16), committet und gepusht; [ADR-0018](adr/0018-fotorechner.md) freigegeben (2026-12-16) | [p3-etappe1-bericht.md](p3-etappe1-bericht.md) |
| 2 Sterne und Sternbilder im Sucher | **abgenommen** (Handtest bestanden 2026-12-16), committet und gepusht; [ADR-0019](adr/0019-sternhimmel.md) freigegeben (2026-12-16) | [p3-etappe2-bericht.md](p3-etappe2-bericht.md) |
| 3 Milchstrasse und Himmelsqualität | **abgenommen** (Handtest bestanden 2026-12-17, ohne Atlas-Import), committet und gepusht; [ADR-0020](adr/0020-milchstrasse-himmelsqualitaet.md) freigegeben (2026-12-17); Falchi-Atlas folgt (Anfrage durch den Auftraggeber) | [p3-etappe3-bericht.md](p3-etappe3-bericht.md) |
| 4 Deep-Sky (UC-03) | **abgenommen** (Handtest bestanden 2026-12-17), committet und gepusht; [ADR-0021](adr/0021-deep-sky.md) freigegeben (2026-12-17) | [p3-etappe4-bericht.md](p3-etappe4-bericht.md) |
| 5 Gebäude und Vegetation | **abgenommen** (Handtest bestanden 2026-12-17), committet und gepusht; [ADR-0022](adr/0022-gebaeude-vegetation.md) freigegeben (2026-12-17) | [p3-etappe5-bericht.md](p3-etappe5-bericht.md) |
| 6 Projektorganisation und Einsätze | **abgenommen** (Handtest bestanden 2026-12-17), committet und gepusht; [ADR-0023](adr/0023-projektorganisation-einsaetze.md) freigegeben (2026-12-17) | [p3-etappe6-bericht.md](p3-etappe6-bericht.md) |

## 3. Entscheide

| Datum | Frage | Entscheid |
|---|---|---|
| 2026-12-15 | Kommerzieller Vertrieb | **nein, nicht kommerziell**. NC-Daten erlaubt, als austauschbare Pakete mit Kennzeichnung «NC» im Register |
| 2026-12-15 | Etappenplan | **wie oben** (Rechner zuerst) |
| 2026-12-15 | Sternkatalog | **Hipparcos** (CC BY-NC 3.0 IGO); Gaia-Auszug für schwache Sterne optional später |
| 2026-12-15 | Sternbilder | **d3-celestial** (BSD-3) für Linien und Grenzen |
| 2026-12-15 | Deep-Sky | **OpenNGC** (CC BY-SA 4.0) |
| 2026-12-15 | Milchstrasse | **schematisch**, ohne Bilddaten |
| 2026-12-15 | Himmelsqualität | **Falchi-Atlas** (CC BY-NC 4.0), regionale Ausschnitte; Bortle-Klasse als Schätzung mit Einzelkriterien |
| 2026-12-15 | Gebäude/Vegetation | **OSM-Gebäude** aus den Paketen; Schweiz optional **swisstopo** (frei, «© swisstopo»); Vegetation **ETH Canopy Height** (CC BY 4.0); ohne Daten «Abdeckung unbekannt» |
| 2026-12-15 | Zubehör (CAM-002) | **Telekonverter, ND- und Polfilter, Filterhalter, Stativ und Kopf, Startracker, Adapter**. Mitgelieferte generische Aufnahmeprofile je Fotoart (Landschaft, Mond, Milchstrasse, Sternspuren, Zeitraffer) mit ISO, Zeit, Blende, Fokus, Weissabgleich, RAW/JPEG; alles einstellbar |
| 2026-12-15 | Rechner-Konventionen | Zerstreuungskreis **Sensordiagonale ÷ 1500** (einstellbar); **vollständige NPF-Regel** (Pixelgrösse, Blende, Brennweite, Deklination) als Vorgabe, 500er-Regel zum Vergleich; Sternpunkt-Toleranz einstellbar |
| 2026-12-16 | Downloads Etappe 2 | **freigegeben**: hip_main.dat + ReadMe (53,3 MB, CDS-Spiegel vizier.cfa.harvard.edu), d3-celestial-Sternbilder (3 Dateien, 125 KB), IAU-Namensliste IAU-CSN.txt (72 KB) |
| 2026-12-16 | Sternkatalog in der App | **Paket in der App** wie Karten und Höhenmodell: Download nach Bestätigung oder Import, Umwandlung in ein kompaktes Paket (NC); Sternbilder und Namen mitgeliefert |
| 2026-12-16 | Sternnamen | **IAU-Namensliste** (WGSN, CC BY; Lizenz im Dateikopf geprüft, vom Auftraggeber am 2026-12-17 bestätigt) |
| 2026-12-17 | Falchi-Atlas beschaffen | GFZ gibt den Atlas nur über ein Anfrageformular frei: **Auftraggeber stellt die Anfrage**, die App **importiert Gebiete aus seiner Datei** (kein Download durch die App) |
| 2026-12-17 | Milchstrasse im Sucher | **Band ±10° und Zentrum** (Sgr A*), dazu Höhe/Azimut und Fenster der Nacht |
| 2026-12-17 | Downloads Etappe 4 | **freigegeben**: OpenNGC v20260501 (GitHub mattiaverga/OpenNGC): NGC.csv, addendum.csv, NGC_guide.txt (zusammen ≈ 3,9 MB); Lizenz CC BY-SA 4.0 an der Quelle geprüft, vom Auftraggeber bestätigt (2026-12-17) |
| 2026-12-17 | Deep-Sky in der App | **mitliefern** (Auszug); **alle** echten Objekte, Umriss als **Ellipse**; Mindesthöhe im Sichtbarkeitsfenster **30°** (einstellbar) |
| 2026-12-17 | Downloads Etappe 5 | **freigegeben («Nur Ausschnitt»)**: ETH Global Canopy Height 2020, Kachel N45E006, nur 46,55–46,85° N / 7,70–8,00° O per Range-Anfragen (5,5 MB geladen); Lizenz CC BY 4.0, vom Auftraggeber bestätigt (2026-12-17) |
| 2026-12-17 | Protomaps-Lizenz | Grundkarte (`protomaps-basemap`) und Schriften (`protomaps-fonts`) **bestätigt**; weiterhin als Paket geladen, nicht mitgeliefert |
| 2026-12-17 | Gebäude und Vegetation | Gebäude **OSM aus der Grundkarte** (Höhe aus OSM, sonst 10 m «geschätzt»); Vegetation als **Paket per Download**; Reichweite **Gebäude 2 km, Bewuchs 1 km** |
| 2026-12-15 | Projektorganisation | Ordner, Tags, Favoriten, Varianten, Notizen, Checklisten und Einsätze; **EXIF aus eigenen Fotos einlesen** (freizügig lizenzierte Rust-Bibliothek, Eintrag ins Register) |
| 2026-12-17 | EXIF-Bibliothek | **kamadak-exif 0.6.2** mit mutate_once 0.1.2 (beide BSD-2-Clause) freigegeben |
| 2026-12-17 | Fotos im Einsatz | **nur EXIF-Werte und Dateipfad**; kein Bild, keine Vorschau |
| 2026-12-17 | Projektgliederung | **Ordnerpfad je Projekt** (beliebig tief) mit Kategorie, Tags und Favorit; Projektliste als Ordnerbaum mit Suchfilter; keine Unterprojekte |
| 2026-12-17 | Einsätze | **Einsatz im Projekt** mit Datum, Status, Varianten, Checkliste, Zeitablauf, Notizen und Fotos; dazu Checklisten-Vorlagen |

## 4. Offen aus P2

- **Protomaps:** Lizenzentscheid zu Grundkarte und Schriften am 2026-12-17 bestätigt (erledigt).
- **HTTPS-Bibliotheken:** Die Bestätigung der neuen freizügigen Lizenzen (ISC, BSD-3, Zlib, CDLA-Permissive-2.0)
  steht aus.
- **Sony-Profile:** Die Werte werden später zusammen mit weiteren Daten geprüft.
- **Geoidgitter:** Der Entscheid lautet weiterhin «später».
- **Zurückgestellt:** Sichtkegel und Kartenrotation, zweite Karte als eigenes Fenster, Favoriten und Notizen
  (Favoriten und Notizen in Etappe 6 umgesetzt), GPS.
- **swisstopo:** Lizenz der freien Daten vom Auftraggeber am 2026-12-17 bestätigt (erledigt); echte Daten brauchen eine eigene Download-Freigabe.
