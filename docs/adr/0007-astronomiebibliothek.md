# ADR-0007: Astronomiebibliothek und Ephemeriden (Konzept ADR-02)

- Status: Akzeptiert für P1 (Auftrag vom 2026-12-14: «ADR-02 auswählen und T-03 umsetzen»);
  fachliche Freigabe durch den Auftraggeber ausstehend
- Bezug: AST-001, Masterprompt §8.1, Konzept §7 und Gate B, Referenzfall T-03/GC-03

## Kontext
Für UC-01 (Vollmond hinter dem Eiger) braucht es topozentrische, scheinbare Sonnen- und
Mondpositionen. Grössenordnungen: Monddurchmesser ≈ 1800″, Bildfeld Vollformat bei 600 mm
≈ 3,44° × 2,29°. Weitere Fehlerquellen sind in Horizontnähe deutlich grösser:
Refraktionsanomalien (Bogenminuten), DEM-Fehler und unbekanntes UT1 bei künftigen Terminen (bis 13,6″).
**Zielvorgabe vor der Messung:** Mondrichtung ≤ 10″, Sonnenrichtung ≤ 2″ gegen eine unabhängige Referenz.

## Geprüfte Optionen (Stand 2026-12-14, an crates.io bzw. Projektseiten geprüft)

| Option | Lizenz | Daten | Bewertung |
|---|---|---|---|
| **sofars 0.6.3** – reine Rust-Portierung von IAU SOFA (`moon98`, `epv00`, IAU 2006/2000A, `c2t06a`, `ab`) | MIT + SOFA-Lizenz | keine (in Code) | offline, deterministisch, keine Datendateien, IAU-Standards für Erdorientierung. Ephemeride vereinfacht → **gemessen** |
| ANISE 1.0.0-beta (Nyx Space) + JPL DE440/DE441 (SPICE-Kernel) | MPL-2.0; JPL-Daten frei | ca. 30 MB+ Kernel, Erdorientierungs-PCK mit begrenzter Vorhersage | höchste Ephemeridengenauigkeit; aber Beta-Version, Datenpakete und -aktualisierung nötig |
| erfars / erfa-sys (Bindings an ERFA C) | MIT/Apache bzw. MPL-2.0 (C-Teil BSD-3) | keine | C-Abhängigkeit im Build (Mobile!), keine Mondephemeride |
| Astronomy Engine | MIT | keine | laut Projekt ±1′ Gesamtgenauigkeit; keine offizielle Rust-Version gefunden |

## Messung (T-03, 2026-12-14)
Referenz: **JPL Horizons, Ephemeride DE441**, 6 Orte (35°–70° N, 30–2110 m), 8 Zeitpunkte
2001–2035 sowie 7 horizontnahe Mondfälle; Daten in `tests/reference/golden/T-03_sun_moon_horizons.json`,
erzeugt mit `tests/reference/tools/fetch_horizons_t03.py`.

| Grösse | Mond (n = 55) | Sonne (n = 48) |
|---|---|---|
| RA/Dec des Datums (UT1-unabhängig): max / RMS | 4,19″ / 2,64″ | 0,05″ / 0,05″ |
| Azimut/Elevation ohne UT1-Daten: max / RMS | 5,44″ / 3,19″ | 3,52″ / 1,78″ |
| Horizontnah (Mond, n = 7): max | 4,57″ | – |
| Distanz: max | 5,0 km | 1,8 km |
| Winkeldurchmesser: max | 0,025″ | 0,001″ |

## Entscheidung
1. **sofars 0.6.3** (Version fest gepinnt) als erste Ephemeride, hinter dem Port
   `pp_astro::Ephemeris` (Adapter `SofaEphemeris`). Die Zielvorgabe wird mit grossem Abstand erfüllt
   (4,2″ ≈ 0,23 % des Monddurchmessers, ≈ 2 Pixel bei 600 mm und 24 MP).
2. **Zugesicherte Schranken** (aus der Messung, aufgerundet): Mond 5″, Sonne 0,5″ Richtungsfehler,
   belegt für 2000–2040. Ohne UT1−UTC kommen bis zu 13,6″ im Azimut hinzu. Ausserhalb von
   2000–2040 wird gerechnet, aber mit Warnung `APPROXIMATE_MODEL` und Status «geschätzt»;
   ausserhalb 1900–2100 folgt der Fehler `E_EPHEMERIS_UNAVAILABLE`.
3. **JPL DE440 über ANISE** bleibt die Ausbauoption, falls ein Anwendungsfall < 1″ verlangt
   (z. B. Bedeckungen, Finsternis-Kontaktzeiten in P4). Der Port erlaubt den Wechsel ohne Änderung der Fachlogik.
4. **Zeitskalen:** TT aus `pp-core` (Schaltsekundentabelle); UT1 nur aus übergebenen EOP-Daten.
   Polbewegung optional. Refraktion folgt mit TER-005 (P2).

## Konsequenzen und Risiken
- `sofars` ist eine Drittportierung mit einem Maintainer. Gegenmassnahmen: Version gepinnt,
  T-03 gegen DE441 in jeder CI. Die Bibliothek prüft ihre Routinen selbst gegen SOFA-Referenzwerte.
- Die SOFA-Lizenz erlaubt kommerzielle Nutzung. Wir verwenden die Bibliothek unverändert;
  Herkunftshinweis in `THIRD_PARTY_NOTICES.md`.
- Die Referenzdaten von Horizons sind eingefroren und versioniert. Neu abrufen nur bewusst,
  denn Horizons kann Modelle und EOP-Vorhersagen ändern.
