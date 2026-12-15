# ADR-0014: Kamera- und Objektivprofile – Bibliothek und Kopie im Projekt

- Status: **Akzeptiert** (P2 Etappe 2; Entscheide des Auftraggebers 2026-12-15)
- Bezug: CAM-001, VIS-001, FR-001, OFF-001; Konflikt K-9

## Kontext
P1 kannte nur das `CameraRig` mit frei eingegebenen Zahlen (Sensor, Brennweite, Crop, Format). CAM-001
verlangt herstellerunabhängige Kamera- und Objektivprofile, die sich importieren und exportieren lassen
und ohne Netz nutzbar sind. Projekte müssen weitergegeben und reproduzierbar gerechnet werden können,
auch wenn die Bibliothek des Empfängers die Profile nicht kennt oder ein Profil später geändert wird.

## Entscheidung
1. **Drei Profilarten** im Vertrag `EquipmentProfile` v1: Kameragehäuse (Sensor, Pixel, Crop-Modus,
   Bildformate), Objektiv (Brennweitenbereich, Lichtstärke, Naheinstellgrenze, Fokus-Breathing,
   Verzeichnung, Konvertertauglichkeit) und Telekonverter (Faktor). Jedes Profil trägt seine Herkunft
   (`BUILTIN` / `USER` / `IMPORTED`) und ob die Werte geprüft sind.
2. **Das Rig bleibt die Rechengrundlage.** Es enthält weiterhin alle Zahlen (Brennweite inkl. Konverter),
   neu optional die Profil-IDs, Bildformat, Fokusdistanz und eine Kopie des Breathing-Modells. Der Kern
   rechnet nur aus dem Rig; ein späteres Ändern eines Profils verändert gespeicherte Ergebnisse nicht.
3. **Ablage (Entscheid 2026-12-15):** eigene und importierte Profile in der lokalen Datenbank
   (Migration 2, Tabelle `equipment`); jedes Projekt speichert **Kopien** der verwendeten Profile
   (`Project.equipment`). Zod prüft, dass jede Profil-ID eines Rigs als Kopie passender Art vorliegt.
4. **Mitgelieferte Profile** stehen im Programm (`pp_photo::equipment::builtin_profiles`), mit festen IDs,
   schreibgeschützt (Duplizieren zum Anpassen). Umfang nach Entscheid: generische Sensorklassen sowie das
   Sony-Beispiel aus UC-01 (α7R V, FE 200–600 mm G OSS, 1,4×/2×-Konverter), Werte aus dem
   Herstellerdatenblatt, als ungeprüft gekennzeichnet. Ein Fixture (`equipment-library.builtin.v1.json`)
   hält Rust und Zod gleich.
5. **Austausch** über `EquipmentLibrary` v1 (JSON). Import ist alles-oder-nichts, IDs mitgelieferter
   Profile werden übersprungen, gleiche IDs ersetzen das eigene Profil, Herkunft wird `IMPORTED`.
6. **Optik (Entscheid 2026-12-15): erfassen, Breathing rechnen.** Wirksame Brennweite bei Fokusdistanz u:
   `THIN_LENS` f·u/(u − f) (Einstellfokus mit Auszug) oder `MEASURED` (Massstab bei Naheinstellgrenze,
   dazwischen linear in 1/u). Unbekanntes Breathing: Bildwinkel für Unendlich mit Warnung.
   Verzeichnung wird nur gespeichert (Foto-Overlay P3).
7. **Bildformat** beschneidet das aktive Fenster: Ist das Format breiter als der Sensor, bleibt die lange
   Seite, sonst die kurze (wie Kameras im 16:9- bzw. 1:1-Modus).

## Konsequenzen
- Ältere Projekte und Rigs bleiben gültig (alle neuen Felder optional, keine neue Schemaversion).
- Die Datenbank wird beim ersten Start auf Version 2 migriert; ältere Programmversionen öffnen sie danach
  nicht mehr (`E_STORAGE_NEWER_DATABASE`), Projekte bleiben unverändert erhalten.
- Bildkreis und herstellerspezifische Crop-Stufen (z. B. 1,3×) sind nicht abgebildet; ein Gehäuse hat
  höchstens einen Crop-Modus. Erweiterung additiv möglich.
