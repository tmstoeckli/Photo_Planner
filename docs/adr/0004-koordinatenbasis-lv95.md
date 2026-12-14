# ADR-0004: Koordinatenbasis und LV95-Transformation

- Status: Akzeptiert (P0); unabhängige Verifikation mit amtlichen Kontrollpunkten in Gate B offen
- Bezug: FR-002, GEO-003, GEO-005, Masterprompt §8.2, T-01/GC-01

## Entscheidung
1. **Intern** WGS84-geodätisch, Winkel in Radiant, Längen in Meter. Kartesisch über ECEF und lokales ENU.
2. **Höhen** tragen immer einen `VerticalReference` (`ELLIPSOID_WGS84`, `ELLIPSOID_BESSEL_1841`,
   `LHN95`, `LN02`, `UNKNOWN`). Ellipsoidische und physikalische Höhen werden nie still vermischt.
3. **LV95**: eigene Implementierung der *strengen* swisstopo-Formeln (Translation CHTRS95→CH1903+,
   Bessel-Ellipsoid, schiefachsige Zylinderprojektion) statt PROJ:
   - keine native C-Abhängigkeit in P0, voll offline, deterministisch;
   - Formeln sind publiziert und kompakt; Tests vergleichen gegen unabhängige Werte.
   PROJ/GDAL bleiben Kandidaten für Reprojektion von Rasterdaten (P1).
4. **Annahme WGS84 ≈ CHTRS95/ETRS89.** Die Differenz liegt durch Kontinentaldrift unter 1 m; die
   Ergebnisse weisen deshalb eine Unsicherheit von 1 m aus. Für cm-Genauigkeit wäre swisstopo
   REFRAME bzw. ein ETRF↔ITRF-Modell nötig (eigenes ADR, wenn ein Anwendungsfall es verlangt).
5. **Höhentransformation** nur ellipsoidisch. LHN95/LN02 werden mangels Geoidmodell (CHGeo2004)
   unverändert übergeben, mit Warnung `HEIGHT_NOT_TRANSFORMED`. Gemessener Lageeinfluss bei 60 m
   Höhenfehler: 1,5 mm (Test `lv95_height_influence_on_position`).
6. **Anwendungsbereich** (technische Festlegung): Fehler ausserhalb von Breite 45,3°–48,3° und Länge
   5,4°–11,1° (bzw. E 2 420 000–2 900 000, N 1 030 000–1 350 000); Warnung
   `OUTSIDE_PRIMARY_DOMAIN` ausserhalb eines Rechtecks um die Schweiz.

## Bekannte Grenzen
- Der Kernbereich ist ein Rechteck. Grenznahe Orte im Ausland (z. B. Konstanz) erhalten keine Warnung.
  Eine Landesgrenzen-Maske folgt mit den Geodaten (P1).
- Die Referenzwerte in T-01 stammen aus den swisstopo-*Näherungs*formeln (≈ 1 m). Eine Prüfung mit
  amtlichen Fixpunkten bzw. REFRAME-Ergebnissen auf mm-Niveau steht aus (Gate B).
