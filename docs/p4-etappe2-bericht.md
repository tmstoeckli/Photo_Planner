# P4 Etappe 2 – Bericht (Import und Export, PRJ-002)

Auftrag: P4 Etappe 2 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0030](adr/0030-import-export.md) (**akzeptiert**, Freigabe 2026-12-18).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfrage zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| Projekt-JSON | **JSON-Datei mit Hülle** (`*.ppproj.json`): Format, Exportversion, Programmversion, Zeitpunkt UTC, Prüfsumme; Fotos als Pfadverweise, fehlende Dateien werden gemeldet; gleiche ID → «als Kopie» oder «ersetzen» |
| PDF | **eigener PDF-Schreiber** (keine Bibliothek) |
| Inhalte | GPX/KML mit Import der Punkte als Standort oder Ziel; KML mit Sichtlinien und Bildwinkel; CSV mit UTC, Ortszeit, WGS84 und LV95; ICS in UTC |
| Referenz | **XSD-Schemas + Python-Prüfung**: offizielle Schemas GPX 1.1 und KML 2.2 (mit Atom, xAL) heruntergeladen, Prüfung mit lxml; eigener ICS-Leser |

Keine neue Bibliothek (`sha2`, `serde_json`, `chrono` waren schon im Bestand). Download: vier XSD-Dateien, zusammen
169 314 Byte, nur als Prüfmittel unter `tests/reference/schemas/p4-exchange/` (Register `xml-schemas-gpx-kml`,
Status **offen**, weil die Lizenzangaben der Schemas noch nicht im Einzelnen bestätigt sind; nicht ausgeliefert).
Neue Fehlercodes: `E_EXCHANGE_INVALID_INPUT`, `E_EXCHANGE_FORMAT`, `E_EXCHANGE_NEWER_VERSION`,
`E_EXCHANGE_CHECKSUM`, `E_EXCHANGE_IO` ([fehlercodes.md](fehlercodes.md)). Keine Vertragsänderung.

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| JSON vollständig und versioniert | Hülle `photoplanner-pro/project-export` v1 mit Projekt v1 und SHA-256 der kanonischen Form (`pp_exchange::envelope`) | `project_export_round_trip_for_all_contract_fixtures` (alle sechs Projekt-Fixtures, Rust); Vitest «Projekt-Roundtrip» (Datei → App-Zustand → Datei ohne Verlust, zweiter Durchgang unverändert); Prüfsumme unabhängig mit Python nachgerechnet |
| Roundtrip | Import: Format, Versionen, Prüfsumme (Kern), Vertrag und Migration (Zod), Vorschau, «Kopie»/«ersetzen» | wie oben; dabei zwei bestehende Verluste behoben (Höhenbezug LN02 → EGM2008, Ende des Zeitfensters) |
| GPX (CRS eindeutig) | GPX 1.1, WGS84, `<ele>` nur über Meer, Bezug im Kommentar; Import von Wegpunkten | `sample.gpx` gültig gegen `gpx.xsd` (lxml); Höhen und Koordinaten unabhängig gelesen |
| KML | KML 2.2: Standorte, Ziele, Sichtlinien, Bildwinkel-Fächer; Import von Placemarks | `sample.kml` gültig gegen `ogckml22.xsd`; Reihenfolge Länge,Breite geprüft; Fächer gegen Geodäte (`offset_point_matches_the_geodesic`) |
| CSV (Zeit und CRS eindeutig) | UTC und Ortszeit mit Versatz; WGS84 und LV95 | Ortszeit mit Python `zoneinfo` nachgerechnet (Winter- und Sommerzeit); LV95 gegen swisstopo-Näherung und T-01 (Abweichung ≤ 0,6 m, Grenze 1,5 m); Höheneinfluss ≤ 0,12 m (`lv95_without_height_is_within_fifteen_centimetres`) |
| ICS | RFC 5545, Zeiten in UTC, stabile Kennungen | eigener Python-Leser: Faltung, Maskierung, `DTSTART`/`DTEND` gegen Ortszeit → UTC (`zoneinfo`) |
| PDF | PDF 1.4, A4, Helvetica, JPEG-Sucherbild, Tabellen | Python-Leser: Querverweistabelle, Seitenzahl, Text (cp1252), eingebettetes Bild; `pdf_sample_is_well_formed` |
| JPEG/PNG | bestehender Bildexport des Suchers (VIS-007, ADR-0025) | unverändert |

Alle Beispieldateien liegen in `tests/reference/golden/P4-05_exchange/`; der Rust-Test verlangt, dass der Kern sie
byte-genau wieder erzeugt. Das Ergebnis der unabhängigen Prüfung (`validate_exchange_p4.py`, 23 von 23 Prüfungen
erfüllt) mit den Prüfsummen der Beispiele steht in `P4-05_exchange_validation.json`; ein Rust-Test verlangt, dass es
zu genau diesen Beispielen gehört.

## Was neu ist

- **Bereich «Projekt», Abschnitt «Import und Export»:** Projekt exportieren (`.ppproj.json`) und importieren (mit
  Vorschau, fehlenden Fotos, «Importieren» / «Als Kopie importieren» / «Vorhandenes ersetzen»); Standorte und Ziele
  als GPX oder KML exportieren, Punkte aus GPX/KML übernehmen (je Punkt Standort, Ziel oder nicht übernehmen;
  Geländehöhe aus dem Höhenmodell); Fotoeinsätze als ICS; Vergleich Standorte × Ziele als CSV; CSV-Trennzeichen.
- **Knöpfe «CSV …» und «ICS …»** bei Planetenereignissen, Finsternissen und Suchtreffern.
- **«Bericht (PDF) …»** neben dem Bildexport des Suchers: A4-Bericht mit Sucherbild.
- Geschrieben wird in eine Nebendatei, die erst nach vollständigem Schreiben die Zieldatei ersetzt.

## Prüfungen

Prüfstand 2026-12-18: `cargo fmt --all`, `npm run verify` alle 6 Prüfungen grün (Rust 355 Tests, vorher 319;
Vitest 94 + 165, vorher 149), App gebaut (`target/p2/debug/photoplanner-desktop.exe`). Neue Tests: `pp-exchange`
(27 Einheitstests, 8 in `tests/exchange_p4.rs`, 1 in `tests/desktop_requests.rs`), Desktop `atomic_write_leaves_no_temporary_file`, Vitest
`exchange.test.ts` (16). Unabhängige Prüfung: `python -I tests/reference/tools/validate_exchange_p4.py` (23/23).

**Korrektur nach dem ersten Handtest (2026-12-18):** «Bericht (PDF) …» meldete `invalid args 'report' for command
'export_pdf_file': unknown field 'jpegBase64'`. Ursache: Bei Aufzählungen mit Feldern (Bildblock des Berichts) gilt
die camelCase-Schreibweise in serde nicht automatisch für die Felder; der Kern erwartete `jpeg_base64`. Behoben mit
`rename_all_fields = "camelCase"` (Bericht und CSV-Spalten). Die Rust-Tests hatten die Strukturen direkt gebaut und
den Weg über JSON nicht geprüft. Neu deshalb eine Brücke: `exchange.test.ts` hält die Anfragen der Oberfläche in
`tests/contracts/desktop/exchange-requests.json` fest, `crates/exchange/tests/desktop_requests.rs` liest und
verarbeitet sie mit den Rust-Typen (gegengeprüft: mit dem alten Stand schlägt der Test fehl).

## Handtest

Vorher eine laufende App schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe`
starten. Sollwerte mit dem Kern gerechnet (Beispieldateien `tests/reference/golden/P4-05_exchange/` und Bericht
P4 Etappe 1). Zum Ansehen der Dateien genügt ein Texteditor; für GPX/KML zusätzlich
[map.geo.admin.ch](https://map.geo.admin.ch) («Werkzeuge → Import»), für PDF ein PDF-Leser.

**Ausgangslage:** Standort **Bern 46.9480 N, 7.4474 O** wie im Handtest P4 Etappe 1, dazu ein Ziel (z. B. Eiger
Gipfel 46.5776 N, 8.0053 O), Projekt gespeichert.

1. Bereich «Projekt», Abschnitt «Import und Export» → «Projekt exportieren …», Datei speichern.
   **Soll:** Meldung «Gespeichert: … (n KB, SHA-256 …)»; die Datei beginnt mit `"format": "photoplanner-pro/project-export"`,
   `"exportVersion": 1`, `"application": "PhotoPlanner Pro"`, `"exportedAt"` (UTC), `"projectSchemaVersion": 1`,
   `"sha256"`, darunter `"project": {…}`.
2. «Projekt importieren …» mit derselben Datei. **Soll:** Vorschau mit Titel, «Exportiert … ; Prüfsumme stimmt
   (SHA-256 …)», Anzahl Standorte/Ziele/Varianten/Einsätze, «Ein Projekt mit dieser ID ist schon in der Datenbank.»;
   Knöpfe «Als Kopie importieren», «Vorhandenes ersetzen …», «Verwerfen». «Als Kopie importieren» → neues Projekt «… (Kopie)» ist geöffnet; Standorte, Ziele, Zeit, Kamera
   und Sucher stimmen mit dem Original überein.
3. Exportierte Datei im Texteditor öffnen, eine Ziffer einer Koordinate ändern, speichern, erneut importieren.
   **Soll:** Fehlermeldung «Prüfsumme stimmt nicht (erwartet …, berechnet …): Datei verändert oder beschädigt»
   (`E_EXCHANGE_CHECKSUM`), keine Vorschau, nichts importiert.
4. «GPX exportieren …» und «KML exportieren …» und in map.geo.admin.ch importieren. **Soll:** Bern und das Ziel an der richtigen
   Stelle; im KML zusätzlich die Sichtlinie Bern → Ziel und der Bildwinkel-Fächer in Blickrichtung des Suchers.
   Im GPX steht bei Bern `<ele>` = Geländehöhe, `<type>Standort</type>` und im Kommentar «Höhe … m, EGM2008
   (orthometrisch, m ü. M.)».
5. «GPX/KML importieren …» mit der GPX-Datei aus Schritt 4. **Soll:** Liste mit beiden Punkten (Vorschlag Standort
   bzw. Ziel, aus der Datei erkannt); «Übernehmen» meldet «Übernommen: 1 Standort(e), 1 Ziel(e) …» und fügt sie
   hinzu; die Geländehöhe erscheint nach kurzer Zeit.
6. Bereich «Himmel», «Planetenereignisse» ab **01.01.2027**, 1 Jahr → «CSV …», Datei im Texteditor öffnen.
   **Soll:** Kopfzeile mit «Zeit UTC», «Zeit Ortszeit (Europe/Zurich)», «Unsicherheit [s]», «Standort Ost LV95 [m]»; Zeile
   «Mars: Opposition» mit **2027-02-19T15:49:31Z** und **2027-02-19T16:49:31+01:00**, Unsicherheit **1740** s,
   Standort **46.9480000; 7.4474000; 2600667.5; 1199657.3**. «Venus – Jupiter: Konjunktion»: **2027-08-26T02:51:50Z** und
   **…04:51:50+02:00** (Sommerzeit). Trennzeichen Semikolon; in Excel öffnen sich die Spalten getrennt.
7. «ICS …» bei derselben Liste, Datei in Outlook oder einem Kalender importieren. **Soll:** Termin «Mars: Opposition»
   am **19.02.2027 um 16:49** (Schweizer Zeit); in der Datei `DTSTART:20270219T154931Z`.
8. Bereich «Projekt», Abschnitt «Fotoeinsätze»: Einsatz mit Beginn **20.02.2027 17:00** und Ende **19:30** anlegen →
   «Import und Export» → «Fotoeinsätze als ICS …». **Soll:** `DTSTART:20270220T160000Z`, `DTEND:20270220T183000Z`; im Kalender 17:00–19:30.
9. Bereich «Planen», Abschnitt «Sucher: Ausrichtung, Himmel, Komposition und Export» → «Bericht (PDF) …» (neben
   «Exportieren …»). **Soll:** PDF A4 mit Titel, Zeit in Ortszeit und
   UTC, Standort mit Höhe und Bezug, Ziel, Kamera und Bildwinkel, Sucherbild, Sonne/Mond, Planeten,
   Datenquellen; Fusszeile «Seite 1 von n».
10. Abschnitt «Import und Export», «CSV-Trennzeichen» auf «Komma (RFC 4180)» stellen, Schritt 6 wiederholen. **Soll:** Trennzeichen
    Komma, Dezimalpunkt unverändert, Text mit Komma in Anführungszeichen.

## Offene Punkte

- Register `xml-schemas-gpx-kml`: Lizenzangaben der Schemas bestätigen (danach Status `cleared`).
- PDF ohne eingebettete Schriften (nicht PDF/A); KML-Höhen werden beim Import nicht übernommen.

## Abnahme

- Handtest durch den Auftraggeber: begonnen; Fehler beim PDF-Bericht gemeldet und behoben (siehe «Prüfungen»).
  Ein abschliessendes Ergebnis der Schritte 1–10 ist nicht gemeldet.
- Freigabe ADR-0030 und Commit durch den Auftraggeber: 2026-12-18.
- `.gitattributes` ergänzt (Freigabe 2026-12-18): Beispieldateien P4-05 byte-genau, PDF und JPEG binär.
