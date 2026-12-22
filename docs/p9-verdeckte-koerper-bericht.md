# Verfolgte Körper hinter Gelände und Gebäuden blass anzeigen (AST-007)

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

- Satellit, Kometen und Radianten, die im Sucher hinter dem Geländehorizont, hinter Gebäuden oder Bewuchs stehen, bleiben sichtbar: Über der
  verdeckenden Fläche erscheint eine **blasse, gestrichelte Kopie** der Marke samt Beschriftung. Wo der Körper frei steht, bleibt es bei der
  gewohnten Marke.
- Die blasse Kopie wird auf die Umrisse von Gelände und Hindernissen zugeschnitten (SVG-Ausschnitt aus denselben Pfaden, die auch die
  Flächen zeichnen). Sie zeigt also genau den verdeckten Teil und kann nicht neben die Fläche geraten.
- Die Kopie ist Bedienhilfe und fehlt im Export des Suchers (Klasse `no-export`).
- **Behoben (im ersten Handtest gefunden):** Der Satellit war unterhalb von −1° Höhe gar nicht im Bild: Der Kern verwarf alle Bahnpunkte
  unter dem Horizont, und mit ihnen den Punkt zur eingestellten Zeit. `satellite_track` hat dafür einen Parameter für die kleinste Höhe
  bekommen; der Sucher verlangt die ganze Bahn (−90°), der Horizontverlauf behält −1°. Über dem Gelände steht jetzt die ganze Satellitenbahn
  (Linie, Minutenpunkte, Marke) blass. Kometen und Radianten wurden nie nach der Höhe gefiltert.
- Keine Änderung in der Projektdatei oder in den Daten.

## Grenzen

- Ein Körper unter dem Horizont ausserhalb des Bildfelds bleibt ausserhalb; das Bildfeld ändert sich nicht.
- Die Verdeckung ist die der gezeichneten Flächen: Hindernisse nur, wenn die Ebene «Gebäude» oder «Bewuchs» eingeschaltet ist.

## Geprüft

Rust-Test `a_satellite_below_the_horizon_keeps_its_image_point` (Satellit mehr als 5° unter dem Horizont, Sucher darauf: Bildpunkt in der Bildmitte,
Bahn reicht unter den Horizont). Vitest `Viewfinder.test.tsx` (4 Fälle, Ausgabe der Zeichnung als Markup): blasse Gruppe nach dem Gelände und mit Ausschnitt gleich dem Geländepfad,
normale Marken bleiben unter dem Gelände, ohne verfolgte Körper oder ohne Gelände keine Kopie, Gebäude gehören zum Ausschnitt.
Nicht geprüft: Aussehen im laufenden Fenster (Lesbarkeit der blassen Marke auf Gelände und Luftbild).

## Handtest

Beispielstandort Grindelwald, 21.12.2026.

1. Im Sucher unter «Satelliten» die ISS in der Spalte «Sucher» setzen, «Folgen» auf «ISS (ZARYA)», Zeit 04:15:33 und eine Zeit,
   zu der die ISS unter dem Horizont steht: Die Marke steht blass auf dem Gelände.
2. «Gebäude» einschalten und den Blick so wählen, dass ein Körper hinter dem Haus steht: blasse Marke auf dem Haus.
3. Körper wieder frei: normale Marke, keine blasse Kopie. Export des Suchers: ohne blasse Marke.
