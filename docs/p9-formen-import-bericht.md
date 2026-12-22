# Import von Linien und Flächen aus GPX und KML (GEO-002)

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

- **Lesen:** Der Import liest jetzt neben den Punkten auch Linien und Flächen.
  - GPX: jede Spur (alle Segmente zusammen) und jede Route wird zu einer Linie.
  - KML: `LineString` wird zur Linie, `Polygon` zur Fläche (nur der äussere Ring; Löcher entfallen), auch in `MultiGeometry` (je Teil eine Form, «Name (1)», «Name (2)»).
  - Ein wiederholter erster Punkt eines Rings entfällt. Eine Fläche braucht mindestens 3, eine Linie mindestens 2 Punkte.
- **Grenzen:** Höchstens 200 Formen je Datei. Hat eine Form mehr als 500 Punkte (Grenze wie beim Zeichnen), wird sie gleichmässig ausgedünnt; erster und letzter Punkt bleiben,
  die Vorschau nennt «500 (von 1801)». Höhen werden nicht übernommen.
- **Oberfläche:** Unter «Austausch» → «GPX/KML importieren …» erscheinen in der Vorschau die Formen mit Name, Art, Punktzahl und Haken. «Linien und Flächen übernehmen» speichert sie
  als eigene Formen; sie stehen danach unter «Linien und Flächen» und lassen sich dort anzeigen, bearbeiten und wieder exportieren.
- **Rückweg des Exports:** Ein KML-Export kommt mit Linien und Flächen zurück. Ein GPX-Export kennt keine Flächen; sie kommen als Linie mit dem Anfangspunkt am Ende zurück.
  Sichtlinien und Bildwinkel einer eigenen KML-Datei erscheinen ebenfalls als Linie und Fläche; die Vorschau lässt abwählen.
- **Nicht geändert:** Die Formen liegen weiter in der Bibliothek (mit Sicherung und Ordner-Sync) und gelten für alle Projekte. Sie einem Projekt zuzuordnen würde
  die Projektdatei und den Vertrag ändern; das steht weiter im Backlog.

## Geprüft

- `cargo test -p pp-exchange` grün, darunter neu `tests/shape_import.rs`: Rückweg von KML und GPX, fremde GPX mit Segmenten und Routen, fremde KML mit Polygon samt Loch,
  `MultiGeometry`, kaputten und zu kurzen Ringen, und das gleichmässige Ausdünnen einer Spur mit 1801 Punkten (Anfang, Ende und Reihenfolge bleiben).
- Typprüfung der Oberfläche grün; `npm run verify` siehe unten.

## Nicht geprüft

- Der Ablauf im laufenden Fenster (Dateidialog, Vorschau, Übernehmen). Der Dateidialog des Systems lässt sich nicht fernsteuern.
- Echte Dateien aus fremden Programmen (Google Earth, Garmin, QGIS); geprüft sind nur selbst geschriebene Beispiele im Stil dieser Formate.

## Handtest

Zuerst alle Fenster mit der App schliessen. Dann starten:

1. «Linien und Flächen» → eine Fläche und eine Linie zeichnen und speichern. «Austausch» → «KML exportieren …» (oder bei den Formen «KML …») und speichern.
2. Beide Formen löschen. «GPX/KML importieren …» und dieselbe Datei wählen: Die Vorschau zeigt eine Linie und eine Fläche. «Linien und Flächen übernehmen»: Beide erscheinen wieder
   unter «Linien und Flächen» mit denselben Massen.
3. Dasselbe mit einer GPX-Datei einer Wanderung (Spur aus einer Uhr oder einer App): Sie kommt als Linie, lange Spuren mit «500 (von N)».
