# Nach P7: Prüfungen in `npm run verify` und Foto-Overlay im Projekt

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden**, [ADR-0048](adr/0048-foto-overlay-im-projekt.md) freigegeben (2026-12-21).

## Prüfungen (NFR-07)

`npm run verify` hat jetzt 8 Schritte. Neu:

- **Zugangsdaten im Repository** (`scripts/check-secrets.mjs`, ohne neue Bibliothek): private Schlüssel, Tokens mit festem Aufbau und fest
  eingetragene Passwörter in verfolgten und neuen Dateien; mit Selbsttest. Es ist eine Mustersuche und findet nicht jedes Geheimnis; die
  Git-Vorgeschichte wird nicht durchsucht. Eine bewusste Ausnahme: der Vertrags-Testfall `observer.extra-field.json`.
- **`cargo audit`**: Schwachstellen brechen ab; die zwei Hinweise «nicht gepflegt» (`chrono`, `chrono-tz`) warnen nur. Braucht
  `cargo install cargo-audit` und Netz (wie `npm audit`).

## Foto-Overlay (VIS-005)

Foto, Brennweite und Landmarken gehören zum Projekt und werden mit «Speichern» gesichert. Beim Öffnen wird das Foto geladen und neu kalibriert.
Neu ist «Foto entfernen»; fehlt die Datei, gibt es «Datei neu zuordnen».

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `photoCalibration.test.ts` | Eingaben und Grenzen; Speichern und Öffnen des Projekts |
| `pp-exchange` | Overlay-Foto zählt zu den Fotopfaden des Projekts |
| App (Testvariante) | gespeichertes Overlay mit 3 Landmarken nach Neustart wiederhergestellt und kalibriert; Ein- und Ausklappen verliert nichts |

Nicht geprüft in der App: Dateidialog («Foto öffnen», «Datei neu zuordnen»), «Foto entfernen», gelöstes Foto-Fenster.

## Handtest (durch den Auftraggeber)

1. Standort setzen, unter «Projekt» → «Foto-Overlay» ein Foto öffnen, drei Landmarken setzen, kalibrieren, Projekt **speichern**.
2. Programm neu starten, Projekt öffnen, Abschnitt «Foto-Overlay»: Foto, Landmarken und Ergebnis sind wieder da.
3. Fotodatei umbenennen, Projekt erneut öffnen: Meldung, «Datei neu zuordnen …» stellt die Landmarken wieder her.
4. «Foto entfernen», speichern, erneut öffnen: Das Overlay ist leer.
