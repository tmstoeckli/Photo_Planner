# P3 Etappe 6 – Bericht (Projektorganisation und Fotoeinsätze, PRJ-001)

Auftrag: «Etappe 6 starten» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md).
Methode: [ADR-0023](adr/0023-projektorganisation-einsaetze.md) (akzeptiert, Freigabe 2026-12-17).

Entscheide des Auftraggebers vom 2026-12-17:

- **Bibliothek freigegeben:** kamadak-exif 0.6.2 (BSD-2-Clause) mit mutate_once 0.1.2 (BSD-2-Clause), über crates.io.
- **Fotos:** nur EXIF-Werte und Dateipfad im Projekt; kein Bild, keine Vorschau.
- **Organisation:** Ordnerpfad je Projekt (beliebig tief), dazu Kategorie, Tags, Favorit; Projektliste als
  Ordnerbaum mit Suchfilter.
- **Einsätze:** im Projekt, mit Status, Varianten, eigener Checkliste, Zeitablauf, Notizen und Fotos; dazu
  Checklisten-Vorlagen.

Kein Download, kein neuer Datenanbieter.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| PRJ-001 | Ordner, Kategorien, Tags, Favoriten, Notizen, Suchfilter | Projektfelder `folder`, `category`, `favorite` (neu), `tags`, `description`; Projektliste mit Ordnerbaum, Suche, «nur ★» | `project_list_shows_organisation` (Speicher), Vitest «Ordnerbaum …», «Suchfilter …», «Ordner, Kategorie, Favorit …», Fixture `project.folder-empty-level` (ungültig) |
| PRJ-001 | Variantenvergleich | Varianten wechseln, kopieren, umbenennen, löschen; Vergleichstabelle | Vitest «duplizieren, umbenennen, wechseln, löschen; Einsätze behalten gültige Bezüge» |
| PRJ-001 | Checklisten, Zeitabläufe, Einsätze | `sessions` im Projekt (Status, Zeitfenster, Varianten, Checkliste, Zeitablauf, Notizen, Fotos); Vorlagen in der Datenbank (Migration 3) | `checklist_templates` (Speicher), Fixtures `project.with-sessions.v1`, `checklist-template.v1`, `project.session-unknown-scenario`, `checklist-template.empty` |
| PRJ-001 | **Abnahme:** Checkliste, Varianten und EXIF bleiben pro Einsatz zugeordnet | Vertrag prüft Varianten des Einsatzes und des Fotos; Löschen einer Variante entfernt nur die Zuordnung | Vitest «Einsatz mit Vorlage; Checkliste, Varianten und EXIF bleiben pro Einsatz zugeordnet», Fixture `project.photo-scenario-not-in-session` |
| CAM-003 | EXIF-/GPS-Import mit Zeit- und Zeitzonenkonflikten, Ergänzen von Hand, nichts still überschreiben | `pp-photo::exif`: Vorrang Versatz > GPS > Zeitzone > unbekannt; Hinweis bei > 2 min Abweichung; Zeit und Ort von Hand ohne EXIF zu ändern | `exif_read` (5 Tests: Versatz und GPS, abweichende Kamerauhr, Zeitzone Winter/Sommer/doppelte Stunde, ARW-Behälter Süd/West, ohne EXIF, fehlende Datei), Fixture `project.photo-capture-time-inconsistent` |

## Festlegungen

- Ordner: 1–10 Stufen zu 1–64 Zeichen, getrennt durch «/»; Leerzeichen am Rand und leere Stufen werden beim
  Verlassen des Felds entfernt.
- Tags: mit Komma getrennt, Doppelte (ohne Gross-/Kleinschreibung) entfallen.
- Fotos: höchstens 500 je Einlesen, 2000 je Einsatz. Bei TIFF-basierten RAW-Dateien liest die App nur die ersten
  4 MiB. Eine schon vorhandene Datei (gleicher Pfad) wird übersprungen.
- Kamerazeit ohne Versatz gilt in der Zeitzone des Einsatzes (Vorgabe Europe/Zurich); in der doppelten Stunde die
  frühere Zeit, mit Hinweis.
- Abweichung zur Variante: Abstand auf der Kugel (mittlerer Erdradius), Zeit gegen den Beginn des Zeitfensters der
  Variante, Brennweite gegen die Kamera der Variante, Richtung nur bei geografischer GPS-Richtung.
- Eine kopierte Variante verwendet dieselbe Kamera-Kombination. Wer verschiedene Brennweiten vergleichen will, wählt
  in der Kopie eine andere Kombination (CAM-002); eine geänderte Brennweite der gemeinsamen Kombination gilt sonst für
  beide.

## Oberfläche

- **Projekt (Seitenleiste):** neue Felder Ordner, ★ Favorit, Kategorie, Tags, Notizen. Die Liste darunter ist ein
  Ordnerbaum mit Suchfeld und «nur ★»; Favoriten stehen oben, dahinter Kategorie und Zahl der Einsätze. Löschen
  fragt nach.
- **Varianten (neues Panel):** Tabelle mit Standort, Ziele, Zeit, Kamera, Refraktion, Einsätze; «aktiv setzen»,
  «umbenennen», «löschen», «Aktive Variante kopieren».
- **Fotoeinsätze (neues Panel):** Einsatz wählen oder neu anlegen (mit Vorlage), Name, Status, Beginn und Ende,
  Varianten, Checkliste mit Gruppen («Vorlage einfügen», «Als Vorlage speichern», eigene Vorlage löschen),
  Zeitablauf (Klick auf die Zeit setzt die Zeit der App), Notizen, «Fotos einlesen …» mit Tabelle (Aufnahme,
  Kamera, Ort, Variante, Abweichung).

## Geänderte und neue Dateien

- Neu: `packages/contracts/src/session.ts`, Schema `checklist-template.v1.schema.json`, Fixtures (2 gültige,
  5 ungültige), `crates/photo/src/exif.rs`, `crates/photo/tests/exif_read.rs`, `crates/photo/examples/testfotos.rs`,
  `apps/desktop/src/sessions.ts`, `sessions.test.ts`, `ProjectBrowser.tsx`, `ScenarioPanel.tsx`, `SessionsPanel.tsx`,
  `docs/adr/0023-projektorganisation-einsaetze.md`, dieser Bericht.
- Geändert: Vertrag `project.ts`/`index.ts` (neue optionale Felder, Bezugsprüfungen), `pp-photo` (`Cargo.toml`,
  `lib.rs`), `pp-storage` (Migration 3, Projektliste mit Organisation, Vorlagen), Tauri `main.rs` (Befehle
  `photo_read`, `list_checklist_templates`, `save_checklist_template`, `delete_checklist_template`), Oberfläche
  (`App.tsx`, `api.ts`, `project.ts`, `style.css`), `docs/fehlercodes.md` (`E_PHOTO`), Register, THIRD_PARTY_NOTICES,
  HANDOVER, P3-Übersicht, ADR-Verzeichnis.
- Vertrag `Project` bleibt Version 1; ältere Projekte laden unverändert.

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün. Rust 266 von 266 Tests (vorher 258; neu `exif_read` 5, Zeitversatz 1,
  Speicher 2), Verträge 85 von 85 (vorher 78; 7 neue Fixtures), Oberfläche 77 von 77 (vorher 68; `sessions.test.ts` 9),
  Clippy und npm audit ohne Befund.
- App gebaut: `target\p2\debug\photoplanner-desktop.exe` (17.12. 14:23).
- Testfotos erzeugt: `data\testfotos\` (5 Dateien, git-ignoriert).

## Handtest

**Vorbereitung – Testfotos.** Die App liest eigene Fotos; für Sollwerte gibt es synthetische Dateien mit bekannten
EXIF-Werten (nur EXIF, kein Bild). Sie liegen schon in `data\testfotos\`; neu erzeugen mit:

```powershell
cargo run -p pp-photo --example testfotos -- data/testfotos
```

| Datei | Inhalt |
|---|---|
| `A_versatz_gps.jpg` | SONY ILCE-7RM5, FE 200-600mm, 560 mm, f/8, 1/250 s, ISO 400; 24.12.2026 17:12:30 **+01:00**; GPS 46° 35′ 6,06″ N, 7° 57′ 41,04″ O, 2061,4 m, Richtung 105,2° (geografisch), GPS-Zeit 16:12:29 UTC |
| `B_ohne_versatz.jpg` | wie A, aber 17:40:00 **ohne Versatz** und ohne GPS |
| `C_uhr_abweichend.jpg` | wie A, aber Kamerazeit 17:22:30 +01:00 (10 min nach der GPS-Zeit) |
| `D_tele.ARW` | TIFF-Behälter wie Sony ARW, 400 mm, 17:05:00 +01:00, ohne GPS |
| `E_ohne_exif.jpg` | JPEG ohne EXIF |

Die Sollwerte der Abweichungen sind mit `sessions.ts` gerechnet und mit einer unabhängigen Rechnung (Python,
Kugelformeln) bestätigt. Zahlen erscheinen in der App mit Dezimalpunkt (Schweizer Schreibweise).

1. **Projektfelder:** «Neu», Titel **Mond am Eiger**. Ordner ` Landschaft / Berner Oberland /` eingeben und das Feld
   verlassen → «Landschaft/Berner Oberland». Kategorie **Mond**, Tags `mond, Eiger, MOND` → nach Verlassen
   «mond, Eiger». ★ Favorit ankreuzen, Notizen «Vollmond über dem Eiger».
2. **Ungültiger Ordner:** `a/b/c/d/e/f/g/h/i/j/k` (11 Stufen) → Fehlermeldung «Ordner: höchstens 10 Stufen zu je
   64 Zeichen, getrennt durch /»; der vorherige Ordner bleibt. Wieder `Landschaft/Berner Oberland` eintragen.
3. **Variante 1:** Standort **Kleine Scheidegg 46,5850° N, 7,9614° O**, Ziel **Eiger 46,5776° N, 8,0053° O**, Zeit
   **24.12.2026 17:10** (Anzeige Europe/Zurich), Kamera-Kombination wie vorgegeben (**600 mm**). Panel «Varianten»:
   eine Zeile «● Variante 1 · Kleine Scheidegg · Eiger · 2026-12-24 17:10 · … · 600 mm · Standard · –».
4. **Variante kopieren:** «Aktive Variante kopieren» → neue Zeile «● Variante 2», jetzt aktiv. Zeit auf **17:40**
   stellen. «umbenennen» bei Variante 2 → **Variante 2 · spät**, Enter. «aktiv setzen» bei Variante 1 → die Zeit
   der App springt auf 17:10; bei Variante 2 auf 17:40. Zum Schluss Variante 1 aktiv lassen.
5. **Einsatz anlegen:** Panel «Fotoeinsätze», Vorlage «Landschaft und Mond (Tele)», «Neuer Einsatz» → Einsatz
   **«Einsatz 1 · 24.12.2026»**, Status geplant, Beginn 24.12.2026 17:10, Ende 24.12.2026 17:10 (Zeitfenster der
   Variante), unter «Varianten im Einsatz» nur Variante 1 angekreuzt. Checkliste: 9 Punkte in den Gruppen Kamera (5),
   Planung (3), Ausrüstung (1).
6. **Checkliste:** drei Punkte abhaken → «3 von 9 erledigt». Punkt «Thermosflasche», Gruppe «Ausrüstung»
   hinzufügen → «3 von 10». «Als Vorlage speichern» → in der Vorlagenliste erscheint
   «Einsatz 1 · 24.12.2026 (Vorlage) (eigene)» und ist gewählt; «Vorlage löschen» entfernt sie wieder.
7. **Zeitablauf:** Schritte **24.12.2026 17:05 «Aufbau»** und **24.12.2026 16:30 «Ankunft»** hinzufügen → Liste nach
   Zeit: 16:30 Ankunft, 17:05 Aufbau. Klick auf «2026-12-24 16:30» setzt die Zeit der App auf 16:30.
8. **Fotos einlesen:** «Fotos einlesen …», alle fünf Dateien aus `data\testfotos` wählen. Hinweise oben:
   - «B_ohne_versatz.jpg: Kein Zeitversatz in EXIF; Kamerazeit als Europe/Zurich gelesen. Bitte prüfen, ob die
     Kamera so eingestellt war.» und «B_ohne_versatz.jpg: Kein GPS-Ort in EXIF.»
   - «C_uhr_abweichend.jpg: Kamerazeit und GPS-Zeit weichen um 10 min ab; Kamerauhr prüfen.»
   - «D_tele.ARW: Kein GPS-Ort in EXIF.»
   - «E_ohne_exif.jpg: Keine lesbaren EXIF-Daten (…); Werte von Hand ergänzen.», «… Keine Aufnahmezeit in EXIF;
     von Hand setzen.» und «… Kein GPS-Ort in EXIF.»

   Tabelle (alle Fotos mit Variante 1, weil der Einsatz genau eine hat):

   | Foto | Aufnahme | Kamera | Ort | Abweichung |
   |---|---|---|---|---|
   | A | 2026-12-24 17:12:30, «EXIF mit Zeitversatz» | ILCE-7RM5 · FE 200-600mm F5.6-6.3 G OSS · 560 mm · f/8 · 1/250 s · ISO 400 | 46,58502° N, 7,96140° O, Richtung 105,2° | Ort 2 m vom Standort, Zeit +2,5 min, Brennweite -40 mm, Richtung +1,4° zum Sucherziel |
   | B | 2026-12-24 17:40:00, «Kamerazeit als Zeitzone gelesen» | wie A | kein Ort, Knopf «Ort = Standort …» | Zeit +30,0 min, Brennweite -40 mm |
   | C | 2026-12-24 17:22:30, «EXIF mit Zeitversatz» | wie A | wie A | Ort 2 m, Zeit +12,5 min, Brennweite -40 mm, Richtung +1,4° |
   | D | 2026-12-24 17:05:00, «EXIF mit Zeitversatz» | … · 400 mm · … | kein Ort | Zeit -5,0 min, Brennweite -200 mm |
   | E | Eingabefeld, «unbekannt» | keine Kameradaten | kein Ort | (leer) |

9. **Nichts doppelt:** dieselben fünf Dateien noch einmal einlesen → Hinweis «Schon im Einsatz, übersprungen:
   A_versatz_gps.jpg, B_ohne_versatz.jpg, C_uhr_abweichend.jpg, D_tele.ARW, E_ohne_exif.jpg»; weiterhin 5 Fotos.
10. **Ergänzen von Hand:** bei B «Ort = Standort der aktiven Variante» → Ort «46,58500° N, 7,96140° O (von Hand)»,
    Abweichung «Ort 0 m vom Standort». Bei E Aufnahmezeit **24.12.2026 17:15:00** eingeben und das Feld verlassen →
    «2026-12-24 17:15:00», «von Hand», Abweichung «Zeit +5,0 min». Die EXIF-Werte bleiben unverändert.
11. **Zweite Variante im Einsatz:** Variante 2 · spät ankreuzen; bei Foto A Variante «Variante 2 · spät» wählen →
    Abweichung «Zeit -27,5 min» (gegen 17:40). Im Panel «Varianten» steht bei beiden Varianten in der Spalte
    «Einsätze» «Einsatz 1 · 24.12.2026».
12. **Abnahme PRJ-001 – Speichern und Laden:** Status «durchgeführt», Notiz zum Einsatz eintragen, «Speichern».
    «Neu», dann «Mond am Eiger» aus der Liste öffnen → Ordner, Kategorie, Tags, Favorit, Notizen, beide Varianten,
    der Einsatz mit «3 von 10 erledigt», Zeitablauf,
    Notiz, 5 Fotos mit denselben EXIF-Werten, Zuordnungen und Abweichungen wie vor dem Speichern.
13. **Projektliste:** zweites Projekt **Milchstrasse Grimsel** ohne Ordner, Kategorie **Astro**, speichern. Liste:
    «📁 Landschaft (1)» → «📁 Berner Oberland (1)» → «★ Mond am Eiger · Mond · 1 Einsatz»; darunter (ohne Ordner)
    «Milchstrasse Grimsel · Astro». Suche `astro` → nur Milchstrasse Grimsel; `berner` → nur Mond am Eiger
    (Ordner aufgeklappt); «nur ★» → nur Mond am Eiger.
14. **Variante löschen:** in «Mond am Eiger» Variante 1 aktiv, bei Variante 2 · spät «löschen» → die Variante
    verschwindet, im Einsatz ist nur Variante 1 angekreuzt, Foto A hat Variante «–» und keine Abweichung mehr. Die
    aktive Variante hat keinen Knopf «löschen».
15. **Löschen mit Rückfrage:** «Einsatz löschen» → Dialog nennt Checkliste, Zeitablauf und «5 Fotoverweisen», die
    Fotodateien bleiben; «Abbrechen». × bei «Milchstrasse Grimsel» in der Liste → Dialog «Projekt löschen?»;
    bestätigen → das Projekt ist weg.

## Bekannte Einschränkungen

- Keine Bildvorschau; wird eine Fotodatei verschoben, stimmt der gespeicherte Pfad nicht mehr (die Werte bleiben).
- Unterprojekte gibt es nicht (Ordnerpfad statt Hierarchie).
- Die Oberfläche bearbeitet immer eine aktive Variante; der Vergleich zeigt Kennzahlen, keine zwei Sucher nebeneinander.
- Kopierte Varianten teilen die Kamera-Kombination (siehe Festlegungen).
- Magnetische GPS-Richtung wird nicht mit der Zielrichtung verglichen (keine Missweisung im Modell).

## Offene Punkte für den Auftraggeber

1. **Handtest** gemäss obiger Liste: bestanden (2026-12-17).
2. **ADR-0023** freigeben (Felder im Projekt, Varianten, Einsätze, Vorlagen, Aufnahmezeit-Regel, Abweichungen): freigegeben (2026-12-17).
3. **Commit und Push:** auf Anweisung vom 2026-12-17 erledigt.
