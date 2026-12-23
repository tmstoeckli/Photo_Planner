# ADR-0057: Verschlüsselter Sync-Ordner und Abgleich im Hintergrund (PRJ-003)

Status: **Akzeptiert** (22.12.2026, Handtest i.O.). Bezug: [ADR-0036](0036-sicherung-sync-versionen.md) (Ordner-Sync, Dreiwegevergleich),
[ADR-0032](0032-schluesselverwaltung.md) (Anmeldeinformationstresor), PRJ-003.

## Entscheid

1. **Verschlüsselung der Dateien im Sync-Ordner.** Neu aufgenommen, vom Auftraggeber am 22.12.2026 freigegeben: `chacha20poly1305` 0.10
   (XChaCha20-Poly1305, 24-Byte-Nonce) und `argon2` 0.5 (Argon2id), beide RustCrypto, rein in Rust, Lizenz MIT oder Apache-2.0.
2. **Ein Ordner gilt als verschlüsselt, wenn `.photoplanner-sync.json` in ihm liegt.** Die Datei enthält Version, Verfahren, Parameter von
   Argon2id (64 MiB, 3 Durchgänge, 1 Bahn; RFC 9106, Ausführung mit begrenztem Speicher), das Salz (16 Byte) und eine **Prüfprobe** (ein bekannter
   Text, verschlüsselt). Eine falsche Passphrase wird daran erkannt, bevor eine Datei gelesen oder geschrieben wird. Beim Lesen sind
   Parameter über 1 GiB, 20 Durchgänge oder 16 Bahnen abgewiesen, damit eine fremde Markierung den Rechner nicht lahmlegt.
3. **Jede Datei ist ein Umschlag** `{"photoplannerSync":1,"nonce":…,"data":…}` mit dem Dateinamen als zugeordneten Daten (AAD): Eine unter
   falschem Namen abgelegte Datei, ein veränderter Text oder ein falscher Schlüssel schlagen bei der Prüfung fehl. Das gilt für Projekte,
   Löschmarken (mit Titel) und die Sammlung. Namen und Endungen der Dateien bleiben (`<id>.json`), damit der Abgleich unverändert arbeitet.
4. **Hashes für den Dreiwegevergleich bleiben Hashes des Klartexts** und liegen nur in der lokalen Datenbank. Die Logik des Abgleichs ändert sich
   nicht; nur Lesen und Schreiben einer Datei gehen durch `read_text` und `write_atomic` mit optionalem Schlüssel.
5. **Passphrase statt Konto.** Mindestens 12 Zeichen; es gibt keine Wiederherstellung. Die Passphrase liegt im Anmeldeinformationstresor
   (Eintrag `sync-folder`, Crate `pp-keystore`), damit der Abgleich ohne Eingabe läuft; der abgeleitete Schlüssel liegt nur im
   Arbeitsspeicher und wird beim Freigeben überschrieben. Auf einem zweiten Gerät gibt man die Passphrase einmal ein.
6. **Einschalten und Ausschalten sind wiederholbar:** Die Markierung wird zuerst geschrieben (ein Abbruch macht nichts unlesbar), dann jede Datei
   einzeln atomar mit Rücklesen umgestellt; ein erneutes Einschalten stellt Rest-Klartextdateien nach. Ausschalten entschlüsselt alles und
   entfernt die Markierung zuletzt. Klartext in einem verschlüsselten Ordner und umgekehrt wird beim Abgleich gemeldet und nie überschrieben.
7. **Abgleich im Hintergrund** (Vorgabe: aus; Haken im Bereich «Sicherung und Sync»): ein Faden, solange das Programm läuft; Lauf 15 s nach dem
   Start, 30 s nach dem Speichern eines Projekts (Meldung `sync_nudge`) und alle 15 min. Es ist derselbe Abgleich wie «Jetzt abgleichen» mit
   derselben Vorab-Sicherung; Konflikte entscheidet er nie. Ist der Ordner nicht erreichbar (Prüfung höchstens 5 s), wird der Lauf mit Meldung
   ausgelassen. Das Ergebnis des letzten Laufs steht im Bereich; hat er lokale Daten verändert, lädt die Oberfläche die Listen neu.

## Folgen und Grenzen

- **Nicht verborgen:** Dateinamen (Projekt-IDs), Anzahl, Grösse und Zeitpunkte der Änderungen; dass der Ordner verschlüsselt ist.
- **Kein Schutz** gegen Schadsoftware auf einem entsperrten Gerät, gegen eine schwache Passphrase oder gegen jemanden mit Zugriff auf den
  Windows-Tresor des Benutzers. Die Passphrase ist die einzige Schranke; ein Wörterbuchangriff auf eine kurze Passphrase wird durch Argon2id nur
  verteuert.
- **Während eines Hintergrund-Abgleichs** ist der Projektspeicher gesperrt wie bei «Jetzt abgleichen»; bei einem langsamen Ordner kann das
  Sekunden dauern. Ein beim Abgleich übernommenes Projekt ersetzt die gespeicherte Fassung; die ersetzte bleibt als Version erhalten. Ein
  geöffnetes, ungespeichertes Projekt wird nicht verändert (gespeichert wird nur auf Wunsch).
- **Nicht geprüft:** Der Referenzwert der Schlüsselableitung stammt aus der verwendeten Bibliothek und ist nicht mit einer zweiten Implementierung
  gegengerechnet. Die Bibliothek bringt eigene Testvektoren nach RFC 9106 mit; die Sicherheit der Verfahren selbst ist nicht Gegenstand dieser Prüfung.
- **Nachgeführt in [ADR-0058](0058-sammlung-versionen-schluesselwechsel.md):** Schlüsselwechsel (neue Passphrase) ohne Ausschalten und Wieder-Einschalten; Versionen und Papierkorb für Einträge der Sammlung.
