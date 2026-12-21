# P7 Etappe D1 – Geoidgitter EGM2008 (GEO-003, TER-005)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden**, [ADR-0044](adr/0044-geoid-egm2008.md) freigegeben (2026-12-21).

## Was sich ändert

Höhen aus dem Copernicus-Höhenmodell gelten über dem Geoid EGM2008. Sichtlinie, Horizont, Sucher, Suche und Messung rechnen sie jetzt im Europa-Ausschnitt
in ellipsoidische Höhen um. Die Warnung «ohne Geoidmodell als ellipsoidisch behandelt» erscheint dort nicht mehr.

Die Wirkung ist klein: Beim Beispiel Grindelwald → Eiger beträgt N am Standort 52,03 m, am Ziel 52,41 m; der Höhenwinkel der Messung ändert sich von
26,2835° auf 26,2863° (+0,0028°).

## Daten

| Angabe | Wert |
|---|---|
| Quelle | cdn.proj.org, `us_nga_egm08_25.tif`, «Derived from work by NGA. Public Domain» |
| Geladen am | 2026-12-21, 80 585 622 Bytes, SHA-256 `4191d471…bef17a` |
| Eingebaut | Ausschnitt 34…72° N, 25° W…45° E, 3 069 506 Bytes, SHA-256 `8064e8f2…556f6f2` |

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-core --test geoid` | Werte für Bern, Island, Mittelmeer im erwarteten Bereich; Interpolation; Ränder; nur EGM2008 |
| `cargo test -p pp-geo --test geoid` | EGM2008-Höhen ergeben denselben Winkel wie die ellipsoidischen; Höhenunterschied unverändert |
| alle Rust-Tests | 569 bestanden vor den neuen Geoidtests, keine Erwartung geändert |
| App (Testvariante, Beispiel Grindelwald → Eiger) | Sichtlinie 26,092° (k = 0,13), keine Geoid-Warnung |

Nicht geprüft: Vergleich mit unabhängig berechneten Undulationswerten (die NGA-Seite war nicht erreichbar); Android-App auf einem Gerät.

## Handtest (durch den Auftraggeber)

1. «Beispiel laden» (Höhenkachel N46 E007/E008): Unter «Sichtlinie: Einzelheiten» steht beim gewählten Modell der Höhenwinkel 26,092°.
2. In den Warnungen und Ergebnisdetails steht nichts mehr von fehlendem Geoidmodell.
3. Sucher, Horizont 360° und eine Rückwärtssuche wie gewohnt verwenden: nichts verschiebt sich sichtbar.
