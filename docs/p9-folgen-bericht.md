# Kometen und Satelliten im Sucher verfolgen (AST-005, AST-007)

Stand: 2026-12-21. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

- Auswahl «Folgen» im Sucher enthält neu den gewählten Satelliten und die im Sucher gezeigten Kometen.
- Der Kern liefert die Richtung des Satelliten zur eingestellten Zeit auch unter dem Horizont und hinter der Kamera.
- Behoben: Nach einem Schwenk verschwanden Kometen, Radianten und die Satellitenbahn.
- Behoben: Bei langer Brennweite verschwand die Satellitenmarke während eines schnellen Überflugs.
- Behoben (im Handtest gefunden): Der Ring der Satellitenmarke war unsichtbar, weil eine allgemeine Stilregel ihm den Rand nahm. Satellit und Komet
  haben nun grössere Marken und Beschriftungen.

## Geprüft

Rust-Test (Richtung hinter der Kamera), Oberflächentest (Satellit und Komet), Testvariante der App mit den vorhandenen Bahnelementen: ISS vor, auf dem
Höhepunkt und nach dem Höhepunkt eines Überflugs jeweils in der Bildmitte.

## Handtest

Voraussetzung: Beispielstandort Grindelwald. Unter «Satelliten» bei der ISS den Punkt in der Spalte «Sucher» setzen, unter «Kometen» bei einem Kometen
den Haken in der Spalte «Sucher». Unter «Hindernisse» **«Gebäude» abwählen**: Am Beispielstandort steht ein Haus, das grosse Teile des Himmels verdeckt.

1. Zeit 21.12.2026, 04:15:33, «Folgen» auf «ISS (ZARYA)»: Blick rund 219,8° / 40,4°, Ring mit Namen in der Bildmitte («im Erdschatten»).
2. 04:16:33: Blick rund 151,5° / 68,8°. 04:17:33: rund 80,4° / 41,0°. (Nach einer Aktualisierung der Bahnelemente weichen die Werte leicht ab.)
3. 17:00:00, «Folgen» auf «2P/Encke»: Blick rund 179,4° / 48,1°, Fadenkreuz mit Namen in der Bildmitte.
4. «Folgen» auf «aus», von Hand schwenken: Kometenmarke und Satellitenbahn bleiben sichtbar.
