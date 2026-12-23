# ADR-0058: Versionen und Papierkorb für Einträge der Sammlung, Schlüsselwechsel des Sync-Ordners (PRJ-003)

Status: **Akzeptiert** (23.12.2026, Handtest i.O.). Bezug: [ADR-0036](0036-sicherung-sync-versionen.md) (Versionen und Papierkorb der
Projekte, Nachtrag zur Sammlung), [ADR-0057](0057-sync-verschluesselt-hintergrund.md) (verschlüsselter Sync-Ordner), PRJ-003.

## Entscheid

Der Auftraggeber hat am 23.12.2026 gewählt: je Eintrag die letzten 10 Fassungen mit zentraler Wiederherstellung; ein wiederholbarer
Schlüsselwechsel mit neuer Passphrase. Keine neue Bibliothek, kein neuer Anbieter.

### Versionen und Papierkorb der Sammlung

1. **Was dazugehört:** Ausrüstung, Checklistenvorlagen, Korrekturprofile, gemerkte Orte sowie Linien und Flächen (die Sammlung des Abgleichs); nicht
   der Suchverlauf.
2. **Datenbankversion 10:** Tabellen `library_versions` (je Art, Eintrag und laufender Nummer: Zeitpunkt, Name, Anlass, Text) und `library_trash`
   (gelöschte Einträge mit letztem Text). Der Text einer Fassung ist derselbe wie in der Sync-Datei; Wiederherstellen läuft über dieselbe Prüfung wie
   ein Eintrag aus dem Ordner.
3. **Wann eine Version entsteht:** Jede Speicher- und Löschfunktion liest die Fassung vor dem Schreiben und vergleicht sie danach. Ändert sich der Text,
   wird die frühere Fassung zur neuen Version; ein unverändertes Speichern legt nichts an. Es bleiben je Eintrag die letzten `VERSIONS_KEEP` = 10
   (fest; die Einstellung «Versionen je Projekt» gilt nur für Projekte). Anlass: «Geändert», «Beim Abgleich ersetzt», «Vor Wiederherstellung einer
   Version», «Aus dem Papierkorb zurückgeholt», beim Löschen «Gelöscht» oder «Im Sync-Ordner gelöscht».
4. **Papierkorb:** Gelöschte Einträge (auch die im Sync-Ordner gelöschten) liegen in `library_trash`, bis sie zurückgeholt werden oder die Tage des
   Projekt-Papierkorbs (`trash_days`, voreingestellt 30) abgelaufen sind. Das Aufräumen beim Start entfernt auch die Versionen von Einträgen, die
   weder existieren noch im Papierkorb liegen. Wird ein Eintrag mit gleicher ID neu angelegt, verlässt er den Papierkorb.
5. **Abgleich:** Zurückholen und Wiederherstellen ändern den lokalen Eintrag; der nächste Abgleich behandelt ihn wie jede andere lokale Änderung
   (Dreiwegevergleich, keine stille Entscheidung). Das Löschen im Ordner legt lokal einen Papierkorbeintrag an, statt wie bisher nur eine Sicherung.
6. **Oberfläche:** «Sicherung und Sync», Abschnitt «Sammlung»: Liste der früheren Fassungen (Art, Name, Zeitpunkt, Anlass, geänderte Felder gegenüber
   heute) mit «Wiederherstellen» und Liste der gelöschten Einträge mit «Zurückholen». Geladen wird nur, solange der Abschnitt offen ist.

### Schlüsselwechsel des Sync-Ordners

1. **Ablauf** (`change_sync_passphrase`): (1) alte Passphrase prüfen, (2) die Markierung nennt zusätzlich den neuen Schlüssel (Feld `next` mit Salz,
   Parametern und Prüfprobe; die Datei wird atomar ersetzt), (3) jede Datei wird einzeln entschlüsselt, neu verschlüsselt und atomar ersetzt;
   was schon mit dem neuen Schlüssel lesbar ist, bleibt unberührt, (4) zuletzt ersetzt die neue Markierung die alte. Dieses Gerät merkt die neue Passphrase
   im Anmeldeinformationstresor.
2. **Wiederholbar:** Ein Abbruch in (3) macht nichts unlesbar, weil die Markierung beide Schlüssel kennt. Der Wechsel wird mit denselben Angaben wiederholt;
   eine andere neue Passphrase wird in diesem Zustand abgewiesen. Eine Datei, die mit keinem der beiden Schlüssel lesbar ist, bricht den Wechsel ab,
   bevor die Markierung ersetzt wird, und wird namentlich gemeldet. Klartext in einem verschlüsselten Ordner wird dabei mit dem neuen Schlüssel verschlüsselt.
3. **Während eines unfertigen Wechsels** ruht der Abgleich mit einer deutlichen Meldung (`FolderEncryption.changing`), weil Dateien mit zwei Schlüsseln
   im Ordner liegen. Nach dem Wechsel melden andere Geräte «gesperrt» und fragen einmal nach der neuen Passphrase; die alte öffnet nichts mehr.
4. **Regeln wie bisher:** Mindestens 12 Zeichen, die neue muss sich von der alten unterscheiden, keine Wiederherstellung bei Verlust der Passphrase.

## Folgen und Grenzen

- **Nicht wiederherstellbar** sind Fassungen von Einträgen, die vor Datenbankversion 10 geändert oder gelöscht wurden; die tägliche Sicherung bleibt dafür der Weg.
- **Speicher:** Linien und Flächen mit vielen Punkten und viele Änderungen belegen Platz (höchstens 10 Fassungen je Eintrag, Einträge mit 500 Punkten rund 20 kB).
- **Schlüsselwechsel schützt nicht** vor einer Kopie des Ordners, die jemand vor dem Wechsel gezogen hat und deren alte Passphrase er kennt, und er ersetzt keine
  Sicherung des Ordners vor dem Wechsel. Gerechnet wird mit der Argon2id-Einstellung aus ADR-0057 (rund 64 MiB und 3 Durchgänge je Ableitung; ein Wechsel leitet zwei Schlüssel ab).
- **Nicht geprüft:** Ein Wechsel mit einem langsamen oder getrennten Netzlaufwerk (Abbruch mitten in der Umstellung ist getestet, ein echtes Netzlaufwerk nicht).
