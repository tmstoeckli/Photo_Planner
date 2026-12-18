# ADR-0031: Suchaufträge im Hintergrund, Monatsabschnitte und Erinnerungen (SRCH-004)

Status: **Akzeptiert** (Freigabe 2026-12-18, P4 Etappe 3)

Bezug: SRCH-004 «Suche im Hintergrund: mehrjährige Suchfenster, Fortschritt, Abbruch, Wiederaufnahme,
Zwischenergebnisse, Auftragsverwaltung, Erinnerungen»; Abnahme «Abbruch stoppt die Berechnung ohne
Projektkorruption». Baut auf der Rückwärtssuche ([ADR-0015](0015-rueckwaertssuche.md)), der Projektspeicherung
([ADR-0011](0011-projektspeicherung-sqlite.md)) und dem ICS-Export ([ADR-0030](0030-import-export.md)) auf.

## Kontext

Bis P4 Etappe 2 lief die Rückwärtssuche als ein einziger Aufruf über höchstens 3 Jahre: Fortschritt und Abbruch ja,
aber kein Zwischenstand, keine Wiederaufnahme, immer nur eine Suche, Ergebnis nur im Arbeitsspeicher. Entscheide
des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| Ablage | **eigene Auftragsliste** in der lokalen Datenbank, getrennt vom Projekt; das Projekt hält nur den Verweis |
| Ablauf | **Warteschlange**, ein Auftrag rechnet; Anhalten, Abbrechen, Fortsetzen; nach einem Neustart «unterbrochen», **Fortsetzen per Klick** |
| Zeitraum | **bis 10 Jahre**, gerechnet und gespeichert in **Abschnitten von 1 Monat** |
| Erinnerungen | **in der App und als Kalender** (ICS mit Alarm), keine neue Bibliothek |

## Entscheidung

1. **Datenbank, Migration 5:** Tabellen `search_jobs` (Anfrage als JSON, Zustand, Zahl der Abschnitte, gespeicherte
   Abschnitte, zusammengeführtes Ergebnis als JSON, Fehlertext, Reihenfolge) und `reminders`. Projekte bleiben in
   `projects` und werden von Aufträgen nie geschrieben. Zustände: `QUEUED`, `RUNNING`, `PAUSED`, `INTERRUPTED`,
   `COMPLETED`, `CANCELLED`, `FAILED`; zulässige Wechsel sind in `pp_storage::search_jobs` festgelegt (z. B. fertig
   bleibt fertig, ein rechnender Auftrag kann nicht gelöscht werden).
2. **Monatsabschnitte (`pp_search::jobs`):** Kalendermonate in UTC; ein Rest unter einem Tag am Anfang gehört zum
   folgenden Monat (Datumsangaben in Ortszeit beginnen 1–2 h vor Mitternacht UTC). Jeder Abschnitt reicht 1 h in den
   nächsten Monat, damit ein Ereignis an der Grenze sicher gefunden wird. Jeder Abschnitt ist eine gewöhnliche
   Rückwärtssuche; **zusammengeführt** wird so: dasselbe Ereignis (unter 10 min und 150 m) einmal mit dem besseren
   Score, Rangfolge und Kürzung wie in der Einzelsuche, Verworfene je Grund summiert, Rechenaufwand summiert,
   Erklärungen nur bei null Treffern (gleiche Texte einmal, höchstens 12). Da die Scores absolut sind, entspricht
   das Ergebnis der Suche am Stück; geprüft synthetisch (mit Unterbrechung und Wiederaufnahme aus dem JSON-Stand)
   und mit dem Copernicus-Gelände (Männlichen → Eiger 2027: dieselben vier Treffer, gleiche Minute, Score ± 0,001).
3. **Transaktion je Abschnitt:** Nach jedem Monat werden Zähler und Ergebnis in einer Transaktion gespeichert; der
   Speicher nimmt nur den nächsten offenen Abschnitt eines laufenden Auftrags an. Anhalten und Abbrechen wirken beim
   nächsten Fortschrittsschritt der Suche (Bruchteile einer Sekunde); der angefangene Monat wird verworfen. Beim
   Start der App werden Aufträge im Zustand `RUNNING` zu `INTERRUPTED`; «Fortsetzen» rechnet ab dem ersten
   ungespeicherten Monat.
4. **Ablaufsteuerung (Desktop):** ein Arbeits-Thread arbeitet die Warteschlange in der Reihenfolge ab. Die Oberfläche
   fragt Liste und Fortschritt jede Sekunde ab, solange ein Auftrag wartet oder rechnet, und lädt das
   Zwischenergebnis, sobald ein weiterer Monat gespeichert ist. «Suche starten» legt jedes Mal einen neuen Auftrag an.
   Der bisherige Befehl `search` (Einzelsuche, `E_SEARCH_BUSY`) entfällt.
5. **Projektbezug:** Das Projekt speichert wie bisher den Suchauftrag `SearchJob` v1 (Anfrage, Bezeichnung, Zustand)
   mit derselben ID wie der Auftrag in der Datenbank; der Zustand wird im Arbeitsstand mitgeführt und mit dem
   Projekt von Hand gespeichert. Die Treffer liegen nur in der Auftragsliste. Der Vertrag `SearchQuery` erlaubt
   jetzt Zeiträume bis 10 Jahre (vorher 3).
6. **Erinnerungen:** «Erinnern» je Treffer mit Vorlauf 3 Tage, 1 Tag, 2 Stunden oder 30 Minuten. Fällige
   Erinnerungen erscheinen beim Start und danach jede Minute als Hinweis oben in der App («Erledigt»). Offene
   Erinnerungen lassen sich als ICS exportieren; jeder Termin hat einen Alarm (`VALARM`, `ACTION:DISPLAY`,
   `TRIGGER:-PT…M`) zum Erinnerungszeitpunkt, damit Kalender auf Rechner oder Telefon auch ohne laufende App
   erinnern. Das ICS-Beispiel P4-05 enthält Alarme und wird vom unabhängigen Python-Leser geprüft.
7. **Fehlercode** `E_SEARCH_JOB` für Auftrags- und Erinnerungsfehler.

## Folgen

- Mehrjährige Suchen sind möglich, ohne dass ein Absturz oder Abbruch mehr als einen Monat Rechenzeit kostet.
- Eine Standortsuche dünnt Kandidaten je Abschnitt (höchstens 3000 Prüfungen) statt über den ganzen Zeitraum aus;
  über mehrere Monate werden dadurch eher mehr Kandidaten geprüft als in der Einzelsuche. Für die Standortsuche
  gibt es keinen Vergleich «am Stück = in Abschnitten».
- Benachrichtigungen im Windows-Infocenter gibt es nicht (keine neue Bibliothek); die App erinnert nur, solange sie
  läuft, der Kalender auch sonst.
- Gelöschte Projekte lassen ihre Aufträge und Erinnerungen stehen (nur Verweis); sie werden in der Liste weiter
  angezeigt und können gelöscht werden.
