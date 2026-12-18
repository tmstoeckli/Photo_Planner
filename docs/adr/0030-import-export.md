# ADR-0030: Import und Export – Projekt-JSON mit Hülle, GPX, KML, CSV, ICS, PDF (PRJ-002)

Status: **Akzeptiert** (Freigabe 2026-12-18; P4 Etappe 2)

Bezug: PRJ-002 «JSON als vollständiger versionierter Projektexport; zusätzlich PDF, JPEG, PNG, GPX, KML, CSV und
ICS mit eindeutigen CRS-/Zeitangaben»; Abnahme «Export/Import-Roundtrip; GPS- und Kalenderdaten gegen Referenz
geprüft». Baut auf dem Projektvertrag v1 und den Migrationen ([ADR-0005](0005-datenvertraege.md), Masterprompt §11),
der Projektspeicherung ([ADR-0011](0011-projektspeicherung-sqlite.md)), den Fotoeinsätzen ([ADR-0023](0023-projektorganisation-einsaetze.md))
und dem Bildexport ([ADR-0025](0025-komposition-export.md)) auf.

## Kontext

Bisher gab es nur den Bildexport (PNG/JPEG, VIS-007) und den Austausch von Kameraprofilen (CAM-001). Projekte lagen
nur in der lokalen Datenbank. Entscheide des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| Projekt-JSON | **eine JSON-Datei mit Hülle** (`*.ppproj.json`): Format, Exportversion, Programmversion, Zeitpunkt (UTC), Prüfsumme; Fotos bleiben Pfadverweise, der Import meldet fehlende Dateien; bei gleicher ID «als Kopie» oder «ersetzen» |
| PDF | **eigener schlanker PDF-Schreiber** im Rust-Kern, keine Bibliothek |
| Inhalte | GPX: Standorte und Ziele; KML: dazu Sichtlinien und Bildwinkel; CSV: Ereignislisten und Tabellen mit UTC, Ortszeit, WGS84 und LV95; ICS: Fotoeinsätze und Ereignisse in UTC; **Import von GPX-/KML-Punkten** als Standorte oder Ziele |
| Referenzprüfung | Download der **offiziellen XSD-Schemas** GPX 1.1 und KML 2.2 (mit Atom, xAL), Validierung mit Python-lxml; **eigener ICS-Leser** nach RFC 5545; Koordinaten gegen die swisstopo-Referenzen |

## Entscheidung

1. **Neuer Baustein `pp-exchange`** (`crates/exchange`): reine Funktionen ohne Dateizugriff; die Desktop-Shell liest
   und schreibt (`apps/desktop/src-tauri/src/exchange.rs`, sieben Befehle). Abhängigkeiten nur aus dem Bestand
   (`pp-core`, `serde_json`, `sha2`, `chrono`); **keine neue Bibliothek**. Geschrieben wird in eine Nebendatei, die
   danach umbenannt wird: Ein Abbruch hinterlässt keine halbe Zieldatei.
2. **Projektexport:** Hülle `photoplanner-pro/project-export`, Exportversion 1, darin das Projekt im Vertrag v1.
   Prüfsumme **SHA-256 der kanonischen Form** (JSON ohne Leerraum, Schlüssel sortiert): Einrückung oder
   Schlüsselreihenfolge dürfen sich ändern, Werte nicht. Der Import prüft Format, Versionen und Prüfsumme im Kern,
   danach Vertrag und Migration mit Zod (`migrateProject`) in der Oberfläche; ein blosses Projektdokument ohne
   Hülle wird mit Hinweis angenommen. Vor dem Übernehmen zeigt die App eine Vorschau (Titel, Exportangaben,
   Inhalt, fehlende Fotos). Gleiche Projekt-ID: «Als Kopie importieren» (neue ID, Titel «(Kopie)») oder
   «Vorhandenes ersetzen» (mit Rückfrage). Neuere Versionen werden abgewiesen, nicht geraten.
3. **Verlustfreiheit:** Der Roundtrip Datei → Arbeitszustand → Datei darf keinen Wert verlieren. Dabei fielen zwei
   bestehende Verluste auf und wurden behoben: der **Höhenbezug** eines Standorts (z. B. LN02) wurde beim Speichern
   als EGM2008 geschrieben, und das **Ende des Zeitfensters** einer Variante wurde auf den Beginn gesetzt. Beide
   bleiben jetzt erhalten, solange Ort/Höhe bzw. Zeitpunkt nicht verändert werden.
4. **GPX 1.1:** Wegpunkte (WGS84, 7 Nachkommastellen ≈ 1 cm). `<ele>` nur für Höhen über Meer (LHN95, LN02,
   EGM2008), der Bezug steht im Kommentar; ellipsoidische oder unbekannte Höhen nur im Kommentar.
5. **KML 2.2:** Ordner Standorte, Ziele, Sichtlinien (aus dem Vergleich Standorte × Ziele mit Sichtangabe) und
   Bildwinkel als Fächer (Blickrichtung und horizontaler Bildwinkel des Suchers, Länge bis zum Ziel); alles am Boden
   (`clampToGround`), Höhen in der Beschreibung. Der Fächer wird in der Tangentialebene mit `R·tan(d/R)` gerechnet und
   im Test gegen die Geodäte (`pp_geo`) geprüft (relativ < 10⁻⁵, Richtung < 0,01°).
6. **Import GPX/KML:** eigener kleiner XML-Leser (ohne Entitäten-Erweiterung, Tiefe begrenzt, höchstens 64 MB und
   1000 Punkte). GPX: Wegpunkte (Spuren und Routen werden mit Hinweis übergangen); KML: Placemarks mit Punkt. Je Punkt
   wählt der Benutzer «Standort», «Ziel» oder «nicht übernehmen»; die Geländehöhe rechnet die App aus dem
   Höhenmodell (Höhen aus der Datei werden nur angezeigt).
7. **CSV (RFC 4180):** Zeitspalten doppelt – UTC (`…Z`) und Ortszeit mit Zeitversatz (`+01:00`/`+02:00`), Zeitzone
   im Spaltentitel; Ortsspalten als Breite/Länge WGS84 und Ost/Nord LV95 auf 0,1 m (ohne Höhe gerechnet: höchstens
   0,12 m Lageeinfluss bei 4600 m, Test). Trennzeichen wählbar: Semikolon (Standard, Excel mit Schweizer
   Einstellungen) oder Komma; Dezimalpunkt, UTF-8 mit BOM, CRLF. Knöpfe «CSV» bei Planetenereignissen, Finsternissen,
   Suchtreffern und beim Vergleich.
8. **ICS (RFC 5545):** alle Zeiten in UTC; stabile Kennungen (`session-…`, `planet-…`, `eclipse-…`, `search-…`)
   machen einen erneuten Import zu einer Aktualisierung; Faltung nach 75 Byte ohne UTF-8-Zeichen zu teilen; Ort als
   Text und `GEO`. Exportiert werden Fotoeinsätze mit Beginn (abgesagte nicht) und die Ereignislisten.
9. **PDF 1.4 (A4):** Standardschriften Helvetica/Helvetica-Bold mit WinAnsiEncoding (nicht eingebettet; Umlaute,
   «», °, ±, –, × enthalten; andere Zeichen werden ersetzt, z. B. ′ → ', ≤ → <=), Breiten nach den Adobe-Metriken.
   Blöcke: Überschrift, Absatz, Hinweis, Schlüssel-Wert-Liste, Tabelle (Kopf auf jeder Seite), JPEG-Bild
   (unverändert, `DCTDecode`); Fusszeile «Seite n von m». Der Bericht beim Sucher enthält Zeit (Ortszeit und UTC),
   Standort, Ziel, Messung, Kamera, Ausrichtung, Sucherbild, Sonne/Mond, Planeten, Notizen und Datenquellen.
10. **Referenzprüfung:** Der Rust-Test `exchange_p4` erzeugt Beispiele für alle Formate unter
    `tests/reference/golden/P4-05_exchange/` und verlangt, dass sie unverändert sind. `validate_exchange_p4.py`
    prüft genau diese Dateien unabhängig (XSD mit lxml, eigener ICS-, CSV- und PDF-Leser, Ortszeit mit `zoneinfo`,
    LV95 mit den swisstopo-Näherungsformeln und T-01, Prüfsumme mit `hashlib`); das Ergebnis mit den Prüfsummen der
    Beispiele steht in `P4-05_exchange_validation.json`, und ein Rust-Test verlangt, dass es zu den Beispielen passt.

## Folgen

- Projekte lassen sich sichern, weitergeben und wieder einlesen; Fotodateien reisen nicht mit (Pfadverweise).
- Die XSD-Schemas liegen nur als Prüfmittel im Repository (Register `xml-schemas-gpx-kml`, Status «offen», bis die
  Lizenzangaben bestätigt sind); die App liest sie nicht.
- Der PDF-Schreiber kann kein freies Layout und keine eingebetteten Schriften; PDF/A ist nicht erfüllt.
- KML-Höhen werden beim Import nicht übernommen (Bezug je nach `altitudeMode` uneindeutig).
- Die Beispieldateien werden byte-genau versioniert (CRLF in ICS und CSV ist Teil des Formats): `.gitattributes`
  hebt für `tests/reference/golden/P4-05_exchange/` die Zeilenende-Umstellung auf; PDF und JPEG sind binär.
