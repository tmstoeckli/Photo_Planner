# P4 Etappe 8 – Bericht (Synchronisation und Sicherung, PRJ-003)

Auftrag: P4 Etappe 8 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0036](adr/0036-sicherung-sync-versionen.md) (**akzeptiert**).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfragen zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| Inhalt des Sync-Ordners | **Eine Datei je Projekt** |
| Konflikt | **Beide behalten, Sie entscheiden** (nichts wird überschrieben) |
| Sicherungen | **Bei jedem Speichern, lokal, letzte 20 je Projekt**; dazu tägliche Gesamtsicherung (7 Tage); Zahlen einstellbar |
| Löschschutz | **Papierkorb 30 Tage**; im Sync-Ordner als gelöscht markiert |

Keine Downloads, kein neuer Datenanbieter, kein Netzwerkzugriff. Keine neue Bibliothek: `sha2` (schon im Bestand, `pp-offline`) kommt in `pp-storage`, `tempfile`
(schon in `pp-storage`) als Test-Abhängigkeit in die Desktop-App.

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| PRJ-003 Konflikterkennung | Dreiwegevergleich über Hashes (lokal / Ordner / letzter Abgleich); Löschmarken; Konflikt ändert keine Seite | `a_simulated_conflict_loses_nothing`, `deletions_travel_as_markers_and_changes_beat_deletions`, `local_deletion_against_remote_change_is_a_conflict`; Handtest 5–7 |
| PRJ-003 automatische Backups | tägliche Sicherung beim Start, «Jetzt sichern», Aufbewahrung einstellbar | `the_daily_backup_is_written_once_and_old_ones_are_pruned`; Handtest 8 |
| PRJ-003 Versionen | je Speichern die bisherige Fassung, letzte 20 | `every_changed_save_keeps_the_previous_version`, `versions_are_limited_per_project`; Handtest 2 |
| PRJ-003 Wiederherstellung | Version, Papierkorb, Sicherung; vorher wird der Stand gesichert | `a_backup_restores_without_silent_loss`, `conflict_choice_*`; Handtest 3, 8 |
| PRJ-003 Schutz vor versehentlichem Löschen | Papierkorb 30 Tage, Rückfrage, Löschmarke statt Entfernen | `deleting_goes_to_the_trash_and_can_be_undone`, `the_trash_is_emptied_only_after_the_retention_time`; Handtest 3, 7 |
| **Abnahme: simulierter Konflikt und Backup-Restore ohne stillen Datenverlust** | die unterlegene Fassung ist immer Version; Wiederherstellung legt Ersetztes in Versionen, Neueres in den Papierkorb | die Tests oben auf zwei Datenbanken und einem Ordner; Handtest 5, 8 |
| PRJ-003 «lokal, Netzwerk, optional Cloud» | ein frei wählbarer Ordner (Laufwerk, Netzlaufwerk, Ordner eines Cloud-Clients); kein eigener Dienst | Handtest 4 |

## Was neu ist

- **`pp_storage::safety`** (Versionen, Papierkorb, Sicherung, Einstellungen) und **`pp_storage::sync`** (Abgleich, Konflikte, Entscheide); Datenbankversion 6.
- **Befehle** in `apps/desktop/src-tauri/src/backup.rs` (`safety_status`, `backup_now`, `backup_restore`, `project_versions`, `project_restore_version`,
  `trash_restore`, `trash_delete`, `sync_set_folder`, `sync_run`, `sync_resolve`); tägliche Sicherung und Aufräumen beim Start.
- **Oberfläche** `SafetyPanel` (Einstellungen, unter «Daten»): Sync-Ordner, Konflikte mit Entscheid, Sicherungen, Versionen, Papierkorb, Zahlen.
  Die Rückfrage beim Löschen eines Projekts nennt jetzt den Papierkorb.

## Prüfungen

- `cargo fmt --all`, `npm run verify`: **alle 6 Prüfungen grün**, Rust 446 Tests, Vitest 94 + 188.
- Neue Tests: `safety_sync.rs` 16 (Versionen, Papierkorb, Sicherung, Sync mit zwei Installationen, alle drei Konfliktarten und Entscheide, fremde/beschädigte
  Dateien), `backup.rs` 2, Vitest `safety.test.ts` 5.

## Handtest

Vorher eine laufende App schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten. Einen leeren Ordner
`C:\Temp\pp-sync` anlegen (Datei-Explorer). Die Bereiche stehen unter «Projekt» (Titel, Speichern) und «Einstellungen» (Abschnitt «Sicherung und Sync»,
unter «Daten»). Zeiten erscheinen in UTC. Enthält Ihre Datenbank weitere Projekte, werden diese im Abgleich mitgezählt («in den Ordner geschrieben», «unverändert»); die Soll-Texte unten nennen darum die Zahl der Projekte mit **N** (= Zahl aller gespeicherten Projekte) und die Zahl der hier berührten Projekte einzeln.

1. **Start.** Abschnitt «Sicherung und Sync» aufklappen. **Soll:** Sicherungen: eine Datei `projekte-JJJJ-MM-TT.sqlite` mit dem heutigen Datum (angelegt beim Start),
   Text «Täglich beim ersten Start, 7 Tage aufbewahrt, in `…\backups`»; Papierkorb «Leer. Gelöschte Projekte bleiben 30 Tage wiederherstellbar.»; Konflikte nicht sichtbar;
   «Kein Sync-Ordner gewählt …».
2. **Versionen.** Unter «Projekt» Titel **Sync-Test A**, «Speichern». Dann Titel **Sync-Test B**, «Speichern». **Soll:** unter «Versionen» das Projekt «Sync-Test B»
   wählen: genau eine Zeile «Nr. 1, Titel Sync-Test A, Anlass Speichern». Nochmals «Speichern» ohne Änderung des Titels (die Änderungszeit ändert sich, daher entsteht eine neue
   Version, Nr. 2 mit Titel «Sync-Test B»). «Wiederherstellen» bei Nr. 1: Meldung «Version 1 von «Sync-Test A» wiederhergestellt.»; unter «Projekte» steht «Sync-Test A»;
   in der Liste kommt eine neue Version mit Anlass «Vor Wiederherstellung einer Version» dazu.
3. **Papierkorb.** In der Projektliste «Sync-Test A» löschen. **Soll:** die Rückfrage nennt den Papierkorb («… wird in den Papierkorb gelegt …»). Danach steht das Projekt unter
   «Papierkorb» mit Anlass «Gelöscht». «Wiederherstellen»: Meldung ««Sync-Test A» wiederhergestellt.», das Projekt ist zurück in der Liste, der Papierkorb leer.
4. **Sync-Ordner.** «Ordner wählen …» → `C:\Temp\pp-sync`; **Soll:** «Sync-Ordner: C:\Temp\pp-sync». «Jetzt abgleichen». **Soll:** «Abgleich: N in den Ordner geschrieben.»;
   im Ordner liegt je Projekt eine Datei `<Projekt-ID>.json` (darunter «Sync-Test A»). Nochmals abgleichen: «Abgleich: N unverändert.»
5. **Konflikt.** Titel in der App auf **Sync-Test lokal** ändern, «Speichern». Im Datei-Explorer die Datei im Ordner mit einem Editor öffnen und die Zeile `"title": …` auf
   **Sync-Test Ordner** ändern, speichern. «Jetzt abgleichen». **Soll:** «Abgleich: N−1 unverändert, 1 Konflikt (nichts überschrieben).»; unter «Konflikte» «Auf beiden Seiten geändert»,
   «Hier: «Sync-Test lokal» … · Sync-Ordner: «Sync-Test Ordner» …», drei Knöpfe «Meine Fassung», «Fassung aus dem Ordner», «Beide behalten». Nichts wurde überschrieben: die Datei im
   Ordner zeigt weiter «Sync-Test Ordner», die Projektliste «Sync-Test lokal». Ein zweites Abgleichen zeigt denselben Konflikt.
   Dann **«Beide behalten»**. **Soll:** in der Projektliste stehen «Sync-Test lokal» und «Sync-Test Ordner (Konfliktkopie)»; der Konflikt ist weg. Abgleichen: «… 1 in den
   Ordner geschrieben …» (die Kopie); im Ordner liegt jetzt eine Datei mehr.
6. **Konflikt entscheiden (anderer Weg).** Die Datei des ersten Projekts wieder ändern (Titel **Sync-Test Ordner 2**), in der App den Titel auf **Sync-Test lokal 2** ändern, speichern,
   abgleichen (Konflikt). **«Fassung aus dem Ordner»**: das Projekt heisst jetzt «Sync-Test Ordner 2»; unter «Versionen» steht die lokale Fassung «Sync-Test lokal 2» (Anlass
   «Vor Übernahme der Fassung aus dem Sync-Ordner»). Mit **«Meine Fassung»** (bei erneutem Konflikt) bleibt umgekehrt die Fassung aus dem Ordner als Version
   «Fassung aus dem Sync-Ordner (verworfen)».
7. **Löschen im Sync.** Die Konfliktkopie in der Projektliste löschen, «Jetzt abgleichen». **Soll:** «… 1 als gelöscht im Ordner vermerkt …»; im Ordner steht statt
   `<ID>.json` eine Datei `<ID>.deleted.json` (kleiner Text mit ID, Titel und Hash). Das Projekt liegt im Papierkorb.
8. **Sicherung und Wiederherstellung.** «Jetzt sichern»: Meldung «Sicherung projekte-JJJJ-MM-TT-HHMMSS.sqlite angelegt.», die Liste zeigt sie. Danach den Titel des Projekts ändern und speichern
   sowie ein neues Projekt «Nach Sicherung» speichern. Bei der gerade angelegten Sicherung «Wiederherstellen …», bestätigen. **Soll:** Meldung «Wiederhergestellt: N Projekte übernommen,
   1 geänderte Fassungen als Version erhalten, 1 neuere Projekte in den Papierkorb gelegt.»; der alte Titel ist zurück, «Nach Sicherung» liegt im Papierkorb, die geänderte Fassung steht unter
   «Versionen». Zusätzlich ist vor dem Wiederherstellen automatisch eine weitere Sicherung entstanden.
9. **Zahlen.** Versionen je Projekt auf 2 setzen, «Speichern», Meldung «Einstellungen gespeichert.»; mehrere Speicherungen des Projekts: die Versionsliste hat nie mehr als 2 Zeilen.
   Ungültig (z. B. 0 oder 500): Fehlermeldung, die bisherigen Zahlen bleiben.

## Offene Punkte

- Abgeglichen werden **nur Projekte**. Kamera-/Objektivprofile, Checklisten-Vorlagen und Korrekturprofile sind durch die Sicherungen geschützt, nicht aber zwischen Geräten abgeglichen.
- Der Abgleich läuft auf Knopfdruck (kein Hintergrund-Sync, keine Überwachung des Ordners).
- Nach der Übernahme eines Projekts aus dem Ordner ein bereits geöffnetes Projekt neu öffnen (kein automatisches Neuladen).
- Verschlüsselung der Sicherungen und des Sync-Ordners gibt es nicht (Dateien im Klartext, wie die Datenbank).

## Abnahme

- Handtest durch den Auftraggeber: Schritte 1–9 bestanden (2026-12-18).
- Freigabe ADR-0036: erteilt (2026-12-18).
