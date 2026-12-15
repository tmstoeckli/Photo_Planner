# ADR-0010: Karten- und Höhendaten für P1 (Konzept ADR-04)

- Status: Akzeptiert (Entscheid des Auftraggebers vom 2026-12-14, Start P1);
  Lizenzen OSM, OpenFreeMap und Copernicus DEM vom Auftraggeber am 2026-12-15 bestätigt (Gate D);
  swisstopo bleibt offen (noch nicht integriert)
- Bezug: GEO-001, GEO-005, TER-001, EXT-002, Konzept Gate D

## Kontext
P1 braucht eine Europakarte und ein einfaches Höhenmodell. swisstopo ist für die Schweiz
genauer, deckt aber nur die Schweiz ab.

## Entscheidung
1. **Karte:** OpenStreetMap-Vektorkacheln (Anbieter z. B. OpenFreeMap) mit MapLibre GL JS.
   Pflicht: Namensnennung «© OpenStreetMap-Mitwirkende».
2. **Höhenmodell:** Copernicus DEM GLO-30 (Europa). Der Kern greift über einen Port
   (`pp_geo::ElevationModel`) auf Höhen zu; die Datenquelle ist austauschbar.
3. **swisstopo** (swissALTI3D, Landeskarten) folgt später als zweite, regional bevorzugte Quelle (GEO-005).
4. Die Quellen bleiben im Register mit Status `open`, bis der Auftraggeber die Bedingungen
   (Offline-Zwischenspeicher, Weitergabe, kommerzielle Nutzung) bestätigt. Bis dahin werden
   keine Karten- oder DEM-Daten mit der Anwendung ausgeliefert (Prüfskript des Registers).

## Umsetzung (P1 Etappe 2)
- Copernicus-Kacheln (GeoTIFF, Float32, DEFLATE mit Fliesskomma-Prädiktor) liest `pp_geo::read_geotiff`
  in reinem Rust (`tiff`). Der Benutzer importiert Kacheln selbst; sie werden in den App-Datenordner kopiert.
  Höhenbezug EGM2008 (neu im Vertrag).
- Die Karte (MapLibre GL, Stil OpenFreeMap «liberty») lädt erst nach Zustimmung (SEC-001, Konflikt K-11).

## Konsequenzen
- Ausserhalb geladener DEM-Kacheln liefert der Kern einen expliziten Fehler statt erfundenem
  Gelände (GEO-005).
- Tests verwenden synthetisches Gelände (`synthetic-test-data`), nicht die echten DEM-Daten.
