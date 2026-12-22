# swissALTI3D, Etappe H1: Leser für LV95-GeoTIFF (ADR-0056)

Stand: 22.12.2026. Umgesetzt und abgenommen; ohne sichtbare Änderung in der App, geprüft mit Tests.

## Umgesetzt

`pp_geo::read_geotiff_lv95` liest eine Höhenkachel in LV95 (EPSG:2056) und rechnet sie auf ein Breiten-/Längengitter um (Zellgrösse wählbar, vorgesehen 2 m).
Die Koordinaten laufen über die strengen swisstopo-Formeln aus `pp-core` (ADR-0004); gerechnet wird an einem groben Netz (alle 64 Zellen) und dazwischen
linear, die Abweichung davon liegt unter 0,001 m. Höhen werden bilinear abgetastet und nicht verändert; der Höhenbezug (LN02) wird vom Aufrufer genannt.
Zellen ausserhalb des Rasters oder neben fehlenden Werten bleiben leer. Die bestehenden Leser (`read_geotiff` und das Fensterlesen) verlangen weiter WGS84
und weisen LV95-Dateien mit klarer Meldung ab.

## Geprüft

- Synthetisches Raster am Nullpunkt Bern (100 × 100 Zellen zu 2 m, Höhe = Ebene): an vier Stichproben stimmt die Höhe nach der Umrechnung auf besser als
  0,12 m mit der Ebene überein (Gradient 0,22, Lageunsicherheit der Umrechnung rund 1 m ist ein Teil davon); die NoData-Zelle ist leer; ausserhalb ist nichts.
- Der Nullpunkt liegt im Ausgabegitter bei der swisstopo-Referenz 46,95108° N / 7,43864° O.
- Falsche Eingaben: WGS84-Datei im LV95-Leser, LV95-Datei im WGS84-Leser, Zellgrösse 0 oder zu fein (zu grosses Gitter).
- Tempo: eine ganze 1-km-Kachel (500 × 500 Zellen) in 11 ms (Debug-Build); 900 Kacheln brauchen rund 10 s.
- **Nicht geprüft:** eine echte swissALTI3D-Datei. Ob ihre GeoKeys, die LZW-Kompression und die Reihenfolge der Bilder (Cloud Optimized GeoTIFF mit
  Übersichten) so aufgebaut sind wie im Test, zeigt sich erst mit der ersten Kachel (nach Ihrer Freigabe in H3, oder mit der Testkachel von swisstopo, wenn Sie
  deren Download freigeben).

## Nächste Etappe

H2: Ebenen mit Vorrang (swissALTI3D vor Copernicus), eigener Höhenbezug je Ebene und Laden der Kacheln nach Bedarf.
