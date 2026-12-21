# ADR-0053: Kamerafahrten und Wege in der 3D-Szene (VIS-003, P8 V5)

Status: **Akzeptiert** (Handtest und Freigabe 2026-12-21)

Bezug: VIS-003 «frei bewegliche Kamera, Vogelperspektive, Kamerafahrten und Wege»; [ADR-0038](0038-3d-szene-threejs.md) (3D-Szene).

## Entscheidung

Umfang vom Auftraggeber gewählt (2026-12-21): drei Fahrten, ohne Videoaufnahme.

1. **Rundflug** um den Standort (40 s, Neigung und Abstand der Vogelperspektive) und **Schwenk** 360° vom Standort (30 s, Neigung und Bildwinkel von
   «Frei umsehen»).
2. **Flug entlang einer gezeichneten Linie** (GEO-002) in 20, 100 oder 500 m über Grund, Blick in Fahrtrichtung. Die Bodenpunkte (alle 50 m) rechnet der
   Kern wie das Gelände (`terrain_path_3d`); die Höhe wird über 250 m geglättet, bleibt aber mindestens die halbe Flughöhe über Grund. Dauer nach
   Länge (150 m/s), 20 bis 180 s. Die Linie erscheint gelb in der Szene.
3. Start, Pause, Stopp und Tempo (0,5 bis 4×). Ziehen im Bild, ein Wechsel der Ansicht, Fahrt, Linie oder des Standorts beendet die Fahrt.

## Grenzen

- Gelände gibt es nur im gewählten Radius um den Standort; eine Linie darüber hinaus führt ins Leere.
- Gebäude und Bäume werden nicht umflogen; in 20 m Höhe kann die Kamera durch sie hindurchfliegen.
- Keine Videoaufnahme.
