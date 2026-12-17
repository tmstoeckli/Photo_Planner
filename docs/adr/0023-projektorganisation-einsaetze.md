# ADR-0023: Projektorganisation und Fotoeinsätze – Ordnerpfad, Varianten, Einsätze mit Checkliste, Zeitablauf und EXIF

Status: **Akzeptiert** (P3 Etappe 6, Freigabe durch den Auftraggeber 2026-12-17)

Bezug: PRJ-001, CAM-003 (EXIF-/GPS-Import); baut auf dem Projektvertrag v1 ([ADR-0005](0005-datenvertraege.md)) und
der Speicherschicht (SQLite, `pp-storage`) auf.

## Kontext

PRJ-001: «Hierarchische Projekte, Kategorien, Ordner, Tags, Favoriten, Metadaten, Variantenvergleich, Suchfilter,
Notizen, Checklisten, Zeitabläufe und abgeschlossene Fotoeinsätze.» Abnahme: «Checkliste, Varianten und
tatsächliche EXIF-Daten bleiben pro Einsatz zugeordnet.»

CAM-003 verlangt beim Import von Fotos Zeit-, Zeitzonen- und Objektivkonflikte zu behandeln, fehlende Felder von
Hand ergänzen zu können und nichts still zu überschreiben.

Entscheide des Auftraggebers:

- 2026-12-15: Ordner, Tags, Favoriten, Varianten, Notizen, Checklisten und Einsätze; EXIF aus eigenen Fotos
  einlesen, mit einer freizügig lizenzierten Rust-Bibliothek.
- 2026-12-17: Bibliothek **kamadak-exif 0.6.2** (BSD-2-Clause, mit mutate_once 0.1.2, BSD-2-Clause); von einem Foto
  **nur EXIF und Dateipfad** speichern; **Ordnerpfad je Projekt** statt Unterprojekten; **Einsatz im Projekt** mit
  Status, Varianten, Checkliste, Zeitablauf, Notizen und Fotos, dazu Checklisten-Vorlagen.

## Entscheidung

1. **Organisation im Projektdokument** (Vertrag v1, neue optionale Felder, keine Migration): `folder` (Pfad
   «Landschaft/Berner Oberland», 1–10 Stufen zu 1–64 Zeichen), `category`, `favorite`; `tags` und `description`
   (Notizen) gab es schon. Die Projektliste der Datenbank liest diese Felder aus dem Dokument und zeigt einen
   **Ordnerbaum** mit Suchfilter (Titel, Ordner, Kategorie, Tags) und «nur Favoriten».
2. **Varianten** sind die vorhandenen `scenarios`. Die Oberfläche bearbeitet weiter genau eine aktive Variante;
   neu kann man sie wechseln, kopieren, umbenennen und löschen (nicht die aktive). Beim Wechsel wird der Arbeitsstand
   ins Projekt übernommen und die gewählte Variante geladen. Eine Vergleichstabelle zeigt je Variante Standort, Ziele,
   Zeit, Kamera, Refraktion und die Einsätze, denen sie zugeordnet ist.
3. **Einsätze** (`sessions`, höchstens 200 je Projekt): Name, Status (geplant/durchgeführt/abgebrochen), optionales
   Zeitfenster, Anzeigezeitzone, zugeordnete Varianten, Checkliste (Punkte mit Gruppe, erledigt), Zeitablauf (UTC,
   Bezeichnung, erledigt), Notizen und Fotos. Der Vertrag prüft, dass zugeordnete Varianten existieren und die
   Variante eines Fotos zum Einsatz gehört. Wird eine Variante gelöscht, verlieren Einsätze und Fotos die Zuordnung,
   das Projekt bleibt gültig.
4. **Checklisten-Vorlagen**: zwei mitgelieferte (Landschaft/Mond, Astro) und eigene in der Datenbank (Tabelle
   `checklist_templates`, Vertrag `ChecklistTemplate`, Migration 3). Ein Einsatz übernimmt eine Kopie; Änderungen an
   der Vorlage ändern bestehende Einsätze nicht.
5. **Fotos**: `pp-photo::exif` liest mit kamadak-exif JPEG, TIFF, HEIF, PNG, WebP und TIFF-basierte RAW (Sony ARW
   u. a.; bei TIFF nur die ersten 4 MiB). Gespeichert werden EXIF-Werte (Kamera, Objektiv, Brennweite, Blende, Zeit,
   ISO, Grösse, Ausrichtung, Aufnahmezeit, Zeitversatz, GPS mit Höhe und Richtung) und der Pfad; das Bild bleibt, wo
   es ist, und wird nicht kopiert oder verändert.
6. **Aufnahmezeit ohne stilles Raten** (CAM-003): Vorrang EXIF-Zeit mit Zeitversatz, dann GPS-Zeit, dann Kamerazeit
   in der Zeitzone des Einsatzes (doppelte Stunde: die frühere, mit Hinweis), sonst «unbekannt» mit Eingabe von Hand.
   Die Quelle wird gespeichert (`captureTimeSource`). Weichen Kamerazeit und GPS-Zeit um mehr als 2 min ab, gibt es
   einen Hinweis; der EXIF-Wert bleibt unverändert. Ein fehlender Ort kann von Hand gesetzt werden
   (`manualPosition`), ohne die EXIF-Werte zu überschreiben.
7. **Abweichung Foto ↔ Variante**: Abstand Aufnahmeort–Standort (Kugel, mittlerer Erdradius), Zeitdifferenz zur
   geplanten Zeit, Brennweite gegen die Kamera der Variante, Aufnahmerichtung gegen die Richtung zum Sucherziel (nur
   bei geografischer Richtung; magnetische wird nicht verglichen).

## Folgen

- Projekte aus früheren Etappen laden unverändert; die neuen Felder fehlen dort einfach.
- Ohne Bild im Projekt bleibt es klein; wird eine Fotodatei verschoben, zeigt der Einsatz weiter die gespeicherten
  Werte, nur der Pfad stimmt nicht mehr.
- Unterprojekte (echte Hierarchie zwischen Projekten) gibt es nicht; der Ordnerpfad deckt die Gliederung ab.
- Eine Vorschau der Bilder gibt es nicht.

## Verworfen

- **Unterprojekte**: aufwändiger (Verschieben und Löschen ganzer Zweige), vom Auftraggeber nicht gewählt.
- **Vorschaubild im Projekt**: macht Projekte gross; vom Auftraggeber nicht gewählt.
- **little_exif**: weniger verbreitet.
