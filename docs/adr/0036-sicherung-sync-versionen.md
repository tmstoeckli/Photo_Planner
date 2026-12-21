# ADR-0036: Sicherung, Versionen, Papierkorb und Ordner-Sync (PRJ-003)

Status: **Akzeptiert** (Freigabe 2026-12-18, P4 Etappe 8)

Bezug: PRJ-003 «Synchronisation und Sicherung: lokal, Netzwerk, optional Cloud; Konflikterkennung, automatische Backups, Versionen,
Wiederherstellung, Schutz vor versehentlichem Löschen», Abnahme «simulierter Konflikt und Backup-Restore ohne stillen Datenverlust»;
[ADR-0011](0011-projektspeicherung-sqlite.md) (SQLite), Plan P4 («Ordner-Sync, kein eigener Cloud-Dienst, keine Konten»).

## Kontext

Entscheide des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| Inhalt des Sync-Ordners | **Eine Datei je Projekt** (Netzlaufwerk oder Ordner eines Cloud-Clients) |
| Konflikt | **Beide behalten, Sie entscheiden**: nichts wird überschrieben |
| Sicherungen | **Bei jedem Speichern, lokal, letzte 20 Versionen je Projekt**, zusätzlich tägliche Gesamtsicherung (7 Tage); Zahlen einstellbar |
| Löschschutz | **Papierkorb 30 Tage**, im Sync-Ordner als gelöscht markiert statt entfernt, zusätzlich die bestehende Rückfrage |

## Entscheidung

1. **Versionen.** Datenbankversion 6 (Migration, bestehende bleiben unverändert): Tabelle `project_versions`. Speichert man ein Projekt und der Text
   unterscheidet sich von der bisherigen Fassung, wird die bisherige Fassung als Version abgelegt (Nummer, Zeitpunkt, Titel, `updatedAt`, Anlass);
   je Projekt bleiben die letzten `versions_keep` (Voreinstellung 20, 1–200). Wiederherstellen einer Version legt zuerst die aktuelle Fassung als neue
   Version ab, es geht nichts verloren.
2. **Papierkorb.** `delete_project` verschiebt das Projekt in die Tabelle `trash` (Dokument unverändert, Zeitpunkt, Anlass). Wiederherstellen ist
   byte-genau und überschreibt nie ein Projekt mit derselben ID. Beim Start räumt die Anwendung Einträge auf, die älter sind als `trash_days`
   (30, 1–365); mit dem Eintrag verschwinden auch die Versionen dieses Projekts. «Endgültig löschen» fragt nach.
3. **Sicherungen.** Beim ersten Start eines Tages schreibt die Anwendung `projekte-JJJJ-MM-TT.sqlite` im Ordner `backups` neben der Datenbank
   (`VACUUM INTO`: vollständige, konsistente Kopie; über eine `.part`-Datei, dann umbenannt). «Jetzt sichern» legt eine Sicherung mit Uhrzeit an.
   Sicherungen älter als `backup_days` (7, 1–90) werden entfernt. **Wiederherstellung** (nur Projekte): vorher wird der aktuelle Stand gesichert;
   jedes ersetzte, geänderte Projekt wird Version, jedes Projekt, das es in der Sicherung nicht gab, kommt in den Papierkorb; fehlende Profile und
   Vorlagen werden ergänzt, nie überschrieben. Fremde oder beschädigte Dateien und neuere Datenbankversionen werden abgewiesen.
4. **Ordner-Sync (nur Projekte).** Im gewählten Ordner liegt je Projekt `<id>.json` (der unveränderte Text); ein gelöschtes Projekt wird zur Löschmarke
   `<id>.deleted.json` (ID, Titel, letzter Hash). Je Projekt merkt sich die Datenbank den Hash (SHA-256) der Fassung beim letzten Abgleich
   (`sync_base`); der **Dreiwegevergleich** lokal / Ordner / letzter Abgleich entscheidet:
   gleich → nichts; nur Ordner geändert → übernehmen (bisherige Fassung wird Version); nur lokal geändert oder im Ordner fehlend → schreiben;
   beide verschieden (oder nie abgeglichen und verschieden) → **Konflikt**; Löschmarke gegen unveränderte lokale Fassung → Papierkorb; Löschmarke gegen
   Änderung, lokal gelöscht gegen Änderung im Ordner → Konflikt. Ein Konflikt ändert **keine** Seite und bleibt bestehen, bis er entschieden ist.
   Entscheid: *meine Fassung* / *Fassung aus dem Ordner* (jeweils bleibt die unterlegene Fassung als Version erhalten) / *beide behalten* (die Fassung aus
   dem Ordner wird als neues Projekt «… (Konfliktkopie)» mit neuer ID angelegt). Bei Löschkonflikten gibt es nur die zwei sinnvollen Entscheide.
   Schreiben über eine temporäre Datei mit Kontrolllesen. Dateien, die keine Projekte sind (auch Konfliktkopien von Cloud-Clients), werden gezählt und
   ignoriert; unlesbare Projektdateien werden gemeldet und nie überschrieben.
5. **Keine Konten, kein eigener Dienst.** Die Übertragung besorgt Laufwerk oder Cloud-Client. Kein Netzwerkzugriff der Anwendung, keine neue Anbieterfreigabe.
   Neue Abhängigkeit: `sha2` in `pp-storage` (dieselbe Bibliothek wie in `pp-offline`, schon im Lizenzbestand); `tempfile` als Test-Abhängigkeit der Desktop-App
   (schon in `pp-storage`).
6. **Zeit.** Zeitstempel der Versionen, des Papierkorbs und der Konflikte setzt SQLite (`strftime(… 'now')`); die Regeln des Sync rechnen nicht mit Zeit
   (nur mit Hashes), also auch nicht mit Uhren verschiedener Geräte.

## Folgen

- Positiv: Konflikte entstehen nie durch Zeitstempel; jede Fassung ist wiederherstellbar; alle Pfade sind mit Tests auf zwei Datenbanken und einem Ordner abgedeckt.
- Negativ/Grenzen: Abgeglichen werden **nur Projekte**; Kamera-/Objektivprofile, Checklisten-Vorlagen und Korrekturprofile sind durch die Sicherungen
  geschützt, werden aber nicht zwischen Geräten abgeglichen (offen). Der Abgleich läuft auf Knopfdruck, nicht im Hintergrund. Ein Cloud-Client, der
  Dateien verzögert überträgt, kann kurzzeitig einen alten Stand zeigen; der nächste Abgleich holt auf. Ein geöffnetes Projekt wird nach einer
  Übernahme aus dem Ordner nicht automatisch neu geladen (erneut öffnen).

## Nachtrag 2026-12-21: eigene Sammlung (P7 Etappe C4)

Status: **Akzeptiert** (Freigabe 2026-12-21)

Entscheid des Auftraggebers: Zusätzlich zu den Projekten werden Ausrüstung, Checklistenvorlagen, Korrekturprofile, gemerkte Orte sowie Linien und
Flächen abgeglichen (nicht der Suchverlauf), mit derselben Konfliktregel. Umsetzung: je Eintrag eine Datei im Unterordner `bibliothek`
(`<art>.<id>.json`, Löschmarke `<art>.<id>.deleted.json`), derselbe Dreiwegevergleich; `sync_base` und `sync_conflicts` führen diese Einträge unter
`<art>:<id>` (keine neue Datenbankversion). Einträge haben weder Versionen noch Papierkorb; vor einem Abgleich, der welche löschen würde, legt die
Anwendung eine Sicherung an. Damit entfällt die oben genannte Grenze «nur Projekte». Unlesbare Dateien werden nie überschrieben (für Projekte
war das bis dahin nicht eingehalten und ist behoben).
