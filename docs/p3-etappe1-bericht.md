# P3 Etappe 1 – Bericht (Fotorechner und Zubehör)

Auftrag: P3 Etappe 1 «Fotorechner und Zubehör» (2026-12-15). Etappenplan und Entscheide:
[p3-uebersicht.md](p3-uebersicht.md). Methode: [ADR-0018](adr/0018-fotorechner.md) (vorgeschlagen).

Entscheide des Auftraggebers vom 2026-12-15:

- **Zerstreuungskreis:** Sensordiagonale ÷ 1500, einstellbar.
- **Astro:** vollständige NPF-Regel als Vorgabe, 500er-Regel zum Vergleich, Sternpunkt-Toleranz einstellbar.
- **Zubehör:** Telekonverter, ND- und Polfilter, Filterhalter, Stativ und Kopf, Startracker, Adapter.
- **Aufnahmeprofile:** generisch je Fotoart (Landschaft, Mond, Milchstrasse, Sternspuren, Zeitraffer) mit ISO,
  Zeit, Blende, Fokus, Weissabgleich und RAW/JPEG; alles einstellbar.

Keine Downloads, keine neuen Anbieter und keine neuen Bibliotheken; die App ist nicht kommerziell.

**Stand: umgesetzt, Handtest des Auftraggebers ausstehend.** Nicht committet.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis |
|---|---|---|---|
| CAL-001 | Formeln, Einheiten, Grenzfälle und Annahmen dokumentiert | Schärfentiefe (Nah-/Fernpunkt, davor/dahinter), Hyperfokaldistanz, Zerstreuungskreis d/1500 oder fest, Fokus-Stacking mit Überlappung, Beugungshinweis, Tiefenbalken (logarithmisch) | [ADR-0018 §3](adr/0018-fotorechner.md); `dof::tests` (Sollwerte von Hand: 50 mm f/8, c = 0,03 → H = 10,467 m, bei 3 m scharf 2,338–4,185 m); Stack lückenlos bis ∞ |
| CAL-002 | 1/125 s mit ND 10 Stops ergibt 8,192 s | EV₁₀₀, Filter einzeln und kombiniert (Profile + Zusatzstufen), Grauverlauf zählt nicht, Kamerazeit in Drittelstufen, Bulb, gleichwertige Belichtung, HDR-Reihe mit Dynamikumfang | `cal002_nd10_turns_1_125_into_8_192_s`: **8,192 s** («Kamera: 8 s»); ND 10 + ND 6 = 524,288 s → Bulb; `exposure::tests` |
| CAL-003 | Vergleich von Sensoren und Brennweiten reproduzierbar | NPF vollständig (Vorgabe), NPF vereinfacht, 500er-Regel, Sternspur in px, Toleranz k, Deklination aus Sucher oder fest, Sequenz/Sternspuren, Startracker (periodischer Fehler), Bildfeldrotation | `cal003_sensor_and_focal_comparison_is_reproducible`: 4 Kombinationen gegen Python-Sollwerte (z. B. α7R V 20 mm f/2,8: NPF 5,035 s, 500er 24,79 s) und bit-gleiche Wiederholung; `cal003_pointing_tracker_rotation_and_sequence` |
| CAL-004 | Unmögliche Intervalle und fehlende Kameradaten werden geprüft | Panorama-Raster (auch 360°-Ring, HDR), Zeitraffer (Bilder, Aufnahmedauer, Ende), Speicher je Serie und Karte | `cal004_impossible_interval_and_missing_camera_data_are_reported`: Intervall < Belichtung und < Belichtung + Speicherpause → «Unmögliches Intervall»; ohne Pixelzahl gemeldet und mit angenommenen 24 MP gerechnet (NPF, Speicher als Schätzung) |
| CAL-005 | Objektivwechsel aktualisiert Bildwinkel, Panorama und Astrozeit gemeinsam | Ein Kern-Aufruf `photo_calc` für alle Rechner und Kombinationen; Bildwinkel aus derselben Funktion wie Sucher/Kamera-Panel; Rechner lesen Rig, Zubehör, Breite des Standorts, Sucherausrichtung und Zeit | `cal005_lens_change_updates_fov_panorama_and_astro_consistently`: 200/400/600 mm und 840 mm (1,4×) – Bildwinkel = `field_of_view`, Panorama-Spalten und NPF passen dazu |
| CAM-002 | Mehrere Kamera-Objektiv-Kombinationen im selben Projekt vergleichbar | Zubehör und Aufnahmeprofile als neue Profilarten (Bibliothek, Import/Export, Kopie im Projekt); Kombinationen im Kamera-Panel (+ Kombination, wechseln, entfernen); Vergleichstabelle; Traglastprüfung; Blende gegen Objektiv × Konverter × Adapter | `project.test.ts` (2 Kombinationen + Einstellungen im Roundtrip; Fixture mit Zubehör), `photoCalc.test.ts` (Speedbooster 50 mm → 35,5 mm, Zubehör-IDs, unbekanntes Zubehör bleibt), `cam002_load_check_and_lens_aperture`; Fixtures Zod = Rust |

## Rechner im Überblick

Alle Formeln, Einheiten und Grenzfälle stehen in [ADR-0018](adr/0018-fotorechner.md). Kurzfassung:

- **Schärfentiefe:** H = f²/(N·c) + f; Nahpunkt s(H − f)/(H + s − 2f); Fernpunkt s(H − f)/(H − s), ab s ≥ H unendlich.
  - f ist die wirksame Brennweite (Konverter, Adapter, Breathing), N die eingestellte Blende.
  - Fokus «wie Kamera» nimmt das Fokusfeld im Kamera-Panel (leer = ∞), sonst die Hyperfokaldistanz.
- **Belichtung:** t' = t · 2^Stufen. Kamerazeit in Drittelstufen; länger als die längste Kamerazeit heisst Bulb
  (Profil, sonst 30 s).
- **Astro:** NPF = k·(16,856·N + 0,0997·f + 13,713·p)/(f·cos δ), daneben vereinfachte NPF und 500er-Regel.
  - δ kommt aus der Sucher-Ausrichtung und der Breite des Standorts, oder fest; fehlt beides, gilt 0°.
  - Pixelabstand aus dem Kameraprofil, sonst aus der Einstellung, sonst aus angenommenen 24 MP geschätzt
    (generische Profile haben keine Pixelzahl). Die Annahme wird gemeldet und im Vergleich gekennzeichnet.
- **Panorama:** Spalten und Zeilen aus Bildwinkel und Überlappung.
- **Zeitraffer:** Bilder = Videodauer × Bildrate; Aufnahmedauer = (Bilder − 1) × Intervall + Belichtung.
- **Speicher:** Dateigrösse aus dem Profil, sonst aus der Pixelzahl geschätzt (RAW 1,75 Byte/Pixel als obere
  Grenze, JPEG 0,4 Byte/Pixel).

## Mitgelieferte Profile (neu)

Generisch und ohne Marken, schreibgeschützt, Herkunft «mitgeliefert, ungeprüft»:

- **Filter:**
  - ND 3 (ND8), ND 6 (ND64), ND 10 (ND1000; Nennwert, genau 9,97 Stufen);
  - Polfilter ≈ 1,5 Stufen;
  - Grauverlauf 3 Stufen.
- **Übriges Zubehör:**
  - Filterhalter 100 mm mit 3 Steckplätzen;
  - Stativ mit Kugelkopf, Panoramakopf;
  - Startracker generisch (3 kg, periodischer Fehler unbekannt);
  - Adapter 1,0× und Speedbooster 0,71×.
- **Aufnahmeprofile:**

  | Profil | ISO | Zeit | Blende | Fokus | Weissabgleich | Serie |
  |---|---|---|---|---|---|---|
  | Landschaft | 100 | 1/125 | f/8 | hyperfokal | 5500 K | – |
  | Mond (Looney-11) | 100 | 1/125 | f/11 | ∞ | 5500 K | – |
  | Milchstrasse | 3200 | 15 s | f/2,8 | ∞ | 4000 K | – |
  | Sternspuren | 800 | 30 s | f/4 | ∞ | 4000 K | 240 × im Intervall 31 s |
  | Zeitraffer | 100 | 1/60 | f/8 | ∞ | 5500 K | 300 × im Intervall 5 s |

  Alle Aufnahmeprofile speichern RAW.

Die Werte sind Richtwerte und als «ungeprüft» gekennzeichnet; eigene Werte über «Duplizieren».

## Oberfläche

- **Seitenleiste «Kamera»:**
  - Neu oben: **Kombination** (Auswahl), **+ Kombination** (kopiert die aktive) und **Entfernen**.
  - Neu unten: **Aufnahmeprofil**; die Werte werden in den Fotorechner kopiert, der Fokus ins Fokusfeld.
  - **Zubehör** (aufklappbar) mit Häkchen je Profil, nach Art gruppiert.
  - Der Adapter-Faktor wirkt auf die Brennweite wie ein Konverter.
- **Panel «Fotorechner»** (volle Breite) mit einklappbaren Abschnitten:
  - Aufnahme;
  - Schärfentiefe und Fokus (mit Tiefenbalken und Stacking-Tabelle);
  - Belichtung, ND und HDR;
  - Astrobelichtung;
  - Panorama;
  - Zeitraffer und Speicher;
  - Vergleich der Kombinationen (ab zwei Kombinationen).
- **Kopfzeile des Panels:** Sie nennt, was gelesen wird: Kombination, Standort mit Breite, Sucher-Ausrichtung und
  Zeit. Dazu kommen Traglast und Hinweise.
- Eingaben, die der Vertrag nicht erlaubt, werden **nicht übernommen**; eine Meldung nennt den Grund.
- **Profilverwaltung:**
  - Neue Abschnitte und Formulare für alle neuen Arten.
  - Das Kameraprofil hat neu Zeitbereich, Dynamikumfang, Dateigrössen, Pause zwischen Aufnahmen und Gewicht.

## Technik

- **Kern:**
  - Neuer Crate `pp-calc` mit den Modulen `dof`, `exposure`, `astro`, `capture` und `settings`.
  - `calculate()` gibt je Rechner `Section::Ok` oder `Section::Unavailable { reason }` zurück.
  - `pp_photo::equipment`: 6 neue Profilarten, neue optionale Felder, 15 neue mitgelieferte Profile (IDs …40–74).
  - `CameraRig` hat neu `accessoryIds` und `shootingProfileId`.
- **Tauri:** neuer Befehl `photo_calc`. Keine neuen Berechtigungen und keine Datenbankmigration, denn die Profile
  liegen als JSON in der bestehenden Tabelle.
- **Verträge:**
  - Neu: `PhotoCalcSettings` v1.
  - Additiv: `EquipmentProfile` (neue Arten und Felder), `CameraRig` (Zubehör, Aufnahmeprofil),
    `Project.photoCalc` und die Referenzprüfung für Zubehör und Aufnahmeprofil.
  - Die JSON-Schemas sind neu erzeugt.
  - 17 neue Fixtures (5 gültig, 12 ungültig) werden von Zod **und** Rust geprüft. Das Fixture der mitgelieferten
    Profile ist neu geschrieben.
  - Die Vorgabe-Einstellungen sind im Kern und in der Oberfläche gleich (Fixture `photo-calc-settings.default.json`).
- Ältere Projekte, Rigs und Profildateien bleiben gültig.

## Geänderte und neue Dateien

- **Neu:**
  - Code:
    - `crates/calc/**` (Crate, 3 Testdateien);
    - `packages/contracts/src/photo-calc.ts`;
    - `apps/desktop/src/{photoCalc.ts,photoCalc.test.ts,PhotoCalcPanel.tsx}`.
  - Schema: `packages/contracts/schemas/photo-calc-settings.v1.schema.json`.
  - Doku: `docs/adr/0018-fotorechner.md`, dieser Bericht.
  - Fixtures in `tests/contracts/`:
    - gültig:
      - `equipment-library.accessories.v1`, `camera-rig.with-accessories.v1`;
      - `photo-calc-settings.{v1,default}`, `project.with-photo-calc.v1`;
    - ungültig:
      - 4 × `equipment-profile.*`, `camera-rig.duplicate-accessory`;
      - 4 × `photo-calc-settings.*`, `project.accessory-wrong-kind`.
- **Geändert (Rust):**
  - `Cargo.toml`, `Cargo.lock` (nur der neue Crate);
  - `crates/photo/src/{camera,equipment,lib}.rs`;
  - `apps/desktop/src-tauri/{Cargo.toml,src/main.rs}`.
- **Geändert (TypeScript):**
  - `packages/contracts/src/{equipment,camera-rig,project,index}.ts` und die daraus erzeugten Schemas;
  - `apps/desktop/src/{App,CameraPanel,EquipmentManager}.tsx`;
  - `apps/desktop/src/{api,equipment,project,project.test}.ts`, `style.css`;
  - `tests/contracts/valid/equipment-library.builtin.v1.json`.
- **Doku:** `docs/adr/README.md`, `docs/p3-uebersicht.md`, `HANDOVER.md`.

## Prüfungen

Lokal am 2026-12-15 über den Endstand:

- `npm run verify`: **alle 6 Schritte grün**.
- **Rust: 205 bestanden, 0 fehlgeschlagen** (vorher 188). Neu ist `pp-calc` mit 17 Tests: 8 Einheitstests,
  6 Abnahmetests, 3 Vertragstests.
- **Verträge: Vitest 75/75** (vorher 60; neue Fixtures und der Vertrag `PhotoCalcSettings`).
- **Desktop:** Vitest 54 von 54 (vorher 45): `photoCalc.test.ts` mit 7 Tests, `project.test.ts` mit 2 neuen Tests.
- **App gebaut:** `target\p2\debug\photoplanner-desktop.exe`.
- Die Oberfläche ist nur über Typprüfung und Tests geprüft. Die laufende App habe ich nicht bedient.

## Handtest

Vorher die laufende App schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.
Die Zahlen erscheinen im Schweizer Format mit Punkt (zum Beispiel «8.192 s»).

1. **Panel sichtbar:** Im Hauptbereich steht oben das Panel **«Fotorechner»** über die ganze Breite.
   - Erwartung: Die Kopfzeile nennt Kombination, Standort, Sucher-Ausrichtung und Zeit.
2. **Ausgangslage:** In der Seitenleiste «Kamera» Folgendes einstellen:
   - Kamera **«Sony α7R V»**;
   - Objektiv **«Objektiv generisch (1–5000 mm)»** mit Brennweite **24**;
   - Fokus leer, Aufnahmeprofil «keines».
   - Im Fotorechner unter «Aufnahme» gilt die Vorgabe: ISO 100, Zeit 1/125, Blende 8.
3. **ND 10 (Abnahme CAL-002):** Unter «Zubehör» **«ND 10 Blenden (ND1000, 3,0)»** anhaken.
   - Erwartung: Jedes Kästchen steht links neben dem ganzen, lesbaren Namen.
   - Erwartung unter «Belichtung, ND und HDR»: Belichtungszeit **«8.192 s (Kamera: 8 s)»**, Faktor 1024.
4. **ND kombiniert:** Dazu **«ND 6 Blenden»** und **«Grauverlauf 3 Blenden»** anhaken.
   - Erwartung: 16 Stufen, Zeit **«8 min 44 s (Bulb)»**.
   - Zwei Hinweise erscheinen: Bulb mit Fernauslöser, und der Grauverlauf zählt nicht.
   - Danach alle drei Filter wieder abwählen.
5. **Schärfentiefe:** Fokus in der Seitenleiste **3** eingeben.
   - Erwartung: Zerstreuungskreis **28.6 µm**, Hyperfokaldistanz **2.54 m**, scharf von **1.37 m** bis **∞**.
   - Der Tiefenbalken zeigt das Band ab etwa 1.4 m bis zum rechten Rand.
   - Dann Fokus **«Hyperfokaldistanz»** wählen. Erwartung: scharf ab **1.27 m** bis ∞.
6. **Fokus-Stacking:** «Stacking von» **0.5** eintragen, «bis» leer lassen.
   - Erwartung: Tabelle mit **3 Positionen**, Fokus 0.62 m, 1.12 m und 2.54 m; die letzte reicht bis ∞.
   - Danach «Stacking von» wieder leeren.
7. **Astro (Milchstrasse):** Folgendes einstellen:
   - Aufnahmeprofil **«Milchstrasse: Milchstrasse»**. Erwartung: ISO 3200, Zeit 15, Blende 2.8, Fokusfeld leer (∞).
   - Brennweite **20**.
   - Unter «Astrobelichtung» Deklination **«fest»** mit **0**.
   - Erwartung: NPF **5.035 s**, NPF vereinfacht **10.53 s**, 500er-Regel **24.79 s**.
   - Erwartung: Sternspur bei 15 s etwa **5.8 px**, mit dem Hinweis, dass 15 s länger als NPF ist.
8. **Objektivwechsel (Abnahme CAL-005):** Unter «Panorama» Breite **360** eintragen (Höhe 40, Überlappung 30).
   - Erwartung bei 20 mm: Bildwinkel 83.50° × 61.51°, Panorama **7 × 1 = 7** Aufnahmen, NPF 5.035 s.
   - Brennweite auf **14** ändern.
   - Erwartung: Bildwinkel 103.78° × 80.73°, Panorama **5 × 1 = 5**, NPF **7.150 s**, 500er-Regel **35.42 s**.
   - Alles ändert sich gleichzeitig, auch der Bildwinkel in der Seitenleiste.
9. **Zeitraffer:** Aufnahmeprofil **«Zeitraffer: Zeitraffer»** wählen.
   - Erwartung: Intervall 5, Videodauer 12 s, **300 Bilder**, Aufnahmedauer **«24 min 55 s»**.
   - Erwartung beim Speicher: Datei **105.4 MB (geschätzt)**, die Karte mit 128 GB fasst **1214** Aufnahmen,
     Zeitraffer 31.61 GB.
10. **Unmögliches Intervall (Abnahme CAL-004):** Unter «Aufnahme» die Zeit **8** eintragen.
    - Erwartung unter «Zeitraffer»: **«Nicht berechenbar: Unmögliches Intervall: 5.0 s ist kürzer als die Belichtung
      (8.0 s).»**
    - Danach die Zeit wieder auf **1/60** setzen.
11. **Fehlende Kameradaten (Abnahme CAL-004):** Kamera **«Vollformat generisch (36 × 24 mm)»** wählen.
    - Erwartung unter «Astro»: Hinweis **«Pixelzahl fehlt im Kameraprofil: Pixelabstand 6.00 µm aus angenommenen
      24 MP geschätzt …»**; NPF wird trotzdem gerechnet: **15.61 s** (14 mm, f/8, δ 0°).
    - Erwartung im Vergleich: Pixelabstand «6.00 µm (Annahme 24 MP)».
    - Erwartung unter «Speicher»: Datei **42.0 MB (geschätzt)**, Karte 128 GB fasst **3047** Aufnahmen, mit dem
      Hinweis auf die angenommenen 24 MP.
    - Dann «Pixelabstand» **5.9** eintragen. Erwartung: NPF **15.51 s**, der Hinweis auf die Annahme verschwindet.
    - Danach «Pixelabstand» wieder leeren.
    - Danach die Kamera wieder auf **«Sony α7R V»** stellen.
12. **Kombinationen vergleichen (Abnahme CAM-002):**
    - Unter «Aufnahme» die Blende auf **2.8** setzen (das Zeitraffer-Profil aus Schritt 9 hat f/8 gesetzt; mit f/8
      wären es NPF 9.418 s und 13.41 s).
    - Brennweite **20**, dann **«+ Kombination»** klicken. Es gibt jetzt «Kombination (2)».
    - In der neuen Kombination Brennweite **14** eintragen.
    - Erwartung: Unten erscheint **«Vergleich der Kombinationen»** mit zwei Spalten, unter anderem NPF 7.150 s gegen
      5.035 s und Panorama 5 gegen 7.
    - Mit «Kombination» zwischen den beiden wechseln: Die Rechner zeigen jeweils die aktive.
13. **Startracker (eigenes Profil):**
    - «Profile verwalten …» → **«+ Startracker»** mit Traglast **3**, Gewicht **1.1**, periodischer Fehler **20**,
      Schneckenperiode **600**; speichern.
    - Unter «Zubehör» anhaken, bei 20 mm, f/2.8 und δ = 0.
    - Erwartung: «Startracker …: bis **12 min 03 s**» (periodischer Fehler 0.105″/s), und eine Traglast-Zeile nennt
      die Teile ohne Gewicht. Mit f/8 statt f/2.8 wären es 22 min 33 s.
14. **Speichern und öffnen:** **Speichern** → **Neu** → das Projekt wieder **öffnen**.
    - Erwartung: Beide Kombinationen, Zubehör, Aufnahmeprofil und die Rechner-Einstellungen (zum Beispiel
      Panorama 360°, Pixelabstand) sind wiederhergestellt.
15. **Einklappen:** Die Abschnitte im Fotorechner einzeln und das ganze Panel über ▾ einklappen.
    - Erwartung: Nach einem Neustart bleibt der Zustand erhalten.
16. **Profilverwaltung:** In «Profile verwalten …» erscheinen die neuen Abschnitte Filter, Filterhalter, Stativ und
    Kopf, Startracker, Adapter und Aufnahmeprofil mit den mitgelieferten Einträgen.
    - Erwartung: Mitgelieferte Profile lassen sich nur duplizieren, nicht bearbeiten oder löschen.

## Bekannte Einschränkungen

- **Faustregeln:** NPF, 500er-Regel und c = d/1500 sind Faustregeln. Nennwerte von Filtern (ND1000 = 9,97 Stufen),
  Brennweiten und Blenden weichen real um einige Prozent ab.
- **Schärfentiefe:**
  - Pupillenmassstab und Abstand Sensor–Hauptebene sind nicht berücksichtigt.
  - Im Nahbereich ab 1:10 sind die Werte nur Richtwerte; es erscheint ein Hinweis.
- **Panorama:**
  - Ohne Fisheye und ohne gesonderte Zenit- und Nadir-Aufnahmen.
  - Oben und unten sind die Spalten nicht ausgedünnt.
  - Die Ergebnisgrösse ist eine Schätzung.
- **Bildfeldrotation:**
  - Gerechnet wird mit der Rate zum Startzeitpunkt.
  - Die Sucher-Ausrichtung gibt es nur mit Standort und Höhenmodell; sonst «fest» wählen.
- **Startracker:** nur der periodische Fehler, kein Fehler der Polausrichtung.
- **Speicher:** Die Schätzung aus der Pixelzahl ist eine obere Grenze für RAW. Für genaue Werte die Dateigrösse ins
  Kameraprofil eintragen.
- **Rechner-Einstellungen** gelten je Projekt, nicht je Variante (additiv erweiterbar).
- **Ältere Programmversionen** lesen Bibliotheken und Projekte mit den neuen Profilarten nicht.
- **Gewichte und Traglasten** der mitgelieferten Profile fehlen absichtlich; sie gehören ins eigene Profil.

## Nachbesserung nach dem ersten Handtest (2026-12-16)

- **Zubehör-Liste unlesbar:** Eine Regel der Seitenleiste machte jedes Eingabefeld 100 % breit, auch die
  Kontrollkästchen; der Name wurde in eine schmale Spalte gedrückt. Kontrollkästchen sind jetzt ausgenommen.
- **NPF bei generischen Kameras «fehlt»:** Die generischen Profile haben keine Pixelzahl. Ohne Pixelzahl im
  Profil und ohne Eintrag unter «Astro» rechnet der Fotorechner jetzt mit angenommenen 24 MP, meldet das und
  kennzeichnet den Pixelabstand im Vergleich als «Annahme 24 MP» (ADR-0018). Handtest-Schritte 3 und 11 sind
  angepasst.
- **Handtest-Anleitung:** Schritt 12 setzte die Blende nicht auf f/2.8 zurück; das Zeitraffer-Profil aus Schritt 9
  hatte f/8 gesetzt. Dadurch wichen NPF und Startracker-Zeit in Schritt 12 und 13 von den Erwartungen ab, obwohl
  die Rechnung stimmte. Schritt 12 setzt die Blende jetzt ausdrücklich.

## Offene Punkte für den Auftraggeber

1. **Handtest** gemäss obiger Liste: bestanden (2026-12-16).
2. **ADR-0018** freigeben (Methode, Formeln, Ablage).
3. **Commit und Push:**
   - Erst auf Anweisung.
   - Der Commit enthält auch die bisher nicht committeten `docs/p3-uebersicht.md` und `docs/p3-lizenzvergleich.md`.
