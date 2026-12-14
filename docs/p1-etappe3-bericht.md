# P1 Etappe 3 – Bericht (Abschluss P1-Lücken)

Auftrag: «Starte Etappe 3», Variante «P1 abschliessen» (2026-12-14). Ziel: die offenen
Abnahmekriterien der P1-Anforderungen schliessen. AST-001 (Auf-/Untergang, Scheibenkontakte) war
ausdrücklich nicht Teil dieser Etappe.

## Ergebnis je Anforderung

| Anforderung | Kriterium (Pflichtenheft) | Umsetzung | Nachweis |
|---|---|---|---|
| GEO-003 | Tests gegen unabhängige geodätische Referenzfälle; Eingaben und Einheiten dokumentiert | `pp_geo::geodesic_inverse` (Vincenty, WGS84) und `pp_geo::measure`: Geodäte, Azimut, Gegenazimut, Höhenunterschied, Schrägdistanz, geometrischer und scheinbarer Höhenwinkel. Referenz T-04 mit GeographicLib 2.1 (Karney), 14 Fälle von 0 m bis 3 000 km, inkl. Polarregion | `crates/geo/tests/reference_t04_geodesic.rs`; Generator `tests/reference/tools/make_geodesic_t04.py`; Konventionen im Golden-File |
| VIS-001 | Vergleich mit analytischen Winkeln und Referenzlandmarken | T-05: Eiger, Mönch, Jungfrau vom Männlichen, 4 Kamera-Setups (24/35/200 mm, Roll 0°/5°), unabhängiges Python-Projektionsmodell. Zusätzlich mit echtem Copernicus-DEM: die Horizontkante fällt in Richtung und Distanz auf den DEM-Gipfel | `crates/viewfinder/tests/reference_t05_landmarks.rs`; `crates/geo/tests/copernicus_local.rs` (läuft nur mit lokalen Kacheln) |
| GEO-002 | Mind. 2 Standorte und 3 Ziele speicher- und vergleichbar | Listen für Standorte und Ziele (Karte oder von Hand), aktiver Standort, Ziel im Sucher. Neuer Tauri-Befehl `compare`: Tabelle Standort × Ziel mit Distanz, Azimut, Höhenunterschied, Höhenwinkel und Sicht (frei/verdeckt ab …) | `apps/desktop/src/project.test.ts` (2 × 3 Roundtrip); Fixture `tests/contracts/valid/project.with-view.v1.json` |
| FR-001 | Speichern, Schliessen, Öffnen stellt alle Felder **und Ansichten** wieder her | Vertrag additiv erweitert: `Project.view` (Kartenausschnitt, Ebenen) und `Scenario.viewfinder` (Ziel/Mond, Schwenk). Speichern ist verlustfrei auch für Felder, die die Oberfläche nicht bearbeitet (Beschreibung, Tags, weitere Varianten, Kameras, Suchaufträge, unbekannte Ebenen) | Tests «Roundtrip …», «zweites Speichern ändert ausser updatedAt nichts», «Felder ausserhalb der Oberfläche bleiben erhalten» |
| GEO-001 | Ebenen einzeln schaltbar; Legende und Quellenangabe korrekt | Schalter für Beschriftungen, Strassen/Wege, Gewässer, Höhenmodell-Kacheln, Sichtlinien, Richtung Sonne/Mond; Legende in der Karte; Quellenangabe des Kartenstils bleibt sichtbar | Sichtprüfung am 2026-12-14: Karte, Legende und Schalter erscheinen (siehe Einschränkungen) |
| TER-001 | DEM-Wechsel ändert Profile sichtbar; Quelle und Rasterweite sichtbar | Kachelliste mit Quelle/Version und Rasterweite N-S × O-W in Metern; unter dem Profil Quelle, Raster und Abtastweite | Code `dem_store.rs` (`spacingNorthM/EastM`), `App.tsx` |
| GEO-005 | Verständliche Grenze ausserhalb der Daten; kein erfundenes Gelände | Hinweis, wenn der aktive Standort oder Punkte im Vergleich ausserhalb der importierten Kacheln liegen; `E_DEM_NO_DATA` wird als «keine Höhendaten – keine Aussage» erklärt. Der Kern rechnet ohne Daten nicht weiter (wie bisher) | Kern-Tests `E_DEM_NO_DATA`; Anzeige in `App.tsx` |

## Wichtige Messwerte

- T-04: grösste Abweichung der Distanz 2·10⁻⁶ m, des Azimuts 7,9·10⁻¹¹ ° (Schranken 1 mm / 1·10⁻⁶ °).
- Copernicus GLO-30 vom Männlichen (Kamera 1,6 m über Grund):

  | Gipfel | Höhe DEM / amtlich | Gipfel-Höhenwinkel | Horizontkante | Distanz Kante / Gipfel |
  |---|---|---|---|---|
  | Eiger | 3 953 / 3 967 m | 15,612° | 15,628° | 6 208 / 6 218 m |
  | Mönch | 4 096 / 4 107 m | 14,383° | 14,380° | 7 320 / 7 325 m |
  | Jungfrau | 4 092 / 4 158 m | 12,417° | 12,487° | 8 247 / 8 509 m |

  Copernicus unterschätzt die Jungfrau um 66 m (Radar-Oberflächenmodell an steilen Gipfeln).
  Die Kante in Jungfrau-Richtung liegt deshalb 260 m vor dem Gipfelpunkt des Modells.

## Geoid (Entscheid ohne zusätzlichen Download)

Copernicus-Höhen beziehen sich auf EGM2008; der Kern rechnet sie ohne Geoidmodell als ellipsoidisch
(Warnung `HEIGHT_NOT_TRANSFORMED`). Die Wirkung ist jetzt quantifiziert (T-04b):

- Eine gemeinsame Verschiebung beider Punkte um 50 m ändert den Höhenwinkel auf 6 km um 0,0001° (0,4″): vernachlässigbar.
- Eine **Geoidneigung** von 1 m zwischen Kamera und Ziel ändert den Höhenwinkel auf 6 km um ≈ 0,0085°
  (≈ 1/60 Monddurchmesser). In den Alpen kann sie auf 10 km einige Dezimeter erreichen.
  Ein Geoidgitter (EGM2008) bleibt Kandidat für P2 (TER-005).

## Geänderte und neue Dateien

- Kern: `crates/geo/src/geodesic.rs` (neu), `crates/geo/src/lib.rs`, `crates/geo/src/dem.rs` (`steps_deg`)
- Tests: `crates/geo/tests/reference_t04_geodesic.rs`, `crates/viewfinder/tests/reference_t05_landmarks.rs` (neu),
  `crates/geo/tests/copernicus_local.rs` (Landmarken-Test); `crates/viewfinder/Cargo.toml` (dev: serde_json)
- Referenzen: `tests/reference/tools/make_geodesic_t04.py`, `make_landmarks_t05.py`,
  `tests/reference/golden/T-04_geodesic.json`, `T-05_viewfinder_landmarks.json`
- Verträge: `packages/contracts/src/project.ts`, `scenario.ts`, Schemas neu erzeugt; Fixtures
  `valid/project.with-view.v1.json`, `invalid/project.viewfinder-target-not-in-scenario.json`, `invalid/project.view-zoom-out-of-range.json`
- Desktop: `apps/desktop/src-tauri/src/main.rs` (Befehl `compare`), `dem_store.rs` (Rasterweite, Version);
  `apps/desktop/src/App.tsx`, `MapView.tsx`, `project.ts`, `project.test.ts`, `api.ts`, `style.css`
- Doku: dieser Bericht, `docs/toleranzmatrix.md`, `docs/konflikte.md` (K-4 gelöst, K-12 neu),
  `docs/register/data-sources.json` (GeographicLib, Landmarken), `HANDOVER.md`, `README.md`

## Prüfungen (lokal, 2026-12-14)

- `npm run verify`: alle 6 Schritte grün (Build, fmt, Clippy `-D warnings`, `cargo test`, `npm run check`, `npm audit`: 0 Schwachstellen).
- Rust: 105 Tests bestanden, 0 fehlgeschlagen (inkl. T-04, T-04b, T-05 und Copernicus-Landmarken mit lokalen Kacheln).
- Verträge: 30 Vitest-Fälle; Desktop: 8 Vitest-Fälle.
- App gebaut (`tauri build --debug --no-bundle`) und gestartet: Karte, Legende und Ebenenschalter sichtbar.

**Nicht geprüft:** die Bedienung in der App (Standorte/Ziele anlegen, Vergleichstabelle, Speichern →
Schliessen → Öffnen mit Kartenausschnitt, Ebenen ausblenden). Die Steuerung wurde abgebrochen, weil
der Auftraggeber gleichzeitig am Rechner arbeitete. Handtest siehe unten.

## Handtest (bitte durchführen)

1. App starten, «+ Standort» wählen, zwei Punkte auf die Karte klicken (z. B. Männlichen, Kleine Scheidegg).
2. «+ Ziel», drei Gipfel anklicken (Eiger, Mönch, Jungfrau). Erwartung: Vergleichstabelle mit 6 Zeilen; Sichtlinien grün/rot.
3. Ein Ziel als «im Sucher» wählen, Schwenk Azimut z. B. −1,5°. Ebenen «Strassen» und «Beschriftungen» ausschalten, Karte drehen/zoomen.
4. Speichern, App schliessen, neu starten, Projekt öffnen. Erwartung: gleiche Punkte, Namen, aktives Ziel, Schwenk, Kartenausschnitt und Ebenen.
5. Einen Standort ausserhalb der Kacheln setzen (z. B. bei Genf ohne Kachel N46 E006). Erwartung: gelber Hinweis, in der Tabelle «keine Höhendaten – keine Aussage».

## Einschränkungen

- Geoid nicht angewendet (s. oben); Wirkung je nach Geoidneigung bis ≈ 0,01° auf wenige km.
- Keine Satelliten- oder Topokarte (nur OSM-Vektorkarte); Grundkarten-Ebenen werden über `source-layer` des Stils gruppiert.
- AST-001 (Auf-/Untergang, Scheibenkontakte), Dämmerung und Mondphase offen.
- Lizenzen (Copernicus, OSM/OpenFreeMap, swisstopo, GeographicLib) bleiben `open` – Prüfung durch den Auftraggeber.
- Vergleich rechnet Ziele auf Geländehöhe (0 m darüber); eine Zielhöhe über Grund fehlt in der Oberfläche.
- Höchstens 50 Standorte × 50 Ziele pro Vergleich.

## Nächster Schritt

Handtest vom Auftraggeber am 2026-12-14 bestanden; committet als `b25bf7c`. Vorschlag für die nächste Etappe:
AST-001 (Auf-/Untergang und Scheibenkontakte am Geländehorizont), damit P1 vollständig abnahmefähig ist.
