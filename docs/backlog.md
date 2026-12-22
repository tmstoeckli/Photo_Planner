# Backlog – zurückgestellte und offene Punkte

Stand: 2026-12-21, nach Abschluss P7. Alle Phasen P1 bis P7 sind abgenommen; in P7 wurde D5 (Gaia-Auszug) zurückgestellt ([P7-Übersicht](p7-uebersicht.md)). Zusammengestellt aus den Abschlussberichten und Übersichten, dem Pflichtenheft und HANDOVER.
«Geprüft» heisst: am 2026-12-21 mit einer Suche im Code bestätigt; alle anderen Punkte sind aus den Berichten übernommen. «Freigabe» heisst: braucht vor Beginn eine ausdrückliche Freigabe des Auftraggebers (Download, neuer Anbieter oder neue Bibliothek).

## 1. Teilweise erfüllte Anforderungen (Restumfang aus [P5](p5-abschlussbericht.md) und [P6](p6-abschlussbericht.md))

| ID | Thema | Offen |
|---|---|---|
| VIS-003 | 3D-Szenen und Licht | Umgesetzt in [P8](p8-uebersicht.md) (V1 bis V5 abgenommen). Grenzen: Luftbild nur Schweiz; Sichtweite von Hand statt aus der Prognose; Fahrten ohne Videoaufnahme |
| VIS-006 | Mobile AR (Android) | Genauigkeit am Gerät vermessen; Linsenverzeichnung; Verwaltung der geladenen Kacheln; automatische Tests der Android-Oberfläche |
| SRCH-005, AI-001 | KI-Planung | Online-Anbieter mit Kosten- und Datenschutzkontrolle (Freigabe), Erklärung der Ergebnisse |
| SEC-002 | Plugins | Signatur und Vertrieb (geprüft: keine Signaturprüfung vorhanden) |

## 2. Auslieferung und Plattformen

| Punkt | Stand | Hinweis |
|---|---|---|
| Windows-Installationspaket (NSIS) | nicht gebaut; eingestellt in `tauri.conf.json` | Tauri lädt dafür das NSIS-Werkzeug (Freigabe) |
| Android (Desktop-Funktionsumfang) | nur die AR-App aus P6 | |
| Schlüsselablage | nur Windows (Anmeldeinformationsverwaltung) | je Plattform ein eigener Zugang nötig |
| Benachrichtigungen | nur in der App und über den Kalender | Windows-Infocenter nicht angebunden |

## 3. Daten und Lizenzen (Freigabe nötig)

| Punkt | Herkunft | Hinweis |
|---|---|---|
| swisstopo-Landeskarte, Höhenbezug LN02 genau (CHGeo2004), automatische Regionalwahl | GEO-005 (P1) | swissALTI3D 2 m ist seit P9 H1–H3 da (ADR-0056 Entwurf); offen: Lizenz von swissALTI3D ausdrücklich bestätigen, Umrechnung LN02/LHN95 (Geoid-Datei nicht gefunden), Landeskarte. Das Luftbild ist seit P7 D2 online vorhanden |
| swisstopo-Gebäude und Oberflächenmodell | TER-004 (P3) | OSM-Gebäudehöhen meist geschätzt (10 m); eigene Download-Freigabe |
| Umrechnung LN02/LHN95 (CHGeo2004) | ADR-0004 | EGM2008 ist mit P7 D1 umgesetzt; Schweizer Höhenbezüge bleiben unumgerechnet |
| Gaia-Auszug (Sterne schwächer als Hipparcos) | AST-005 (P3) | Zurückgestellt 2026-12-21 (P7 D5); Lizenz CC BY-NC 3.0 IGO |
| Kartenebenen: Schutzgebiete ausserhalb der Schweiz und Angaben per Klick; Luftbild ausserhalb der Schweiz | GEO-001 (P1/P2) | neue Anbieter, Lizenzprüfung. Luftbild Schweiz, NASA-Nachtlichter und Schutzgebiete Schweiz sind mit P7 D2–D4 vorhanden |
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
| swissALTI3D: 8 von 475 Kacheln unlesbar (LZW-Randblock) | GEO-005 (P9 H3) | Dateien sind in Ordnung (Prüfsumme stimmt); Behebung braucht neuere `tiff`-Version oder `weezl` als direkte Abhängigkeit (Freigabe). Dort gilt Copernicus |
| Gezeichnete Formen einem Projekt zuordnen | GEO-002 (P7 C2) | Zeichnen, Verschieben, Export und Import (GPX/KML) sind umgesetzt; die Formen liegen in der Bibliothek und gelten für alle Projekte (Projektdatei und Vertrag ändern sich dafür) |
| Echte Nebelumrisse | AST-006 (P3) | heute Ellipse |
| Versionen für Einträge der Sammlung; Schlüsselwechsel des verschlüsselten Sync-Ordners | PRJ-003 (P7 C4, P9) | Sync verschlüsselt und im Hintergrund sind umgesetzt (ADR-0057); neue Passphrase heisst heute: ausschalten und neu einschalten |
| Satellitenblitze/-züge, Kometen mit Störungsrechnung und Schweiflänge, Mondrand nicht kugelförmig | AST-007 (P4) | Genauigkeit der Quellen |
| PDF/A mit eingebetteten Schriften; KML-Höhen beim Import | PRJ-002 (P4) | |
| Wetter: Klimatologie, Export, Wetterbild im Sucher, Geländehöhe statt Modellgelände | MET-001/004 (P4) | Entscheid 2026-12-18: nur Hinweis |
| Seeing-Datenquelle | MET-002 (P4) | bleibt «keine Angabe» |

## 5. Qualität und Betrieb

| Punkt | Herkunft | Hinweis |
|---|---|---|
| Secret-Scanning: Git-Vorgeschichte; `chrono`/`chrono-tz` ersetzen | NFR-07 | Mustersuche und `cargo audit` laufen in `npm run verify`; die beiden Bibliotheken gelten als nicht gepflegt |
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

**Gestrichen auf Entscheid des Auftraggebers (2026-12-21):** Lichtverschmutzung aus dem Falchi-Atlas (Kartenebene und Prüfung mit der echten Datei; der
vorhandene Import bleibt im Programm, ist aber weiterhin nur mit Testdaten geprüft); signierte Android-App (die App wird nur privat benutzt, die
Debug-APK genügt); macOS und iOS (NFR-01).
