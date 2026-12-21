# Backlog – zurückgestellte und offene Punkte

Stand: 2026-12-18, nach Abnahme P4. Zusammengestellt aus den Abschlussberichten und Übersichten von P1 bis P4, dem Pflichtenheft und HANDOVER.
Nicht erneut am Code geprüft. «Freigabe» heisst: braucht vor Beginn eine ausdrückliche Freigabe des Auftraggebers (Download, neuer Anbieter oder neue Bibliothek).

## 1. Phase P5 (Pflichtenheft, MUSS; [Übersicht](p5-uebersicht.md))

| ID | Titel | Hinweis |
|---|---|---|
| VIS-003 | 3D-Szenen und Licht | **Relief und Licht umgesetzt (2026-12-19)**, [Bericht](p5-etappe2-bericht.md); offen: Satellitentextur, Atmosphäre, Kamerafahrten und Wege, Gelände-LOD, Hindernisse in 3D |
| VIS-005 | Foto-Overlay und Kalibrierung | **Etappe 1 umgesetzt (2026-12-19)**, [Bericht](p5-etappe1-bericht.md); offen: Speichern im Projekt, Ausrichtung in die Planung übernehmen |
| VIS-006 | Mobile AR | **mit P6 abgenommen (2026-12-21), Restumfang im Bericht** ([Abschlussbericht](p6-abschlussbericht.md)), [Übersicht](p6-uebersicht.md), [ADR-0043](adr/0043-mobile-ar-android.md); native Android-App |
| SRCH-005 | Natürlichsprachliche Planung | **Wunsch → Suchfilter mit lokalem Modell umgesetzt**, [Bericht 7](p5-etappe7-bericht.md); KI liefert keine Ephemeriden; offen: Online-Anbieter |
| SEC-002 | Plugins | **Katalog und Wetter umgesetzt, in Himmelssuche und Wetterbereich eingebunden (2026-12-19)**, [Bericht 3](p5-etappe3-bericht.md), [Bericht 4](p5-etappe4-bericht.md); Karten- und Rechner-Provider umgesetzt ([Bericht 6](p5-etappe6-bericht.md)); offen: Signatur/Vertrieb |
| AI-001 | Hybrid-KI | lokaler Teil (Intent-Parsing) umgesetzt; offen: Erklärungen, Online-Modelle mit Kosten- und Datenschutzkontrolle (Schlüsselablage aus P4 vorhanden) |

Exit-Kriterium P5: plattformspezifische Abnahme und Sicherheitsprüfung.

## 2. Plattformen

| Punkt | Stand | Hinweis |
|---|---|---|
| macOS, Android, iOS (NFR-01) | nur Windows gebaut und getestet | Plattform-Spikes in P0 bewusst ausgelassen (K-3); Plattformmatrix pro Release fehlt |
| Schlüsselablage | nur Windows (Anmeldeinformationsverwaltung) | je Plattform ein eigener Zugang nötig |
| Benachrichtigungen | nur in der App und über den Kalender | Windows-Infocenter nicht angebunden |

## 3. Daten und Lizenzen (Freigabe nötig)

| Punkt | Herkunft | Hinweis |
|---|---|---|
| swisstopo-Daten, automatische Regionalwahl | GEO-005 (P1) | Lizenz offen; eigene Download-Freigabe |
| swisstopo-Gebäude | TER-004 (P3) | OSM-Gebäudehöhen meist geschätzt (10 m) |
| Geoidgitter EGM2008 | K-10 (P1/P2) | Entscheid «später»; Warnung `HEIGHT_NOT_TRANSFORMED` bleibt |
| Gaia-Auszug (Sterne schwächer als Hipparcos) | AST-005 (P3) | neuer Download |
| Falchi-Atlas mit echter Datei prüfen | AST-008 (P3) | GFZ gibt ihn nur auf Anfrage frei; Anfrage durch den Auftraggeber |
| Weitere Kartenebenen: Luftbild, Lichtverschmutzung, Schutzgebiete, eigene Annotationen | GEO-001 (P1/P2) | neue Anbieter, Lizenzprüfung |
| Weitergabe (Release) der fünf in P4 bestätigten Quellen | EXT-002 | `celestrak-gp`, `mpc-comet-elements`, `xml-schemas-gpx-kml`, `iers-eop-user-supplied`, `sony-equipment-specs`: bestätigt für private, nichtkommerzielle Nutzung; Weitergabe nicht geklärt, nicht im Release |
| Sony-Profilwerte gegen Datenblatt prüfen | CAM-001 (P2) | vor einem Release |
| Open-Meteo bei kommerzieller Nutzung | MET-001 (P4) | Abonnement nötig |
| Protomaps-Grundkarte und -Schriften | P2 Etappe 4/5 | im P2-Bericht als offen geführt; Register-Stand vor Release prüfen |
| Meteorstromliste erneuern | AST-007 (P4) | Tabelle gilt für 2027 |

## 4. Funktionsumfang, bewusst zurückgestellt

| Punkt | Herkunft | Hinweis |
|---|---|---|
| GPS | GEO-002 (P2) | «später (mit Mobile)» |
| Sichtkegel und Kartenrotation, zweite Karte als eigenes Fenster | GEO-004 / UX (P2) | nur vorgemerkt |
| Favoriten, Linien/Polygone, Notizen, Suchhistorie | GEO-002 (P1/P2) | in P2 Etappe 5 nicht umgesetzt |
| Kalender und Vergleich im Ranking | SRCH-003 (P2) | Rangliste und Karte vorhanden |
| Erreichbarkeit als Suchbedingung | SRCH-002 (P2) | laut P2-Übersicht teilweise offen |
| «Objekt folgen» im Sucher | AST-005 (P3) | |
| Echte Nebelumrisse; Deep-Sky-Objekt im Projekt speichern | AST-006 (P3) | heute Ellipse |
| Profil-Sync (Profile und Vorlagen zwischen Geräten) | PRJ-003 (P4) | heute nur Projekte, Sync auf Knopfdruck, unverschlüsselt |
| Satellitenblitze/-züge, Kometen mit Störungsrechnung und Schweiflänge, Mondrand nicht kugelförmig | AST-007 (P4) | Genauigkeit der Quellen |
| PDF/A mit eingebetteten Schriften; KML-Höhen beim Import | PRJ-002 (P4) | |
| Wetter: Klimatologie, Export, Wetterbild im Sucher, Geländehöhe statt Modellgelände | MET-001/004 (P4) | Entscheid 2026-12-18: nur Hinweis |
| Seeing-Datenquelle | MET-002 (P4) | bleibt «keine Angabe» |

## 5. Qualität und Betrieb

| Punkt | Herkunft | Hinweis |
|---|---|---|
| Schwellen der fotografischen Chancen, Höhenwind, Transparenz mit eigenen Beobachtungen kalibrieren | MET-002/003 (P4) | heute Annahmen |
| LV95 gegen amtliche Kontrollpunkte (mm-Niveau) | HANDOVER | bisher ≈ 1 m gegen Näherungsformeln |
| `cargo audit` und Secret-Scanning in `npm run verify` | HANDOVER, NFR-07 | fehlen noch |
| Zeitplan für die Datensicherung (FreeFileSync) | HANDOVER | läuft nur von Hand |
| Eigener Abschlussbericht P2 | – | nur Etappenberichte vorhanden |
| Neue Modelle und Kataloge: Gate-Prüfung vor dem Fixieren der Performancebudgets | NFR-03 | Benchmark vor Fixierung |

## 6. Bewusst belassen (kein Backlog)

Milchstrasse schematisch (Band ±10°, Entscheid 2026-12-15); Pupillenmassstab, Fisheye und Zenit-/Nadir-Sonderaufnahmen (CAL-001/004);
keine Unterprojekte und keine Bildvorschau der Fotos (PRJ-001); Objektivverzeichnung nur aus eigenen Profilwerten (VIS-002).
