# ADR-0048: Foto-Overlay im Projekt speichern

Status: **Akzeptiert** (Freigabe 2026-12-21)

Bezug: VIS-005, ADR-0037, PRJ-001.

## Entscheidung

1. Der Projektvertrag v1 erhält das optionale Feld `photoOverlay`: Dateiname, Pfad, Bildgrösse, Brennweite, «Brennweite mitbestimmen» und bis 40
   Landmarken (Bildlage, Name, Breite, Länge, Höhe).
2. Das **Foto wird nicht kopiert**, nur sein Pfad gespeichert, wie bei den Fotos der Einsätze.
3. Das **Ergebnis wird nicht gespeichert**, sondern beim Öffnen aus den Eingaben neu gerechnet (mit dem aktuellen Standort, Höhenmodell und
   Kamerasatz).
4. Ein Overlay je Projekt. Fehlt die Datei, bleiben die Landmarken erhalten und lassen sich einer neuen Datei zuordnen.

## Folgen

- Ältere Programmversionen lehnen ein Projekt mit Overlay ab (strikter Vertrag), wie bei früheren optionalen Feldern.
- Exporte und der Ordnerabgleich enthalten den lokalen Dateipfad; der Import meldet das Foto als fehlend, wenn es dort nicht liegt.
- Offen bleibt aus VIS-005: die berechnete Ausrichtung in die Planung übernehmen.
