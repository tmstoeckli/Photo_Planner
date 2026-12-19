# ADR-0042: KI-Assistent: lokales Modell übersetzt Wünsche in Suchfilter (SRCH-005, AI-001, ADR-08; P5 Etappe 7)

Status: **Angenommen** (P5 Etappe 7, Handtest bestanden und Freigabe des Auftraggebers am 2026-12-19)

Bezug: SRCH-005 «Natürlichsprachliche Planung», AI-001 «Hybrid-KI», Konzept-ADR-08 «Lokales KI-Modell und optionaler Online-Provider»; SEC-001 (Datenschutz); Grundsatz «Deterministische Fachlogik: KI darf Eingaben interpretieren, aber keine Ephemeriden erfinden».

## Entscheidung (Auftraggeber, 2026-12-19)

1. **Weg: lokaler Modellserver.** Die App spricht mit einem Server auf dem eigenen Rechner (OpenAI-kompatible Schnittstelle, z. B. Ollama oder LM Studio). Adressen ausser `127.0.0.1`, `localhost` und `[::1]` weist der Kern ab
   (nur `http://`, kein Pfad, keine Zugangsdaten, keine Weiterleitungen). **Kein Online-Anbieter, kein Schlüssel, keine neue Bibliothek** (die vorhandene HTTP-Bibliothek `ureq` wird verwendet). Server und Modell installiert der Benutzer selbst.
   Ein Online-Anbieter bleibt eine spätere, eigene Entscheidung (neuer Datenanbieter, Schlüssel im Schlüsselspeicher, Kosten- und Datenschutzhinweis).
2. **Umfang: Wunsch → Suchfilter.** Die KI wird nicht zum Erklären der Ergebnisse verwendet (AI-001 «Erklärungen» bleibt offen).
3. **Die KI liefert nur Filter, nie Astronomie.** Die Antwort muss ein JSON-Objekt aus 13 benannten Feldern sein (Modus, Körper, Ziel, Zeitraum, Komposition, Mindestbeleuchtung, Sonnenbereich, Entfernung, Sicht, Bildausschnitt, Trefferzahl,
   «unklar»). Der Kern prüft jedes Feld einzeln (Wörter aus fester Liste, Zahlenbereiche, existierende Daten, Zeitraum höchstens 10 Jahre, Entfernung min ≤ max) und verwirft Ungültiges mit Angabe des Grundes; fremde Felder
   (z. B. Winkel, Aufgangszeiten) werden ignoriert und angezeigt. Ein Text ohne JSON-Objekt ist ein Fehler, kein Raten.
4. **Interpretation sichtbar und korrigierbar.** Die App trägt die Absicht in die Felder des Suchformulars ein und listet jede Änderung, jedes Nicht-Verstandene und jede verworfene oder ignorierte Angabe. Gesucht wird erst auf Ihren Knopfdruck, durch die unveränderte deterministische Suche.
   Ein Ziel wird nur gesetzt, wenn es im Projekt vorkommt; die KI darf kein neues erfinden.
5. **Datenschutz.** An den Modellserver gehen nur der Wunsch (höchstens 500 Zeichen), das heutige Datum und die Namen der Ziele (höchstens 50); nie Koordinaten, Projekte, Fotos oder Notizen. Aufruf nur auf Knopfdruck. Adresse und Modell merkt sich die App im lokalen Speicher der Oberfläche, nicht im Projekt.

## Folgen

- Neues Crate `pp-ai` (Prüfung und Anfrage), Tauri-Befehle `ai_list_models`, `ai_interpret_search`; Fehlercodes `E_AI_ENDPOINT`, `E_AI_UNREACHABLE`, `E_AI_RESPONSE`, `E_AI_INPUT`.
- Die Qualität der Übersetzung hängt vom gewählten Modell ab; kleine Modelle lassen mehr Felder weg oder nennen sie unklar. Das ist gewollt: Fehlendes bleibt fehlend.
- Nicht Teil: Online-Anbieter, Erklärung der Ergebnisse, Gesprächsverlauf, KI-Zugriff auf Projektdaten, Planung ohne Rückfrage.
