# Numerische Toleranzmatrix – Entwurf (P0)

> Status: **Entwurf**, nicht freigegeben (Konzept ADR-05). Enthält nur Werte, die in P0 durch
> Tests belegt sind. Weitere Zeilen werden mit ADR-02/ADR-04 ergänzt.

| Größe | Verfahren | Toleranz im Test | Gemessen (2026-12-14) | Referenz | Test |
|---|---|---|---|---|---|
| LV95 E/N vs. publiziertes Rechenbeispiel | streng (swisstopo) | 1,5 m | 0,26 m | swisstopo-Näherungsbeispiel (≈1 m genau) | `t01_published_forward_example` |
| WGS84 aus LV95 (Bern 2 600 000 / 1 200 000) | streng | 1,5 m | 0,66 m | swisstopo-Näherungsformel, Werte auf 5 Dezimalen gerundet | `t01_published_inverse_example` |
| LV95 über Gitter Schweiz vs. Näherungsformel | streng | 1,5 m | max. 0,80 m | swisstopo-Näherungsformel (unabhängige Implementierung im Test) | `t01_grid_against_independent_approximation` |
| LV95-Roundtrip Lage | streng | 1 mm | 6·10⁻⁹ m | Selbstkonsistenz | `t01_roundtrip_grid_submillimetre` |
| LV95-Roundtrip ellipsoidische Höhe | streng | 1 mm | 3·10⁻⁹ m | Selbstkonsistenz | ebd. |
| Bern-Projektionszentrum → (2 600 000, 1 200 000) | streng | 1 µm | < 1 µm | Definition | `projection_center_maps_to_false_origin` |
| ECEF ↔ geodätisch (WGS84, Bessel) | iterativ | 1 µm | < 1 µm | Selbstkonsistenz | `roundtrip_grid` |
| TT − UTC | Tabelle + Definition | exakt | exakt | IERS Bulletin C | `time_scale_golden_cases` |
| TDB − TT | USNO-Circ.-179-Näherung | \|Δ\| < 1,7 ms (Plausibilität) | – | Amplitude der Reihe | `tdb_minus_tt_amplitude` |
| Lokale Zeit Europe/Zurich bei Zeitumstellung | tzdb | exakt | exakt | EU-Regel 2000/84/EG | `t02_dst_golden_cases` |

| Mondrichtung RA/Dec des Datums, topozentrisch scheinbar | sofars moon98 + IAU 2006/2000A | 5″ | max. 4,19″, RMS 2,64″ (n = 55) | JPL Horizons DE441 | `t03_sun_and_moon_against_horizons_de441` |
| Sonnenrichtung RA/Dec des Datums | sofars epv00 | 0,5″ | max. 0,05″ (n = 48) | JPL Horizons DE441 | ebd. |
| Mond Azimut/Elevation ohne UT1-Daten (airless) | dito + c2t06a, UT1 = UTC | 5″ + 13,6″ | max. 5,44″, RMS 3,19″ | JPL Horizons DE441 | ebd. |
| Sonne Azimut/Elevation ohne UT1-Daten | dito | 0,5″ + 13,6″ | max. 3,52″ | JPL Horizons DE441 | ebd. |
| Mond horizontnah (|El| < 6°), airless | dito | 5″ + 13,6″ | max. 4,57″ (n = 7) | JPL Horizons DE441 | ebd. |
| Mond-Winkeldurchmesser | R = 1737,4 km | (informativ) | max. 0,025″ | JPL Horizons | ebd. |

| Geodätische Distanz WGS84 (Vincenty) | iterativ, 1e-12 | 1 mm | 2·10⁻⁶ m (n = 14, bis 3 000 km) | GeographicLib 2.1 (Karney) | `t04_geodesic_against_geographiclib` |
| Azimut / Gegenazimut | dito | 1·10⁻⁶ ° | 7,9·10⁻¹¹ ° | GeographicLib 2.1 | ebd. |
| Schrägdistanz, geometrischer Höhenwinkel (ECEF/ENU) | geschlossen | 1 mm / 1·10⁻⁸ ° | innerhalb | unabhängige ECEF/ENU-Formeln im Generator | ebd. |
| Wirkung Geoid: gemeinsame Verschiebung 50 m auf 6 km | analytisch | < 2·10⁻⁴ ° | 1,2·10⁻⁴ ° | sin·cos·Δh/R | `t04b_geoid_effect_is_quantified` |
| Wirkung Geoid: Neigung 1 m über 6,2 km | analytisch | 0,005–0,012 ° | 0,0085 ° | Δh/s | ebd. |
| Sucher: Azimut/Höhe Eiger, Mönch, Jungfrau | Pinhole + Roll | 1·10⁻⁷ ° | innerhalb (n = 12) | unabhängiges Python-Modell | `t05_landmarks_against_independent_projection` |
| Sucher: Bildposition der Landmarken | dito | 1·10⁻³ mm | innerhalb | dito | ebd. |
| Horizontkante = DEM-Gipfel (Copernicus, lokal) | Strahlverfolgung | 0,3 ° / 400 m | max. 0,07 ° / 262 m (Jungfrau) | DEM-Gipfelpunkt | `landmarks_form_the_horizon_from_maennlichen` |

Die Schranken für Sonne/Mond gelten für 2000–2040 (Referenzzeitraum 2001–2035). Ausserhalb wird mit
Status «geschätzt» und Warnung gerechnet. Refraktion ist nicht enthalten.

**Hinweis:** Die mm-Genauigkeit der LV95-Formeln ist noch **nicht** gegen amtliche Kontrollpunkte
belegt. Die Tests zeigen nur, dass die Implementierung innerhalb der Genauigkeit der
Näherungsformeln (≈ 1 m) liegt und in sich konsistent ist.
