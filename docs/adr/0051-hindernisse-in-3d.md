# ADR-0051: Gebäude und Bewuchs in der 3D-Szene (VIS-003, TER-004, P8 V3)

Status: **Akzeptiert** (Handtest und Freigabe 2026-12-21)

Bezug: VIS-003; [ADR-0022](0022-gebaeude-vegetation.md) (Hindernis-Ebenen), [ADR-0038](0038-3d-szene-threejs.md) (3D-Szene).

## Entscheidung

1. **Dieselben Daten und Regeln wie im Sucher.** Gebäude (OpenStreetMap aus den Grundkarten-Paketen) bis 2 km, Bewuchs (ETH, 10-m-Raster) bis 1 km ab
   10 m Höhe und nicht näher als 15 m; das Gebäude, in dem der Standort liegt, bleibt weg. Die Ebenen-Schalter des Suchers gelten auch hier.
2. **Körper aus dem Kern** (`pp_viewfinder::obstacle3d`): Gebäude mit flachem Dach (Gelände in der Grundrissmitte + Höhe), Bewuchs als Kronendach je
   Rasterzelle mit Seiten nur am Rand. Jede Ecke wird wie das Gelände mit `direction_to` gelegt. Befehl `obstacle_mesh_3d`, binär.
3. **Darstellung.** Foto: einfarbig mit Licht; Präzision: Teil der Silhouette.

## Grenzen

- Die meisten OSM-Gebäude haben keine Höhe (in Grindelwald 859 von 873); für sie gilt 10 m.
- Das Copernicus-Höhenmodell ist ein Oberflächenmodell: In Wald und Ortschaft steckt ein Teil der Höhe schon im Gelände.
- Dächer sind flach, der Bewuchs ist klotzig; Stand des Bewuchses 2020.
- Ohne Pakete für den Standort bleibt die Szene wie bisher und sagt es.
