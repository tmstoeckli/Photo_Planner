# P3 Etappe 2 – Bericht (Sterne und Sternbilder im Sucher)

Auftrag: «Starte P3 Etappe 2» (2026-12-16). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md).
Methode: [ADR-0019](adr/0019-sternhimmel.md) (akzeptiert, Freigabe 2026-12-16).

Entscheide des Auftraggebers vom 2026-12-16:

- **Downloads:** hip_main.dat und ReadMe (53,3 MB, CDS-Spiegel vizier.cfa.harvard.edu; CDS Strassburg selbst
  lieferte 404), drei Sternbild-Dateien aus d3-celestial (125 KB), IAU-Namensliste IAU-CSN.txt (72 KB).
- **Sternkatalog:** als **Paket in der App** wie Karten und Höhenmodell (Download nach Bestätigung oder Import).
  Sternbilder und Namen werden mitgeliefert.
- **Sternnamen:** IAU-Namensliste. Lizenz im Dateikopf: «Creative Commons Attribution» → verwendet.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| AST-005 | Katalogobjekte nach ID suchbar | Suche nach HIP-Nummer, IAU-Name, Bayer-Bezeichnung (α/alf/alpha + Abkürzung, lateinischer Name oder Genitiv) und Sternbild (Abkürzung, lateinisch, deutsch) | `pp-sky` `search_by_hip_name_bayer_and_constellation`, `real_hipparcos_catalogue_if_present`; Vitest `sky.test.ts` |
| AST-005 | korrekt im Sucher projiziert | Scheinbare Örter: Eigenbewegung, Aberration, `c2t06a`, Refraktion wie Sonne/Mond; gleiche Projektion wie der Sucher | `stars_match_sofa_atco13` (< 0,1″ gegen SOFA, Schranke 1″), `proper_motion_matches_sofa_starpm`; `searched_star_is_centred_and_matches_sofa` (Sirius in Bildmitte, Ort = SOFA) |
| AST-005 | Sternbilder | 88 Sternbilder (89 Einträge, Schlange zweigeteilt): Linien, Grenzen, Namen deutsch | `limiting_magnitude_lines_labels_and_polaris` |
| AST-005 | Grenzhelligkeit | Vorgabe 6,0 mag, einstellbar −2…12; Katalog nach Helligkeit sortiert | `limiting_magnitude_lines_labels_and_polaris` (mehr Sterne bei höherer Grenze, alle ≤ Grenze) |
| AST-005 | Gelände | Sterne und Linien unter der Geländekante entfallen; Ziel meldet «hinter dem Gelände» | `terrain_hides_stars_and_target` |
| – | ohne Katalog | Sucher zeigt die 451 IAU-Namen (J2000) mit Hinweis | `without_package_named_stars_from_iau_list` |
| – | Paket | Download/Import → `stars.hipparcos`, Prüfsummen, Ablehnung unvollständiger Dateien | `stars_package.rs` (2 Tests) |

## Daten

| Quelle | Inhalt | Lizenz | Weg in die App |
|---|---|---|---|
| Hipparcos (ESA 1997, CDS I/239) | 118 217 Sterne (bis etwa 12 mag), Eigenbewegung, Parallaxe, B−V | CC BY-NC 3.0 IGO (**NC**) | Paket `stars.hipparcos` (4,7 MB), nicht ausgeliefert |
| d3-celestial (O. Frohn) | Sternbildlinien, Grenzen, Namen | BSD-3-Clause | eingebettet, Lizenztext in `crates/sky/data/d3-celestial/LICENSE` und THIRD_PARTY_NOTICES |
| IAU-CSN (WGSN) | 451 Eigennamen mit HIP und J2000-Ort | CC BY | eingebettet |

Aus dem echten Katalog: 1 Eintrag ohne V-Helligkeit entfällt, 262 Sterne ohne Astrometrie erhalten den
gerundeten Ort aus RAhms/DEdms. Bis 6,0 mag: 5 044 Sterne, bis 6,5 mag: 8 874.

## Oberfläche

- **Sucher:** Sterne als Punkte (Grösse nach Helligkeit, Farbe nach B−V), Sternbildlinien (blau),
  Grenzen (gestrichelt, braun), Sternbildnamen (Grossbuchstaben), Namen heller Sterne (bis 2,5 mag,
  höchstens 12), gesuchtes Objekt als gelber Kreis mit Beschriftung. Maus über einem Stern: Name, HIP,
  Helligkeit, Azimut, Höhe.
- **Unter dem Sucher:** Schalter Sterne / Sternbildlinien / Grenzen / Namen, Feld Grenzhelligkeit, Zeile mit
  Anzahl Sterne und Katalog, Suchfeld «Himmelsobjekt suchen». Gewähltes Objekt mit Azimut, Höhe (mit und
  ohne Refraktion), α/δ des Datums und Sichtbarkeit; Knöpfe «Sucher ausrichten» und «Objekt entfernen».
  Die Einstellungen bleiben nach einem Neustart erhalten.
- **Offline-Pakete:** neues Kästchen «Sternkatalog (Hipparcos …; nur nicht kommerziell)» bei «Gebiet
  herunterladen» und Abschnitt «Sternkatalog» mit «hip_main.dat importieren …».

## Geänderte und neue Dateien

- Neu: `crates/sky/` (Crate `pp-sky` mit Daten), `crates/astro/src/stars.rs`, `crates/offline/src/stars.rs`,
  `crates/offline/tests/stars_package.rs`, `crates/viewfinder/src/sky.rs`, `crates/viewfinder/tests/sky_in_viewfinder.rs`,
  `apps/desktop/src-tauri/src/sky.rs`, `apps/desktop/src/{SkyControls.tsx, sky.ts, sky.test.ts}`,
  `tests/contracts/valid/data-package.stars.json`, `docs/adr/0019-sternhimmel.md`, dieser Bericht.
- Geändert: `Cargo.toml`/`Cargo.lock` (neues Mitglied), `crates/astro` (Modul, zwei Hilfsfunktionen im
  Beobachtungsrahmen), `crates/offline` (Download-Eintrag Sterne), `crates/viewfinder` (`Scene.sky`), Tauri
  (`main.rs`, `offline.rs`), Oberfläche (`App.tsx`, `Viewfinder.tsx`, `OfflinePanel.tsx`, `api.ts`, `offline.ts`,
  `style.css`), Vertrag `DataPackage.crs` (+ Schema), Register, THIRD_PARTY_NOTICES, HANDOVER, P3-Übersicht,
  ADR-Verzeichnis.
- Keine neue Bibliothek. Neue Daten nur wie freigegeben.

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün. Rust 218 von 218 Tests (vorher 205), Verträge 76 von 76,
  Oberfläche 58 von 58, Clippy ohne Befund, npm audit ohne Befund.
- App gebaut: `target\p2\debug\photoplanner-desktop.exe` (16.12. 22:36).

## Handtest

Ort und Zeit für die Sollwerte: Standort **46,60° N, 7,90° O** (bei Interlaken), Zeit **20.12.2026, 22:00 MEZ**
(21:00 UTC), Refraktion Standard. Abweichungen bis etwa 0,1° sind wegen der Standorthöhe normal.

1. **Ohne Sternkatalog:** App starten, Standort setzen, Zeit einstellen. Unter dem Sucher steht «… Sterne im Bild
   bis 6,0 mag · ohne Sternkatalog (nur IAU-Namen)» und der Hinweis «Sternkatalog nicht installiert …».
   Im Sucher sind helle Sterne mit Namen und Sternbildlinien zu sehen.
2. **Suche nach ID:** Im Feld «Himmelsobjekt suchen» `HIP 32349` eingeben → Treffer «Sirius (α CMa, HIP 32349)».
   Ebenso finden `sirius`, `alf CMa`, `α CMa` und `alpha Canis Majoris` denselben Stern.
3. **Objekt wählen:** Sirius anklicken. Erwartet: Az **131,97°**, Höhe **12,79°** (ohne Refraktion 12,72°),
   «über der Geländekante» oder «hinter dem Gelände», je nach Bergen in Richtung Südost.
4. **Sucher ausrichten:** «Sucher ausrichten» → Schwenk/Neigung ändern sich, der gelbe Kreis «Sirius …» steht in
   der Bildmitte (Schnittpunkt der Achsen).
5. **Sternbild:** `Orion` suchen → «Sternbild Orion». Wählen und ausrichten: Az **130,76°**, Höhe **47,00°**;
   im Bild die Orion-Figur mit Betelgeuse (Az 129,41°, Höhe 39,76°) und Rigel (Az 149,10°, Höhe 30,35°).
   Maus über einen Stern zeigt Name, HIP, Helligkeit, Azimut und Höhe.
6. **Polaris:** `HIP 11767` → Polaris: Az **359,92°**, Höhe **47,23°** (≈ geografische Breite).
7. **Sternkatalog laden:** Panel «Offline-Pakete» → «Sternkatalog» ankreuzen (Höhenmodell/Grundkarte nach
   Wunsch abwählen) → «Prognose abrufen» zeigt den Eintrag Sternkatalog (≈ 53 MB laden, 4,7 MB Paket) und
   vizier.cfa.harvard.edu → herunterladen und bestätigen. Danach steht in der Paketliste
   «Sternkatalog Hipparcos (118217 Sterne, NC)», Art «Sternkatalog», Gebiet «ganzer Himmel».
   *Alternativ:* «hip_main.dat importieren …» mit `C:\Projekte\Photo_Planner\data\stars\hipparcos\hip_main.dat`
   → «118 217 Sterne übernommen (Paket 4.7 MB)».
8. **Mit Katalog:** Die Zeile unter dem Sucher nennt jetzt «Hipparcos (118 217 Sterne, ESA, NC)»; der Hinweis
   ist weg, deutlich mehr Sterne im Bild. Sirius hat dieselben Werte wie in Schritt 3 (Abweichung < 0,01°).
9. **Grenzhelligkeit:** 6 → 4 setzen (Enter): weniger Sterne; 8: viel mehr Sterne. 20 wird auf 12 begrenzt.
   Am ganzen Himmel gibt es 519 Sterne bis 4 mag und 5 044 bis 6 mag (im Bild entsprechend der Ausschnitt).
10. **Schalter:** Sterne, Sternbildlinien, Grenzen (gestrichelt) und Namen einzeln aus- und einschalten.
    Nach einem Neustart sind die Einstellungen unverändert.
11. **Sommerhimmel:** Zeit **10.08.2027, 23:00 MESZ** (21:00 UTC). `Vega` → Az **194,35°**, Höhe **82,00°**;
    `Schwan` → Az **68,95°**, Höhe **72,66°**; Sirius → «unter dem Horizont» (Höhe −60,15°).
12. **Gelände:** Ein Objekt knapp über dem Horizont wählen (z. B. Vega am 20.12.2026 22:00 MEZ: Höhe 5,37°).
    Liegt die Geländekante in dieser Richtung höher, steht «hinter dem Gelände (Kante …°)» und der Stern fehlt
    im Bild.
13. **Paket löschen:** Sternkatalog in der Paketliste löschen → der Sucher fällt auf die IAU-Namen zurück
    (Hinweis wie in Schritt 1).
14. **Nachtmodus:** Ansicht «Rotlicht» → Sterne und Linien erscheinen rot, lesbar.

## Bekannte Einschränkungen

- Sternbildlinien verbinden J2000-Orte ohne Eigenbewegung (Abweichung höchstens rund 1′, nicht sichtbar).
- «Sucher ausrichten» setzt einen festen Schwenk; bei Zeitänderung wandert der Stern aus der Mitte.
  «Objekt folgen» fehlt.
- Hipparcos reicht bis etwa 9–12 mag; schwächere Sterne bräuchten einen Gaia-Auszug (später, optional).
- Ein reiner Sternkatalog-Download braucht trotzdem ein gültiges Gebiet im Formular (wird ignoriert).
- Die Suche liefert höchstens 20 Treffer.

## Offene Punkte für den Auftraggeber

1. **Handtest** gemäss obiger Liste: bestanden (2026-12-16).
2. **ADR-0019** freigeben (Methode, Paketformat, Darstellung): freigegeben (2026-12-16).
3. **Lizenzeinschätzung IAU-CSN** (CC BY laut Dateikopf) bestätigen: bestätigt (2026-12-17).
4. **Commit und Push:** auf Anweisung vom 2026-12-16 erledigt (Commit `a4663db`).
