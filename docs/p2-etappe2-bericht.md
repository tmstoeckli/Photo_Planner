# P2 Etappe 2 – Bericht (Kamera- und Objektivprofile)

Auftrag: «Starte Etappe 2» (2026-12-15). Etappenplan: [p2-uebersicht.md](p2-uebersicht.md).
Entscheide des Auftraggebers vom 2026-12-15:

- mitgelieferte Profile: **generisch und das Sony-Beispiel**;
- Ablage: **Bibliothek plus Kopie im Projekt**;
- Optik: **alles erfassen, Fokus-Breathing rechnen**.

Es gab keine Downloads und keine neuen Anbieter.

**Stand: abgeschlossen.** Handtest vom Auftraggeber am 2026-12-15 bestanden; Commit freigegeben.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis |
|---|---|---|---|
| CAM-001 | «Eigene Profile importierbar/exportierbar und ohne Netz nutzbar» | Kamera-, Objektiv- und Konverterprofile ([ADR-0014](adr/0014-kamera-objektivprofile.md)); lokale Bibliothek (SQLite, offline); Import/Export als JSON (`EquipmentLibrary` v1); 10 mitgelieferte Profile; Auswahl in der Seitenleiste, wirkt auf Bildwinkel, Sucher, Horizont-Bildfeld und Vergleich | `equipment_import_save_delete` (Import, erneuter Import ersetzt, mitgelieferte geschützt, ungültige Datei ändert nichts), `version_1_database_is_migrated_without_loss`, `equipment_contracts` (Fixtures Rust = Zod, mitgelieferte Profile = Fixture), `equipment.test.ts`, `project.test.ts` (Kopie im Projekt) |
| CAM-001 | Felder «Sensor, Pixelpitch, Zoom, Blende, Mindestfokus, Konverter …» | Sensor B × H, Pixel (→ Pixelabstand), Crop-Modus, Bildformate; Brennweitenbereich, Lichtstärke, Naheinstellgrenze, Fokus-Breathing, Verzeichnung, Konvertertauglichkeit; Konverterfaktor; Herkunft und «geprüft» | Vertrag `packages/contracts/src/equipment.ts`, gespiegelt in `crates/photo/src/equipment.rs` |
| VIS-001 (Erweiterung) | Bildwinkel aus der Kombination | Brennweite × Konverter, Crop, Bildformat (16:9, 1:1 …), Hoch/Quer, Fokus-Breathing | `cam001_profiles.rs`: analytische Sollwerte (Python, unabhängig), z. B. α7R V + 600 mm × 1,4 = 840 mm → 2,434704° × 1,623272° |

## Profile

| Art | Mitgeliefert (schreibgeschützt, Herkunft «mitgeliefert, ungeprüft») |
|---|---|
| Kamera | Vollformat 36 × 24 (Crop 1,5×), APS-C 1,5 (23,5 × 15,6), APS-C 1,6 (22,3 × 14,9), Micro Four Thirds (17,3 × 13,0), 1 Zoll (13,2 × 8,8), **Sony α7R V** (35,7 × 23,8 mm, 9504 × 6336 px, Crop 1,5×) |
| Objektiv | Generisch 1–5000 mm (für jede Brennweite), **Sony FE 200–600 mm F5.6–6.3 G OSS** (f/5,6, Naheinstellgrenze 2,4 m, Konverter ja, Breathing unbekannt) |
| Telekonverter | **Sony 1,4× (SEL14TC)**, **Sony 2,0× (SEL20TC)** |

Die **Sony-Werte stammen aus meinem Gedächtnis und sind nicht gegen das Datenblatt geprüft.** Sie sind als
«ungeprüft» gekennzeichnet und im Datenregister mit Status `open` eingetragen (`sony-equipment-specs`). Vor einem
Release braucht es deine Prüfung und Freigabe; siehe [Offene Punkte](#offene-punkte-für-den-auftraggeber).

## Rechnung

- **Brennweite im Rig** = Brennweite am Objektiv × Konverterfaktor. Liegt sie ausserhalb des Zoombereichs,
  wird sie angeglichen und gemeldet.
- **Bildformat:** Ist das Format breiter als der Sensor, bleibt die lange Seite, sonst die kurze.
  Beispiel: 36 × 24 in 16:9 ergibt 36 × 20,25 mm, in 1:1 ergibt es 24 × 24 mm.
- **Fokus-Breathing** (wirksame Brennweite bei Fokusdistanz u):
  - «Dünne Linse mit Auszug»: f · u / (u − f). Beispiel: 50 mm bei 1 m ergibt 52,63 mm.
  - «Gemessen»: Massstab bei der Naheinstellgrenze, dazwischen linear in 1/u.
  - Unbekanntes Breathing: Der Bildwinkel gilt für Unendlich, mit Warnung.
- **Verzeichnung** wird nur gespeichert (Foto-Overlay in P3).
- **Crop-Faktor ≠ 1,5** aus einem Kameraprofil wird als `CUSTOM` ins Rig geschrieben (K-9).

## Oberfläche

- **Seitenleiste «Kamera»:**
  - Felder: Kamera, Objektiv, Brennweite (mit Bereich), Telekonverter, Format (quer/hoch), Bildformat,
    Ausschnitt (ganzer Sensor oder Crop-Modus), Fokus (leer = ∞).
  - «Von Hand» erlaubt freie Sensormasse und eine freie Brennweite, wie in P1.
  - Darunter: Bildwinkel, wirksame Brennweite, Bildfeld in mm, Hinweise und die Herkunft ungeprüfter Profile.
- **«Profile verwalten …»:**
  - Listen nach Art: eigene, «nur im Projekt», mitgelieferte.
  - Anlegen, Bearbeiten, Duplizieren.
  - Löschen in zwei Schritten.
  - Importieren über einen Dateidialog.
  - Ausgewählte Profile exportieren, auch mitgelieferte.
  - Formular mit Vertragsprüfung: Fehler erscheinen sofort, Speichern ist erst gültig möglich.
- Ein **Projekt** speichert Kopien der verwendeten Profile. Ein Empfänger ohne diese Profile sieht sie als
  «nur im Projekt» und kann sie mit «In Bibliothek» übernehmen.

## Technik

- **Kern:**
  - `pp_photo::camera`: `CameraRigV1` hat die neuen optionalen Felder `cameraBodyId`, `lensId`,
    `teleconverterId`, `aspectRatio`, `focusDistanceM` und `focusBreathing`.
  - `CameraRig::effective_focal_length_mm`; `active_frame` berücksichtigt jetzt Bildformat und Breathing.
  - `pp_photo::equipment` (neu): Profile, Validierung, Austauschdatei, `builtin_profiles` mit festen IDs `5a0e1c00-…`.
- **Speicher:** Migration 2 legt die Tabelle `equipment` an. `save_equipment`, `list_equipment`, `delete_equipment`
  und `import_equipment` (alles oder nichts) sind neu; mitgelieferte Profile führen zu `E_STORAGE_BUILTIN_PROFILE`.
- **Tauri:**
  - Neue Commands `list_equipment`, `save_equipment`, `delete_equipment`, `import_equipment` und `export_equipment`.
  - Der Dateizugriff liegt im Kern-Prozess (höchstens 10 MB, Fehlercode `E_EQUIPMENT_FILE`).
  - Neue Berechtigung `dialog:allow-save` für den Export-Dialog.
- **Verträge:**
  - Neu: `EquipmentProfile` v1 und `EquipmentLibrary` v1.
  - Additiv: `CameraRig` (Felder wie oben) und `Project.equipment`.
  - Neue Prüfung: Jede Profil-ID im Rig braucht eine Kopie passender Art.
  - Die JSON-Schemas sind neu erzeugt. 14 neue Fixtures (5 gültig, 9 ungültig) werden von Zod **und** Rust geprüft.
- Ältere Projekte und Rigs bleiben gültig, eine neue Schemaversion ist nicht nötig.

## Geänderte und neue Dateien

- **Neu:**
  - Code: `crates/photo/src/equipment.rs`, `crates/photo/tests/{cam001_profiles,equipment_contracts}.rs`,
    `packages/contracts/src/equipment.ts`, `apps/desktop/src/{equipment.ts,equipment.test.ts,CameraPanel.tsx,EquipmentManager.tsx}`.
  - Schemas: `packages/contracts/schemas/equipment-{profile,library}.v1.schema.json`.
  - Doku: `docs/adr/0014-kamera-objektivprofile.md`, dieser Bericht.
  - Fixtures in `tests/contracts/`:
    - gültig: `equipment-profile.v1`, `equipment-library.v1`, `equipment-library.builtin.v1`, `camera-rig.with-profiles.v1`, `project.with-equipment.v1`;
    - ungültig: 4 × `equipment-profile.*`, 2 × `equipment-library.*`, 2 × `camera-rig.*`, `project.rig-lens-missing-in-equipment`.
- **Geändert (Rust):** `crates/photo/src/{camera,lib}.rs`, `crates/storage/{Cargo.toml,src/lib.rs,tests/project_store.rs}`,
  `apps/desktop/src-tauri/src/main.rs`, `apps/desktop/src-tauri/capabilities/default.json`.
- **Geändert (TypeScript):** `packages/contracts/src/{camera-rig,project,index}.ts`, `packages/contracts/schemas/{camera-rig,project}.v1.schema.json`,
  `apps/desktop/src/{App.tsx,api.ts,project.ts,project.test.ts,style.css}`.
- **Doku:** `docs/adr/README.md`, `docs/fehlercodes.md`, `docs/konflikte.md` (K-9 ergänzt),
  `docs/register/data-sources.json` (`sony-equipment-specs`), `docs/p2-uebersicht.md`, `HANDOVER.md`.

## Prüfungen

Lokal am 2026-12-15 über den Endstand:

- `npm run verify`: **alle 6 Schritte grün**.
- **Rust: 154 bestanden, 0 fehlgeschlagen** (Etappe 1: 140). Neu:
  - `cam001_profiles` (5),
  - `equipment_contracts` (4, darunter der Abgleich der mitgelieferten Profile mit dem Fixture),
  - `pp_photo::equipment` (3),
  - Speicher: Migration und Bibliothek (2).
- **Verträge: Vitest 47/47** (vorher 33, +14 Fixtures).
- **Desktop: Vitest 30/30** (vorher 21): `equipment.test.ts` 7 Tests, `project.test.ts` 2 neue.
- Alle Referenzfälle aus P1 und Etappe 1 sind unverändert grün. Ein Rig ohne neue Felder rechnet wie bisher (GC-06).
- **App gebaut:** `target/p2/debug/photoplanner-desktop.exe`.

**Handtest:** vom Auftraggeber am 2026-12-15 bestanden gemeldet (Schritte unten).

## Handtest

1. Laufende App schliessen, dann `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.
   Die Datenbank wird beim ersten Start auf Version 2 gebracht. Bestehende Projekte öffnen wie vorher;
   die Kamera steht auf «Von Hand» mit den bisherigen Werten.
2. Seitenleiste **«Kamera»**: Kamera **«Sony α7R V»**, Objektiv **«Sony FE 200–600 …»**, Brennweite **600**.
   - Erwartung: Bildwinkel **3,408° × 2,272°**, Brennweite 600 mm, Bildfeld 35,7 × 23,8 mm, darunter der Hinweis
     «mitgeliefert, ungeprüft».
3. Telekonverter **«Sony 1,4×»**.
   - Erwartung: **2,435° × 1,623°**, Brennweite 840 mm (600 mm × 1.4). Der Sucherrahmen wird kleiner.
4. Brennweite **700** eingeben und Enter drücken.
   - Erwartung: Der Hinweis meldet «Brennweite auf 600 mm gesetzt (Bereich 200–600 mm)».
5. Ausschnitt **«Crop-Modus (1.5×)»**, danach Bildformat **«16:9»**.
   - Erwartung beim Crop-Modus (mit 1,4×): Der Bildwinkel wird 1,5-mal kleiner.
   - Erwartung bei 16:9: Die Höhe des Bildfelds schrumpft, die Breite bleibt.
   - Zum Schluss Ausschnitt wieder auf «Ganzer Sensor» und Bildformat auf «Sensorformat» stellen.
6. Fokus **30** eingeben.
   - Erwartung: Der Bildwinkel bleibt gleich, mit dem Hinweis «Fokus-Breathing des Objektivs unbekannt …».
7. **«Profile verwalten …»** → bei «Sony FE 200–600» **Duplizieren**. Dann:
   - Fokus-Breathing **«Gemessen»** wählen, Massstab **0,8** bei Distanz **2,4** eintragen und speichern.
   - In der Seitenleiste die Kopie wählen und Fokus **2,4** eintragen.
   - Erwartung: Die wirksame Brennweite ist 0,8 × (Brennweite × Konverter) mit dem Vermerk «wirksam (Fokus-Breathing)»,
     der Bildwinkel wird entsprechend weiter.
8. In der Verwaltung die Kopie anhaken und **«Auswahl exportieren»** in eine Datei speichern. Danach:
   - Die Kopie **löschen** (zweimal klicken).
   - **Importieren …** mit derselben Datei.
   - Erwartung: «Importiert: 1 neu, 0 ersetzt». Das Profil erscheint wieder, jetzt mit Herkunft «importiert».
9. **Speichern** → **Neu** → Projekt wieder **öffnen**.
   - Erwartung: Kamera, Objektiv, Konverter, Brennweite, Format und Fokus sind wiederhergestellt.
10. Optional: die Kopie in der Verwaltung löschen und das Projekt neu öffnen.
    - Erwartung: Das Profil steht als «nur im Projekt» in der Verwaltung und lässt sich mit «In Bibliothek» zurückholen.
      Der Bildwinkel ist unverändert.
11. Bei einem mitgelieferten Profil gibt es weder «Bearbeiten» noch «Löschen».

## Bekannte Einschränkungen

- Die **Sony-Werte sind ungeprüft** (aus dem Gedächtnis, nicht aus dem Datenblatt abgeschrieben). Möglich sind
  Abweichungen im Zehntelmillimeterbereich, etwa beim Sensor 35,7 × 23,8 gegenüber 35,9 × 24,0 mm.
- Das **Fokus-Breathing des FE 200–600** ist nicht veröffentlicht; ohne eigene Messung gilt Unendlich.
  Innenfokus-Zooms haben im Nahbereich meist einen *weiteren* Bildwinkel (Massstab < 1); «Dünne Linse» passt für sie nicht.
- Diese Felder fehlen (additiv nachrüstbar):
  - der Bildkreis;
  - mehrere Crop-Stufen pro Gehäuse, etwa 1,3× (vorerst über ein eigenes Kameraprofil lösen);
  - eine Lichtstärke, die von der Brennweite abhängt (nur der Wert am kurzen Ende ist erfasst).
- Die **Verzeichnung** wird gespeichert, aber nicht gerechnet (Foto-Overlay P3).
- Wird ein Profil **geändert**, ändern sich bereits gespeicherte Rigs erst, wenn du es in der Seitenleiste neu wählst
  oder einen Wert änderst. Das ist Absicht: Gespeicherte Ergebnisse sollen reproduzierbar bleiben.
- Nach dem ersten Start öffnen **ältere Programmversionen** die Datenbank nicht mehr (`E_STORAGE_NEWER_DATABASE`).
  Die Projekte selbst bleiben unverändert.
- Die Zahlen erscheinen wie in der übrigen App im Schweizer Format, zum Beispiel «1.4».

## Offene Punkte für den Auftraggeber

1. ~~Handtest~~ – bestanden 2026-12-15.
2. **Sony-Profile:** Die Werte bitte gegen das Datenblatt prüfen und über die Aufnahme in künftige Releases
   entscheiden. Das ist ein Lizenz- und Markenentscheid und liegt bei dir; im Register ist der Status `open`.
3. Commit freigegeben (2026-12-15); `git push origin main` nur auf ausdrückliche Anweisung.

## Nächster Schritt

Etappe 3 (Rückwärtssuche UC-01, SRCH-001/002/003) gemäss [Etappenplan](p2-uebersicht.md#3-vorgeschlagene-etappen).
Sie startet nur auf Auftrag.
