# ADR-0052: Atmosphäre in der 3D-Szene (VIS-003, P8 V4)

Status: **Akzeptiert** (Handtest und Freigabe 2026-12-21)

Bezug: VIS-003 «Atmosphäre»; [ADR-0038](0038-3d-szene-threejs.md) (3D-Szene).

## Entscheidung

1. **Dunst nach Koschmieder** mit wählbarer Sichtweite (150, 60, 20, 5 km; Vorgabe 60): Schwächung 3,912 / V je Meter, exponentiell mit dem Abstand.
2. **Himmel** mit Verlauf, Hof um die Sonne, Abendrot auf der Sonnenseite und kühlerer Gegenseite; bei kurzer Sichtweite gräulich und gleichmässig.
3. Nur im Aussehen «Foto». Sonne und Mond bleiben an den berechneten Orten; «Präzision» bleibt unverändert.
4. **Boden unter der Kamera** (Fehlerbehebung): Die Mitte des Gitters liegt auf der Geländehöhe am Standort statt auf der mittleren Höhe des ersten
   Rings, und gezeichnet wird ab 0,5 m statt 10 m (logarithmische Tiefe). Vorher sah man an Hängen durch den Boden.

## Grenzen

- Die Farben sind eine Näherung ohne Strahlungstransport; Wolken fehlen.
- Die Sichtweite wird von Hand gewählt, nicht aus der Wetterprognose übernommen.
- Der Dunst ist in allen Höhen gleich (kein Nebelmeer), und Sonne und Mond werden nicht abgeschwächt.
