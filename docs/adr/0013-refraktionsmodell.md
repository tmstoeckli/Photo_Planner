# ADR-0013: Refraktionsmodell und Unsicherheitsband

- Status: **Akzeptiert** (P2 Etappe 1) – Bandbreiten vom Auftraggeber am 2026-12-15 freigegeben
- Bezug: TER-005, TER-003, TER-002, AST-001; Konflikt K-8; Masterprompt §8.4 (Unsicherheiten)

## Kontext
P1 rechnete fest mit k = 0,13 für Gelände und Ziele und mit der Standardatmosphäre (Sæmundsson, 1010 hPa,
10 °C) für Sonne und Mond. TER-005 verlangt: geometrische und refraktionskorrigierte Sichtlinie vergleichbar,
Standardatmosphäre und manuelle Temperatur-/Druckwerte, aussergewöhnliche Refraktion als Unsicherheit;
Abnahme «Modellwechsel und Eingabewerte ändern Ergebnisse reproduzierbar».

## Entscheidung
1. **Ein Modell für alles** (`pp_core::atmosphere::RefractionModel`, Vertrag `Scenario.refraction`):
   `GEOMETRIC` (k = 0, keine astronomische Refraktion), `STANDARD` (k = 0,13; 1010 hPa; 10 °C – identisch
   mit P1), `MANUAL` (Druck 500–1100 hPa, Temperatur −50…50 °C, k −0,5…1). Sichtlinie, Vergleich,
   Horizont, Sucher, Kontakte und Bahnkurven verwenden dasselbe Modell.
2. **Terrestrisch: k direkt.** k hängt fast nur vom Temperaturgradienten in Bodennähe ab, kaum von
   Druck/Temperatur. Eine Herleitung von k aus Druck und Temperatur mit Standardgradient (≈ 0,17 bei
   1010 hPa/10 °C) wäre mit dem geodätischen Standardwert 0,13 unverträglich und wurde verworfen.
3. **Astronomisch: Sæmundsson** mit Faktor (P/1010)·(283/T). Ein strengeres Schichtenmodell
   (z. B. Auer-Standish) bringt bei unbekanntem Temperaturprofil keine bessere Vorhersage.
4. **Unsicherheitsband** um das gewählte Modell, gegensinnig kombiniert (konservativ):
   Grenzfall «Körper tief/Gelände hoch» = k + 0,1 und astronomisch × 0,8; Grenzfall «Körper hoch/Gelände tief»
   = k − 0,1 und astronomisch × 1,2. Beim geometrischen Modell gibt es kein Band (Vergleichsfall).
   - Sichtlinie: Sichtbarkeit und Freiheit für k = 0, Modell und beide Bandgrenzen (exakt, gleiche Rechnung).
   - Horizontmaske: Geländekante für beide Bandgrenzen (ein Strahl, alle k gleichzeitig).
   - Sucher: Sichtbarkeit von Sonne/Mond in beiden Grenzfällen.
   - Kontakte: früheste/späteste Zeit linear geschätzt (Δt = −δ/f′), geprüft gegen vollständige
     Neuberechnung (< 5 s); streifende Kontakte (|Δt| > 30 min) werden als solche gekennzeichnet.
5. Almanach-Auf-/Untergang (34′) und Dämmerung (geometrische Sonnenhöhe) bleiben **per Definition**
   unabhängig vom gewählten Modell.

## Annahme zur Bandbreite (freigegeben 2026-12-15)
k ± 0,1 deckt die übliche Tagesschwankung über Gelände ab (typisch etwa 0,05–0,25); ± 20 % der astronomischen
Refraktion entsprechen am Horizont ≈ ± 6′. Inversionen, Föhn oder überhitzter Boden können beides deutlich
überschreiten; die Warnung sagt das ausdrücklich. Die Werte sind Konstanten in `pp_core::atmosphere`
(`BAND_TERRAIN_K_DELTA`, `BAND_ASTRONOMICAL_RELATIVE`) und lassen sich nach Entscheid ändern oder
einstellbar machen.

## Konsequenzen
- Standard reproduziert P1 bitgenau (alle P1-Tests unverändert grün).
- Projekte ohne `refraction` öffnen mit Standardatmosphäre (additives Feld, Schemaversion bleibt 1).
- Das Band verdreifacht die Strahlen der Horizontmaske nicht (gleiche Abtastung), kostet aber je Kontakt
  zwei zusätzliche Strahlen und je Körper im Sucher zwei Strahlen.
