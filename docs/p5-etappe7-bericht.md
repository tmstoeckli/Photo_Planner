# P5 Etappe 7 – Bericht (KI-Assistent: Wunsch → Suchfilter, SRCH-005 und AI-001)

Auftrag: «Nächste Etappe starten» (2026-12-19). Entscheide: **lokaler Modellserver** (kein Online-Anbieter), Umfang **Wunsch in Suchfilter übersetzen** (keine Erklärung der Ergebnisse).
Methode: [ADR-0042](adr/0042-ki-lokal-wunsch-zu-suchfiltern.md) (**angenommen**). Keine neue Bibliothek, kein neuer Datenanbieter, kein Schlüssel, kein Netzzugriff ausser zum eigenen Rechner.

## Was neu ist

- Im Suchbereich oben «Wunsch in Worten (lokale KI)»: Adresse des Modellservers (Standard `http://127.0.0.1:11434`, Ollama), «Modelle laden», Modell, Wunschfeld, «In Suchfelder übersetzen».
- Die KI antwortet mit einem JSON-Objekt aus festen Feldern; der Kern prüft jedes einzeln. Die App trägt das Gültige in die Suchfelder ein und zeigt **jede Änderung als Satz**, dazu «Unklar», verworfene und ignorierte Angaben. Suchen Sie danach wie gewohnt mit «Suche starten».
- **Die KI rechnet nichts:** Winkel, Zeiten und Treffer kommen nur aus der deterministischen Suche. Liefert die KI trotzdem Felder wie `azimuthDeg`, werden sie ignoriert und gemeldet.
- Datenschutz: Nur Wunsch, heutiges Datum und Namen der Ziele gehen an den Modellserver; Adressen ausser dem eigenen Rechner werden abgewiesen.

## Nachweise

| Anforderung | Nachweis |
|---|---|
| Nur der eigene Rechner als Modellserver | `only_the_own_machine_is_accepted_as_model_server` (18 abgewiesene Schreibweisen, u. a. `127.0.0.1.evil.org`, `user@`, Pfad, `https`, `0.0.0.0`) |
| Anfrage enthält nichts aus dem Projekt | `the_request_carries_only_the_wish_the_date_and_target_names`, `control_characters_in_the_wish_…` |
| KI liefert keine Astronomie | `the_ai_cannot_deliver_angles_positions_or_times_…` (azimuth, elevation, Aufgangszeit, Position: ignoriert, nicht in der Absicht) |
| Jedes Feld geprüft, Ungültiges einzeln verworfen | `invalid_values_are_dropped_one_by_one_and_named`, `dates_must_exist_and_make_sense_together` (Schaltjahr, 30. Februar, Zeitraum rückwärts, über 10 Jahre, Entfernung min > max), `spelling_variants_…` |
| Fehlendes bleibt fehlend (AI-001 Abnahme) | `what_the_wish_does_not_say_stays_missing`, Feld «Unklar» |
| Kein Raten bei Unbrauchbarem | `an_answer_that_is_no_object_is_an_error_not_a_guess`, `server_errors_and_missing_text_are_reported_plainly` |
| Echter HTTP-Weg | `real_http_round_trip_to_a_local_server` (Mini-Server auf 127.0.0.1: Modellliste, Antwort, HTTP-Fehler mit Text), `a_server_that_is_not_there_is_reported_not_hung` |
| Zuordnung ins Formular | `search.test.ts` «applyIntent» (5 Tests: vollständiger Wunsch, unbekanntes Ziel, widersprüchliche Daten/Entfernung, Mindestbeleuchtung nur für den Mond) |

Kern `pp-ai`: 15 Tests; Tauri: 2 Tests mit echtem HTTP; Oberfläche: 5 neue Tests.

## Handtest

Zwei Wege. **A (ohne Modell, empfohlen für die Abnahme):** Nachbildung des Modellservers starten, in einem Terminal im Projektordner:

```powershell
python -I tests/reference/ai/fake_model_server.py
```

(Beenden mit Ctrl+C; läuft nur auf 127.0.0.1, falls Port 11434 durch Ollama belegt ist, einen anderen Port angeben und in der App eintragen.) **B (echtes Modell):** Ollama starten, ein Modell holen (z. B. `ollama pull llama3.2`).

| Nr. | Schritt | Erwartung |
|---|---|---|
| 1 | Beispielprojekt laden («Grindelwald → Eiger»), Suchbereich öffnen | oben der Kasten «Wunsch in Worten (lokale KI)» mit dem Text, dass nichts ins Netz geht |
| 2 | Weg A: «Modelle laden» | Auswahl «test-modell», «zweites-modell» |
| 3 | Wunsch «Vollmond hinter dem Eiger im Winter», «In Suchfelder übersetzen» | Felder oben unten angepasst: Körper Mond, Ziel Eiger, Zeitraum 01.01.2027 bis 31.03.2027, Komposition «Scheibe sitzt auf dem Ziel», Mondbeleuchtung mindestens 98 %, Sonnenstand blaue Stunde; Liste dieser Änderungen im Kasten |
| 4 | Gleiche Antwort: Meldungen | «Unklar: Uhrzeit nicht genannt»; «Ungültige Angaben … maxResults: ganze Zahl von 1 bis 200 erwartet»; «Fremde Angaben … (azimuthDeg) wurden ignoriert» |
| 5 | «Suche starten» | normale Suche; die Ergebnisse haben mit der KI nichts zu tun (Zahlen aus der Suche) |
| 6 | Wunsch «Sonne am Abend», übersetzen | Sonne, goldene Stunde; Hinweis «Ziel «Matterhorn» gibt es im Projekt nicht»; Hinweis, dass der Zeitraum (rückwärts) nicht übernommen wurde; Hinweis, dass Mindestbeleuchtung nur für den Mond gilt; das Ziel bleibt unverändert |
| 7 | Wunsch «Irgendwas Schönes» | «Es wurde kein Feld gesetzt», «Unklar: Wunsch zu allgemein» |
| 8 | Adresse auf `http://example.org` oder `https://127.0.0.1:11434`, «Modelle laden» | Fehler «nur der eigene Rechner» bzw. «nur http:// zum eigenen Rechner», keine Verbindung |
| 9 | Server beenden (Ctrl+C), «In Suchfelder übersetzen» | Fehler «Der Modellserver antwortet nicht», App bleibt bedienbar |
| 10 | Weg B (nur wenn Ollama installiert): echter Wunsch | Felder werden plausibel gesetzt; was das Modell weglässt, bleibt unverändert |

## Grenzen

- Qualität der Übersetzung hängt vom Modell ab; kleine Modelle lassen Felder weg oder liefern Unsinn, der verworfen wird. Der Test mit einem echten Modell ist nicht automatisiert und nur in Weg B möglich.
- Nur Suchfilter (Modus, Körper, Ziel, Zeitraum, Komposition, Mindestbeleuchtung, Sonnenstand, Entfernung, Sicht, Bildausschnitt, Trefferzahl). Suchgebiet zeichnen, Gewichte, Toleranz bleiben von Hand.
- Kein Online-Anbieter, keine Erklärung der Ergebnisse, kein Gesprächsverlauf (AI-001 teilweise: lokaler Teil).
- Der Wunsch wird beim Übersetzen sofort in die Felder geschrieben (Rückgängig: die Felder von Hand ändern); die Interpretation wird nicht im Projekt gespeichert.
- Adresse und Modell stehen im lokalen Speicher der Oberfläche, nicht im Projekt.
- Handtest durch den Auftraggeber bestanden (2026-12-19).
