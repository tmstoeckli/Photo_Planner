# P3 – Übersicht: Astrofotografie und Fotorechner

**P3 abgeschlossen und abgenommen (2026-12-17):** [p3-abschlussbericht.md](p3-abschlussbericht.md).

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
| VIS-002 | Optische Profile: Verzeichnung, Fokus-Breathing, tatsächlicher Bildwinkel über optionale Kalibrierungsprofile; fehlende Daten nicht ohne Kennzeichnung schätzen | Profil ein/aus zeigt erwartete, reproduzierbare Projektion |
| VIS-004 | Himmelsprojektion: Sterne, Milchstrasse, Deep-Sky, Sternenspuren und Finsternisse im Sucher; Darstellungsparameter steuern nur die Helligkeit | Umschalten der Visualisierung verändert keine berechneten Koordinaten |
| VIS-007 | Komposition und Export: Drittelregel, Goldener Schnitt, Hilfslinien, Zielpositionen, Vorlagen, Hoch-/Querformat, Vorschau mit optionalen Metadaten | PNG/JPEG-Ausgabe stimmt mit dem Sucherframing überein |
| CAM-003 | EXIF und Kalibrierung: Import mit Zeit-, Zeitzonen- und Objektivkonflikten, Ergänzen von Hand, eigene Korrekturprofile | importiertes Foto erstellt eine bearbeitbare Planung ohne stilles Überschreiben |

VIS-002, VIS-004, VIS-007 und CAM-003 fehlten im ursprünglichen Etappenplan; sie folgen im Nachtrag (Etappen 7–10,
Abschnitt 5). Ausgangskriterium P3 laut Pflichtenheft: **UC-02 und UC-03 abgenommen**.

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
| 7 Sternspuren und Finsternisse (VIS-004) | **abgenommen** (Handtest bestanden 2026-12-17), committet und gepusht; [ADR-0024](adr/0024-finsternisse-sternspuren.md) freigegeben (2026-12-17) | [p3-etappe7-bericht.md](p3-etappe7-bericht.md) |
| 8 Komposition und Export (VIS-007) | **abgenommen** (Handtest bestanden 2026-12-17), committet und gepusht; [ADR-0025](adr/0025-komposition-export.md) freigegeben (2026-12-17) | [p3-etappe8-bericht.md](p3-etappe8-bericht.md) |
| 9 Optische Profile und Foto-Kalibrierung (VIS-002, CAM-003) | **abgenommen** (Handtest bestanden 2026-12-17), committet und gepusht; [ADR-0026](adr/0026-optische-profile-foto-kalibrierung.md) freigegeben (2026-12-17) | [p3-etappe9-bericht.md](p3-etappe9-bericht.md) |
| 10 UC-02 Milchstrassenbogen (AST-004, CAL-003, CAL-004) | **abgenommen** (Handtest bestanden 2026-12-17), committet und gepusht; [ADR-0027](adr/0027-milchstrassenbogen-panorama-raster.md) freigegeben (2026-12-17) | [p3-etappe10-bericht.md](p3-etappe10-bericht.md) |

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
| 2026-12-17 | Verzeichnung: Eingabe | **k1–k3 oder «% in der Sensorecke»** je Brennweite (Brown-Conrady radial, r = 1 in der Sensorecke) |
| 2026-12-17 | Verzeichnung: Zoom | **linear interpoliert** zwischen zwei Einträgen, gekennzeichnet; ausserhalb «keine Angabe» |
| 2026-12-17 | Planung aus Foto | **neue Variante** im selben Projekt, dem Einsatz und dem Foto zugeordnet |
| 2026-12-17 | Korrekturprofile | **Profile in der App** (lokale Datenbank), im Einsatz gewählt, Kopie der Werte im Einsatz |
| 2026-12-17 | UC-02: Raster-Ausschnitt | **Vorschlag aus der Bogenlage**, von Hand änderbar |
| 2026-12-17 | UC-02: Abnahmefall | **Kleine Scheidegg**, mondlose Nacht im **April 2027** (Neumond 7.4.2027; Nacht 6./7. April, 04:30 MESZ) |
| 2026-12-17 | Abschluss P3 | **abgenommen**; Abweichungen in den **P4-Backlog**; HTTPS-Lizenzen **bestätigt** |

## 4. Offen aus P2

- **Protomaps:** Lizenzentscheid zu Grundkarte und Schriften am 2026-12-17 bestätigt (erledigt).
- **HTTPS-Bibliotheken:** neue freizügige Lizenzen (ISC, BSD-3, Zlib, CDLA-Permissive-2.0, Unicode-3.0) vom
  Auftraggeber am 2026-12-17 bestätigt (erledigt).
- **Sony-Profile:** Die Werte werden später zusammen mit weiteren Daten geprüft.
- **Geoidgitter:** Der Entscheid lautet weiterhin «später».
- **Zurückgestellt:** Sichtkegel und Kartenrotation, zweite Karte als eigenes Fenster, Favoriten und Notizen
  (Favoriten und Notizen in Etappe 6 umgesetzt), GPS.
- **swisstopo:** Lizenz der freien Daten vom Auftraggeber am 2026-12-17 bestätigt (erledigt); echte Daten brauchen eine eigene Download-Freigabe.

## 5. Nachtrag (Etappen 7–10)

Abgleich mit dem Pflichtenheft am 2026-12-17: Die Etappen 1–6 sind abgenommen, P3 aber noch nicht. Offen sind VIS-002,
VIS-004 (Sternspuren, Finsternisse), VIS-007 und der Rest von CAM-003 (EXIF-Import in Einsätze gibt es seit
Etappe 6) sowie die Abnahme von UC-02. Keine neuen Daten und keine neuen Bibliotheken geplant.

| Etappe | Inhalt | Anforderungen | Abnahme |
|---|---|---|---|
| 7 | **Himmelsprojektion vervollständigen:** Sternspuren im Sucher (Bögen für die Belichtungsdauer aus dem Astro-Rechner, Startracker berücksichtigt); Sonnen- und Mondfinsternisse selbst berechnet (Suche über Jahre, Kontaktzeiten, Bedeckungsgrad bzw. Kern-/Halbschatten am Standort, Höhe/Azimut), in Ereignisliste und Sucher; Test, dass Darstellungsschalter keine Koordinaten ändern | VIS-004 | Umschalten der Darstellung ändert keine berechneten Koordinaten; Finsternisse gegen veröffentlichte NASA-Werte (nur Testsollwerte) |
| 8 | **Komposition und Export:** Hilfslinien Drittel, Goldener Schnitt, Diagonalen, Mitte, Horizont-Waage; Zielposition (Ziel auf Drittelpunkt o. Ä. legen, Ausrichtung wird berechnet); Vorlagen; Hoch-/Querformat; Export PNG und JPEG genau im Sucherformat (wählbare Breite), optional Infozeile im Bild und Angaben als Metadaten in der Datei | VIS-007 | Exportiertes Bild stimmt mit dem Sucherframing überein (Pixelvergleich der Lage von Ziel, Horizont und Rahmen) |
| 9 | **Optische Profile und Foto-Kalibrierung:** Verzeichnung im Objektivprofil (radial k1–k3 oder % am Rand, eigene Werte; ohne Werte «keine Angabe»), Profil ein/aus im Sucher; Planung aus einem Foto (Standort, Zeit, Kamera/Objektiv, Richtung aus EXIF, fehlende Felder von Hand); Objektivkonflikt EXIF ↔ Profil sichtbar; eigene Korrekturprofile (Zeitversatz der Kamera, Richtungskorrektur) | VIS-002, CAM-003 | Profil ein/aus zeigt erwartete, reproduzierbare Projektion; importiertes Foto erstellt eine bearbeitbare Planung ohne stilles Überschreiben |
| 10 | **UC-02 Milchstrassenbogen:** Band und galaktisches Zentrum im 360°-Horizont, Panorama-Raster des Rechners als Kacheln darüber, Dunkelheitsfenster und Kameraeinstellungen daneben; Abnahme UC-02 an festem Standort mit Sollwerten | UC-02 (AST-004, CAL-003, CAL-004) | UC-02 abgenommen; danach Abschluss P3 |

Entscheide des Auftraggebers vom 2026-12-17:

| Thema | Entscheid |
|---|---|
| Finsternisse | **selbst berechnen** aus den vorhandenen Ephemeriden (Sonnen- und Mondfinsternisse), geprüft gegen veröffentlichte NASA-Werte |
| Verzeichnung | **eigene Werte eingeben** im Objektivprofil; keine Datenbank, keine Kalibrierung aus Fotos |
| Export | **PNG und JPEG mit Infozeile** (optional) und Metadaten in der Datei |
| UC-02 | Planung **im 360°-Horizont** mit Panorama-Raster |

Jede Etappe beginnt nur auf Auftrag; Commit und Push nur auf Anweisung.
