# P3 Etappe 4 – Bericht (Deep-Sky, UC-03)

Auftrag: «Starte P3 Etappe 4 Deep-Sky» (2026-12-17). Etappenplan und Entscheide: [p3-uebersicht.md](p3-uebersicht.md).
Methode: [ADR-0021](adr/0021-deep-sky.md) (akzeptiert, Freigabe 2026-12-17).

Entscheide des Auftraggebers vom 2026-12-17:

- **Download freigegeben:** OpenNGC Release **v20260501** (2026-05-01) von GitHub mattiaverga/OpenNGC:
  `NGC.csv` (3 876 288 Byte am Tag v20260501), `addendum.csv` (17 484 Byte), `NGC_guide.txt` (2 935 Byte), abgelegt in
  `data/openngc/` (git-ignoriert). Lizenz vorher geprüft: README «CC-BY-SA-4.0», `.reuse/dep5` weist alle Dateien
  CC-BY-SA-4.0 zu. (Die beim Nachfragen genannte Grösse 3 943 440 Byte war die von `master`; geladen wurde der Tag.)
- **Mitliefern:** kompakter Auszug fest in der App (wie Sternbilder und IAU-Namen).
- **Umfang:** alle echten NGC/IC/Messier-Objekte, Umriss als Ellipse.
- **Mindesthöhe:** Vorgabe 30°, einstellbar.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| AST-006 / UC-03 | Objektposition | Deep-Sky-Ziel mit scheinbarem Ort (Aberration, Präzession/Nutation, Erdrotation; SOFA), Refraktion nach Modell, Projektion wie Sterne | `andromeda_position_outline_and_framing` (M 31 gegen SOFA `atco13` < 1″, Ausrichten zentriert), `track_matches_sofa_atco13` (4 Objekte über 24 h < 1″) |
| AST-006 / UC-03 | Bildausschnitt aus dem Kameraprofil | Umriss (Ellipse aus Achsen und Positionswinkel) mit dem Aufnahmefenster des gespeicherten Kameraprofils; Anteil an Bildbreite/-höhe, «passt», Lage der grossen Achse, Brennweite für halbe Bildhöhe | `andromeda_…` (Achsenenden 2·f·tan(a/2) < 0,5 %; Positionswinkel 35° ± 0,5° gegen die Nordrichtung im Bild; Bildanteile gegen geschlossene Formel < 2 %; 300 mm passt, 600 mm nicht) |
| AST-006 | Messier-, NGC-/IC-Kataloge, erweiterbar | OpenNGC-Auszug, 13 371 Objekte, Leser nach Spaltennamen (weitere Dateien im OpenNGC-Format lesbar) | `extract_is_complete` (alle 110 Messier, 652 Duplikate zugeordnet), `known_objects_match_independent_values` (Örter gegen SIMBAD < 1,5′), `parses_rows_duplicates_and_cross_references` |
| AST-006 | Suche nach Nummer und Name | `M 31`, `Messier 31`, `NGC 224`, `IC 434`, `Mel 22`, deutsche/englische Namen | `search_by_designation_and_name`, `resolve_deep_sky_target` |
| AST-006 | Scheinbare Grösse, FOV-Vorschau | Grösse und Ellipse im Sucher; Ebene mit eigener Grenzhelligkeit | `andromeda_…` (M 31, M 32, M 110 im Bild; Grenzhelligkeit 5 lässt M 32 weg) |
| AST-006 / UC-03 | Sichtbarkeitsfenster, Höhe, Mondabstand | Nacht, über Mindesthöhe, ohne störenden Mond; Kulmination, bester Zeitpunkt, Mondabstand | `andromeda_in_october` (Kulmination 84,46° ± 0,1°, Fenster nur bei Nacht und über 30°), `southern_object_never_reaches_minimum` |
| AST-006 / UC-03 | Objektbahn | ± 6 h im Sucher (10 min), Höhenkurve der Nacht (5 min) | `object_path_and_limits` (73 Punkte, Kulmination M 42 ≈ 37,7°) |
| AST-006 | Himmelsqualität | Panel «Himmelsqualität» (Etappe 3) gilt weiter; das Fenster nutzt dieselbe Dunkelheits- und Mondregel | wie Etappe 3 |

## Oberfläche

- **Sucher:** Deep-Sky-Objekte als Ellipsen, orange (Galaxien), türkis (Nebel), gelb gestrichelt (Sternhaufen);
  unter 6 px ein kleines Quadrat. Namen für Messier- und benannte Objekte (höchstens 30), wenn «Namen» an ist. Maus
  über einem Objekt: Bezeichnung, Name, Helligkeit, Grösse. Das gewählte Objekt: gelbe, leicht gefüllte Ellipse,
  gelber Kreis mit Beschriftung und die **Objektbahn** (gelb gestrichelt, Stundenmarken mit Schweizer Zeit).
- **Unter dem Sucher:** Schalter «Deep-Sky» und «bis [mag]» (Vorgabe 10); die Zeile nennt «… Deep-Sky-Objekte bis
  10.0 mag (OpenNGC, CC BY-SA)». Suchfeld-Beispiel «M 31, NGC 7000, Orionnebel, Sirius, α Ori»; Deep-Sky-Treffer mit
  Typ und Grösse.
- **Gewähltes Deep-Sky-Objekt:** Typ, Sternbild, Grösse, Positionswinkel, Helligkeit, Flächenhelligkeit, Zweitnamen,
  englische Namen; Zeile **Bildausschnitt** (Kameraprofil, Bildfeld, Urteil, Anteile, Brennweite für halbe
  Bildhöhe, Lage der grossen Achse).
- **Sichtbarkeitsfenster** (für jedes gewählte Himmelsobjekt): Mindesthöhe (Vorgabe 30°, gespeichert), Höhenkurve
  (Nacht dunkel hinterlegt, Mindesthöhe gestrichelt, Mondstörung orange, aktuelle Zeit rot; Klick stellt die Zeit),
  Fenster, Kulmination, höchster Stand bei Nacht, Mondabstand. Zeiten anklickbar.

## Geänderte und neue Dateien

- Neu: `crates/sky/src/deepsky.rs`, `crates/sky/data/openngc/openngc-extract.csv`, `crates/sky/examples/openngc_extract.rs`,
  `crates/sky/tests/deepsky.rs`, `crates/skyquality/src/object.rs`, `crates/skyquality/tests/object_window.rs`,
  `crates/viewfinder/tests/deep_sky_in_viewfinder.rs`, `apps/desktop/src/ObjectWindowPanel.tsx`,
  `docs/adr/0021-deep-sky.md`, dieser Bericht.
- Geändert: `crates/sky` (`lib.rs`, `search.rs`), `crates/skyquality` (`lib.rs`, `quality.rs`, `Cargo.toml`: Testabhängigkeiten
  `pp-sky` und `sofars` – beide schon im Projekt), `crates/viewfinder/src/sky.rs`, Tauri (`main.rs`, `skyquality.rs`),
  Oberfläche (`App.tsx`, `Viewfinder.tsx`, `SkyControls.tsx`, `SkyQualityPanel.tsx`, `api.ts`, `sky.ts`, `sky.test.ts`,
  `style.css`), `Cargo.toml` (Optimierung `pp-sky`/`pp-skyquality` im Entwicklungs-Build), Register,
  THIRD_PARTY_NOTICES, HANDOVER, P3-Übersicht, ADR-Verzeichnis.
- Keine neue Bibliothek. Verträge unverändert (keine Fixture nötig): Sucher-Einstellungen bleiben lokal, das Objekt
  gilt in der Sitzung, das Kameraprofil kommt aus dem Projekt.

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün. Rust 244 von 244 Tests (vorher 232), Verträge 77 von 77,
  Oberfläche 64 von 64 (vorher 60), Clippy ohne Befund, npm audit ohne Befund.
- App gebaut: `target\p2\debug\photoplanner-desktop.exe` (17.12. 08:52).

## Handtest

Standort **46,60° N, 7,90° O** (wie in Etappe 2 und 3), Refraktion Standard, Kameraprofil **Vollformat 35,9 × 24 mm**
mit Roll 0°. Uhrzeiten in Schweizer Zeit; Fenster auf ±5 min. In «…» zitierte Anzeigen stehen wie in der App (Dezimalpunkt), übrige Sollwerte mit Komma. Die Sollwerte gelten für 800 m Höhe; Abweichungen bis
etwa 0,1° (Ort) und ±5 min (Fenster) sind je nach Gelände normal.

1. **Suche nach Nummer:** Im Feld «Himmelsobjekt suchen» `M 31` eingeben → Treffer «M 31 · Andromedagalaxie (NGC 224)
   · 3.44 mag · Galaxie · 2.96° × 1.16°». Ebenso `m31`, `Messier 31`, `NGC 224` und `ngc0224`.
2. **Suche nach Name und Sonderfälle:**
   - `Plejaden` → «M 45 · Plejaden, Siebengestirn (Mel 22)».
   - `Pferdekopf` → «B 33 · Pferdekopfnebel · Dunkelnebel · 6′ × 4′».
   - `NGC 7000` → «NGC 7000 · Nordamerikanebel».
   - `M102` → «M 101 · Feuerradgalaxie (NGC 5457)» (Duplikat in OpenNGC).
   - `NGC 5866` → zuerst NGC 5866, dann NGC 5866B.
   - `Andromeda` → zuerst «Sternbild Andromeda», dann M 31.
3. **Position (UC-03):** Zeit **20.12.2026, 20:00 MEZ**, Brennweite **600 mm**, M 31 wählen. Erwartet: Az **241,31°**,
   Höhe **80,43°** (ohne Refraktion 80,43°), α **0,737 h**, δ **41,42°** (Datum), «über der Geländekante».
   Darunter: «Galaxie im Sternbild And · 2.96° × 1.16° · Positionswinkel 35° · V 3.4 mag · Flächenhelligkeit 23.6 mag/″²
   · Andromeda Galaxy».
4. **Bildausschnitt aus dem Kameraprofil (UC-03):** «Sucher ausrichten». Erwartet unter dem Ziel:
   «Bildausschnitt (Vollformat 35,9 × 24 mm, Bildfeld 3.43° × 2.29°): passt nicht ins Bild (42 % der Bildbreite,
   124 % der Bildhöhe); grosse Achse = halbe Bildhöhe bei 232 mm; grosse Achse 72° gegen die Bildwaagrechte». Im
   Sucher steht die gelbe Ellipse steil in der Bildmitte und ragt oben und unten über den Rand.
5. **Andere Brennweite:** Brennweite auf **200 mm** stellen (Kamera-Panel). Erwartet: Bildfeld 10,26° × 6,87°,
   «passt ins Bild (14 % der Bildbreite, 41 % der Bildhöhe)»; im Bild auch M 32 und M 110 als kleine Ellipsen.
6. **Sichtbarkeitsfenster mit Mond:** gleiche Zeit, Panel «Sichtbarkeitsfenster» unter dem Ziel. Erwartet:
   «Nacht vom 20.12.2026»; astronomische Nacht **18:35–06:15**; über 30° bei Nacht **18:35–01:05**; ohne störenden
   Mond **keines**; Kulmination **19:15**, Az 179,5°, Höhe 84,8°; Mond um 20:00: **32°** vom Objekt, **85 %**
   beleuchtet, kleinster Abstand im Fenster 32°. Die Höhenkurve zeigt einen orangen Streifen (Mond) über der Nacht.
7. **Neumond, Orionnebel:** Zeit **08.01.2027, 22:00 MEZ**, `Orionnebel` wählen. Erwartet: Az **163,68°**, Höhe
   **36,77°**; Fenster: Nacht **18:50–06:20**, über 30° **20:40–01:05**, ohne störenden Mond **20:40–01:05**;
   Kulmination **22:50**, Az 179,3°, Höhe **38,0°**; Mond 134° entfernt, 1 % beleuchtet. Bei 200 mm: «klein im Bild
   (10 % der Bildbreite, 22 % der Bildhöhe); grosse Achse = halbe Bildhöhe bei 458 mm».
8. **Mindesthöhe:** im Fenster 30 → **20** (Enter): über 20° bei Nacht **19:20–02:20**. Nach einem Neustart bleibt 20;
   danach wieder 30 einstellen.
9. **Zeit anklicken:** Auf «22:50» (Kulmination) klicken → Zeit springt; Sucher, Karte und Zeitleiste folgen. Ein Klick
   in die Höhenkurve stellt die Zeit auf diesen Punkt (5-Minuten-Raster).
10. **Objektbahn:** Zeit wieder 08.01.2027, 22:00 MEZ, 50 mm, auf den Orionnebel ausrichten: Eine gelb gestrichelte
    Bahn mit Stundenmarken (volle Stunden, Schweizer Zeit) läuft von links (Osten) nach rechts (Westen) durch das
    Bild; die Marke «22:00» liegt in der Bildmitte beim Objekt.
11. **Kleines Objekt:** Zeit **10.08.2027, 23:00 MESZ**, `M 57` (Ringnebel), 600 mm, ausrichten. Erwartet: Az 174,13°,
    Höhe 76,41°; «sehr klein im Bild (1 % der Bildbreite, 1 % der Bildhöhe)»; im Sucher eine winzige Ellipse im gelben Kreis
    (andere so kleine Objekte erscheinen als Quadrat).
    Fenster: über 30° **22:55–04:15**, ohne störenden Mond **00:30–04:15**.
12. **Nie sichtbar:** Zeit **21.04.2027, 00:00 MESZ**, `Omega Centauri`. Erwartet: «unter dem Horizont» (Höhe −5,18°);
    Fenster «nicht sichtbar», Hinweis «Das Objekt erreicht in diesem Zeitraum die Mindesthöhe von 30° nicht
    (höchstens -4.2°).»
13. **Deep-Sky-Ebene:** Zeit wie Schritt 3, 50 mm, auf M 31 ausgerichtet: im Bild rund 30 Objekte (u. a. M 31, M 33,
    M 34, NGC 752, NGC 457). Grenzhelligkeit Deep-Sky **6** → nur noch die hellsten (M 31, M 33, M 34, NGC 752, NGC 7686 und benannte
    Objekte ohne Helligkeit);
    **20** wird auf 16 begrenzt. Am ganzen Himmel gibt es 115 Objekte bis 6 mag, 589 bis 10 mag, 1 813 bis 12 mag.
    Schalter «Deep-Sky» aus → keine Ellipsen; das gewählte Ziel bleibt. Einstellungen bleiben nach einem Neustart.
14. **Nachtmodus:** Ansicht «Rotlicht» → Ellipsen, Bahn und Höhenkurve rot, lesbar.
15. **Herkunft:** Unter dem Sucher «Details» des Ergebnisses: Quelle **openngc** «OpenNGC v20260501 (Mattia Verga,
    CC BY-SA 4.0)».

## Bekannte Einschränkungen

- Die Ellipse ist ein Schema aus Katalogwerten (Grösse je nach Quelle verschieden, z. B. Plejaden 150′); unregelmässige
  Nebel (Cirrusnebel, Nordamerikanebel) erscheinen als Ellipse. Die OpenNGC-Umrisse wären ein späterer Ausbau.
- Für viele Galaxien liegt nur die B-Helligkeit vor (0,5–1 mag schwächer als V).
- Das Sichtbarkeitsfenster berücksichtigt Dunkelheit, Mindesthöhe und Mond, nicht das Gelände; dafür zeigt der Sucher
  die Geländekante in Richtung des Ziels.
- Das gewählte Objekt wird nicht im Projekt gespeichert (wie Sterne, ADR-0019).
- Fenster in 5-Minuten-Schritten; nahe dem Zenit ändert sich der Azimut der Kulmination in 5 min um Grade.

## Offene Punkte für den Auftraggeber

1. **Handtest** gemäss obiger Liste: bestanden (2026-12-17).
2. **ADR-0021** freigeben (Auszug, Darstellung, Bildausschnitt, Fensterregeln): freigegeben (2026-12-17).
3. **Lizenz bestätigen:** OpenNGC CC BY-SA 4.0 als mitgelieferter Auszug (Register `openngc`, Status `cleared` nach
   Entscheid vom 2026-12-15; Share-Alike gilt nur für die Datendatei): vom Auftraggeber bestätigt (2026-12-17).
4. **Commit und Push:** auf Anweisung vom 2026-12-17 erledigt.
