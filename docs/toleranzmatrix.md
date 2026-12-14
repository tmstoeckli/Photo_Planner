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

**Hinweis:** Die mm-Genauigkeit der LV95-Formeln ist noch **nicht** gegen amtliche Kontrollpunkte
belegt. Die Tests zeigen nur, dass die Implementierung innerhalb der Genauigkeit der
Näherungsformeln (≈ 1 m) liegt und in sich konsistent ist.
