# P4 Etappe 3 – Bericht (Suche im Hintergrund, SRCH-004)

Auftrag: P4 Etappe 3 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0031](adr/0031-suchauftraege-hintergrund.md) (**akzeptiert**, Freigabe 2026-12-18).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfrage zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| Ablage | **eigene Auftragsliste** in der lokalen Datenbank; das Projekt hält nur den Verweis |
| Ablauf | **Warteschlange**, ein Auftrag rechnet; nach einem Neustart «unterbrochen», **Fortsetzen per Klick** |
| Zeitraum | **bis 10 Jahre**, Abschnitte von **1 Monat** |
| Erinnerungen | **in der App und als Kalender** (ICS mit Alarm) |

Keine neue Bibliothek, keine neuen Daten. Datenbank-Migration 5 (Tabellen `search_jobs`, `reminders`); Vertrag
`SearchQuery`: Zeitraum bis 10 Jahre (vorher 3). Neuer Fehlercode `E_SEARCH_JOB`; `E_SEARCH_BUSY` wird nicht mehr
vergeben ([fehlercodes.md](fehlercodes.md)).

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| mehrjährige Suchfenster | Aufträge bis 10 Jahre in Kalendermonaten (`pp_search::jobs::plan_chunks`) | `job_chunks_are_calendar_months_with_overlap` (lückenlos, 1 h Überlappung, 01.01.2027–31.12.2036 Ortszeit = 120 Abschnitte, über 10 Jahre abgewiesen) |
| Zwischenergebnisse | Ergebnis nach jedem Monat zusammengeführt und gespeichert (`merge`) | `chunked_search_with_resume_matches_the_single_run` (synthetisch, mit Wiederaufnahme aus dem JSON-Stand); `chunked_job_matches_single_run_on_copernicus` (Männlichen → Eiger 2027: vier Treffer, gleiche Minute, Score ± 0,001) |
| Fortschritt, Abbruch, Wiederaufnahme | Warteschlange mit Arbeits-Thread; Anhalten/Abbrechen beim nächsten Fortschrittsschritt; Fortsetzen ab dem ersten ungespeicherten Monat; Neustart → «unterbrochen» | `pause_resume_and_interruption_keep_the_saved_chunks`, `queue_order_and_chunk_progress` |
| **Abbruch ohne Projektkorruption** | Aufträge in eigener Tabelle, eine Transaktion je Monat, Projekte werden nie geschrieben | `search_jobs_never_touch_the_project_document` (Programmende mitten im Auftrag, Neustart, Abbruch: Projektdokument Byte für Byte gleich) |
| Auftragsverwaltung | Abschnitt «Suchaufträge»: Zustand, Fortschritt, Anzeigen, Anhalten, Fortsetzen, Abbrechen, Löschen | Handtest |
| Erinnerungen | «Erinnern» je Treffer, Hinweis in der App, ICS mit Alarm (`VALARM`) | `reminders_become_due_and_can_be_dismissed`; ICS-Beispiel P4-05 mit Alarmen, unabhängig gelesen (24/24); Brücke Oberfläche → Kern für Erinnerung und Kalender |

## Was neu ist

- **Bereich «Rückwärtssuche»:** «Suche starten» legt einen Auftrag an, der im Hintergrund Monat für Monat rechnet;
  Fortschritt «Monat i/n», Treffer schon während der Rechnung; «Anhalten» und «Abbrechen».
- **Abschnitt «Suchaufträge»:** alle Aufträge mit Zustand (wartet, rechnet, angehalten, unterbrochen, fertig,
  abgebrochen, Fehler), Fortschritt und Knöpfen; Hinweis auf unterbrochene Aufträge nach dem Start.
- **Erinnerungen:** Auswahl «Erinnerung 3 Tage / 1 Tag / 2 Stunden / 30 Minuten vorher» und Knopf «Erinnern» je
  Treffer; Abschnitt «Erinnerungen» mit «Erledigt», «Löschen» und Export als ICS mit Alarm; fällige Erinnerungen
  oben in der App.
- Die Einzelsuche ohne Auftrag (Befehl `search`) entfällt.

## Prüfungen

Prüfstand 2026-12-18: `cargo fmt --all`, `npm run verify` grün (alle 6 Prüfungen; Rust 365 Tests, Vitest 94 + 167),
Python-Prüfung ICS/GPX/KML 24/24. App gebaut (`target\p2\debug\photoplanner-desktop.exe`); die Oberfläche selbst
ist erst mit dem Handtest geprüft.

## Handtest

Vorher eine laufende App schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe`
starten. Sollwerte mit dem Kern und den lokalen Copernicus-Kacheln gerechnet (Test
`chunked_job_matches_single_run_on_copernicus`), Ortszeiten mit Python `zoneinfo`.

**Ausgangslage:** Copernicus-Kacheln N46 E007 und N46 E008 importiert; Projekt mit Standort **Männlichen**
(46.6122 / 7.9416) und Ziel **Eiger** (46.5775 / 8.0053), Männlichen aktiv (wie Handtest P2 Etappe 3), gespeichert.

1. Bereich **«Rückwärtssuche»**: Termine, Mond, Ziel Eiger, **01.01.2027 – 31.12.2027**, «Scheibe sitzt auf dem Ziel»,
   Toleranz 0.5, sonst Standard → **Suche starten**.
   **Soll:** im Abschnitt «Suchaufträge» ein Auftrag «Mond über Eiger (Termine)», kurz «rechnet», dann «fertig»
   mit **12/12 Mt.**; über der Trefferliste «Fertig: 12 Monate gerechnet.»; **4 Treffer** wie in P2:
   **24.06.2027 01:53** (Score 0.704, Abw. 0.17), 13.09.2027 20:30 (0.616), 28.10.2027 08:41 (0.578),
   03.09.2027 12:15 (0.402).
2. Zeitraum **01.01.2027 – 31.12.2036** (10 Jahre) → **Suche starten**.
   **Soll:** Fortschritt «Monat i/120 …», die Trefferliste füllt sich schon während der Rechnung; am Ende «fertig»
   mit 120/120 Mt. und **35 Treffer**: Rang 1 **05.04.2034 23:41** (Score 0.903, Abw. 0.00), Rang 2
   **30.05.2032 02:37** (0.823), Rang 3 **17.06.2033 01:37** (0.800); 24.06.2027 01:53 auf **Rang 8**.
   «Verworfene Kandidaten»: **19×** «Lage zum Ziel ausserhalb der Toleranz». Der Auftrag aus Schritt 1 steht weiter
   in der Liste; «Anzeigen» zeigt wieder dessen vier Treffer.
3. **Anhalten und Fortsetzen:** Modus «Standorte im Suchgebiet», ein Suchgebiet um Männlichen–Wengen zeichnen (wie P2,
   Schritt 8), Zeitraum 2027–2036 → **Suche starten**, nach einigen Monaten **«Anhalten»**.
   **Soll:** Zustand «angehalten», Text «Angehalten; Zwischenstand nach n von 120 Monaten …», Treffer der fertigen
   Monate sichtbar. **«Fortsetzen»** (im Abschnitt «Suchaufträge»): rechnet ab Monat n+1 weiter, nicht von vorn.
4. **Unterbrechung (Abnahme SRCH-004):** Während der Auftrag aus Schritt 3 rechnet, die App über das Fenster-X
   schliessen und neu starten. **Soll:** Hinweis «1 Auftrag wurde beim letzten Beenden unterbrochen …», Zustand
   «unterbrochen» mit unverändertem Stand n/120; das Projekt öffnet normal mit Männlichen und Eiger, nichts fehlt.
   «Fortsetzen» rechnet ab dem nächsten Monat weiter.
5. **Abbrechen:** «Abbrechen» beim laufenden Auftrag. **Soll:** Zustand «abgebrochen», Zwischenergebnis weiter über
   «Anzeigen» sichtbar, kein «Fortsetzen» mehr.
6. **Warteschlange:** zwei Suchen kurz nacheinander starten (z. B. Schritt 2 zweimal). **Soll:** die zweite steht auf
   «wartet», bis die erste fertig ist, dann «rechnet».
7. **Erinnerung (fällig):** Termine, Zeitraum **01.01.2026 – 31.12.2026** → Suche starten; bei einem Treffer **vor dem
   heutigen Datum** «Erinnern» (Auswahl «1 Tag vorher»). **Soll:** sofort oben in der App «Erinnerung: Mond über
   Eiger (Termine) – Treffer n – Termin …» mit «Erledigt»; im Abschnitt «Erinnerungen» die Zeile mit Termin und
   «Erinnern am» = Termin minus 1 Tag. «Erledigt» → Hinweis verschwindet, Zeile grau.
8. **Erinnerung (Kalender):** Bei Rang 1 der 10-Jahres-Suche (05.04.2034 23:41) «Erinnern» mit «3 Tage vorher»;
   im Abschnitt «Erinnerungen» → «ICS …», Datei speichern und in Outlook öffnen. **Soll:** Termin am
   **05.04.2034 23:41** mit Erinnerung **3 Tage** vorher; in der Datei `DTSTART:20340405T214106Z` und
   `TRIGGER:-PT4320M`.
9. **Löschen:** beim Auftrag aus Schritt 1 «Löschen» → Rückfrage «Suchauftrag löschen?» → «Löschen». **Soll:** Auftrag
   weg; Erinnerungen und Projekt bleiben.

## Offene Punkte

- Keine Benachrichtigung im Windows-Infocenter (keine neue Bibliothek); erinnert wird in der App, solange sie läuft,
  und über den Kalender.
- Standortsuche: kein Vergleich «am Stück = in Abschnitten» (Ausdünnung je Abschnitt, siehe ADR-0031).

## Abnahme

- Handtest durch den Auftraggeber: **bestanden** (Schritte 1–9, 2026-12-18).
- Freigabe ADR-0031: **erteilt** 2026-12-18.
- **Abgenommen 2026-12-18.**
