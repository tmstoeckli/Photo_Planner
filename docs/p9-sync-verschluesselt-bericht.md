# Sync verschlüsselt und im Hintergrund (PRJ-003, ADR-0057)

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

- **Verschlüsselter Sync-Ordner:** Bereich «Sicherung und Sync» → «Ordner verschlüsseln …». Alle Dateien im Ordner (Projekte, Löschmarken, Sammlung)
  werden zu Umschlägen mit XChaCha20-Poly1305; der Schlüssel entsteht aus der Passphrase (mindestens 12 Zeichen) mit Argon2id. Der Dateiname ist
  an die Prüfung gebunden: vertauschte, veränderte oder unverschlüsselte Dateien werden gemeldet und nie überschrieben.
- **Passphrase:** Sie liegt im Windows-Anmeldeinformationstresor und wird beim Abgleich geladen. Auf einem zweiten Gerät gibt man sie einmal ein
  («Entsperren»); eine falsche Passphrase wird an der Prüfprobe erkannt, ohne dass etwas gelesen oder geschrieben wird. Es gibt keine Wiederherstellung.
- **Ausschalten:** «Verschlüsselung ausschalten» stellt den Ordner wieder auf Klartext um. «Passphrase hier vergessen» entfernt sie nur von diesem Gerät.
- **Abgleich im Hintergrund:** Haken «Im Hintergrund abgleichen» (Vorgabe: aus). Lauf 15 s nach dem Start, 30 s nach dem Speichern eines Projekts
  und alle 15 min, solange das Programm läuft. Derselbe Abgleich wie der Knopf, mit derselben Vorab-Sicherung; Konflikte entscheidet er nie.
  Ein nicht erreichbarer Ordner (Antwort länger als 5 s) hält das Programm nicht auf. Das Ergebnis des letzten Laufs steht im Bereich; haben
  Läufe lokale Daten verändert, lädt die Oberfläche die Listen neu.
- Neue Bibliotheken (am 22.12.2026 freigegeben): `chacha20poly1305` und `argon2` (RustCrypto, rein in Rust). Fehlercode `E_SYNC_LOCKED`.

## Geprüft

- 5 Rust-Tests über zwei simulierte Geräte (`sync_encrypted.rs`): Der Ordner enthält danach keinen Titel, Ortsnamen oder Koordinaten im Klartext;
  ohne Passphrase und mit falscher Passphrase ändert sich nichts (`E_SYNC_LOCKED`); mit richtiger Passphrase wandern Projekt und Ort; Änderung,
  Konflikt samt Entscheid «meine» und Löschmarke (ohne Titel im Klartext) verhalten sich wie im Klartext; eine vertauschte und eine
  unverschlüsselte Datei werden gemeldet und bleiben unverändert; erneutes Einschalten stellt Reste um; Ausschalten stellt den Klartext her;
  zu kurze Passphrasen schreiben nichts.
- 4 Tests des Moduls (Umschlag, AAD-Bindung, Prüfprobe, überhöhte Parameter einer fremden Markierung, fester Referenzwert der Schlüsselableitung)
  und 2 Tests des Zeitplans (Start, Speichern, Periode; Zähler und Fehlerstatus), dazu Vitest für Passphrasenprüfung und Statuszeile.

## Nicht geprüft

- Die Oberfläche im laufenden Fenster und der echte Anmeldeinformationstresor (die Tests laufen ohne Tresor).
- Ein echter Cloud-Client oder ein Netzlaufwerk; der Hintergrundfaden über längere Zeit.
- Der Referenzwert der Schlüsselableitung ist nicht mit einer zweiten Implementierung gegengerechnet (keine verfügbar).
- Zeit für Argon2id auf schwächeren Rechnern (hier rund 0,2 s mit den für diese Bibliothek optimierten Entwicklungs-Einstellungen).

## Handtest

Starten Sie die App, wählen Sie unter «Sicherung und Sync» einen leeren Testordner und gleichen Sie einmal ab.

1. «Ordner verschlüsseln …», Passphrase (mindestens 12 Zeichen) zweimal eingeben, «Verschlüsseln». Öffnen Sie eine `.json`-Datei im Ordner mit
   dem Editor: nur ein Umschlag, kein Titel. Die Zeile «Verschlüsselt und entsperrt» steht da.
2. «Passphrase hier vergessen»: Der Ordner ist gesperrt, «Jetzt abgleichen» meldet, dass die Passphrase gebraucht wird. Falsche Passphrase:
   «Die Passphrase ist falsch». Richtige Passphrase: «Entsperren», danach läuft der Abgleich wieder.
3. Haken «Im Hintergrund abgleichen» setzen, ein Projekt ändern und speichern: Nach etwa 30 s (die Anzeige erneuert sich alle 30 s) steht
   «Zuletzt im Hintergrund abgeglichen …».
4. «Verschlüsselung ausschalten»: Die Dateien sind wieder lesbar.
