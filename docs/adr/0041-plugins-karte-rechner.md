# ADR-0041: Plugins: Karten- und Rechner-Provider, Berechtigung «Planungswerte» (SEC-002, P5 Etappe 6)

Status: **Angenommen** (P5 Etappe 6, Handtest bestanden und Freigabe des Auftraggebers am 2026-12-19)

Bezug: SEC-002 «Versionierte, dokumentierte Schnittstellen für Karten-, Wetter-, Katalog- und Rechnerprovider»; baut auf [ADR-0039](0039-plugins-webassembly.md) auf (Sandbox, Manifest, Freigaben, Prüfung durch den Host); SEC-001 (Datenschutz).

## Kontext

Entscheide des Auftraggebers vom 2026-12-19: **Karten-Plugin** liefert Punkte und Linien für die Karte (keine Kartenkacheln); **Rechner-Plugin** bekommt Zugriff auf Planungswerte.

## Entscheidung

1. **Zwei neue Arten** (`map`, `calculator`) in derselben Schnittstelle Version 1 (nur neue Methoden und Manifestfelder, bestehende Plugins bleiben gültig).
2. **Karte (`map.features`).** Anfrage: Kartenausschnitt (West, Süd, Ost, Nord in Grad; höchstens 20° je Seite, kein Überschreiten der Datumsgrenze) und Höchstzahl. Antwort: Objekte als Ort, Linie oder Fläche
   (Stützpunkte `[Breite, Länge]`; höchstens 500 Objekte und 500 Stützpunkte je Objekt, Linie mindestens 2, Fläche mindestens 3 Punkte). Der Host prüft Bereiche, Längen und Form (unbekannte Felder werden abgewiesen)
   und zeichnet die Objekte als eigene Ebene auf der Karte, mit Herkunft. Die Objekte gehören nicht zum Projekt und gehen beim Beenden verloren.
3. **Rechner (`calc.run`).** Das Manifest beschreibt die Eingaben (Schlüssel, Beschriftung, Einheit, Vorgabe, Minimum, Maximum; 1 bis 12); die App baut daraus die Eingabemaske und prüft jede Eingabe gegen das Manifest,
   bevor das Plugin sie sieht. Antwort: 1 bis 50 benannte Ergebnisse (endliche Zahl, Betrag höchstens 10¹², Einheit, Bemerkung). Die Rechnung selbst ist die des Plugins und wird nicht nachgerechnet.
4. **Berechtigung «Planungswerte» (`permissions.planning`, nur für Rechner).** Standort, Kamerahöhe über Grund, Zeit der Planung (UTC) und Ort des gewählten Ziels. Das Manifest *fragt* an; ohne Freigabe des Benutzers
   (Kontrollkästchen im Plugin-Bereich, Standard aus, bei beschädigtem Zustand aus) bekommt das Plugin **nichts davon**, auch wenn die Oberfläche sie schickt: Der Kern entscheidet. Die Werte werden vorher auf Bereiche geprüft.
   Mehr als diese fünf Angaben gibt es nicht: keine Projekte, Namen, Notizen, Fotos oder andere Orte. Hat das Plugin zusätzlich Netzfreigaben, können diese Angaben an die freigegebenen Hosts gehen; die Oberfläche sagt das vor dem Berechnen.
5. **Datenschutz bei Karten-Plugins:** Der sichtbare Ausschnitt geht erst nach Bestätigung an das Plugin (und an seine freigegebenen Hosts). Plugins laufen nie von selbst.

## Folgen

- Keine neue Bibliothek, keine neuen Daten, keine Änderung am Projektformat (die Plugin-Ebene steht nicht in den Kartenebenen des Projekts).
- Beispiel-Plugins `beispiel.karte` und `beispiel.rechner` unter `tests/reference/plugins/`; der Rechner liest die Eingabe aus der Anfrage und meldet, ob er Planungswerte bekommen hat.
- Nicht Teil: Grundkarten (Kacheln) als Plugin, Rechner, die Projekte schreiben, Signatur und Vertrieb.
- Grenze: Das Plugin darf die Planungswerte weitergeben, wenn es zugleich Netz hat; deshalb gilt die Freigabe nur bewusst, und Rechner ohne Netz sind der Normalfall.
