# ADR-0009: 2D-Sucher in P1, 3D-Framework später (Konzept ADR-03)

- Status: Akzeptiert (Entscheid des Auftraggebers vom 2026-12-14, Start P1)
- Bezug: VIS-001, Masterprompt §14 P1 «Einfacher virtueller Sucher», Konzept Gate C, GC-06

## Kontext
Das Konzept stellt CesiumJS und Three.js zur Wahl. P1 verlangt nur einen *einfachen* Sucher.
Massgebend für den Anwendungsfall «Mond hinter Eiger» ist die Geometrie: Bildwinkel,
Richtung von Ziel, Sonne und Mond sowie die Geländekante.

## Entscheidung
1. P1 zeichnet den Sucher in **2D**: das Bildfeld der Kamera als Rechteck in Azimut/Elevation,
   darin das Horizontprofil aus dem Höhenmodell, Sonne und Mond massstabsgetreu und das Ziel.
2. Die Projektion rechnet der Kern (`crates/photo`, Lochkameramodell, Konzept §8):
   Bildwinkel = 2·atan(Sensormass / (2·Brennweite)). Die Oberfläche zeichnet nur.
3. Die Wahl zwischen CesiumJS und Three.js wird **vor P5** (fotorealistische 3D-Simulation) getroffen.

## Umsetzung (P1 Etappe 2)
- `crates/viewfinder` setzt die Szene zusammen: Horizont aus `pp_geo::horizon_profile` (k = 0,13),
  Sonne/Mond aus `pp-astro` mit astronomischer Refraktion der Standardatmosphäre (Näherung),
  Verdeckung je Körper gegen die Geländekante in seiner Richtung, Projektion über `pp-photo`.
- Die Oberfläche zeichnet die Szene als SVG (`apps/desktop/src/Viewfinder.tsx`).

## Konsequenzen
- Kein 3D-Framework und keine Terrain-Streaming-Dienste in P1.
- Das Horizontprofil im Sucher kommt aus derselben Sichtlinien-Berechnung wie TER-002.
