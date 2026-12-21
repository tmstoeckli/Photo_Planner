# Übergabe – PhotoPlanner Pro

Stand: 2026-12-18 · Branch `main`

## Wo das Projekt steht
- **P0 (technische Grundlagen): abgeschlossen.** Rust-Kern (`crates/core`) mit Einheiten,
  Zeitbasis (UTC, Sommerzeit, TAI/TT/TDB), Koordinaten (WGS84, ECEF/ENU, LV95) und Provenienz;
  versionierte Datenverträge (`packages/contracts`, Zod → JSON Schema); Prüfskripte; ADR- und Lizenzregister.
- **Gate B Astronomie (Konzept ADR-02): abgeschlossen.** ADR-0007 wählt `sofars` (IAU SOFA).
  `crates/astro` berechnet Sonne/Mond topozentrisch. T-03 gegen JPL Horizons DE441
  (103 Fälle): Mond max. 4,2″, Sonne max. 0,05″.
- **P1 gestartet (Auftrag 2026-12-14), Etappe 1 umgesetzt:** Bildwinkel (`crates/photo`), Sichtlinie
  (`crates/geo`), SQLite-Projektspeicher (`crates/storage`), Tauri-2-Spike (`apps/desktop`).
  Entscheide: ADR-0008 (Tauri 2), ADR-0009 (2D-Sucher), ADR-0010 (OSM + Copernicus DEM), ADR-0011 (SQLite).
  Bericht: [docs/p1-etappe1-bericht.md](docs/p1-etappe1-bericht.md).
- **P1 Etappe 2 umgesetzt (Freigabe 2026-12-14):** Europakarte (MapLibre/OpenFreeMap, nur nach Zustimmung),
  Copernicus-DEM-Import (GeoTIFF, EGM2008), Geländehorizont, Refraktionsnäherung, Sucher-Szene
  (`crates/viewfinder`), Oberfläche mit Sucher, Sichtlinienprofil und Projekten.
  Bericht: [docs/p1-etappe2-bericht.md](docs/p1-etappe2-bericht.md). **Manueller Abnahmedurchgang ausstehend.**
- **P1 Etappe 3 umgesetzt (Auftrag «P1 abschliessen», 2026-12-14):** Geodäten-Messung mit Referenz T-04
  (GeographicLib), Sucher-Landmarken T-05 und Copernicus-Gipfeltest, mehrere Standorte/Ziele mit Vergleich,
  Ansichtszustand im Projekt (Vertrag additiv, K-12), schaltbare Ebenen mit Legende, DEM-Quelle/Rasterweite,
  Datengrenze. Bericht: [docs/p1-etappe3-bericht.md](docs/p1-etappe3-bericht.md). Handtest bestanden, Commit `b25bf7c`;
  AST-001 (Auf-/Untergang, Scheibenkontakte) offen.
- **P1 Etappe 4 umgesetzt (AST-001, 2026-12-14):** Auf-/Untergang, Kulmination, Scheibenkontakte am
  Geländehorizont, Mondphase/Beleuchtung, Perigäum/Apogäum, Bahnen im Sucher; Referenz T-06 gegen JPL Horizons.
  Bericht: [docs/p1-etappe4-bericht.md](docs/p1-etappe4-bericht.md). Commit vom Auftraggeber freigegeben (2026-12-14); Ergebnis des Handtests nicht gemeldet.
- **P1 Etappe 5 umgesetzt (AST-002, 2026-12-14):** Dämmerung (bürgerlich/nautisch/astronomisch), blaue und goldene
  Stunde, eigene Sonnenhöhen, Höchststand, interaktive Zeitleiste (1 s bis 1 Jahr, Vor-/Rücklauf); Referenz T-06b gegen
  JPL Horizons, Abnahmetest Zeitleiste = Sucher. Bericht: [docs/p1-etappe5-bericht.md](docs/p1-etappe5-bericht.md).
  Handtest vom Auftraggeber bestanden (2026-12-15), Commit freigegeben.
- **P1 abgeschlossen und abgenommen (2026-12-15):** Abnahmematrix aller P1-Anforderungen, Ergebnisdetails (FR-003),
  Toleranzmatrix mit Referenzhardware. Bericht: [docs/p1-abschlussbericht.md](docs/p1-abschlussbericht.md).
  Auftraggeber: Handtest Mond hinter Eiger i. O., Abweichungen → P2-Backlog, K-13 belassen.
  Lizenzen OSM/OpenFreeMap/Copernicus/GeographicLib bestätigt (Gate D), Toleranzmatrix freigegeben (ADR-05).
- **P2 begonnen (Auftrag 2026-12-15).** Übersicht, Backlog, Etappenplan und Entscheide: [docs/p2-uebersicht.md](docs/p2-uebersicht.md)
  (Geoid-Download, Geocoding und weitere Kartenanbieter: «später entscheiden»).
- **P2 Etappe 1 umgesetzt (Gelände und Refraktion):** TER-003 360°-Horizontmaske mit Referenzgipfel- und Kontakttests,
  TER-005 wählbares Refraktionsmodell (geometrisch/Standard/eigene Werte) mit Unsicherheitsband ([ADR-0013](docs/adr/0013-refraktionsmodell.md),
  Bandbreite freigegeben), eigene Sonnenhöhen und Refraktion im Projekt (`Scenario`, additiv).
  Bericht: [docs/p2-etappe1-bericht.md](docs/p2-etappe1-bericht.md). Handtest bestanden (2026-12-15), committet.
- **P2 Etappe 2 umgesetzt (Kamera- und Objektivprofile, CAM-001):** Profile für Kamera/Objektiv/Konverter, lokale Bibliothek
  (Datenbank v2), Kopie im Projekt, Import/Export (JSON), Fokus-Breathing und Bildformat im Bildwinkel, 10 mitgelieferte
  Profile (Sony-Werte ungeprüft, Register `open`) – [ADR-0014](docs/adr/0014-kamera-objektivprofile.md),
  Bericht: [docs/p2-etappe2-bericht.md](docs/p2-etappe2-bericht.md). Handtest bestanden (2026-12-15), committet. Offen: Sony-Werte prüfen/freigeben.
- **P2 Etappe 3 umgesetzt (Rückwärtssuche UC-01, SRCH-001/002/003):** neuer Crate `pp-search` (Termin- und Standortsuche,
  grob-zu-fein, Ausweis aller Verwerfungen, transparenter Score), Vertrag `SearchQuery` v1 (`SearchJob.query`),
  Tauri-Befehle `search`/`search_progress`/`search_cancel`, Panel «Rückwärtssuche» mit Suchgebiet auf der Karte.
  Bericht: [docs/p2-etappe3-bericht.md](docs/p2-etappe3-bericht.md), Methode [ADR-0015](docs/adr/0015-rueckwaertssuche.md)
  (akzeptiert). Handtest bestanden (2026-12-15), committet und gepusht. Sony-Werte werden später mit weiteren Daten
  geprüft.
- **P2 Etappe 4 umgesetzt (Offline-Pakete und Karten, OFF-001/002, Backlog GEO-001/TER-001):** neuer Crate `pp-offline`
  (Paketspeicher mit atomarer Übernahme, Protomaps-Auszug per Range-Anfragen, Copernicus-Download über AWS, Schummerung
  und Höhenlinien aus dem DEM), Protokoll `pptiles`, Panel «Offline-Pakete», Grundkarte online/offline,
  `DataPackage` additiv erweitert. Testpakete in `data/offline-test/` (git-ignoriert, neu laden mit
  `cargo run -p pp-offline --example offline_testdata -- run`). Bericht: [docs/p2-etappe4-bericht.md](docs/p2-etappe4-bericht.md),
  [ADR-0016](docs/adr/0016-offline-pakete.md) (akzeptiert). Handtest bestanden (2026-12-15), committet und gepusht.
  Lizenzentscheid `protomaps-basemap`/`protomaps-fonts`: am 2026-12-17 bestätigt (Register **cleared**, nicht ausgeliefert). **Nächste Etappe nur auf Auftrag**
  (Vorschlag: Etappe 5 Oberfläche, braucht Geocoding-Entscheid).
- **P2 Etappe 5 umgesetzt (Ortssuche offline, Nachtmodus, Layouts; GEO-002, UX-001/002):** neuer Crate `pp-places`
  (Namensindex aus den Grundkarten-Paketen, Koordinatenparser WGS84/Grad-Minuten-Sekunden/LV95/LV03), Befehl
  `place_search`, Suchfeld unter «Standorte und Ziele»; Ansicht System/Hell/Dunkel/Rotlicht (SVG-Farbfilter am
  Wurzelelement), eigener Bestätigungsdialog statt `window.confirm`, einklappbare Seitenleiste und Abschnitte
  (`localStorage`), einspaltig unter 760 px. Bericht: [docs/p2-etappe5-bericht.md](docs/p2-etappe5-bericht.md),
  [ADR-0017](docs/adr/0017-ortssuche-offline-und-ansicht.md) (akzeptiert). Handtest bestanden (2026-12-15), committet und gepusht. GPS später.
- **P3 begonnen (Auftrag 2026-12-15).** Übersicht, Etappenplan und Entscheide: [docs/p3-uebersicht.md](docs/p3-uebersicht.md),
  Lizenzgrundlage [docs/p3-lizenzvergleich.md](docs/p3-lizenzvergleich.md) (App nicht kommerziell).
- **P3 Etappe 1 umgesetzt (Fotorechner und Zubehör, CAL-001…005, CAM-002):** neuer Crate `pp-calc` (Schärfentiefe,
  Hyperfokaldistanz, Fokus-Stacking; EV/ND/Bulb/HDR; NPF vollständig + 500er-Regel, Sternspuren, Sequenzen, Startracker,
  Bildfeldrotation; Panorama, Zeitraffer, Speicher), Befehl `photo_calc` für alle Kombinationen in einem Aufruf,
  Vertrag `PhotoCalcSettings` v1 (`Project.photoCalc`), Zubehör und Aufnahmeprofile als neue Profilarten
  (`CameraRig.accessoryIds`/`shootingProfileId`), Kombinationen und Vergleich im Kamera-Panel, Panel «Fotorechner».
  Bericht: [docs/p3-etappe1-bericht.md](docs/p3-etappe1-bericht.md), [ADR-0018](docs/adr/0018-fotorechner.md) (akzeptiert).
  Nachbesserung nach dem ersten Handtest: Zubehör-Liste lesbar, NPF ohne Pixelzahl mit angenommenen 24 MP.
  Handtest bestanden (2026-12-16), committet und gepusht (mit `docs/p3-uebersicht.md` und `docs/p3-lizenzvergleich.md`).
  ADR-0018 freigegeben (2026-12-16).
- **P3 Etappe 2 umgesetzt (Sterne und Sternbilder im Sucher, AST-005):** neuer Crate `pp-sky` (Hipparcos-Leser und
  Paketformat `stars.bin`, eingebettete Sternbilder aus d3-celestial und IAU-Sternnamen, Suche nach HIP/Name/Bayer/Sternbild),
  scheinbare Sternörter in `pp-astro::stars` (gegen SOFA `atco13` < 0,1″), `compose_sky` im Sucher, Sternpaket
  `stars.hipparcos` über den Download-Manager oder Import, Befehle `sky_search`/`sky_import`, `scene` mit `sky`.
  Vertrag `DataPackage.crs` erlaubt `ICRS`. Bericht: [docs/p3-etappe2-bericht.md](docs/p3-etappe2-bericht.md),
  [ADR-0019](docs/adr/0019-sternhimmel.md) (akzeptiert). Handtest bestanden (2026-12-16), committet und gepusht.
  ADR-0019 freigegeben (2026-12-16).
- **P3 Etappe 3 umgesetzt (Milchstrasse und Himmelsqualität, AST-004, AST-008):** galaktische Koordinaten in
  `pp-astro::galactic` (SOFA g2icrs, Sgr A*), schematische Milchstrasse im Sucher (Band ±10°, Äquator, Zentrum),
  neuer Crate `pp-skyquality` (Dunkelheit, Mond, Lichtverschmutzung → mag/″² → Bortle-Schätzung, galaktisches Zentrum,
  Fenster der Nacht), Ausschnitt-Leser `pp-geo::read_geotiff_window`, Paket `falchi.lightpollution.*` per Import aus der
  Atlasdatei des Benutzers, Befehle `sky_quality`/`lightpollution_import`, Panel «Himmelsqualität und Milchstrasse».
  Bericht: [docs/p3-etappe3-bericht.md](docs/p3-etappe3-bericht.md), [ADR-0020](docs/adr/0020-milchstrasse-himmelsqualitaet.md)
  (akzeptiert, Freigabe 2026-12-17). Falchi-Atlas: Anfrage bei der GFZ durch den Auftraggeber, Prüfung mit echten Daten folgt. Handtest bestanden (2026-12-17, Schritt 10 mit Atlas offen), committet und gepusht.
- **P3 Etappe 4 umgesetzt (Deep-Sky, AST-006/UC-03):** OpenNGC v20260501 (CC BY-SA 4.0) als mitgelieferter Auszug
  (`crates/sky/data/openngc/openngc-extract.csv`, 13 371 Objekte, erzeugt mit `cargo run -p pp-sky --example openngc_extract`
  aus `data/openngc/`), Leser und Suche in `pp-sky::deepsky` (M/NGC/IC, Duplikate als Zweitnamen, deutsche Namen),
  Deep-Sky-Ebene mit Ellipsen, Bildausschnitt aus dem Kameraprofil und Objektbahn in `compose_sky`, Sichtbarkeitsfenster
  `pp-skyquality::object` und Befehl `sky_object_window`, Panel «Sichtbarkeitsfenster» mit Höhenkurve. Mindesthöhe 30°.
  Bericht: [docs/p3-etappe4-bericht.md](docs/p3-etappe4-bericht.md), [ADR-0021](docs/adr/0021-deep-sky.md) (akzeptiert,
  Freigabe 2026-12-17). Handtest bestanden (2026-12-17), committet und gepusht.
- **P3 Etappe 5 umgesetzt (Gebäude und Bewuchs, TER-004):** `pp-geo::obstacles` (Hinderniskante je Azimut und
  Sichtlinienprüfung je Ebene, Abdeckung, Aussage nie «garantiert frei»), Gebäude aus der Grundkarte
  (`pp-places::buildings`, Zoom 14, Höhe sonst 10 m «geschätzt», 2 km), Bewuchs als Paket `eth.canopy.*`
  (`pp-offline::canopy`, Gebietsauszug ≤ 0,5° per Range-Anfragen aus den ETH-Kacheln, Bewuchs ab 10 m, 1 km),
  Silhouetten im Sucher (`pp-viewfinder::obstacles`) und im 360°-Horizont, Befehl `obstacle_horizon`, Schalter unter
  dem Sucher, Option im Download-Manager. Testausschnitt `data/canopy/canopy-interlaken.bin` (aus
  `cargo run -p pp-offline --example canopy_extract`). Bericht: [docs/p3-etappe5-bericht.md](docs/p3-etappe5-bericht.md),
  [ADR-0022](docs/adr/0022-gebaeude-vegetation.md) (akzeptiert, Freigabe 2026-12-17). Lizenzen ETH CC BY 4.0 und Protomaps bestätigt.
  Handtest bestanden (2026-12-17), committet und gepusht.
- **P3 Etappe 6 umgesetzt (Projektorganisation und Fotoeinsätze, PRJ-001, CAM-003):** Projektfelder Ordnerpfad,
  Kategorie, Favorit (Vertrag v1, optional); Projektliste als Ordnerbaum mit Suche und «nur ★»; Varianten wechseln,
  kopieren, umbenennen, löschen, vergleichen; Einsätze (`sessions`) mit Status, Zeitfenster, Varianten, Checkliste,
  Zeitablauf, Notizen und Fotos; Checklisten-Vorlagen (SQLite-Migration 3, Vertrag `ChecklistTemplate`).
  EXIF-Leser `pp-photo::exif` (kamadak-exif, BSD-2-Clause; nur Werte und Pfad; Aufnahmezeit Versatz > GPS > Zeitzone >
  von Hand). Befehle `photo_read` und Vorlagen. Testfotos: `cargo run -p pp-photo --example testfotos`. Bericht:
  [docs/p3-etappe6-bericht.md](docs/p3-etappe6-bericht.md), [ADR-0023](docs/adr/0023-projektorganisation-einsaetze.md)
  (akzeptiert, Freigabe 2026-12-17). Handtest bestanden (2026-12-17), committet und gepusht.
- **P3-Nachtrag geplant (2026-12-17):** VIS-002, VIS-004, VIS-007, Rest CAM-003 und Abnahme UC-02 als Etappen 7–10,
  siehe [docs/p3-uebersicht.md](docs/p3-uebersicht.md) Abschnitt 5. P3 ist erst danach abgeschlossen.
- **P3 Etappe 7 umgesetzt (Sternspuren und Finsternisse, VIS-004):** `pp-astro::eclipses` (Sonnenfinsternisse am
  Standort, Mondfinsternisse mit Erdschatten nach Danjon, Suche bis 30 Jahre, Sichtbarkeit), Sternspuren im Sucher
  (`SkyOptions.trailMinutes`, Dauer auch aus dem Astro-Rechner), Erdschatten und dunkle Mondscheibe im Sucher, Panel
  «Finsternisse», Befehl `eclipses`. Abnahmetest «Darstellung ändert keine Koordinaten». Bericht:
  [docs/p3-etappe7-bericht.md](docs/p3-etappe7-bericht.md), [ADR-0024](docs/adr/0024-finsternisse-sternspuren.md)
  (akzeptiert, Freigabe 2026-12-17). Handtest bestanden (2026-12-17), committet und gepusht.
- **P3 Etappe 8 umgesetzt (Komposition und Export, VIS-007):** Hilfslinien (Drittel, Goldener Schnitt, Diagonalen,
  Mitte, Waage = `Scene.levelLine`), Ziel auf Bildpunkt legen (`pp_photo::aim_for_image_point`, Befehl
  `aim_image_point`), Vorlagen (lokal), Hoch-/Querformat, Export PNG/JPEG aus dem Sucher-SVG mit Infozeile und XMP
  (`pp_photo::export`, Befehl `export_image`). Bericht: [docs/p3-etappe8-bericht.md](docs/p3-etappe8-bericht.md),
  [ADR-0025](docs/adr/0025-komposition-export.md) (akzeptiert, Freigabe 2026-12-17). Feld «Drehung (Roll)» unter dem Sucher.
  Handtest bestanden (2026-12-17), committet und gepusht.
- **P3 Etappe 9 umgesetzt (Optische Profile und Foto-Kalibrierung, VIS-002, CAM-003):** radiale Verzeichnung
  (`pp_photo::distortion`, `CameraRig.distortion` als Kopie aus dem Objektivprofil, interpoliert gekennzeichnet) in
  `project`/`unproject` – alle Sucherebenen, Bildwinkel und Rechner nutzen sie; Schalter «Objektivprofil
  (Verzeichnung) anwenden»; `Scene.levelHorizon`. Korrekturprofile (`CorrectionProfile` v1, Datenbankversion 4,
  Befehle `list/save/delete_correction_profile`), `Session.correction`; Objektivkonflikt EXIF ↔ Profil; «Variante aus
  Foto». Bericht: [docs/p3-etappe9-bericht.md](docs/p3-etappe9-bericht.md),
  [ADR-0026](docs/adr/0026-optische-profile-foto-kalibrierung.md) (akzeptiert, Freigabe 2026-12-17). Handtest bestanden (2026-12-17), committet und gepusht.
- **P3 Etappe 10 umgesetzt (UC-02 Milchstrassenbogen, AST-004, CAL-003, CAL-004):** Bogenlage im Kern
  (`pp_skyquality::arch`: Äquator, Band ±10°, Scheitel, Neigung, Fusspunkte am Horizont und an der Geländekante,
  Zentrum, Verlauf, Vorschlag für den Ausschnitt; Befehl `milky_way`), Panorama-Raster am Himmel
  (`pp_calc::sky_grid`: Spalten je Zeile, Umrisse, Aufnahmedauer; Befehl `sky_grid`); im 360°-Horizont Schalter
  «Milchstrasse» und «Panorama-Raster» mit Spalten Bogen, Raster, Dunkelheit und Kamera. Abnahmetest
  `crates/skyquality/tests/uc02_milky_way.rs` gegen `tests/reference/tools/make_milkyway_uc02.py`. Bericht:
  [docs/p3-etappe10-bericht.md](docs/p3-etappe10-bericht.md), [ADR-0027](docs/adr/0027-milchstrassenbogen-panorama-raster.md)
  (akzeptiert, Freigabe 2026-12-17). Gerade Rahmen im Horizont nach dem ersten Handtest. Handtest bestanden
  (2026-12-17), committet und gepusht. Damit sind UC-02 und UC-03 abgenommen.
- **P3 abgeschlossen und abgenommen (2026-12-17):** Abnahmematrix aller 16 P3-Anforderungen, Abweichungen als
  P4-Backlog, HTTPS-Lizenzen bestätigt. Bericht: [docs/p3-abschlussbericht.md](docs/p3-abschlussbericht.md).
  P4 erst nach ausdrücklichem Auftrag.
- **Gestaltungs-Etappe G1 umgesetzt (vor P4):** Navigationsleiste mit Arbeitsbereichen (Planen, Himmel,
  Rückwärtssuche, Rechner, Projekt, Offline-Pakete), Karte oben, Sucher und Sichtlinie darunter, beide Höhen mit
  Trennlinien verschiebbar; Sucher und Sichtlinie mit der Maus vergrösser- und verschiebbar (nur Darstellung),
  Vollbild; Standorte und Ziele auf der Karte ziehen.
  Bericht: [docs/g1-gestaltung-bericht.md](docs/g1-gestaltung-bericht.md). Handtest bestanden, committet (2026-12-18).
- **Gestaltungs-Etappe G2 umgesetzt (auf G1):** Bereich «Einstellungen» (Farbschema, Geräteprofile, Höhenmodell/
  GeoTIFF, Refraktion, Offline-Pakete; ersetzt «Offline-Pakete»), Breite der Seitenleiste ziehbar, Sucher: Ziehen =
  Schwenk/Neigung, Shift = Roll, rechte Maustaste/Leertaste = Ausschnitt; Beschnittrahmen mit Brennweite und Pixeln,
  Export «nur Beschnitt»; Zeitleiste und Horizont zoombar. Freie Fensteranordnung folgt als G3.
  Bericht: [docs/g2-gestaltung-bericht.md](docs/g2-gestaltung-bericht.md). Handtest bestanden, committet (2026-12-18).
- **Gestaltungs-Etappe G3 umgesetzt:** Sucher, Sichtlinie, Horizont 360° und Zeitleiste als eigene Fenster
  (Knopf oder Kopfzeile über den Rand ziehen), voll bedienbar, gerechnet nur im Hauptfenster; Lage gespeichert und
  beim Start wiederhergestellt. [ADR-0028](docs/adr/0028-geloeste-fenster.md) (freigegeben 2026-12-18).
  Bericht: [docs/g3-gestaltung-bericht.md](docs/g3-gestaltung-bericht.md). Handtest bestanden, committet (2026-12-18).
- **P4 vorbereitet:** [docs/p4-uebersicht.md](docs/p4-uebersicht.md) mit Anforderungen, Entscheiden vom 2026-12-18
  (ohne neue Daten zuerst; private, nicht-kommerzielle Nutzung; Ordner-Sync) und Etappenplan (8 Etappen).
  Etappe 1 (Planeten, AST-003) beginnt nach der Abnahme von G3.
- **P4 Etappe 1 abgenommen (Planeten und Konstellationen, AST-003, 2026-12-18):** `pp_astro::planets` (SOFA plan94 in
  der Kette von Sonne und Mond, Helligkeit nach Mallama & Hilton 2018), `pp_astro::planet_events` (Oppositionen,
  Konjunktionen nach Länge mit engstem Abstand am Standort, Elongationen, Bedeckungen durch den Mond, Merkur-/Venus-
  transite, frei definierter Winkelabstand; dokumentierte Suchauflösung und Unsicherheit je Ereignis), Planeten im
  Sucher und im Horizont 360°, Abschnitte «Planeten» und «Planetenereignisse» im Bereich «Himmel». Referenzen P4-01
  bis P4-04 (JPL Horizons, NASA-Transite). Bericht: [docs/p4-etappe1-bericht.md](docs/p4-etappe1-bericht.md),
  [ADR-0029](docs/adr/0029-planeten-ereignisse.md) (akzeptiert, Freigabe 2026-12-18). **Abgenommen 2026-12-18** (Handtest bestanden).
- **P4 Etappe 2 abgenommen (Import und Export, PRJ-002, 2026-12-18):**
  Baustein `pp-exchange` (Projekt-JSON mit Hülle und SHA-256, GPX 1.1, KML 2.2, CSV mit UTC/Ortszeit und WGS84/LV95,
  ICS in UTC, eigener PDF-Schreiber), Abschnitt «Import und Export» im Bereich «Projekt», CSV/ICS-Knöpfe bei
  Planetenereignissen, Finsternissen und Suchtreffern, «Bericht (PDF) …» beim Sucher. Referenz P4-05 (offizielle
  XSD-Schemas, unabhängiger Python-Prüfer). Bericht: [docs/p4-etappe2-bericht.md](docs/p4-etappe2-bericht.md),
  [ADR-0030](docs/adr/0030-import-export.md) (akzeptiert, Freigabe 2026-12-18). **Abgenommen 2026-12-18**
  (Handtest 1–10 bestanden). Register `xml-schemas-gpx-kml` offen (Lizenzangaben).
- **P4 Etappe 3 abgenommen (Suche im Hintergrund, SRCH-004, 2026-12-18; Handtest 1–9 bestanden, ADR-0031 freigegeben):**
  Suchaufträge in eigener Tabelle (Migration 5), Warteschlange, Monatsabschnitte mit Transaktion je Monat,
  Zusammenführung wie die Suche am Stück (`pp_search::jobs`), Anhalten/Fortsetzen/Abbrechen, «unterbrochen» nach
  Neustart, Zeiträume bis 10 Jahre; Erinnerungen in der App und als ICS mit Alarm. Bericht:
  [docs/p4-etappe3-bericht.md](docs/p4-etappe3-bericht.md), [ADR-0031](docs/adr/0031-suchauftraege-hintergrund.md)
  (akzeptiert).
- **P4 Etappe 4 abgenommen (Datenlebenszyklus und Schlüsselablage, OFF-003, EXT-001, 2026-12-18; Handtest 1–9
  bestanden, ADR-0032 freigegeben):** Datenübersicht mit Alter/Gültigkeit/Ersatz (`pp_offline::lifecycle`), Protokoll
  `packages/log.jsonl`, Schaltsekunden eingebaut Bulletin C 72 und zur Laufzeit aktualisierbar (`leapseconds`), jeder
  Abruf über `providers::admit` (Freigabe, Tageskontingent, Ersatz, `packages/providers.json`), Schlüssel in der
  Windows-Anmeldeinformationsverwaltung (neuer Crate `pp-keystore`, einziger Ort mit `unsafe`). Bericht:
  [docs/p4-etappe4-bericht.md](docs/p4-etappe4-bericht.md), [ADR-0032](docs/adr/0032-datenlebenszyklus-dienste-schluessel.md)
  (akzeptiert).
- **P4 Etappe 5 abgenommen (Satelliten, Kometen, Meteorströme, Mondkonstellationen, AST-007, 2026-12-18; Handtest
  1–11 bestanden, ADR-0033 freigegeben):** SGP4 über die Bibliothek `sgp4` 2.4 (`pp_astro::satellites`: Überflüge, Sichtbarkeit im Sonnenlicht,
  Transite vor Sonne/Mond mit Mittellinie), Kometen als Zweikörperbahn (`comets`), Meteorströme nach der IMO-Liste 2027
  (`meteors`), Super-/Minimond, Blue Moon, Sichel und Sternbedeckungen (`moon_specials`); Pakete `celestrak.tle` (veraltet
  ab 3, abgelaufen ab 14 Tagen) und `mpc.comets` (`pp_offline::orbits`), neue Dienste `celestrak-gp` (12/Tag) und
  `mpc-comet-elements`; Sucher-Ebene `pp_viewfinder::skyobjects`. Referenzen: JPL Horizons `P4-07_sky_horizons.json`.
  Bericht: [docs/p4-etappe5-bericht.md](docs/p4-etappe5-bericht.md),
  [ADR-0033](docs/adr/0033-satelliten-kometen-meteore-mond.md) (akzeptiert).
- **P4 Etappe 6 abgenommen (Wetter, MET-001, MET-004, 2026-12-18; Handtest 1–9 bestanden, ADR-0034 freigegeben):** Open-Meteo mit ICON-CH1/CH2, ECMWF IFS und
  GFS (neuer Crate `pp-weather`: Modellvergleich, Horizont, Einordnung «keine konkrete Wettervorhersage» ausserhalb, Nebelobergrenze als
  Spanne aus Druckflächen, nur ECMWF/GFS); Prognose als Paket `open-meteo.forecast.<ort>` (`pp_offline::weather`, veraltet ab 12 h, abgelaufen
  nach 48 h nach dem Modelllauf), Dienst `open-meteo` (Standort auf 0,01° gerundet, 5 Abrufe je Aktualisierung, Kontingent 60/Tag), Abschnitt
  «Wetter» in der App. Referenz: echte Antwort vom 2026-12-18 in `tests/reference/golden/P4-08_weather/`. Bericht:
  [docs/p4-etappe6-bericht.md](docs/p4-etappe6-bericht.md), [ADR-0034](docs/adr/0034-wetter-modellvergleich-horizont.md) (akzeptiert).
- **P4 Etappe 7 abgenommen (Astrowetter und fotografische Chancen, MET-002, MET-003, 2026-12-18; Handtest 1–8 bestanden, ADR-0035 freigegeben):** Seeing bleibt
  ausdrücklich «keine Angabe»; getrennte Hinweise je Nachtstunde (Wolken, Wind, Höhenwind 250 hPa, Transparenz, Mond); fünf Chancen (Nebelmeer, Alpenglühen,
  Wolkenlücken, Gegenlicht, dramatische Wolken) als Stufe mit Begründung je Modell und Modellübereinstimmung, für Sonnenaufgang, Sonnenuntergang und die Zeit
  der App (`pp_weather::outlook`, `pp_weather::day`, Befehl `weather_outlook`, `OutlookSection.tsx`). Abfrage neu mit `wind_speed_250hPa`; Referenz
  `tests/reference/golden/P4-09_astroweather/`. Lizenz Open-Meteo im Register bestätigt («cleared»). Bericht:
  [docs/p4-etappe7-bericht.md](docs/p4-etappe7-bericht.md), [ADR-0035](docs/adr/0035-astrowetter-chancen.md) (akzeptiert).
- **P4 Etappe 8 abgenommen (Synchronisation und Sicherung, PRJ-003, 2026-12-18; Handtest 1–9 bestanden, ADR-0036 freigegeben):** Datenbankversion 6 (`project_versions`,
  `trash`, `sync_base`, `sync_conflicts`, `settings`); Versionen je Projekt (20), Papierkorb (30 Tage), tägliche Sicherung (7 Tage) mit Wiederherstellung,
  Ordner-Sync mit einer Datei je Projekt, Löschmarken und Dreiwegevergleich über Hashes (`pp_storage::{safety, sync}`, Befehle in `backup.rs`, Oberfläche
  `SafetyPanel.tsx` unter Einstellungen). Konflikt: nichts wird überschrieben, Entscheid meine/Ordner/beide. Nur Projekte werden abgeglichen (Profile über Sicherungen
  geschützt). Bericht: [docs/p4-etappe8-bericht.md](docs/p4-etappe8-bericht.md), [ADR-0036](docs/adr/0036-sicherung-sync-versionen.md) (akzeptiert).
- **P4 Abschlussbericht erstellt (2026-12-18):** alle acht Etappen abgenommen (ADR-0029 bis ADR-0036); Nachweis des Ausgangskriteriums «Datenalterung und
  Lizenzprüfung funktionieren» (Altersregeln je Datenart, Register mit Sperre im Build und Gegenprobe). Bericht: [docs/p4-abschlussbericht.md](docs/p4-abschlussbericht.md);
  **P4 abgenommen (2026-12-18).**
- **Backlog-Übersicht (2026-12-18):** alle zurückgestellten und offenen Punkte aus P1 bis P4 sowie P5: [docs/backlog.md](docs/backlog.md).

## Arbeitsweise
Entwickelt wird **nur auf diesem Rechner** (ADR-0012). Massgebend ist `main` im lokalen Repository;
keine Pull Requests, keine GitHub-CI. Vor jedem Commit `npm run verify` (alle Prüfungen am Stück).
GitHub (`origin`) dient nur als Sicherungskopie (`git push origin main`). P1 Etappe 1+2 liegen auf `main`
(Commit `2d6dbda`); PR #1 wurde ohne Merge geschlossen.

## Prüfstand (zuletzt lokal ausgeführt 2026-12-21)
`npm run verify`: 6 von 6 grün (Bau, Format, Clippy, `cargo test` 550/550, `npm run check` mit Vitest 94/94 + 236/236, Schema-Drift und Lizenzregister,
`npm audit`). Die Android-App wird davon nicht gebaut; Bau und Handtests siehe die P6-Berichte. Handtests aller Phasen bis P6 durch den Auftraggeber bestanden.
Copernicus-Testkacheln liegen lokal in `data/dem/` (git-ignoriert).

## Offene Punkte
1. **Gate A:** Windows-Spike erledigt (ADR-0008); zwei synchronisierte Fenster und Mobile offen.
2. **Gate D:** Lizenzen OSM/OpenFreeMap/Copernicus am 2026-12-15 bestätigt; swisstopo (freie Geodaten, «© swisstopo») am 2026-12-17 bestätigt (Status `cleared`, nicht ausgeliefert).
3. **Schaltsekundentabelle:** eingebaut ist IERS Bulletin C 72 (2026-07), bestätigt bis 2027-06-28; danach warnt die App. Eine neuere
   `Leap_Second.dat` kann zur Laufzeit übernommen werden.
4. Refraktion (TER-005) und eigene Sonnenhöhen im Projekt: P2 Etappe 1 umgesetzt. Geoidgitter: Entscheid «später» (mit Etappe 4).
5. LV95 gegen amtliche Kontrollpunkte (mm-Niveau) prüfen; bisher nur gegen Näherungsformeln (≈ 1 m).
6. `npm run verify`: Secret-Scanning und `cargo audit` sind seit 2026-12-21 enthalten (8 Schritte).
7. Datensicherung: FreeFileSync-Job nach `F:\Backup\PhotoPlanner` eingerichtet und am 2026-12-14 erfolgreich gelaufen
   (siehe README, Abschnitt Datensicherung). Startet bisher nur von Hand; kein Zeitplan.
8. **P2-Backlog aus dem P1-Abschluss:** Topo-/Satelliten-/Reliefkarte, Orts-/Gipfelsuche, GPS, Favoriten, Höhenlinien/Schummerung,
   wählbare Refraktion, swisstopo-Daten, eigene Sonnenhöhen im Projekt, Geoidmodell (Liste im Abschlussbericht).
9. **P4-Backlog aus dem P3-Abschluss:** Gaia-Sterne, «Objekt folgen», echte Nebelumrisse, Deep-Sky-Objekt im
   Projekt, swisstopo-Gebäude, Falchi-Atlas mit echter Datei prüfen; dazu Geoidgitter, Sichtkegel/Kartenrotation,
   zweites Fenster, GPS (Liste im [P3-Abschlussbericht](docs/p3-abschlussbericht.md)).

- **P5 begonnen (2026-12-19):** Übersicht und Entscheide: [docs/p5-uebersicht.md](docs/p5-uebersicht.md). **Etappe 1 (VIS-005 Foto-Overlay und Kalibrierung)
  umgesetzt**, [ADR-0037](docs/adr/0037-foto-kalibrierung.md) akzeptiert, Bericht [docs/p5-etappe1-bericht.md](docs/p5-etappe1-bericht.md); Handtest i. O. und ADR freigegeben (2026-12-19).

- **P5 Etappe 2 umgesetzt (VIS-003 3D-Szene, Relief und Licht, 2026-12-19):** Three.js, [ADR-0038](docs/adr/0038-3d-szene-threejs.md) akzeptiert,
  Bericht [docs/p5-etappe2-bericht.md](docs/p5-etappe2-bericht.md); Handtest i. O. und ADR freigegeben (2026-12-19).

- **P5 Etappe 3 umgesetzt (SEC-002 Plugins, Katalog und Wetter, 2026-12-19):** WebAssembly-Sandbox (wasmtime), [ADR-0039](docs/adr/0039-plugins-webassembly.md) angenommen,
  Schnittstelle [docs/plugin-schnittstelle.md](docs/plugin-schnittstelle.md), Bericht [docs/p5-etappe3-bericht.md](docs/p5-etappe3-bericht.md); Handtest bestanden, Freigabe erteilt (2026-12-19); inkl. Korrektur der 3D-Szene (Zeichenfläche entsteht verzögert).

- **P5 Etappe 4 umgesetzt (Plugins in der App, 2026-12-19):** Plugin-Katalog in der Himmelssuche (Ziel `PLG …`, vom Kern geprüft), Plugin-Prognosen im Wetterbereich;
  Bericht [docs/p5-etappe4-bericht.md](docs/p5-etappe4-bericht.md); Handtest bestanden (2026-12-19).

- **P5 Etappe 5 umgesetzt (Mehrmonitor, 2026-12-19):** 3D-Szene, Foto-Overlay, Wetter und Karte als gelöste Fenster, [ADR-0040](docs/adr/0040-weitere-geloeste-fenster.md) angenommen,
  Bericht [docs/p5-etappe5-bericht.md](docs/p5-etappe5-bericht.md); Handtest bestanden, Freigabe erteilt.

- **P5 Etappe 6 umgesetzt (Plugins: Karten- und Rechner-Provider, 2026-12-19):** Karten-Plugin (Objekte auf der Karte), Rechner-Plugin mit Eingabemaske und Planungswerten nur nach Freigabe,
  [ADR-0041](docs/adr/0041-plugins-karte-rechner.md) angenommen, Bericht [docs/p5-etappe6-bericht.md](docs/p5-etappe6-bericht.md); Handtest bestanden, Freigabe erteilt.

- **P5 Etappe 7 umgesetzt (KI-Assistent, lokales Modell, 2026-12-19):** Wunsch in Worten → Suchfilter (SRCH-005), Antwort der KI wird geprüft, KI liefert keine Astronomie;
  [ADR-0042](docs/adr/0042-ki-lokal-wunsch-zu-suchfiltern.md) angenommen, Bericht [docs/p5-etappe7-bericht.md](docs/p5-etappe7-bericht.md); Handtest bestanden, Freigabe erteilt.

- **P5 Etappe 8 (Plattform- und Sicherheitsabnahme, 2026-12-19, **P5 abgenommen 2026-12-20**):** [docs/p5-abschlussbericht.md](docs/p5-abschlussbericht.md); neue Prüfung `apps/desktop/src-tauri/tests/security_surface.rs` schreibt die Angriffsfläche fest;
  Windows-Release gebaut; `cargo audit` ohne Schwachstellen (2 Warnungen «nicht gepflegt»: chrono, chrono-tz), Messreihe Kern und Oberfläche im Bericht. P5 abgenommen mit Restumfang
  (Mobile AR, NSIS, macOS/Android/iOS, Texturen/Atmosphäre/Kamerafahrten, Speichern von VIS-005 im Projekt, KI-Erklärungen/Online-Modelle, Plugin-Signatur); Mobile AR läuft als Phase P6.
- **P6 begonnen (Mobile AR, Android, 2026-12-20):** [docs/p6-uebersicht.md](docs/p6-uebersicht.md), [ADR-0043](docs/adr/0043-mobile-ar-android.md) (angenommen 2026-12-21). Entscheide: native Kotlin-App mit Rust-Kern als Bibliothek,
  native Sensoren und Kamera, echtes Telefon als Testgerät, NDK und Rust-Android-Ziele freigegeben; Rust-Ziele und NDK r27d installiert, `pp-astro` baut für Android arm64; **Etappe 1 umgesetzt (Gerüst `apps/mobile`, Brücke `crates/mobile` und `crates/mobile-jni`, im Emulator geprüft, Handtest bestanden 2026-12-21, gepusht als `19c5109`):** [docs/p6-etappe1-bericht.md](docs/p6-etappe1-bericht.md); zweite Ausnahme vom `unsafe`-Verbot (JNI-Hülle).
  **Etappe 2 umgesetzt (Standort, Lagesensor, Blickrichtung; 2026-12-21), Handtest bestanden:** [docs/p6-etappe2-bericht.md](docs/p6-etappe2-bericht.md).
  **Etappe 3 umgesetzt (Kamerabild mit Überlagerung, Camera2 ohne Bibliothek; 2026-12-21), Handtest bestanden (Fairphone 4, Android 15):** [docs/p6-etappe3-bericht.md](docs/p6-etappe3-bericht.md).
  **Etappe 4 umgesetzt (Gelände und Verdeckung, App lädt Kacheln selbst; 2026-12-21), Handtest bestanden:** [docs/p6-etappe4-bericht.md](docs/p6-etappe4-bericht.md).
  **Etappe 5 umgesetzt (Nachkalibrierung, Vertrauensindikator, Fallback; 2026-12-21), Handtest bestanden, P6 abgenommen:** [docs/p6-abschlussbericht.md](docs/p6-abschlussbericht.md).

- **P7 begonnen (Bedienung/Planung, dann Daten/Karten; 2026-12-21):** [docs/p7-uebersicht.md](docs/p7-uebersicht.md). **Etappe C1 (Orte merken, GEO-002, Datenbankversion 7) abgenommen:** [docs/p7-etappe-c1-bericht.md](docs/p7-etappe-c1-bericht.md). **Etappe C2 (Linien und Flächen, Datenbankversion 8) abgenommen:** [docs/p7-etappe-c2-bericht.md](docs/p7-etappe-c2-bericht.md). **Etappe C3 («Objekt folgen» im Sucher) abgenommen:** [docs/p7-etappe-c3-bericht.md](docs/p7-etappe-c3-bericht.md). **Etappe C4 (Profil-Sync) abgenommen, Block C abgeschlossen:** [docs/p7-etappe-c4-bericht.md](docs/p7-etappe-c4-bericht.md); Nachtrag in ADR-0036. **Etappe D1 (Geoidgitter EGM2008, ADR-0044) abgenommen:** [docs/p7-etappe-d1-bericht.md](docs/p7-etappe-d1-bericht.md). **Etappe D2, Luftbild Schweiz online (ADR-0045) abgenommen:** [docs/p7-etappe-d2-bericht.md](docs/p7-etappe-d2-bericht.md); swisstopo-Höhenmodell und -Gebäude sind offen. **Etappe D3, NASA-Nachtlichter online (ADR-0046) abgenommen:** [docs/p7-etappe-d3-bericht.md](docs/p7-etappe-d3-bericht.md); eine Ebene aus dem Falchi-Atlas ist offen. **Etappe D4, Schutzgebiete Schweiz online (ADR-0047) abgenommen:** [docs/p7-etappe-d4-bericht.md](docs/p7-etappe-d4-bericht.md). **D5 (Gaia-Auszug) ist zurückgestellt; Block D und damit die P7-Etappen sind durch.** Offen bleiben im Backlog swisstopo-Höhenmodell und -Gebäude sowie die Kartenebene aus dem Falchi-Atlas, je Etappe mit Freigabe für Quelle, Lizenz und Grösse.
- **Nach P7 (2026-12-21):** Suche nach Zugangsdaten und `cargo audit` in `npm run verify`; Foto-Overlay wird im Projekt gespeichert (ADR-0048), abgenommen: [docs/p8-pruefungen-overlay-bericht.md](docs/p8-pruefungen-overlay-bericht.md).

## Einstieg
- Überblick: [README.md](README.md) · Entscheidungen: [docs/adr](docs/adr/README.md)
- Berichte: [docs/p0-bericht.md](docs/p0-bericht.md), [docs/bericht-adr02-t03.md](docs/bericht-adr02-t03.md)
- Konflikte zwischen den Anforderungsdokumenten: [docs/konflikte.md](docs/konflikte.md)
- Voraussetzungen: rustup (Version aus `rust-toolchain.toml`), MSVC Build Tools, Node ≥ 22, WebView2.
  Vor dem Rust-Build einmal `npm run build -w @photoplanner/desktop` (Tauri bettet `dist/` ein).
