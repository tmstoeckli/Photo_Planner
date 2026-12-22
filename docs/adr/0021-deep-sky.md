# ADR-0021: Deep-Sky aus OpenNGC – mitgelieferter Auszug, Umriss als Ellipse, Bildausschnitt und Sichtbarkeitsfenster

Status: **Akzeptiert** (P3 Etappe 4, Freigabe durch den Auftraggeber 2026-12-17)

Bezug: AST-006, UC-03; baut auf [ADR-0019](0019-sternhimmel.md) (Sternörter, Suche, Sucher) und
[ADR-0020](0020-milchstrasse-himmelsqualitaet.md) (Fenster der Nacht, Mondregel) auf.

## Kontext

AST-006 verlangt Messier-, NGC-/IC- und erweiterbare Objektkataloge mit scheinbarer Grösse, Bildfeld,
Sichtbarkeitsfenster, Mondabstand, Himmelsqualität, Objektbahn und FOV-Vorschau. Abnahme: «UC-03 liefert
Objektposition und Bildausschnitt aus gespeichertem Kameraprofil». UC-03 «Deep-Sky-Objekt planen» erwartet
Objektbahn, Höhe, Mondabstand, FOV und geeignete Zeitfenster.

Entscheide des Auftraggebers:

- 2026-12-15: Datenquelle **OpenNGC** (CC BY-SA 4.0).
- 2026-12-17: Download freigegeben (Release v20260501: `NGC.csv` 3,9 MB, `addendum.csv` 17 KB, `NGC_guide.txt`);
  Katalog **mitliefern**; **alle** echten Objekte, Umriss als **Ellipse**; Mindesthöhe im Fenster **30°**
  (einstellbar).

Geprüft am 2026-12-17 an der Quelle: aktuelles Release v20260501 (2026-05-01); README «released under
CC-BY-SA-4.0 license»; `.reuse/dep5` weist alle Dateien CC-BY-SA-4.0 zu.

## Entscheidung

1. **Auszug statt Rohdatei** (`crates/sky/data/openngc/openngc-extract.csv`, 974 KB, eingebettet): 17 Spalten im
   Originalformat (Name, Type, RA, Dec, Const, MajAx, MinAx, PosAng, B-Mag, V-Mag, SurfBr, Pm-RA, Pm-Dec, M, NGC, IC,
   Common names), Zeilen vom Typ `NonEx` (10) entfernt, Werte unverändert. Kopf mit Quelle, Lizenz und Änderungen
   (Share-Alike: Auszug unter CC BY-SA 4.0). Erzeugt mit `cargo run -p pp-sky --example openngc_extract`; das
   Beispiel prüft, dass Auszug und Original denselben Katalog ergeben.
2. **Leser `pp-sky::deepsky`** nach Spaltennamen (liest Auszug und Original gleich, also erweiterbar um weitere
   Dateien im OpenNGC-Format): 13 371 Objekte; 652 `Dup`-Einträge werden Zweitnamen des Hauptobjekts (Spalten
   NGC/IC, sonst M; z. B. M 102 → M 101), Querverweise NGC/IC ebenso. Örter J2000, Eigenbewegung (sofern
   angegeben) ab J2000. Helligkeit V, sonst B. Deutsche Namen für 42 bekannte Objekte (eigene Liste).
3. **Suche** (in `pp_sky::search`, Kennung `DSO <OpenNGC-Name>`): Bezeichnungen `M 31`, `m31`, `Messier 31`,
   `NGC 224`, `ngc0224`, `IC 434`, `Mel 22`, `B 33` (genau, dann Varianten wie `NGC 5866B`); Namen deutsch oder
   englisch als Teilwort (`Andromeda`, `Plejaden`, `Pferdekopf`) nach Sternen und Sternbildern. Eine reine Zahl
   bleibt eine HIP-Nummer.
4. **Sucher** (`compose_sky`):
   - Ebene «Deep-Sky» (Vorgabe an) mit eigener Grenzhelligkeit (Vorgabe 10 mag, −2…16): Objekte bis zu dieser
     Helligkeit, ohne Helligkeit nur Messier-Objekte und benannte; Sterne/Doppelsterne/Novae des NGC entfallen.
     Höchstens 1500 im Bild. Umriss als Ellipse (48 Punkte) aus grosser/kleiner Achse und Positionswinkel (von Nord
     über Ost; ohne kleine Achse Kreis, ohne Winkel 0°), Punkt für Punkt wie die Sterne projiziert (Aberration,
     Erdrotation, Refraktion). Unter 6 px zeichnet die Oberfläche ein Zeichen je Typ (Galaxie, Nebel, Haufen).
   - Ziel: Ort wie bei Sternen; zusätzlich Typ, Grösse, Umriss und **Bildausschnitt** (`Framing`): Der Umriss wird
     mit auf das Objekt ausgerichtetem Sucher und dem Aufnahmefenster des Kameraprofils projiziert; daraus Anteil an
     Bildbreite und -höhe, «passt», Lage der grossen Achse im Bild und die Brennweite, bei der die grosse Achse die
     halbe Bildhöhe füllt (h / (4 · tan(a/2))).
   - **Objektbahn** jedes Ziels: ± 6 h in 10-Minuten-Schritten, Stundenmarken mit Ortszeit.
5. **Sichtbarkeitsfenster** (`pp-skyquality::object`, Befehl `sky_object_window`): Nacht von 12 bis 12 Uhr lokal in
   5-Minuten-Schritten: astronomische Nacht, Objekt über der Mindesthöhe bei Nacht, dasselbe ohne störenden Mond
   (gleiche Regel wie ADR-0020: Mond unter dem Horizont oder ≤ 10 % beleuchtet), Kulmination, höchster Stand bei
   Nacht, Mondabstand zum Zeitpunkt und kleinster Mondabstand im Fenster, Höhenkurve. Funktioniert für jedes Ziel
   der Himmelssuche (auch Sterne).
6. **Tauri**: `scene` liefert `sky.deepSky` und am Ziel `deepSky`/`path`; Quelle `openngc` im Ergebnis;
   `sky_object_window` neu. Keine Vertragsänderung: Sucher-Einstellungen bleiben lokal (`localStorage`, neue Felder
   `deepSky`, `deepSkyMagnitude` mit Vorgaben), das gewählte Objekt gilt nur in der Sitzung (wie ADR-0019);
   der Bildausschnitt rechnet mit dem im Projekt gespeicherten Kameraprofil.
7. **Oberfläche**: Schalter «Deep-Sky» und Grenzhelligkeit unter dem Sucher; Treffer mit Typ und Grösse; beim Ziel
   Typ, Grösse, Positionswinkel, Helligkeit, Zweitnamen, Bildausschnitt; Panel «Sichtbarkeitsfenster» mit
   Höhenkurve (Nacht hinterlegt, Mindesthöhe gestrichelt, Mondstörung orange; Klick stellt die Zeit) und
   anklickbaren Zeiten. Mindesthöhe lokal gespeichert.

## Nachweise

- Objektbahn gegen SOFA `atco13` (4 Objekte, 24 h, ohne Refraktion): < 1″. Ziel M 31 im Sucher gegen `atco13`: < 1″.
- Umriss: Abstand der Achsenenden im Bild = 2 · f · tan(a/2) (< 0,5 %); Positionswinkel gegen die Nordrichtung im
  Bild (aus einem um 0,1° nördlicheren Punkt) 35° ± 0,5°; Bildanteile gegen die geschlossene Formel der gedrehten
  Ellipse (< 2 %).
- Katalog: alle 110 Messier-Objekte, Örter bekannter Objekte gegen SIMBAD (< 1,5′), Duplikate vollständig zugeordnet.

## Konsequenzen

- OpenNGC-Grössen sind Katalogwerte (je nach Objekt Isophote oder visuelle Ausdehnung); die Ellipse ist ein Schema,
  keine Gestalt (z. B. Cirrusnebel, Nordamerikanebel). Die OpenNGC-Umrisse (`outlines/`) wären ein späterer Ausbau.
- Für Galaxien liegt oft nur die B-Helligkeit vor; sie ist rund 0,5–1 mag schwächer als V, die Ebene zeigt solche
  Galaxien also eher zurückhaltend.
- Share-Alike betrifft nur den Auszug; Änderungen daran sind wieder unter CC BY-SA 4.0 weiterzugeben.
- Erweiterbarkeit: Weitere Kataloge im OpenNGC-Format liest derselbe Leser; ein Import in der Oberfläche ist nicht
  umgesetzt.
- Fenstergrenzen ±5 min; Kulmination auf 5 min, nahe dem Zenit ändert der Azimut dabei um Grade.

**Nachtrag 22.12.2026 (P9):** Für 182 Objekte liefert die Anwendung zusätzlich echte Umrisse aus OpenNGC (`outlines_stellarium.dat`, CC BY-SA 4.0); der Sucher zeichnet sie anstelle der Ellipse. Die Ellipse bleibt Rückfall und Grundlage des Bildausschnitts. Einzelheiten: `docs/p9-nebelumrisse-bericht.md`.
