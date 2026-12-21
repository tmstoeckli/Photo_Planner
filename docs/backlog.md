# Backlog – zurückgestellte und offene Punkte

Stand: 2026-12-21, nach Abschluss P7. Alle Phasen P1 bis P7 sind abgenommen; in P7 wurde D5 (Gaia-Auszug) zurückgestellt ([P7-Übersicht](p7-uebersicht.md)). Zusammengestellt aus den Abschlussberichten und Übersichten, dem Pflichtenheft und HANDOVER.
«Geprüft» heisst: am 2026-12-21 mit einer Suche im Code bestätigt; alle anderen Punkte sind aus den Berichten übernommen. «Freigabe» heisst: braucht vor Beginn eine ausdrückliche Freigabe des Auftraggebers (Download, neuer Anbieter oder neue Bibliothek).

## 1. Teilweise erfüllte Anforderungen (Restumfang aus [P5](p5-abschlussbericht.md) und [P6](p6-abschlussbericht.md))

| ID | Thema | Offen |
|---|---|---|
| VIS-003 | 3D-Szenen und Licht | Satellitentextur (Freigabe), Atmosphäre, Kamerafahrten und Wege, Gelände-LOD, Hindernisse in 3D |
| VIS-005 | Foto-Overlay und Kalibrierung | Speichern im Projekt, Ausrichtung in die Planung übernehmen (geprüft: es gibt nur Laden und Kalibrieren) |
| VIS-006 | Mobile AR (Android) | iOS (braucht einen Mac); Genauigkeit am Gerät vermessen; Linsenverzeichnung; Gebäude und Bäume als Verdeckung; Verwaltung der geladenen Kacheln; Projekte und Standorte vom Desktop; automatische Tests der Android-Oberfläche |
| SRCH-005, AI-001 | KI-Planung | Online-Anbieter mit Kosten- und Datenschutzkontrolle (Freigabe), Erklärung der Ergebnisse |
| SEC-002 | Plugins | Signatur und Vertrieb (geprüft: keine Signaturprüfung vorhanden) |

## 2. Auslieferung und Plattformen

| Punkt | Stand | Hinweis |
|---|---|---|
| Windows-Installationspaket (NSIS) | nicht gebaut; eingestellt in `tauri.conf.json` | Tauri lädt dafür das NSIS-Werkzeug (Freigabe) |
| Signierte Android-App | nur Debug-APK | Signaturschlüssel und Verteilweg entscheiden |
| macOS, iOS (NFR-01) | nicht gebaut, nicht geprüft | Mac nötig; Plattformmatrix pro Release fehlt |
| Android (Desktop-Funktionsumfang) | nur die AR-App aus P6 | |
| Schlüsselablage | nur Windows (Anmeldeinformationsverwaltung) | je Plattform ein eigener Zugang nötig |
| Benachrichtigungen | nur in der App und über den Kalender | Windows-Infocenter nicht angebunden |

## 3. Daten und Lizenzen (Freigabe nötig)

| Punkt | Herkunft | Hinweis |
|---|---|---|
| swisstopo-Höhenmodell (swissALTI3D) und Landeskarte, automatische Regionalwahl | GEO-005 (P1) | Lizenz geklärt, Download nicht freigegeben; braucht LV95-Raster und Höhenbezug LN02. Das Luftbild ist seit P7 D2 online vorhanden |
| swisstopo-Gebäude und Oberflächenmodell | TER-004 (P3) | OSM-Gebäudehöhen meist geschätzt (10 m); eigene Download-Freigabe |
| Umrechnung LN02/LHN95 (CHGeo2004) | ADR-0004 | EGM2008 ist mit P7 D1 umgesetzt; Schweizer Höhenbezüge bleiben unumgerechnet |
| Gaia-Auszug (Sterne schwächer als Hipparcos) | AST-005 (P3) | Zurückgestellt 2026-12-21 (P7 D5); Lizenz CC BY-NC 3.0 IGO |
| Falchi-Atlas mit echter Datei prüfen | AST-008 (P3) | GFZ gibt ihn nur auf Anfrage frei; Anfrage durch den Auftraggeber |
| Kartenebenen: Lichtverschmutzung aus dem Falchi-Atlas; Schutzgebiete ausserhalb der Schweiz und Angaben per Klick; Luftbild ausserhalb der Schweiz | GEO-001 (P1/P2) | neue Anbieter, Lizenzprüfung. Luftbild Schweiz, NASA-Nachtlichter und Schutzgebiete Schweiz sind mit P7 D2–D4 vorhanden |
| Weitergabe (Release) der fünf in P4 bestätigten Quellen | EXT-002 | `celestrak-gp`, `mpc-comet-elements`, `xml-schemas-gpx-kml`, `iers-eop-user-supplied`, `sony-equipment-specs`: bestätigt für private, nichtkommerzielle Nutzung; Weitergabe nicht geklärt, nicht im Release |
| Sony-Profilwerte gegen Datenblatt prüfen | CAM-001 (P2) | vor einem Release |
| Open-Meteo bei kommerzieller Nutzung | MET-001 (P4) | Abonnement nötig |
| Protomaps-Grundkarte und -Schriften | P2 Etappe 4/5 | im P2-Bericht als offen geführt; Register-Stand vor Release prüfen |
| Meteorstromliste erneuern | AST-007 (P4) | Tabelle gilt für 2027 |
| Datensatzeigene Bedingungen der BAFU-Schutzgebiete auf geocat.ch prüfen | P7 D4, ADR-0047 | vor einem Release; bisher nur die allgemeinen Bedingungen der Geodienste gelesen |

## 4. Funktionsumfang, bewusst zurückgestellt

| Punkt | Herkunft | Hinweis |
|---|---|---|
| GPS auf dem Desktop | GEO-002 (P2) | auf Android mit P6 vorhanden |
| Sichtkegel und Kartenrotation | GEO-004 / UX (P2) | nur vorgemerkt |
| Punkte gezeichneter Formen verschieben, Formen je Projekt und exportieren | GEO-002 (P7 C2) | Orte (C1) sowie Linien und Flächen (C2) sind umgesetzt |
| Kalender und Vergleich im Ranking | SRCH-003 (P2) | Rangliste und Karte vorhanden |
| Erreichbarkeit als Suchbedingung | SRCH-002 (P2) | laut P2-Übersicht teilweise offen |
| Kometen und Satelliten im Sucher verfolgen | AST-005 (P7 C3) | Sonne, Mond, gewähltes Objekt und Planeten sind mit C3 umgesetzt |
| Echte Nebelumrisse; Deep-Sky-Objekt im Projekt speichern | AST-006 (P3) | heute Ellipse |
| Sync verschlüsselt und im Hintergrund; Versionen für Einträge der Sammlung | PRJ-003 (P7 C4) | Projekte und eigene Sammlung werden auf Knopfdruck abgeglichen, unverschlüsselt |
| Satellitenblitze/-züge, Kometen mit Störungsrechnung und Schweiflänge, Mondrand nicht kugelförmig | AST-007 (P4) | Genauigkeit der Quellen |
| PDF/A mit eingebetteten Schriften; KML-Höhen beim Import | PRJ-002 (P4) | |
| Wetter: Klimatologie, Export, Wetterbild im Sucher, Geländehöhe statt Modellgelände | MET-001/004 (P4) | Entscheid 2026-12-18: nur Hinweis |
| Seeing-Datenquelle | MET-002 (P4) | bleibt «keine Angabe» |

## 5. Qualität und Betrieb

| Punkt | Herkunft | Hinweis |
|---|---|---|
| Secret-Scanning in `npm run verify` | HANDOVER, NFR-07 | geprüft: fehlt |
| `cargo audit` in `npm run verify` | HANDOVER, NFR-07 | einmal am 2026-12-19 ausgeführt (0 Schwachstellen), läuft nicht automatisch; `chrono` und `chrono-tz` gelten als nicht gepflegt |
| Performance: schwächere Grafik, Mehrmonitor-Last, Karte mit Linien und Flächen | P5-Messreihe | Suchkern, 3D, Karte und App-Start sind gemessen |
| Neue Modelle und Kataloge: Gate-Prüfung vor dem Fixieren der Performancebudgets | NFR-03 | Benchmark vor Fixierung |
| Schwellen der fotografischen Chancen, Höhenwind, Transparenz mit eigenen Beobachtungen kalibrieren | MET-002/003 (P4) | heute Annahmen |
| Schwellen des Vertrauensindikators (Mobile) am Gerät prüfen | VIS-006 (P6) | heute gesetzt, nicht gemessen |
| Geoid-Umrechnung in der Android-App am Gerät prüfen | P7 D1 | bisher nur durch Tests im Kern und in der Desktop-App geprüft |
| LV95 gegen amtliche Kontrollpunkte (mm-Niveau) | HANDOVER | bisher ≈ 1 m gegen Näherungsformeln |
| Schaltsekundentabelle erneuern | Kern | gültig bis 2027-06-28 (geprüft) |
| Zeitplan für die Datensicherung (FreeFileSync) | HANDOVER | läuft nur von Hand |
| Eigener Abschlussbericht P2 | – | nur Etappenberichte vorhanden (geprüft) |

## 6. Bewusst belassen (kein Backlog)

Milchstrasse schematisch (Band ±10°, Entscheid 2026-12-15); Pupillenmassstab, Fisheye und Zenit-/Nadir-Sonderaufnahmen (CAL-001/004);
keine Unterprojekte und keine Bildvorschau der Fotos (PRJ-001); Objektivverzeichnung nur aus eigenen Profilwerten (VIS-002).
