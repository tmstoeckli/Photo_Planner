# P7 Etappe C4 – Profil-Sync (PRJ-003)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden**, Nachtrag zu [ADR-0036](adr/0036-sicherung-sync-versionen.md) freigegeben (2026-12-21).

## Entscheide des Auftraggebers (2026-12-21)

| Frage | Entscheid |
|---|---|
| Was wird zusätzlich abgeglichen? | Alles Eigene: Ausrüstung, Checklistenvorlagen, Korrekturprofile, gemerkte Orte, Linien und Flächen; nicht der Suchverlauf |
| Verschieden geändert? | Wie bei Projekten: nichts wird überschrieben, Sie entscheiden |

## Was jetzt da ist

- «Jetzt abgleichen» (Einstellungen → Sicherung und Sync) nimmt die Sammlung mit. Im Sync-Ordner liegt sie im Unterordner `bibliothek`, eine Datei je Eintrag.
- Änderungen und Löschungen wandern mit. Konflikte erscheinen in derselben Liste wie bei Projekten: «Meine Fassung», «Fassung aus dem Ordner», «Beide behalten».
- Vor einem Abgleich, der hier Einträge der Sammlung löschen würde, wird eine Sicherung angelegt.
- Alles aus dem Ordner wird vor dem Speichern geprüft wie eine Eingabe.

## Behobener Fehler im bestehenden Sync

War die Datei eines Projekts im Sync-Ordner **unlesbar** (beschädigt, halb übertragen oder von einer neueren Version) und das Projekt auch lokal vorhanden, hat der Abgleich die Datei mit der lokalen Fassung **überschrieben**. ADR-0036 schliesst das aus. Jetzt wird die Datei gemeldet und bleibt unverändert (Test `an_unreadable_file_of_a_local_project_is_never_overwritten`, vor der Korrektur rot).

## Grenzen

- Einträge der Sammlung haben keine Versionen und keinen Papierkorb: bei einem Konflikt entfällt die nicht gewählte Fassung (ausser «Beide behalten»). Gelöschtes holt eine Sicherung zurück, Überschriebenes nicht.
- Merken zwei Geräte unabhängig denselben Ort, gibt es ihn danach zweimal.
- Der Abgleich läuft auf Knopfdruck, die Dateien sind unverschlüsselt; die Android-App gleicht nicht ab.
- Geräte mit einer älteren Programmversion gleichen nur die Projekte ab.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-storage --test sync_library` | alle fünf Arten zwischen zwei Datenbanken, Änderung, Löschung, Konflikte mit allen Entscheiden, unlesbare und unzulässige Dateien |
| `cargo test -p pp-storage --test safety_sync` | bisherige Fälle und der behobene Fehler |
| Vitest `safety.test.ts` | Texte zu Konflikten der Sammlung |
| App (Testvariante, zweiter Stand = geleerter Datenordner) | Ort und Linie schreiben und übernehmen, Konflikt, «Beide behalten» |

Nicht in der App geprüft: Ausrüstung, Vorlagen und Korrekturprofile; Löschen mit vorheriger Sicherung.

## Handtest (durch den Auftraggeber)

Am besten mit zwei Geräten und einem gemeinsamen Ordner.

1. Gerät A: Ort merken, Linie zeichnen, eigenes Objektiv anlegen; Sync-Ordner wählen, «Jetzt abgleichen». Im Ordner entsteht `bibliothek`.
2. Gerät B: denselben Ordner wählen, abgleichen: alles ist da (Orte, Linien, Ausrüstung), ohne Neustart.
3. Denselben Ort auf A und B verschieden umbenennen; A abgleichen, dann B: Konflikt, nichts überschrieben. «Beide behalten».
4. Auf A die Linie löschen, abgleichen; auf B abgleichen: die Linie ist weg, unter «Sicherungen» gibt es eine neue.

Mit nur einem Gerät lassen sich Schritt 1 und der Blick in den Ordner prüfen.
