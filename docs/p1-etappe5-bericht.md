# P1 Etappe 5 – Bericht (AST-002 Dämmerung und Zeitleiste)

Auftrag: «Starte Etappe 5» (2026-12-14). Umfang: AST-002 vollständig.
Referenzwerte wieder bei JPL Horizons abgefragt (gleiche öffentliche Orte und gleiches Verfahren wie T-06).

## AST-002 – Abdeckung

Pflichtenheft: «Bürgerliche, nautische und astronomische Dämmerung, goldene/blaue Stunde mit dokumentierter
Definition, frei wählbare Sonnenhöhen, Sonnenhöchststand; interaktive Zeitleiste Sekunden bis Jahre mit
Vor-/Rücklauf.» Abnahme: «Zeitleiste und Sucher zeigen bei identischem UTC-Zeitpunkt dieselbe Position.»

| Teil | Umsetzung | Nachweis |
|---|---|---|
| Bürgerliche, nautische, astronomische Dämmerung | `pp_astro::sun_bands`: Zeiträume je Band, lückenlos über den Tag, mit Morgen/Abend | T-06b: 256 Schwellendurchgänge, max. 0,17 s; 440 Bandgrenzen |
| Goldene/blaue Stunde | dieselbe Funktion, Definition unten | T-06b (Schwellen −6°, −4°, +6°) |
| Frei wählbare Sonnenhöhen | `pp_astro::elevation_crossings` (bis 16 Höhen, −90°…+90°; geometrisch oder mit Refraktion) | T-06b (+10°), Unit-Tests (Validierung, Refraktion) |
| Sonnenhöchststand | obere Kulmination (`transits`), in der Oberfläche «Höchststand» | T-06b: Höhe 0,34″ vom Maximum |
| Interaktive Zeitleiste | `Timeline.tsx`: Bänder, Höhenkurven Sonne/Mond, Ereignismarken, Klicken/Ziehen, Schritte 1 s … 1 Jahr, Vor-/Rücklauf | `timeline.test.ts` (Zeitschritte, Abbildung); Handtest offen |
| **Abnahme Zeitleiste = Sucher** | Kurven der Zeitleiste aus derselben Rechnung wie der Sucher; die Marken am Zeitpunkt kommen direkt aus der Sucherszene und werden nur gezeigt, wenn die Szene für genau diesen UTC-Zeitpunkt gerechnet ist | `timeline_and_viewfinder_show_the_same_position_at_the_same_utc`: Abweichung < 1·10⁻⁹° (n = 18) |

## Definitionen

Alle Schwellen gelten für die **Höhe des Sonnenmittelpunkts ohne Refraktion**, wie im Astronomical Almanac.

| Band | Mittelpunktshöhe h |
|---|---|
| Nacht | h < −18° |
| Astronomische Dämmerung | −18° ≤ h < −12° |
| Nautische Dämmerung | −12° ≤ h < −6° |
| Bürgerliche Dämmerung | −6° ≤ h < −50′ |
| Tag | h ≥ −50′ (= Auf-/Untergang des Oberrands mit 34′ Refraktion, wie in Etappe 4) |
| Blaue Stunde | −6° ≤ h < −4° |
| Goldene Stunde | −4° ≤ h < +6° |

Für blaue und goldene Stunde gibt es keine Norm. Die Werte oben sind die Festlegung dieser App. Wer andere
Grenzen will, trägt eigene Sonnenhöhen ein.

## Oberfläche

- Neues Panel **«Zeitleiste»** über dem Sucher:
  - Farbbänder für Nacht, Dämmerungen und Tag; oben schmale Streifen für die blaue und die goldene Stunde.
  - Höhenkurven von Sonne (durchgezogen) und Mond (gestrichelt), Horizontlinie, Marken für Auf-/Untergang (↑↓) und Kulmination (▲).
  - Senkrechte rote Linie = gewählter Zeitpunkt, mit Sonne und Mond aus der Sucherszene.
  - Klicken oder Ziehen setzt den Zeitpunkt (auf die Sekunde).
  - Knöpfe −/+ 1 J, 1 Mt, 1 T, 1 h, 10 min, 1 min, 1 s.
  - Rücklauf/Anhalten/Vorlauf mit Schritt je Takt (10 s bis 1 Monat, Takt 0,6 s).
  - Zeile darunter: Datum und Uhrzeit, aktuelles Band, Azimut/Höhe von Sonne und Mond.
- Seitenleiste «Zeit»: Eingabe mit Sekunden; neues Feld **«Eigene Sonnenhöhen»** (z. B. «3; 10; -2,5»).
- Panel «Sonne und Mond am …»:
  - Tabelle Dämmerung, blaue und goldene Stunde mit Morgen und Abend (Zeiten anklickbar);
  - Hinweis, wenn es keine astronomische Nacht gibt;
  - Durchgänge der eigenen Sonnenhöhen;
  - «Höchststand» statt «Kulmination» bei der Sonne.

Zeitschritte: Sekunden bis Stunden sind feste Dauern in UTC. Tage, Monate und Jahre sind Kalenderschritte in
Europe/Zurich: Die lokale Uhrzeit bleibt, der Kern rechnet nach UTC um. Bei der Zeitumstellung gilt die frühere
Zuordnung. Monatsenden werden begrenzt (31.01. + 1 Monat → 28./29.02.).

## Technik

- Tagesereignisse (`day_events`) liefern neu `sunBands`, `sunElevationCrossings` und `timeline` (Bahnpunkte alle 10 min).
- Neuer Tauri-Befehl `moon_now`: Beleuchtung des Mondes zu einem Zeitpunkt.
  - Die Tagesereignisse werden nur noch bei anderem Standort, Datum, Höhenmodell oder anderen Sonnenhöhen neu gerechnet.
  - Vorher lösten sie bei jeder Uhrzeitänderung neu aus. Das hätte die Wiedergabe gebremst.
- Die Suche verwendet dieselbe interpolierte Sonnenbahn wie in Etappe 4, mit Abtastschritt 60 s.

## Geänderte und neue Dateien

- Kern:
  - `crates/astro/src/twilight.rs` (neu), `events.rs` (Hilfsfunktionen crate-intern geöffnet), `lib.rs`
  - `crates/viewfinder/src/events.rs`
- Tests:
  - `crates/astro/tests/reference_t06b_twilight.rs` (neu)
  - `crates/viewfinder/tests/timeline_agrees_with_viewfinder.rs` (neu)
  - `crates/viewfinder/tests/copernicus_events.rs` (neue Signatur)
- Referenz: `tests/reference/tools/fetch_horizons_t06b.py`, `tests/reference/golden/T-06b_twilight_horizons.json`
- Desktop:
  - `apps/desktop/src-tauri/src/main.rs` (`sky_events` mit Sonnenhöhen, `moon_now`), `Cargo.toml` (`pp-astro`), `Cargo.lock`
  - `apps/desktop/src/Timeline.tsx`, `timeline.ts`, `timeline.test.ts` (neu)
  - `apps/desktop/src/App.tsx`, `SkyEvents.tsx`, `api.ts`, `style.css`
- Doku: dieser Bericht, `docs/toleranzmatrix.md`, `docs/konflikte.md` (K-13), `docs/register/data-sources.json`, `HANDOVER.md`, `README.md`

## Prüfungen (lokal, 2026-12-14)

- `npm run verify`: alle 6 Schritte grün.
- Rust: 126 Tests bestanden, 0 fehlgeschlagen. Neu sind 4 Unit-Tests für die Dämmerung, 3 Tests T-06b und der Abnahmetest Zeitleiste = Sucher.
- Desktop-Vitest: 12/12, davon 4 neu für die Zeitleiste. Contracts: 30/30.
- App gebaut nach `target/etappe5/debug/photoplanner-desktop.exe`.

**Handtest:** vom Auftraggeber am 2026-12-15 bestanden gemeldet (Schritte unten).

## Handtest

1. Laufende App schliessen, dann `C:\Projekte\Photo_Planner\target\etappe5\debug\photoplanner-desktop.exe` starten.
2. Standort Männlichen (46.6122 / 7.9416), Datum 20.03.2027.
   - Erwartung: Zeitleiste mit dunkler Nacht links und rechts, hellem Tag in der Mitte, blaue und orange Streifen am Morgen und am Abend.
   - Die Tabelle «Dämmerung, blaue und goldene Stunde» zeigt Zeiten für Morgen und Abend.
3. In der Zeitleiste klicken und ziehen. Erwartung: Uhrzeit, Sucher und rote Linie folgen.
   - Die Werte «Sonne … / …°» unter der Leiste entsprechen der Tabelle im Sucher.
4. Knöpfe ausprobieren: +1 s, +10 min, +1 T, +1 Mt, +1 J. Erwartung: Die lokale Uhrzeit bleibt bei Tag/Monat/Jahr gleich.
5. Vorlauf ▶▶ mit «10 min / Takt». Erwartung: Die Linie wandert, der Sucher läuft mit; ❚❚ hält an.
6. Eigene Sonnenhöhen «10» eintragen. Erwartung: rote Marken bei 10° in der Zeitleiste und Zeiten im Panel.
7. Datum 21.06.2027: Hinweis «Keine astronomische Nacht an diesem Tag».

## Einschränkungen

- Dämmerung ohne Refraktion und ohne Gelände: Sie gilt für den mathematischen Horizont. Berge verkürzen die
  tatsächliche goldene Stunde am Standort. Die Kontakte am Gelände (Etappe 4) zeigen, wann die Sonne hinter dem Grat verschwindet.
- Eigene Sonnenhöhen werden nicht im Projekt gespeichert (nur für die Sitzung). Das würde den Projektvertrag erweitern; offen für später.
- Bänder kürzer als 1 min (Sonne streift eine Schwelle) können fehlen.
- Der Höchststand ist die Kulmination. Das echte Höhenmaximum liegt bis 41 s daneben, die Höhe weicht < 0,5″ ab.
- Die Zeitleiste zeigt einen lokalen Tag. Bei Schritten über den Tag hinaus lädt sie den neuen Tag nach
  (bis zur Antwort zeigt sie einen Hinweis statt der Linie).
- Wiedergabe: Der Sucher rechnet je Takt neu. Im Debug-Build kann er bei schnellem Takt hinterherhinken;
  die Marken erscheinen erst, wenn die Szene zum Zeitpunkt passt.

## Nächster Schritt

Handtest bestanden, Commit freigegeben (2026-12-15). Danach P1-Abschluss prüfen (offene Punkte in HANDOVER), insbesondere
den manuellen Abnahmedurchgang aus Etappe 2 und die Lizenzbestätigungen (Gate D).
