# P1 – Abschlussbericht und Abnahmeprotokoll

Auftrag: «Schliesse P1 ab» (2026-12-15). P1 laut Masterprompt §14: «Erster funktionsfähiger Prototyp» mit
Europakarte, Fotostandort, Zielpunkt, Sonnen- und Mondposition, einfachem Höhenmodell, Sichtlinie, Bildwinkel,
einfachem virtuellem Sucher und lokaler Projektspeicherung. Abnahme laut Entwicklungskonzept: «Mond-hinter-Eiger-Workflow
reproduzierbar».

**Stand: P1 abgenommen am 2026-12-15** (Entscheide des Auftraggebers unten). Alle automatischen Prüfungen grün.

## Abnahmematrix der P1-Anforderungen (Pflichtenheft, Zielphase P1)

| ID | Abnahmekriterium | Erfüllt durch | Nachweis | Status |
|---|---|---|---|---|
| FR-003 | Ergebnisdetails zeigen Quelle, Alter und Hinweis auf Einflussgrössen | `CalculationResult` mit Methode, Quellen, Unsicherheit, Warnungen; **neu im Abschluss:** aufklappbare «Ergebnisdetails» unter Sucher, Sichtlinie und Tagesereignissen, Rechenzeitpunkt (`calculatedAt`), Dateistand der DEM-Kachel als Alter | `ResultDetails.test.tsx`; Kern-Tests der Provenienz (P0); Handtest 2026-12-15 i. O. | erfüllt |
| GEO-001 | Layer einzeln schaltbar; Legende und Quellenangabe korrekt | Ebenen-Schalter, Legende, Attribution (Etappe 3) | Handtest Etappe 3 bestanden | erfüllt, **mit Abweichung** (s. u.) |
| GEO-002 | Mind. 2 Standorte und 3 Ziele speicher- und vergleichbar | Listen, Vergleich Standort × Ziel (Etappe 3) | `project.test.ts` (2 × 3 Roundtrip); Handtest Etappe 3 | erfüllt |
| GEO-003 | Tests gegen unabhängige geodätische Referenz | Vincenty + Messung (Etappe 3) | T-04 gegen GeographicLib: 2·10⁻⁶ m | erfüllt |
| GEO-005 | Verständliche Begrenzung ausserhalb der Daten, kein erfundenes Gelände | `E_DEM_NO_DATA`, Hinweise, Horizont «unvollständig» | Kern-Tests; `missing_data_is_reported_not_invented` | erfüllt |
| TER-001 | DEM-Wechsel ändert Profile nachvollziehbar; Quelle und Rasterweite sichtbar | Kachelliste mit Version, Rasterweite, jetzt mit Dateistand | Etappe 3; Copernicus-Tests (lokal) | erfüllt |
| TER-002 | Künstliches Testgelände ergibt erwartete Sichtbarkeit | Sichtlinie mit Erdkrümmung, Refraktion k, Profil, Abschattung | `crates/geo/tests/reference_04_line_of_sight.rs` (u. a. `grid_dem_with_ridge`) | erfüllt |
| AST-001 | Referenzfälle gegen etablierte Ephemeriden; Scheibenkontakte am Horizont getestet | Etappe 4 | T-03, T-06 gegen DE441; Ringwall und Copernicus-Eiger | erfüllt |
| AST-002 | Zeitleiste und Sucher zeigen bei gleichem UTC dieselbe Position | Etappe 5 | T-06b; `timeline_and_viewfinder_show_the_same_position_at_the_same_utc`; Handtest bestanden | erfüllt |
| VIS-001 | Vergleich mit analytischen Bildwinkeln und Referenzlandmarken | 2D-Sucher (ADR-0009) | `reference_gc06_fov.rs` (600 mm: 3,44° × 2,29°); T-05 Landmarken | erfüllt |

P0-Anforderungen mit P1-Bezug (FR-001 Ansichten, EXT-002 Register, SEC-001 Einwilligung) sind seit Etappe 3 bzw. P0 erfüllt
(K-4, K-7, K-11, K-12).

### Masterprompt §14 (P1-Umfang)

| Punkt | Umsetzung |
|---|---|
| Europakarte | MapLibre + OpenFreeMap (nur nach Zustimmung, K-11) |
| Fotostandort, Zielpunkt | mehrere, Karte oder Koordinaten |
| Sonnen- und Mondposition | topozentrisch, Ereignisse, Dämmerung, Zeitleiste |
| Einfaches Höhenmodell | Copernicus GLO-30, lokal importiert |
| Sichtlinie | mit Profil und Abschattungspunkt |
| Bildwinkel | Sensor, Crop, Hoch/Quer |
| Einfacher virtueller Sucher | 2D, Gelände, Sonne/Mond massstabsgetreu, Bahnen |
| Lokale Projektspeicherung | SQLite, verlustfrei inkl. Ansicht |

### Konzept-Abnahme «Mond hinter Eiger reproduzierbar»

- Automatisch: `crates/viewfinder/tests/copernicus_events.rs` findet vom Männlichen den Mond am 24.06.2027
  um 01:45:13 MESZ am Eigergipfel (Oberrand erscheint, Azimut 126,7°, Horizont 15,1°) und 01:52:12 ganz frei.
  Der Test läuft nur mit den lokalen Copernicus-Kacheln (nicht im Repository).
- Von Hand: Handtest-Schritte in [Etappe 4](p1-etappe4-bericht.md#handtest). Der Auftraggeber hat den Commit von
  Etappe 4 freigegeben, das Ergebnis dieses Handtests aber nicht ausdrücklich gemeldet. Der Handtest von Etappe 5
  (Männlichen, Zeitleiste) ist bestanden.

## Abweichungen vom vollen Anforderungstext (Entscheid: in P2 umsetzen)

Die Abnahmekriterien sind erfüllt. Einige Teile der Anforderungstexte gehen aber über das P1-Kriterium hinaus und sind
nicht umgesetzt:

| ID | Nicht umgesetzt | Grund | Vorschlag |
|---|---|---|---|
| GEO-001 | Topo-, Satelliten-/Luftbild- und Reliefkarte; Layer Lichtverschmutzung, Schutzgebiete, eigene Annotationen | Braucht weitere Anbieter mit Lizenzprüfung (Gate D) | P2, nach Anbieterentscheid |
| GEO-002 | GPS, Orts-/Gipfelsuche, Favoriten, Linien/Polygone, Notizen, Suchhistorie | Ortssuche braucht einen Geocoding-Dienst (Standortübermittlung, SEC-001) | P2 |
| TER-001 | Höhenlinien, Schummerung, 3D, LOD | 3D ist P5 (ADR-03); Höhenlinien/Schummerung aus lokalem DEM möglich | P2 |
| TER-002 | wählbares Refraktionsmodell (nur k fest 0,13) | vollständige Refraktion ist TER-005 | P2 |
| GEO-005 | swisstopo-Daten, automatische Regionalwahl | Lizenz offen | P2 |
| AST-002 | eigene Sonnenhöhen im Projekt speichern | Vertragsänderung | P2 |
| – | Geoidmodell (EGM2008 → Ellipsoid) | Download nötig; Wirkung quantifiziert (T-04b) | P2 |

## Entscheide des Auftraggebers zur Abnahme (2026-12-15)

| Punkt | Entscheid |
|---|---|
| 1. Mond hinter Eiger von Hand, Ergebnisdetails | **in Ordnung** |
| 2. Lizenzen OSM/OpenFreeMap/Copernicus/GeographicLib (Gate D) | **bestätigt** – Register auf `cleared`; swisstopo bleibt offen (nicht integriert) |
| 3. Toleranzmatrix (ADR-05) freigeben | **freigegeben** |
| 4. Abweichungen | **in P2 umsetzen** (Liste oben wird P2-Backlog) |
| 5. K-13 Testnummern | **belassen** |

Damit ist P1 abgenommen.

## Geänderte Dateien im Abschluss

- `apps/desktop/src/ResultDetails.tsx`, `ResultDetails.test.tsx` (neu); `App.tsx`, `api.ts`, `style.css`
- `apps/desktop/src-tauri/src/main.rs` (Rechenzeitpunkt), `dem_store.rs` (Dateistand in der Quellversion)
- Doku: dieser Bericht, `docs/toleranzmatrix.md` (freigegeben, Referenzhardware), `docs/register/data-sources.json` (4 Quellen geklärt),
  `docs/adr/README.md`, `docs/adr/0010-geodaten-osm-copernicus.md`, `docs/konflikte.md` (K-13), `HANDOVER.md`, `README.md`

## Prüfungen (lokal, 2026-12-15)

- `npm run verify`: alle 6 Schritte grün.
- Rust: 126 Tests bestanden, 0 fehlgeschlagen (inkl. Copernicus-Tests mit lokalen Kacheln).
- Verträge 30/30; Desktop-Vitest 14/14, davon 2 neu für die Ergebnisdetails.
- App gebaut nach `target/p1/debug/photoplanner-desktop.exe`.

**Nicht geprüft:** die Anzeige der Ergebnisdetails in der laufenden App.

## Nächster Schritt

P2 erst nach ausdrücklichem Auftrag (Masterprompt): Geländehorizont, Standort-/Terminsuche, Offline-Pakete,
Objektivprofile sowie der P2-Backlog aus den Abweichungen oben.
