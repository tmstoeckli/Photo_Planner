# Formpunkte verschieben und Formen exportieren (GEO-002)

Stand: 21.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

- Beim Zeichnen oder Bearbeiten lassen sich gesetzte Punkte auf der Karte ziehen (auch im gelösten Kartenfenster); Länge, Fläche und Richtung folgen.
  Gespeichert wird erst mit «Speichern».
- Je gespeicherte Form «KML …» und «GPX …», ab zwei Formen zusätzlich «Alle als KML …» und «Alle als GPX …».
- KML: Linien als `LineString`, Flächen als `Polygon`. GPX kennt keine Flächen: Jede Form ist eine Spur (`trk`), Flächen sind geschlossen und im Feld
  `type` als «Fläche» bezeichnet. Länge bzw. Fläche stehen in der Beschreibung.

## Geprüft

- Beide Formate gegen die offiziellen Schemas (`tests/reference/tools/validate_exchange_p4.py`, Beispiele `shapes.gpx`, `shapes.kml`).
- Testvariante mit eigenem Datenordner: Fläche gezeichnet, Punkt gezogen, gespeichert, exportiert. Den Dateidialog selbst hat erst der Handtest.

## Grenzen

- Der Import liest aus GPX und KML weiterhin nur Punkte, keine Linien oder Flächen.
- Der Projekt-Export (GPX/KML) enthält die Formen nicht; sie gehören nicht zu einem Projekt.

## Handtest

1. «Linien und Flächen» → «Fläche zeichnen», drei Punkte in die Karte klicken.
2. Einen Punkt ziehen: Die Karte verschiebt sich nicht, die Fläche folgt, die Masse ändern sich.
3. «Speichern», dann «Bearbeiten»: Punkte lassen sich erneut ziehen; «Abbrechen» verwirft die Verschiebung.
4. «KML …» und speichern; die Datei zeigt in Google Earth oder QGIS dieselbe Fläche. Gleiches mit «GPX …» (dort als Umrisslinie).
