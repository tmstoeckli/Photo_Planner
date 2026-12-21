# Ausrichtung aus dem Foto in die Planung (VIS-005, ADR-0054)

Stand: 2026-12-21. Umgesetzt und abgenommen (Handtest i.O.).

## Geprüft

- Oberflächentest (übernommene Werte, Hochformat, übrige Kameraangaben bleiben).
- Testvariante der App mit einem Probebild und willkürlichen Landmarken: Die Kalibrierung ergab Azimut 211,023°, Elevation 25,976°, Roll −111,372°; nach
  der Übernahme zeigte der Sucher 211,02° / 25,98° und Roll −111,4°, Brennweite 35 mm.

## Nicht geprüft

Ein echtes Foto mit Aufnahmezeit (Übernahme der Zeit), Hochformatfoto, abgelöstes Fotofenster.

## Handtest

1. Unter «Foto-Overlay» ein eigenes Foto laden, mindestens drei Landmarken setzen, «Kalibrieren».
2. «Ausrichtung in die Planung übernehmen»: Im Sucher stehen Azimut, Elevation und Roll wie im Ergebnis, die Brennweite entspricht der des Fotos.
3. Hat das Foto eine Aufnahmezeit: Die Zeit der Planung springt darauf (ohne Häkchen «auch Aufnahmezeit» bleibt sie).
4. Standort verschieben: Der Knopf ist gesperrt, mit dem Hinweis, neu zu kalibrieren.
