# Architecture Decision Records – Register

Status: **Akzeptiert** = gilt für die Umsetzung; **Vorgeschlagen** = Empfehlung, Freigabe durch den
Auftraggeber ausstehend; **Offen** = Entscheidung steht aus (Gate laut Entwicklungskonzept).

Technische ADRs aus P0 sind für die P0-Umsetzung akzeptiert, stehen aber unter dem Vorbehalt der
fachlichen und technischen Freigabe durch den Auftraggeber (Masterprompt §3, Rangfolge).

| ADR | Titel | Status | Gate / Entscheid vor |
|---|---|---|---|
| [0001](0001-modularer-monolith-monorepo.md) | Modularer Monolith und Monorepo-Struktur | Akzeptiert (P0) | – |
| [0002](0002-rust-kern-typescript-vertraege.md) | Rust-Rechenkern, TypeScript-Verträge, npm-Workspaces | Akzeptiert (P0) | – |
| [0003](0003-zeitbasis.md) | Zeitbasis: UTC, Zeitzonen, Zeitskalen | Akzeptiert (P0) | – |
| [0004](0004-koordinatenbasis-lv95.md) | Koordinatenbasis und LV95-Transformation | Akzeptiert (P0) | Gate B (Verifikation) |
| [0005](0005-datenvertraege.md) | Datenverträge: Zod führend, JSON Schema, gemeinsame Fixtures | Akzeptiert (P0) | – |
| [0006](0006-toolchain-ci.md) | Toolchain-Pinning und CI | Akzeptiert (P0); CI-Teil ersetzt durch [0012](0012-lokale-entwicklung.md) | – |
| [0007](0007-astronomiebibliothek.md) | Astronomiebibliothek: sofars (IAU SOFA), Port für DE440 | Akzeptiert (Gate B Astronomie) | – |
| [0008](0008-desktop-shell-tauri.md) | Desktop-Shell Tauri 2 | Akzeptiert (P1) | – |
| [0009](0009-sucher-2d.md) | 2D-Sucher in P1, 3D-Framework später | Akzeptiert (P1) | vor P5 (3D) |
| [0010](0010-geodaten-osm-copernicus.md) | Karten OSM, Höhenmodell Copernicus DEM | Akzeptiert (P1), Lizenzen bestätigt 2026-12-15 | Gate D erledigt (swisstopo offen) |
| [0011](0011-projektspeicherung-sqlite.md) | Lokale Projektspeicherung in SQLite | Akzeptiert (P1) | – |
| [0012](0012-lokale-entwicklung.md) | Entwicklung nur lokal, Prüfungen lokal statt GitHub-CI | Akzeptiert | – |
| [0013](0013-refraktionsmodell.md) | Refraktionsmodell und Unsicherheitsband (TER-005) | Akzeptiert (P2 E1), Bandbreite freigegeben 2026-12-15 | – |
| [0014](0014-kamera-objektivprofile.md) | Kamera- und Objektivprofile: Bibliothek + Kopie im Projekt (CAM-001) | Akzeptiert (Entscheid 2026-12-15) | Abnahme P2 Etappe 2 |
| [0015](0015-rueckwaertssuche.md) | Rückwärtssuche grob-zu-fein, transparenter Score, Ausweis der Verwerfungen (SRCH-001/002/003) | Akzeptiert (Freigabe 2026-12-15) | Abnahme P2 Etappe 3 |
| [0016](0016-offline-pakete.md) | Offline-Pakete: Paketspeicher mit atomarer Übernahme, Protomaps-Auszug, Relief lokal (OFF-001/002) | Akzeptiert (Freigabe 2026-12-15) | Abnahme P2 Etappe 4 |
| [0017](0017-ortssuche-offline-und-ansicht.md) | Ortssuche offline aus den Kartenpaketen; Ansicht hell/dunkel/Rotlicht; Layout gespeichert (GEO-002, UX-001/002) | Akzeptiert (Freigabe 2026-12-15) | Abnahme P2 Etappe 5 |
| [0018](0018-fotorechner.md) | Fotorechner: gemeinsame Rechenbasis `pp-calc`, Formeln und Grenzfälle, Zubehör und Aufnahmeprofile als Profilarten (CAL-001…005, CAM-002) | Akzeptiert (Freigabe 2026-12-16) | Abnahme P3 Etappe 1 |
| [0019](0019-sternhimmel.md) | Sternhimmel im Sucher: Hipparcos als Paket (`stars.bin`), Sternbilder d3-celestial und IAU-Namen eingebettet, scheinbare Sternörter mit SOFA (AST-005) | Akzeptiert (Freigabe 2026-12-16) | Abnahme P3 Etappe 2 |
| [0020](0020-milchstrasse-himmelsqualitaet.md) | Milchstrasse schematisch (galaktische Koordinaten, Sgr A*), Himmelsqualität mit Einzelkriterien und Bortle-Schätzung, Falchi-Atlas als importierter Ausschnitt (AST-004, AST-008) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 3 |
| [0021](0021-deep-sky.md) | Deep-Sky aus OpenNGC: Auszug mitgeliefert (CC BY-SA 4.0), Suche nach M/NGC/IC und Namen, Umriss als Ellipse, Bildausschnitt aus dem Kameraprofil, Objektbahn und Sichtbarkeitsfenster (AST-006, UC-03) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 4 |
| [0022](0022-gebaeude-vegetation.md) | Gebäude (OSM aus der Grundkarte, 2 km) und Bewuchs (ETH Canopy Height als Paket, 1 km) als getrennte Hindernis-Ebenen mit ausdrücklicher Abdeckung; nie «garantiert frei» (TER-004) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 5 |
| [0023](0023-projektorganisation-einsaetze.md) | Projektorganisation (Ordnerpfad, Kategorie, Favorit, Tags), Varianten wechseln und vergleichen, Fotoeinsätze mit Checkliste, Zeitablauf, Notizen und EXIF der eigenen Fotos (nur Werte und Pfad); Aufnahmezeit ohne stilles Raten (PRJ-001, CAM-003) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 6 |
| [0024](0024-finsternisse-sternspuren.md) | Sonnen- und Mondfinsternisse selbst gerechnet (topozentrisch bzw. Erdschatten nach Danjon), Sternspuren als Drehung um den Himmelspol; Darstellungsschalter ändern keine Koordinaten (VIS-004) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 7 |
| [0025](0025-komposition-export.md) | Hilfslinien mit Waage aus dem Kern, Ziel auf Bildpunkt (Ausrichtung per Newton), Vorlagen, Hoch-/Querformat; Export PNG/JPEG durch Rastern des Sucher-SVG, Infozeile, XMP in der Datei (VIS-007) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 8 |
| [0026](0026-optische-profile-foto-kalibrierung.md) | Radiale Verzeichnung (Brown-Conrady, Sensorecke = 1) in der einen Kernprojektion, Profil ein/aus, interpoliert gekennzeichnet; Korrekturprofile (Uhrgang, Richtung) ohne Änderung der EXIF-Werte; Objektivkonflikt; «Variante aus Foto» (VIS-002, CAM-003) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 9 |
| [0027](0027-milchstrassenbogen-panorama-raster.md) | Milchstrassenbogen im 360°-Horizont (Scheitel, Neigung, Fusspunkte am Horizont und Gelände, Verlauf), Ausschnitt als Vorschlag aus dem Bogen, Panorama-Raster am Himmel mit Spalten je Zeile und tatsächlichen Umrissen (UC-02, AST-004, CAL-004) | Akzeptiert (Freigabe 2026-12-17) | Abnahme P3 Etappe 10 |
| [0028](0028-geloeste-fenster.md) | Gelöste Fenster für Sucher, Sichtlinie, Horizont und Zeitleiste: ein Rechenort im Hauptfenster, Daten und Bedienungen als Ereignisse, Lage gespeichert und wiederhergestellt, eingeschränkte Berechtigungen der Fenster (Gestaltung G3) | Akzeptiert (Freigabe 2026-12-18) | Abnahme G3 |
| [0029](0029-planeten-ereignisse.md) | Planeten und Planetenereignisse mit SOFA plan94: gleiche scheinbare Kette wie Sonne und Mond, Helligkeit nach Mallama & Hilton 2018, Ereignisfindung mit dokumentierter Abtastung und Verfeinerung, Unsicherheit je Ereignis aus geprüften Richtungsschranken (AST-003) | Akzeptiert (Freigabe 2026-12-18) | Abnahme P4 Etappe 1 |
| [0030](0030-import-export.md) | Import und Export: Projekt-JSON mit Hülle und SHA-256 der kanonischen Form, GPX 1.1, KML 2.2 mit Sichtlinien und Bildwinkel, CSV mit UTC/Ortszeit und WGS84/LV95, ICS in UTC, eigener PDF-Schreiber; Prüfung gegen die offiziellen XSD-Schemas und unabhängige Leser (PRJ-002) | Akzeptiert (Freigabe 2026-12-18) | Abnahme P4 Etappe 2 |
| [0031](0031-suchauftraege-hintergrund.md) | Suchaufträge im Hintergrund: eigene Auftragsliste in der Datenbank (Projekt unberührt), Warteschlange, Monatsabschnitte mit Transaktion je Monat und Zusammenführung wie die Suche am Stück, Fortsetzen nach Unterbrechung, Zeiträume bis 10 Jahre, Erinnerungen in der App und als ICS mit Alarm (SRCH-004) | Akzeptiert (Freigabe 2026-12-18) | Abnahme P4 Etappe 3 |
| [0032](0032-datenlebenszyklus-dienste-schluessel.md) | Datenlebenszyklus und Online-Dienste: Datenübersicht mit Alter, Gültigkeit, Ersatz und Aktualisierung, Aktualisierungsprotokoll, Schaltsekunden aktualisierbar (eingebaut Bulletin C 72); jeder Abruf über die Dienstliste mit Freigabe, Tageskontingent und Ersatz; API-Schlüssel in der Windows-Anmeldeinformationsverwaltung (`pp-keystore`, windows-sys) (OFF-003, EXT-001) | Akzeptiert (Freigabe 2026-12-18) | Abnahme P4 Etappe 4 |
| [0033](0033-satelliten-kometen-meteore-mond.md) | Satelliten, Kometen, Meteorströme, Mondkonstellationen: SGP4 (Bibliothek `sgp4` 2.4) aus CelesTrak-TLE mit Altersregeln 3/14 Tage, Überflüge und ISS-Transite mit Mittellinie, Kometen als Zweikörperbahn aus MPC-Elementen, Meteorströme nach der IMO-Liste 2027, Super-/Minimond (360 000/405 000 km), Blue Moon, Sichel, Sternbedeckungen; Pakete `celestrak.tle`/`mpc.comets` (AST-007) | Akzeptiert (Freigabe 2026-12-18) | Abnahme P4 Etappe 5 |
| [0034](0034-wetter-modellvergleich-horizont.md) | Wetter: Open-Meteo mit ICON-CH1/CH2, ECMWF IFS und GFS; Modellvergleich mit Streuung, Horizont je Modell und «keine konkrete Wettervorhersage» ausserhalb, Prognose als Paket je Ort (veraltet ab 12 h, abgelaufen nach 48 h), Nebelobergrenze als Spanne aus Druckflächen (nur ECMWF/GFS), Standort auf 0,01° gerundet (MET-001, MET-004) | Akzeptiert (Freigabe 2026-12-18) | Abnahme P4 Etappe 6 |
| [0035](0035-astrowetter-chancen.md) | Astrowetter und fotografische Chancen: Seeing ausdrücklich «keine Angabe», getrennte Hinweise (Wolken, Wind, Höhenwind, Transparenz), fünf Chancen als Stufe mit Begründung und Modellübereinstimmung, Regeln offengelegt (MET-002, MET-003) | Akzeptiert (P4 Etappe 7) |
| [0036](0036-sicherung-sync-versionen.md) | Sicherung und Sync: Versionen je Projekt (20), Papierkorb (30 Tage), tägliche Sicherung mit Wiederherstellung ohne stillen Überschreiben, Ordner-Sync mit Dreiwegevergleich über Hashes, Konflikt mit Entscheid «meine / Ordner / beide», Löschmarken (PRJ-003) | Akzeptiert (P4 Etappe 8) |
| [0037](0037-foto-kalibrierung.md) | Foto-Overlay und Kalibrierung (VIS-005): Blickrichtung (und auf Wunsch Brennweite) aus mindestens drei Landmarken durch Ausgleichung auf dem Kameramodell des Suchers, Fehler je Punkt in Pixeln und Grad mit Überbestimmung, Overlay mit dem bestehenden Sucher, Bildanzeige über `photo_image`; keine neue Bibliothek | **Akzeptiert** (P5 Etappe 1) |
| [0038](0038-3d-szene-threejs.md) | 3D-Szene (VIS-003): Three.js (ADR-03 entschieden), Polargitter aus dem Kern mit derselben Richtungsrechnung wie der Sucher, Präzisions- und Fotoaussehen auf denselben Koordinaten, drei Ansichten | **Akzeptiert** (P5 Etappe 2) |
| [0039](0039-plugins-webassembly.md) | Plugins (SEC-002): WebAssembly-Module (wasmtime) mit Manifest, Berechtigungen nur nach Freigabe, Treibstoff- und Speichergrenzen, frische Instanz je Aufruf, Antwortprüfung durch den Host; Katalog und Wetter | **Angenommen** (P5 Etappe 3) |
| [0040](0040-weitere-geloeste-fenster.md) | Weitere gelöste Fenster: 3D-Szene, Foto-Overlay, Wetter, Karte (P5 Mehrmonitor); Klarstellung zu den Rechten gelöster Fenster | **Angenommen** (P5 Etappe 5) |
| [0041](0041-plugins-karte-rechner.md) | Plugins: Karten- und Rechner-Provider; Berechtigung «Planungswerte» nur nach Freigabe (SEC-002, P5 Etappe 6) | **Angenommen** (P5 Etappe 6) |
| [0042](0042-ki-lokal-wunsch-zu-suchfiltern.md) | KI-Assistent: lokales Modell übersetzt Wünsche in Suchfilter, KI liefert keine Astronomie (SRCH-005, AI-001, ADR-08; P5 Etappe 7) | **Angenommen** (P5 Etappe 7) |
| [0043](0043-mobile-ar-android.md) | Mobile AR auf Android: native Kotlin-App mit Rust-Kern (VIS-006, Konzept-ADR-07; P6) | **Angenommen** (P6 Etappe 1) |
| [0044](0044-geoid-egm2008.md) | Geoidgitter EGM2008 als eingebauter Europa-Ausschnitt (GEO-003, TER-005; P7 Etappe D1) | **Angenommen** (P7 Etappe D1) |
| [0045](0045-luftbild-swissimage-online.md) | Luftbild Schweiz (SWISSIMAGE) als Online-Ebene mit eigener Zustimmung (GEO-001; P7 Etappe D2) | **Angenommen** (P7 Etappe D2) |
| [0046](0046-nachtlichter-nasa-gibs.md) | Nachtlichter (NASA GIBS) als Online-Ebene mit eigener Zustimmung (GEO-001; P7 Etappe D3) | **Angenommen** (P7 Etappe D3) |
| [0047](0047-schutzgebiete-bafu.md) | Schutzgebiete Schweiz (BAFU) als Online-Ebene mit Legende (GEO-001; P7 Etappe D4) | **Angenommen** (P7 Etappe D4) |
| [0048](0048-foto-overlay-im-projekt.md) | Foto-Overlay im Projekt speichern (VIS-005) | **Angenommen** |
| ADR-01 (Konzept) | Desktop-/Mobile-Shell (Tauri 2 oder Alternative) | **Entschieden → [ADR-0008](0008-desktop-shell-tauri.md)** (Mobile offen) | Gate A |
| ADR-02 (Konzept) | Astronomiebibliothek, Ephemeriden, Zeitskalen-Präzision | **Entschieden → [ADR-0007](0007-astronomiebibliothek.md)** | Gate B |
| ADR-03 (Konzept) | CesiumJS vs. Three.js, Offline-Terrain | **P1: 2D → [ADR-0009](0009-sucher-2d.md)**; 3D offen | vor P5 |
| ADR-04 (Konzept) | DEM-/Kartenanbieter, Caching- und Weitergaberechte | **Anbieter → [ADR-0010](0010-geodaten-osm-copernicus.md)**; Rechte bestätigt 2026-12-15 (siehe Register) | Gate D |
| ADR-05 (Konzept) | Numerische Toleranzmatrix, Referenzhardware | **Freigegeben 2026-12-15** – [toleranzmatrix.md](../toleranzmatrix.md) | Abnahme P1 |
| ADR-06 (Konzept) | Sync-Protokoll und Konfliktstrategie | Offen | vor P4 |
| ADR-07 (Konzept) | Mobile AR-Bridge | **Entschieden** → [ADR-0043](0043-mobile-ar-android.md) (native Kotlin-App, Rust-Kern als Bibliothek; P6) | P6 |
| ADR-08 (Konzept) | Lokales KI-Modell / Online-Provider | **Lokal gewählt** → [ADR-0042](0042-ki-lokal-wunsch-zu-suchfiltern.md); Online-Anbieter offen | vor P5 |

## ADR-02 Kandidaten (historisch)

Entschieden in [ADR-0007](0007-astronomiebibliothek.md). Ursprüngliche Kandidatenliste: Zu prüfen im Gate B mit mindestens 20 unabhängigen Sonne-/Mond-Referenzfällen:

- **IAU SOFA / ERFA** (Referenzimplementierung der IAU-Standards für Präzession, Nutation, Zeitskalen) –
  Einbindung aus Rust über C-Bindings oder Portierung; Lizenzen von SOFA und ERFA unterscheiden sich.
- **JPL-Ephemeriden (DE440/DE441)** über einen SPICE-Kernel-Leser; in Rust z. B. die Bibliothek ANISE.
  Höchste Genauigkeit, aber grosse Datendateien und eigene Lizenz-/Versionsfragen.
- **Astronomy Engine** (MIT, C/JS/Python u. a.) – kompakt und offline, Genauigkeit laut Projekt im
  Bogenminutenbereich; für Mond-hinter-Gipfel bei 600 mm ggf. nicht ausreichend.

Alle Angaben zu Versionen, APIs und Lizenzen sind vor der Entscheidung an den offiziellen Quellen zu
verifizieren (Masterprompt §5). Der Rust-Kern ist so geschnitten, dass die Bibliothek hinter einem
Adapter im künftigen Crate `crates/astro` liegt.
