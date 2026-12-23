# P2 – Übersicht, Backlog und Etappenplan

Abschluss: [p2-abschlussbericht.md](p2-abschlussbericht.md) (23.12.2026).

Auftrag: «Phase P2 beginnen» (2026-12-15). Grundlage: Masterprompt §14 P2 («Erweiterte Planung»: Geländehorizont,
Standortsuche, Terminsuche, Rückwärtssuche, Offline-Datenpakete, Objektivprofile), Pflichtenheft (Anforderungen mit
Zielphase P2, Phasentabelle: Exit-Kriterium «Standort- und Terminsuche mit erklärbarer Bewertung») und der P2-Backlog aus
dem [P1-Abschluss](p1-abschlussbericht.md).

## 1. P2-Anforderungen aus dem Pflichtenheft

| ID | Titel | Kern des Anforderungstexts | Abnahmekriterium | Stand nach P1 |
|---|---|---|---|---|
| GEO-004 | Mehrkarten- und Kompassansicht | Synchronisierte Karten mit eigenen Ebenen/Zoomstufen, freie Rotation, Nordausrichtung, mobile Kompassorientierung, Kamera-Sichtkegel | Änderung eines Standortes synchronisiert alle Ansichten ohne Datenverlust | eine Karte, kein Sichtkegel |
| TER-003 | Tatsächlicher Geländehorizont | Winkelaufgelöste Horizontmaske rund um den Beobachter, Sonnen-/Mondscheiben-Schnitt mit Geländekanten, Kontaktzeiten | Referenzgipfel und synthetische Profile bestehen Winkel- und Kontakttests | Kern weitgehend da (`pp_geo::horizon`, Kontakte aus P1 E4); keine 360°-Ansicht, keine eigene Abnahme |
| TER-005 | Refraktion und Höhenbezug | Geometrische und refraktionskorrigierte Sichtlinie vergleichbar; Standardatmosphäre, manuelle Temperatur/Druck; aussergewöhnliche Refraktion als Unsicherheit | Modellwechsel und Eingabewerte ändern Ergebnisse reproduzierbar | k fest 0,13; Sæmundsson mit Standardatmosphäre; kein Geoid (K-10) |
| CAM-001 | Kamera- und Objektivdatenbank | Herstellerunabhängige Kamera- und Objektivprofile (Sensor, Pixelpitch, Zoom, Blende, Mindestfokus, Bildkreis, Konverter …) | Eigene Profile importierbar/exportierbar und ohne Netz nutzbar | nur `CameraRig` (Sensor, Brennweite, Crop) → **Etappe 2 umgesetzt** ([Bericht](p2-etappe2-bericht.md)); Bildkreis offen |
| SRCH-001 | Rückwärtssuche | Zeiten und Standorte aus Motiv, Himmelsobjekt, Kompositionsziel, Brennweite, Zeitfenster, Suchpolygon, Ausschlusszonen | UC-01 findet Kandidaten und begründet auch Fälle ohne Lösung | **Etappe 3 umgesetzt** ([Bericht](p2-etappe3-bericht.md)) |
| SRCH-002 | Geometrische Nebenbedingungen | Sichtlinie, Horizont, Distanz, Winkel, Objektgrösse, Bildkoordinaten, Mondphase, Dämmerung, Erreichbarkeit, Toleranzen | Nicht erfüllbare Bedingungen werden ausgewiesen, keine erfundenen Treffer | **Etappe 3 umgesetzt**; Erreichbarkeit zu Fuss seit P9 (Wegnetz der Offline-Karte, Tobler) |
| SRCH-003 | Ranking und Alternativen | Mehrkriterielle Gewichtung, transparente Scores, Rangliste, Karte, Kalender, Vergleich | Gewichtsänderung ändert Score deterministisch und nachvollziehbar | **Etappe 3 umgesetzt** (Rangliste, Karte); Kalender/Vergleich offen |
| UX-001 | Arbeitsbereiche | Seitenleiste, Tabs, andockbare Fenster, speicherbare Layouts, mehrere Monitore; mobil responsiv | Layout nach Neustart wiederhergestellt; 320 px ohne horizontales Scrollen | festes Layout |
| UX-002 | Darstellung und Bedienung | Deutsch zuerst, i18n, hell/dunkel/Rotlicht, Shortcuts, Kalender, Animationsgeschwindigkeit | Nachtmodus blendet keine unkontrolliert hellen Dialoge ein | nur hell |
| OFF-001 | Offline-Kern | Karten, DEM, Ephemeriden, Sucher, Sichtlinien, Projekte ohne Netz; Online-Funktionen markiert | E2E-Test mit deaktiviertem Netzwerk besteht Kern-UC-01 | alles ausser Karte offline; Karte nur online |
| OFF-002 | Download- und Speichermanager | Gebiets-/Layer-/LOD-Auswahl, Speicherprognose, Fortschritt, Checksummen, Fortsetzung, Quoten, sichere Cache-Bereinigung | Unterbrochener Download lässt bestehende Projekte unverändert | DEM nur manueller Import |

Nicht P2 (zur Abgrenzung): TER-004 Gebäude/Vegetation, CAM-002, CAL-*, PRJ-001 (P3); SRCH-004 Hintergrundsuche, OFF-003,
PRJ-002/003 (P4).

## 2. P2-Backlog aus dem P1-Abschluss (Abweichungen, Entscheid «in P2 umsetzen»)

| Herkunft | Punkt | Abhängigkeit |
|---|---|---|
| GEO-001 | Topo-, Satelliten-/Luftbild-, Reliefkarte; Layer Lichtverschmutzung, Schutzgebiete, eigene Annotationen | neue Anbieter → Lizenzentscheid (Gate D) |
| GEO-002 | GPS, Orts-/Gipfelsuche, Favoriten, Linien/Polygone, Notizen, Suchhistorie | Ortssuche braucht Geocoding-Dienst oder Offline-Namensliste (SEC-001) |
| TER-001 | Höhenlinien, Schummerung (aus lokalem DEM); LOD | keine (3D erst P5) |
| TER-002 | wählbares Refraktionsmodell | = TER-005 |
| GEO-005 | swisstopo-Daten, automatische Regionalwahl | Lizenz swisstopo offen |
| AST-002 | eigene Sonnenhöhen im Projekt speichern | additive Vertragsänderung |
| K-10 | Geoidmodell EGM2008 → Ellipsoid | Download eines Geoidgitters |

Weitere offene Punkte aus HANDOVER (nicht fachlich P2): Schaltsekunden-Bulletin C, LV95-Kontrollpunkte, `cargo audit`/Secret-Scan.

## 3. Vorgeschlagene Etappen

| Etappe | Inhalt | Anforderungen | Neue Daten/Anbieter |
|---|---|---|---|
| **1 Gelände und Refraktion** | 360°-Horizontmaske mit Sonnen-/Mondbahn, Referenzgipfel- und synthetische Abnahmetests; wählbares Refraktionsmodell (geometrisch / Standard / Temperatur+Druck) in Sichtlinie, Horizont und Sucher mit Unsicherheitsband; eigene Sonnenhöhen im Projekt | TER-003, TER-005, Backlog AST-002/TER-002 | keine (Geoid optional, s. Entscheide) |
| 2 Objektivprofile | Kamera-/Objektivdatenbank, Import/Export (JSON), eingebaute Profile (u. a. Sony-Vollformat + 200–600 mm), Auswahl im Sucher | CAM-001 | keine |
| 3 Rückwärtssuche UC-01 | Terminsuche (Mond/Sonne hinter Ziel) und Standortsuche im Suchpolygon, Nebenbedingungen, erklärbare Scores, Rangliste | SRCH-001/002/003 | keine |
| 4 Offline-Pakete und Karten | Download-/Speichermanager für Karten- und DEM-Gebiete, Offline-E2E UC-01, Höhenlinien/Schummerung, weitere Kartenebenen | OFF-001/002, Backlog GEO-001/TER-001/GEO-005 | Anbieterentscheide nötig |
| 5 Oberfläche | Nachtmodus/Rotlicht, Layouts, 320 px, Sichtkegel, synchronisierte Karten, Ortssuche, Favoriten, GPS | UX-001/002, GEO-004, Backlog GEO-002 | Geocoding-Entscheid |

Reihenfolge-Begründung: Etappe 1–3 brauchen keine neuen Anbieter und bauen fachlich aufeinander auf (die Suche nutzt
Horizontmaske, Refraktion und Objektivprofile). Etappen 4–5 hängen von Lizenz- und Anbieterentscheiden ab.

## 4. Entscheide des Auftraggebers

| Datum | Frage | Entscheid |
|---|---|---|
| 2026-12-15 | Umfang Etappe 1 | **Gelände und Refraktion** (TER-003, TER-005, eigene Sonnenhöhen im Projekt) |
| 2026-12-15 | Geoidgitter EGM2008 herunterladen | **später** – kein Download; Warnung `HEIGHT_NOT_TRANSFORMED` bleibt, Nachholen mit Etappe 4 |
| 2026-12-15 | Orts-/Gipfelsuche (Geocoding) | **später entscheiden** – vor Etappe 5 mit Anbietervergleich |
| 2026-12-15 | Weitere Kartenebenen / Offline-Karten | **später entscheiden** – vor Etappe 4 mit Lizenzvergleich |
| 2026-12-15 | Etappe 2: mitgelieferte Profile | **generisch + Sony-Beispiel** (α7R V, FE 200–600, 1,4×/2×), Werte ungeprüft |
| 2026-12-15 | Etappe 2: Ablage der Profile | **Bibliothek + Kopie im Projekt** ([ADR-0014](adr/0014-kamera-objektivprofile.md)) |
| 2026-12-15 | Etappe 2: Verzeichnung / Fokus-Breathing | **alles erfassen, Breathing rechnen**; Verzeichnung nur gespeichert |
| 2026-12-15 | Etappe 3: Suchmodi | **Termin- und Standortsuche** ([ADR-0015](adr/0015-rueckwaertssuche.md)) |
| 2026-12-15 | Etappe 3: Bedingungen | **Lage zum Ziel + Pflichtbedingungen** (Sichtlinie immer; Mondphase, Sonnenhöhe, Distanz, Bildfeld optional); keine Hangneigung |
| 2026-12-15 | Etappe 3: Wetter | **ohne Wetter**; Kriterium «nicht verfügbar», Gewicht wirkt nicht |
| 2026-12-15 | Etappe 3: Abnahme | Handtest bestanden, ADR-0015 freigegeben |
| 2026-12-15 | Sony-Profilwerte (Etappe 2) | werden **später zusammen mit weiteren Daten geprüft**; bis dahin «ungeprüft», nicht für Release freigegeben |
| 2026-12-15 | Etappe 4: Offline-Grundkarte | **Protomaps-Auszug** (OSM, ODbL); Relief und Höhenlinien lokal aus dem DEM ([ADR-0016](adr/0016-offline-pakete.md)) |
| 2026-12-15 | Etappe 4: DEM-Download | **ja, Copernicus über AWS Open Data**, nur nach Bestätigung je Download |
| 2026-12-15 | Etappe 4: Geoidgitter | **weiter später**; Warnung `HEIGHT_NOT_TRANSFORMED` bleibt |
| 2026-12-15 | Etappe 4: Testauszug laden | **ja**, Berner Oberland in `data/offline-test/` (git-ignoriert) |
| 2026-12-15 | Etappe 4: Abnahme | Handtest bestanden, ADR-0016 freigegeben; Lizenzentscheid Protomaps-Grundkarte/-Schriften weiter offen (Register `open`) |
| 2026-12-15 | Orts-/Gipfelsuche (Geocoding) | **offline aus den Kartenpaketen** (Gipfel, Orte, Hütten) + Koordinaten WGS84/LV95/Grad-Minuten-Sekunden; kein Online-Dienst ([ADR-0017](adr/0017-ortssuche-offline-und-ansicht.md)) |
| 2026-12-15 | Etappe 5: Umfang | **Nachtmodus/Rotlicht + Layouts** (UX-001/002) und Ortssuche; Sichtkegel/Rotation, zweite Karte, Favoriten/Notizen nicht |
| 2026-12-15 | Etappe 5: GPS | **später** (mit Mobile) |
| 2026-12-15 | Etappe 5: zweite Karte | falls später: **zweites Fenster** (nur vorgemerkt) |
| 2026-12-15 | Etappe 5: Abnahme | Handtest bestanden, ADR-0017 freigegeben, committet und gepusht |
