# P2 – Abschlussbericht: Erweiterte Planung

Auftrag: «Phase P2 beginnen» (2026-12-15); Abschlussbericht am 23.12.2026 nachgetragen, weil für P2 bisher nur Etappenberichte vorlagen (Backlog, Zeile «Eigener Abschlussbericht P2»).
Grundlage: Masterprompt §14 P2 («Erweiterte Planung»), Pflichtenheft (Exit-Kriterium P2: **«Standort- und Terminsuche mit erklärbarer Bewertung»**),
Etappenplan und Entscheide in [p2-uebersicht.md](p2-uebersicht.md).

**Stand:** P2 wurde am 2026-12-15 in fünf Etappen umgesetzt; jede Etappe wurde vom Auftraggeber im Handtest abgenommen (Berichte unten). **Das Exit-Kriterium ist erfüllt**
(Etappe 3, Handtest bestanden). Einzelne P2-Anforderungen blieben bei der Abnahme teilweise offen; was davon später nachgeholt wurde und was heute noch offen ist,
steht in Abschnitt 1. Dieser Bericht fasst zusammen und ändert nichts an den damaligen Abnahmen; die Angaben zum heutigen Stand stammen aus Backlog und Berichten der späteren Phasen und
sind in dieser Sitzung nicht neu am Programm geprüft.

## 1. Stand der P2-Anforderungen

Die Spalte «Bei der Abnahme» zeigt den Stand am 2026-12-15, die Spalte «Heute» den Stand am 23.12.2026 nach den späteren Phasen.

| ID | Titel | Bei der Abnahme (15.12.2026) | Heute (23.12.2026) |
|---|---|---|---|
| TER-003 | Tatsächlicher Geländehorizont | umgesetzt (Etappe 1): 360°-Horizontmaske, Sonnen- und Mondbahn, Kontakte; Winkel gegen synthetische Profile und Referenzgipfel | erfüllt; seither zusätzlich Gebäude, Bewuchs und swisstopo-Oberfläche als Hindernisse ([P3](p3-abschlussbericht.md), [P9](p9-h3-bericht.md)) |
| TER-005 | Refraktion und Höhenbezug | umgesetzt (Etappe 1): geometrisch, Standardatmosphäre, eigene Werte, Unsicherheitsband ([ADR-0013](adr/0013-refraktionsmodell.md)); **ohne** Geoid (Warnung `HEIGHT_NOT_TRANSFORMED`) | erfüllt; Geoid EGM2008 seit P7 D1, LN02 und LHN95 mit CHGeo2004 seit 23.12.2026 ([ADR-0059](adr/0059-chgeo2004-ln02-lhn95.md)) |
| CAM-001 | Kamera- und Objektivdatenbank | umgesetzt (Etappe 2): Profile, Import und Export, 10 mitgelieferte Profile ([ADR-0014](adr/0014-kamera-objektivprofile.md)); **Bildkreis offen**; Sony-Werte ungeprüft | Bildkreis seit 23.12.2026 als optionales Objektivfeld mit Warnung in der Kameraauswahl; Sony-Profilwerte am 23.12.2026 vom Auftraggeber als korrekt bestätigt (Profile «geprüft») |
| SRCH-001 | Rückwärtssuche | umgesetzt (Etappe 3): Termin- und Standortsuche ([ADR-0015](adr/0015-rueckwaertssuche.md)) | erfüllt |
| SRCH-002 | Geometrische Nebenbedingungen | umgesetzt (Etappe 3); Erreichbarkeit nicht verfügbar | Erreichbarkeit zu Fuss seit P9 über das Wegnetz der Offline-Karte ([Bericht](p9-erreichbarkeit-bericht.md)) |
| SRCH-003 | Ranking und Alternativen | umgesetzt (Etappe 3): Score mit Aufschlüsselung, Rangliste, Karte; **Kalender und Vergleich offen** | Kalender und Vergleich seit P9 ([Bericht](p9-ranking-bericht.md)) |
| OFF-001 | Offline-Kern | umgesetzt (Etappe 4): Karte, DEM, Schriften, Relief, Suche und Projekte aus lokalen Paketen; Test `offline_uc01` | erfüllt |
| OFF-002 | Download- und Speichermanager | umgesetzt (Etappe 4): Gebiet, Ebenen, Zoomstufe, Prognose, Fortschritt, Prüfsummen, Fortsetzen, Quote ([ADR-0016](adr/0016-offline-pakete.md)); Test `interrupted_download_leaves_existing_packages_unchanged_and_resumes` | erfüllt |
| UX-001 | Arbeitsbereiche | teilweise (Etappe 5): Seitenleiste, einklappbare Abschnitte, Layout nach Neustart, einspaltig unter 760 px (320 px geprüft); keine andockbaren Fenster | gelöste Fenster und Mehrmonitor seit P5 ([ADR-0040](adr/0040-weitere-geloeste-fenster.md)) |
| UX-002 | Darstellung und Bedienung | teilweise (Etappe 5): hell, dunkel, Rotlicht; Bestätigungen als eigener Dialog | Deutsch-Oberfläche vorhanden; mehrsprachige Oberfläche (i18n) und Tastenkürzel nicht Gegenstand der späteren Berichte, nicht geprüft |
| GEO-004 | Mehrkarten- und Kompassansicht | **nicht in P2 umgesetzt** (am 15.12. bewusst ausgeklammert; zweite Karte als zweites Fenster nur vorgemerkt) | Sichtkegel und Kartendrehung seit P9 ([Bericht](p9-sichtkegel-bericht.md)); Karte als gelöstes Fenster seit P5; zwei Karten mit eigenen Ebenen und Zoomstufen nicht umgesetzt |

## 2. Backlog aus dem P1-Abschluss (Entscheid «in P2 umsetzen»)

| Herkunft | Punkt | Ergebnis |
|---|---|---|
| GEO-001 | Topo-, Luftbild-, Reliefkarte, Layer, Schutzgebiete | Reliefkarte und Höhenlinien lokal aus dem DEM (Etappe 4); Landeskarte, Luftbild, Nachtlichter und Schutzgebiete Schweiz in P7 und P9; **Ausland offen** (Bedingungen gelesen, zurückgestellt: [p9-ausland-bedingungen.md](p9-ausland-bedingungen.md)) |
| GEO-002 | GPS, Ortssuche, Favoriten, Linien und Flächen, Notizen | Ortssuche offline und Koordinateneingabe (Etappe 5); Orte merken, Linien und Flächen in P7 und P9; **GPS auf dem Desktop offen** (auf Android seit P6) |
| TER-001 / TER-002 | Höhenlinien, Schummerung, wählbares Refraktionsmodell | umgesetzt (Etappen 4 und 1) |
| GEO-005 | swisstopo-Daten, automatische Regionalwahl | swissALTI3D seit P9 ([ADR-0056](adr/0056-swissalti3d-hoehenmodell.md)); **automatische Regionalwahl offen** |
| AST-002 | eigene Sonnenhöhen im Projekt | umgesetzt (Etappe 1, `Scenario.sunElevationsDeg`) |
| K-10 | Geoidmodell | EGM2008 in P7 D1; CHGeo2004 am 23.12.2026 |

## 3. Etappen und Commits

| Etappe | Inhalt | ADR | Commit | Bericht |
|---|---|---|---|---|
| 1 | Geländehorizont 360° und Refraktionsmodell | [0013](adr/0013-refraktionsmodell.md) | `e6357b9` | [Etappe 1](p2-etappe1-bericht.md) |
| 2 | Kamera- und Objektivprofile | [0014](adr/0014-kamera-objektivprofile.md) | `ab52da5` | [Etappe 2](p2-etappe2-bericht.md) |
| 3 | Rückwärtssuche UC-01 (Termin- und Standortsuche) | [0015](adr/0015-rueckwaertssuche.md) | `3f7f2e4` | [Etappe 3](p2-etappe3-bericht.md) |
| 4 | Offline-Pakete und Karten | [0016](adr/0016-offline-pakete.md) | `53bdad2` | [Etappe 4](p2-etappe4-bericht.md) |
| 5 | Ortssuche offline, Nachtmodus und Rotlicht, Layouts | [0017](adr/0017-ortssuche-offline-und-ansicht.md) | `ef36300`, Freigabe ADR `64b1753` | [Etappe 5](p2-etappe5-bericht.md) |

**Neue Rust-Crates in P2:** `pp-search` (Etappe 3) und `pp-offline` (Etappe 4); Ortsindex `pp-places` in Etappe 5. **Neue Datenanbieter in P2:** Protomaps-Builds und -Schriften (Etappe 4, Entscheid
des Auftraggebers 15.12.2026); Downloads nur Copernicus DEM (AWS Open Data) und der Testauszug Berner Oberland in `data/offline-test/` (git-ignoriert). Im Datenregister stehen `protomaps-basemap` (ODbL 1.0)
und `protomaps-fonts` (SIL OFL 1.1) heute als «cleared»; das Backlog führt sie weiter mit «Register-Stand vor Release prüfen».

## 4. Entscheide des Auftraggebers in P2

Die vollständige Tabelle steht in [p2-uebersicht.md](p2-uebersicht.md), Abschnitt 4. Wesentlich:
- Geoid und Geocoding-Dienst: zuerst «später», dann offline aus Kartenpaketen bzw. EGM2008 in P7 D1.
- Etappe 3: Termin- und Standortsuche, Bedingungen «Lage zum Ziel + Pflichtbedingungen», **ohne Wetter** (Kriterium «nicht verfügbar»; Wetter seit P4).
- Etappe 4: Protomaps-Auszug als Offline-Grundkarte, Relief und Höhenlinien lokal aus dem DEM, DEM-Download nur nach Bestätigung je Download.
- Etappe 5: Nachtmodus mit Rotlicht, Layouts und Ortssuche; **ausgeklammert** wurden Sichtkegel und Rotation, zweite Karte, Favoriten und Notizen sowie GPS.

## 5. Grenzen und offene Punkte aus P2

- **Sony-Profilwerte (Etappe 2):** am 23.12.2026 vom Auftraggeber als korrekt bestätigt und als «geprüft» gekennzeichnet; Sonys Seiten lassen keinen automatischen Abruf zu (HTTP 403), ein maschineller Abgleich fehlt. Die Weitergabe in einem Release bleibt offen (EXT-002).
- **Bandbreite des Refraktionsbands** (k ± 0,1, astronomisch ± 20 %) ist eine Annahme, keine Messung (ADR-0013).
- Die **Verzeichnung** wurde in P2 nur erfasst bzw. gespeichert; die Verzeichnung wird in der Android-App seit P9 angewendet (VIS-006), im Desktop-Sucher nur aus eigenen Profilwerten.
- **Windows-Dateidialoge** liessen sich im Nachtmodus nicht umfärben (dokumentierte Grenze, Etappe 5).
- **Zweite Karte**, **GPS auf dem Desktop** und **Favoriten/Notizen** blieben aus P2 offen; GPS und Favoriten stehen im Backlog, die zweite Karte nur als «zweites Fenster» vorgemerkt.

## 6. Abnahme

P2 war mit dem Handtest der fünf Etappen am 2026-12-15 abgenommen. Dieser Bericht ändert den Abnahmestand nicht und ist eine Zusammenfassung zum Nachschlagen.
Er enthält keine neuen Messungen; die Zeile «Heute» stützt sich auf die Berichte der späteren Phasen und auf das Backlog.
