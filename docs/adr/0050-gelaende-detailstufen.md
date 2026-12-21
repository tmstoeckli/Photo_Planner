# ADR-0050: Detailstufen des Geländes in der 3D-Szene (VIS-003, P8 V2)

Status: **Akzeptiert** (Handtest und Freigabe 2026-12-21)

Bezug: VIS-003 «Relief»; [ADR-0038](0038-3d-szene-threejs.md) (3D-Szene, Polargitter).

## Kontext

Die Ringe wuchsen rein geometrisch ab 40 m. Bei 20 km Radius und 96 Ringen lagen sie in 6 km Abstand rund 400 m auseinander, obwohl das Höhenmodell
30 m auflöst; Grate und Gipfel wurden abgeschnitten.

## Entscheidung

1. **Nah im Raster des Höhenmodells, fern wachsend.** Ringschritt = max(Raster, g · Abstand); `g` folgt aus Ringzahl und Radius. Reichen die Ringe für
   das Raster bis zum Rand, sind sie gleichmässig verteilt.
2. **Ein Gitter.** Alle Ringe haben gleich viele Azimutschritte; es gibt keine Nähte, Löcher oder überlappenden Teilflächen.
3. **Stufen.** Normal 200 Ringe, «feineres Gitter» 400, je 1440 Azimutschritte (0,25°: in 6 km rund 26 m). Höchstens 400 Ringe.

| Ringabstand bei 20 km Radius | 500 m | 2 km | 6 km | 12 km | 20 km |
|---|---|---|---|---|---|
| bisher (96 Ringe) | 34 m | 135 m | 406 m | 811 m | 1352 m |
| normal (200) | 31 m | 34 m | 103 m | 205 m | 342 m |
| fein (400) | 31 m | 31 m | 35 m | 70 m | 116 m |

## Folgen

- Messung in der Testvariante (Debug-Build, Grindelwald, Rechnen und Zeichnen): normal rund 0,6 s, fein rund 1,3 s.
- Rund viermal (normal) bis achtmal (fein) so viele Ecken wie das bisherige normale Gitter; auf schwacher Grafik nicht gemessen.
- Feiner als das Höhenmodell (30 m) wird die Silhouette nicht; im Teleblick bleiben Kanten sichtbar.
