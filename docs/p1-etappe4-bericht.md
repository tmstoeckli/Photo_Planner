# P1 Etappe 4 – Bericht (AST-001 Sonne und Mond)

Auftrag: «Starte Etappe 4» (2026-12-14). Umfang laut Rückfrage: **AST-001 vollständig**.
AST-002 (Dämmerung, goldene/blaue Stunde, Zeitleiste) folgt als Etappe 5.
Abfrage von Referenzwerten bei JPL Horizons wurde vom Auftraggeber freigegeben.

## AST-001 – Abdeckung

Pflichtenheft: «Topozentrische Positionen, Azimut/Höhe, Auf-/Untergänge, Mondphase, Beleuchtungsgrad,
Entfernung, scheinbarer Durchmesser, Kulmination, Perigäum/Apogäum, Mondbahn. Geometrische, scheinbare
und beobachtete Koordinaten unterscheiden.» Abnahme: «Referenzfälle gegen etablierte Ephemeriden und
Zeitstandards; Scheibenkontakte am Horizont getestet.»

| Teil | Umsetzung | Nachweis |
|---|---|---|
| Topozentrische Position, Azimut/Höhe, Entfernung, Durchmesser | bestand (P1-Vorstufe) | T-03 gegen DE441 |
| Geometrisch / scheinbar / beobachtet | `TopocentricPosition` um geometrischen Azimut/Höhe ergänzt; scheinbar = Lichtlaufzeit + Aberration; beobachtet = mit Refraktion (`RefractionMode`) | Unit-Test: Sonne 15–26″ Unterschied (Aberration), Mond < 3″ |
| Auf-/Untergang | `pp_astro::horizon_crossings` für Oberrand/Mitte/Unterrand gegen beliebigen Horizont; Refraktion keine/Almanach 34′/Standardatmosphäre | T-06: 160 Ereignisse, max. 0,88 s |
| Kulmination | `pp_astro::transits` (Meridiandurchgang Ost→West) | T-06: 24 Fälle, 0,50 s / 1,8″ |
| Mondphase, Beleuchtungsgrad | `moon_illumination` (Phasenwinkel, Anteil, Elongation, zu-/abnehmend), `lunar_phases` | T-06: Anteil 2,4·10⁻⁵, Phasen 13,6 s |
| Perigäum/Apogäum | `lunar_distance_extremes` | T-06: 7,2 min / 6,8 km |
| Mondbahn | `pp_astro::track`; im Sucher Bahn von Sonne und Mond ± 3 h, Punkte alle 10 min, Stundenmarken | Unit-Test Szene (Bahnpunkt «jetzt» = Körperposition) |
| **Scheibenkontakte am Horizont** | `pp_viewfinder::day_events`: Oberrand/Mitte/Unterrand gegen den Geländehorizont aus dem Höhenmodell | Synthetischer Ringwall (Reihenfolge, Horizonthöhe analytisch); Copernicus: Mond über dem Eiger |

## Beispiel mit echtem Gelände (Copernicus, lokal)

Männlichen, Kamera 1,6 m über Grund, Nacht 23./24. Juni 2027 (MESZ = UTC + 2 h):

| Zeit MESZ | Ereignis | Azimut | Horizont |
|---|---|---|---|
| 01:21:45 | Oberrand erscheint (Vorgipfel) | 122,0° | 11,8° |
| 01:28:55 | Scheibe ganz frei | 123,4° | 12,3° |
| 01:38:22 | Scheibe verschwindet hinter der Eigerflanke | 125,3° | 14,1° |
| 01:45:13 | Oberrand erscheint links vom Eigergipfel | 126,7° | 15,1° |
| 01:52:12 | Scheibe ganz frei | 128,1° | 15,5° |

Das passt zur Planung aus Etappe 2 («24.06.2027 01:52»).

## Oberfläche

- Neues Panel **«Sonne und Mond am …»** für den aktiven Standort und das lokale Datum:
  - Auf-/Untergang (Oberrand, Almanach-Konvention) und Kulmination;
  - Tabelle der Kontakte am Gelände (Oberrand erscheint → Scheibe ganz frei; Unterrand berührt → Scheibe verschwunden);
  - Mondphase, Beleuchtung, Entfernung, Durchmesser, nächste Phasen, Perigäum/Apogäum.
- Ein Klick auf eine Zeit stellt Sucher, Karte und Profil auf diesen Moment.
- Der Sucher zeigt die Bahnen von Sonne und Mond ± 3 h mit Stundenmarken.
- Fehlen Höhendaten, erscheint ein Hinweis (GEO-005). Es wird kein Gelände angenommen.

## Technik

- Neuer Tauri-Befehl `sky_events`: lokales Datum + Zeitzone → UTC-Fenster (Mitternacht bis Mitternacht, sommerzeitfest).
- Bahn intern alle 10 min exakt gerechnet und kubisch interpoliert. T-06 liefert damit unveränderte Werte.
- Geländehorizont: Grobabtastung 0,5° als Schranke, dann Strahlen im 0,05°-Raster nur in Horizontnähe.
- `Cargo.toml`: `pp-astro`, `pp-geo`, `pp-viewfinder` und `sofars` werden auch im Entwicklungs-Build optimiert.
  Der Debug-Test am Eiger dauert damit 6,5 s statt 130 s.
- `UtcInstant`: `unix_seconds`, `from_unix_seconds`, `plus_seconds`.

## Geänderte und neue Dateien

- Kern:
  - `crates/astro/src/events.rs` (neu), `topocentric.rs` (Beobachtungsrahmen, geometrische Richtung, Ekliptik), `vector.rs`, `lib.rs`
  - `crates/viewfinder/src/events.rs` (neu), `lib.rs` (Bahnen in der Szene)
  - `crates/core/src/time/instant.rs`; `Cargo.toml` (Profil)
- Tests:
  - `crates/astro/tests/reference_t06_events.rs` (neu)
  - `crates/viewfinder/tests/copernicus_events.rs` (neu, nur mit lokalen Kacheln)
- Referenz: `tests/reference/tools/fetch_horizons_t06.py`, `tests/reference/golden/T-06_events_horizons.json`
- Desktop:
  - `apps/desktop/src-tauri/src/main.rs` (`sky_events`)
  - `apps/desktop/src/SkyEvents.tsx` (neu), `App.tsx`, `Viewfinder.tsx`, `api.ts`, `style.css`
- Doku: dieser Bericht, `docs/toleranzmatrix.md`, `docs/konflikte.md` (K-8), `docs/register/data-sources.json`, `HANDOVER.md`, `README.md`

## Prüfungen (lokal, 2026-12-14)

- `npm run verify`: alle 6 Schritte grün.
- Rust: 118 Tests bestanden, 0 fehlgeschlagen, inkl. T-06 (5 Tests) und Copernicus-Kontakte.
- App gebaut nach `target/etappe4/debug/photoplanner-desktop.exe`.
  - Die laufende App-Instanz des Auftraggebers wurde nicht beendet.

**Nicht geprüft:** die Bedienung der neuen Oberfläche (Panel, Klick auf Zeiten, Bahnen im Sucher). Handtest siehe unten.

## Handtest

1. `C:\Projekte\Photo_Planner\target\etappe4\debug\photoplanner-desktop.exe` starten (vorher die laufende App schliessen).
2. Standort Männlichen (46.6122 / 7.9416), Ziel Eiger, Datum 24.06.2027, Zeit 01:45.
   - Erwartung: Panel zeigt Kontakte wie in der Tabelle oben.
   - Der Mond steht im Sucher knapp links vom Eiger, seine Bahn verläuft schräg nach rechts oben.
3. In der Kontakttabelle auf «Scheibe ganz frei 01:52:12» klicken. Erwartung: Sucher springt auf 01:52, der Mond steht ganz über dem Grat.
4. Datum auf einen Tag im Dezember stellen: Die Sonne geht spät auf, die Kontakte verschieben sich.

## Einschränkungen

- Refraktion:
  - Standardatmosphäre (Sæmundsson) am Gelände, 34′ am mathematischen Horizont.
  - Inversionen und Föhn können Kontakte um Minuten verschieben.
  - Das vollständige Modell folgt mit TER-005 (P2).
- UT1 = UTC angenommen. Der Zeitfehler der Ereignisse bleibt unter 1 s.
- Perigäum/Apogäum: SOFA `moon98` liegt bis 7 min bzw. 7 km neben DE441. Für Fotoplanung ist das unkritisch.
- Kontakte hängen vom Höhenmodell ab: Copernicus unterschätzt steile Gipfel (Jungfrau −66 m, siehe Etappe 3).
- Polarregionen: Ereignisse werden gefunden, aber streifende Durchgänge (Sonne knapp am Horizont) sind empfindlich auf die Refraktion.
- Ephemeride belegt 2000–2040. Ausserhalb: Warnung.

## Nächster Schritt

Commit vom Auftraggeber freigegeben (2026-12-14); Handtest-Ergebnis nicht gemeldet. Danach Etappe 5: AST-002 (Dämmerung, goldene/blaue Stunde, Zeitleiste).
