# Erreichbarkeit zu Fuss als Suchbedingung (SRCH-002)

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

In der Rückwärtssuche gibt es unter «Erreichbarkeit zu Fuss» eine Bedingung: höchstens N Minuten Gehzeit (5 bis 600) vom **Ausgangspunkt** (aktiver Standort
oder ein anderer Standort des Projekts). Die Gehzeit ist zugleich ein Kriterium: Score = 1 − Gehzeit/Höchstzeit; das Gewicht «Erreichbarkeit» wirkt nur mit
eingeschalteter Bedingung. Die Trefferliste zeigt die Spalte «Gehzeit», der Vergleich eine Zeile dazu.

- **Wegnetz:** aus der Ebene `roads` der Offline-Grundkarte (Protomaps/OpenStreetMap, Zoom 14). Es zählen Fusswege und Pfade (Treppen halb so schnell),
  Nebenstrassen, Hauptstrassen ohne Autobahn und Schnellstrasse, Fussgängerzonen. Bahnen, Seilbahnen und Fähren zählen nicht.
- **Gehzeit:** Wanderfunktion von Tobler, `v = 6·exp(−3,5·|s + 0,05|)` km/h mit der Steigung `s` aus dem Höhenmodell (auf ±0,6 begrenzt, mindestens
  0,3 km/h). Vom Ausgangspunkt zum nächsten Weg (höchstens 300 m) und vom Weg zum Ziel (höchstens 200 m) gilt freies Gelände mit 4 km/h über die Luftlinie.
- **Terminsuche:** Ist der feste Standort nicht in der Zeit erreichbar, gibt es keine Treffer und eine eigene Begründung («kein Termin kann das ändern»).
  **Standortsuche:** Kandidaten über der Grenze oder ausserhalb des Netzes fallen weg und erscheinen unter den verworfenen.
- **Rechenweg:** Das Netz entsteht einmal je Suchauftrag (Dijkstra von Ausgangspunkt aus, bis zur Höchstzeit) und gilt für alle Monatsabschnitte.
  Kachelränder werden zugeschnitten und Punkte näher als 1,5 m verbunden. Neu: eigener Leser für Vektorkacheln (`crates/offline/src/mvt.rs`), keine neue
  Bibliothek.
- **Ohne Grundkarte** für das Gebiet bricht der Auftrag mit einer klaren Meldung ab («Kartenpaket des Gebiets laden»); es wird nie stillschweigend ohne
  Bedingung gesucht.

## Geprüft

- Rust: Tobler-Werte gegen die Formel (5,0368 km/h eben, 3,5497 km/h bei 10 %); synthetisches Netz mit von Hand gerechneter Gehzeit (eben, 10 % Steigung),
  Autobahn bleibt draussen, Kachelnaht verbunden (Puffer zählt nicht doppelt), Ausgangspunkt zu weit vom Weg, ungültige Eingaben.
- Suche (synthetisches Gelände): Standortsuche verwirft Treffer über der Grenze (nachgerechnet bis 833 m Luftlinie bei 5 km/h), Score folgt der Gehzeit;
  Terminsuche mit und ohne Erreichbarkeit; Auftrag mit `access` ohne Gehzeit-Feld wird abgelehnt.
- Echte Karte (Oberland-Paket, 143 Kacheln, 59 245 Knoten): Netz in 0,35 s; Gehzeiten nach Tobler **ohne Relief** vom Standort bei Grindelwald:
  Bahnhof 9,8 min, Pfingstegg 48,3 min, Bussalp 59,0 min. Mit dem Höhenmodell fallen sie in der App länger aus.
- App (Testvariante mit eigenem Datenordner): Oberfläche, Suchauftrag mit Erreichbarkeit läuft durch (Netz wird gebaut), ohne Grundkarte erscheint die Meldung.
- `npm run verify`: 8 von 8 Prüfungen grün.
- **Nicht geprüft:** ein Lauf mit echten Treffern. Im Beispielprojekt verdeckt das Gelände den Eiger, die Suche liefert dort keinen Treffer; die Spalte
  «Gehzeit» mit echten Werten gehört zum Handtest.

## Grenzen

- Pausen, Gepäck, Schnee, Gelände abseits der Wege und der Zustand der Wege sind nicht berücksichtigt; Seilbahnen und Bergbahnen zählen nicht als Weg.
- Das Netz reicht bis 25 km um den Ausgangspunkt und höchstens 2500 Kacheln; grössere Gebiete werden abgelehnt.
- Pakete der Grundkarte decken oft nur einen Ausschnitt ab; Wege ausserhalb gelten als nicht vorhanden.
- Beim Wiederherstellen der Suche aus einem Auftrag ist der Ausgangspunkt wieder «aktiver Standort» (die gespeicherte Anfrage selbst bleibt exakt).
- Ältere App-Fassungen lehnen gespeicherte Aufträge mit `access` ab (strenger Vertrag).

## Handtest

1. Rückwärtssuche mit einem Ziel, das vom Standort aus frei sichtbar ist, über einen Monat, mit grosszügiger Toleranz.
2. Unter «Erreichbarkeit zu Fuss» einschalten, Ausgangspunkt wählen, Gehzeit höchstens 60 min, Gewicht «Erreichbarkeit» auf 0,3 stellen.
3. Treffer prüfen: Spalte «Gehzeit» erscheint, kein Wert über 60 min, die Reihenfolge berücksichtigt die Gehzeit.
4. Gehzeit auf 10 min senken: weniger oder keine Treffer; Begründung unter den verworfenen Kandidaten.
