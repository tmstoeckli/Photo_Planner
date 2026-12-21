# ADR-0054: Ausrichtung eines kalibrierten Fotos in die Planung übernehmen (VIS-005)

Status: **Akzeptiert** (Handtest und Freigabe 2026-12-21)

Bezug: VIS-005; [ADR-0037](0037-foto-kalibrierung.md) (Kalibrierung), [ADR-0048](0048-foto-overlay-im-projekt.md) (Overlay im Projekt).

## Entscheidung

1. Knopf «Ausrichtung in die Planung übernehmen» beim Ergebnis der Kalibrierung. Übernommen werden **Blickrichtung** (als Schwenk des Suchers),
   **Roll**, **Brennweite** und **Hoch-/Querformat**; Sensor, Crop und Objektivprofil bleiben.
2. Die **Aufnahmezeit** wird mit übernommen, wenn das Foto eine hat (Häkchen, vorgewählt).
3. Ein laufendes «Objekt folgen» endet. Wurde nach dem Kalibrieren der Standort geändert, ist die Übernahme gesperrt.

## Grenzen

- Die Blickrichtung wird wie jeder Schwenk relativ zum Ziel der Planung geführt: Ein Zielwechsel nimmt den Schwenk mit.
- Die Änderung lässt sich nicht mit einem Knopf zurücknehmen; ohne «Speichern» bleibt das gespeicherte Projekt unverändert.
