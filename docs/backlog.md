# Backlog – zurückgestellte und offene Punkte

Stand: 2026-12-21, nach Abschluss P7. Alle Phasen P1 bis P7 sind abgenommen; in P7 wurde D5 (Gaia-Auszug) zurückgestellt ([P7-Übersicht](p7-uebersicht.md)). Zusammengestellt aus den Abschlussberichten und Übersichten, dem Pflichtenheft und HANDOVER.
«Geprüft» heisst: am 2026-12-21 mit einer Suche im Code bestätigt; alle anderen Punkte sind aus den Berichten übernommen. «Freigabe» heisst: braucht vor Beginn eine ausdrückliche Freigabe des Auftraggebers (Download, neuer Anbieter oder neue Bibliothek).

## 1. Teilweise erfüllte Anforderungen (Restumfang aus [P5](p5-abschlussbericht.md) und [P6](p6-abschlussbericht.md))

| ID | Thema | Offen |
|---|---|---|
| VIS-003 | 3D-Szenen und Licht | Umgesetzt in [P8](p8-uebersicht.md) (V1 bis V5 abgenommen). Grenzen: Luftbild nur Schweiz; Sichtweite von Hand statt aus der Prognose; Fahrten ohne Videoaufnahme |
| VIS-006 | Mobile AR (Android) | Genauigkeit am Gerät: Messmodus «Messen …» seit 23.12.2026 gebaut (Ziel antippen, Fehler roh und nachkalibriert, Streuung Mitte gegen Rand, Standortbeitrag, Teilen); die Messreihe im Feld und die Schwellen daraus stehen aus; automatische Tests der Android-Oberfläche. Linsenverzeichnung seit 23.12.2026: Modell im Kern (wie VIS-002), Kamera-Angaben (entzerrt das Gerät selbst? Koeffizienten) und Regler «Verzeichnung …»; Handtest steht aus, ob die Gerätekoeffizienten stimmen (Umrechnung aus Camera2 ungeprüft am Gerät). Verwaltung der geladenen Kacheln seit 23.12.2026 («Gelände verwalten …»: Anzeige, nicht gebrauchte oder alle löschen; Handtest steht aus). Kompass seit 23.12.2026: Knopf «Kompass …» mit laufender Anleitung bis «gut», Versatz der Nachkalibrierung bleibt über das Beenden der App erhalten (mit Datum), Feldstärke mit Warnung ab 25 % Abweichung (Handtest steht aus) |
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
| Höhenbezug LN02 genau (CHGeo2004), automatische Regionalwahl | GEO-005 (P1) | swissALTI3D 2 m ist seit P9 H1–H3 da (ADR-0056 Entwurf); Lizenz von swissALTI3D am 23.12.2026 bestätigt, Quellenangabe «© swisstopo» wird in Sucher und Ergebnisdetails angezeigt; Umrechnung LN02/LHN95 mit CHGeo2004 ist seit dem 23.12.2026 da (ADR-0059); die Kacheln bleiben im Rahmen EGM2008 (Abweichung höchstens 0,81 m gemessen); offen: automatische Regionalwahl. Die Landeskarte ist seit P9 als Online-Ebene da. Das Luftbild ist seit P7 D2 online vorhanden |
| swisstopo-Oberfläche (swissSURFACE3D), Rest | TER-004 (P3) | Ebene «Oberfläche» in Silhouette, Sucher und Panorama sowie Download in der App stehen (ADR-0056, Nachtrag). Sichtlinie zum Ziel prüft sie seit 22.12.2026 ebenfalls. 3D-Ansicht zeigt sie seit 23.12.2026 als Säulen zu 8 m (bis 1 km). Rechenzeit gemessen am 23.12.2026 (ADR-0056, Nachtrag): Silhouette 30–40 ms im Entwicklungsbau, genügt, Umkreis 1,5 km bleibt. Es fehlt: echter Download über den Katalog (Handtest), Lizenzbestätigung |
| Umrechnung LN02/LHN95 (CHGeo2004) | ADR-0004 | Umgesetzt, Handtest steht aus (ADR-0059); EGM2008 ist mit P7 D1 umgesetzt |
| Gaia-Auszug (Sterne schwächer als Hipparcos) | AST-005 (P3) | Zurückgestellt 2026-12-21 (P7 D5); Lizenz CC BY-NC 3.0 IGO |
| Kartenebenen: Schutzgebiete ausserhalb der Schweiz und Angaben per Klick; Luftbild ausserhalb der Schweiz | GEO-001 (P1/P2) | zurückgestellt am 23.12.2026, Stand in docs/p9-ausland-bedingungen.md: BD ORTHO (Frankreich) hat die Licence Ouverte 2.0, aber WMTS-Zugang, Host und Quellenangabe sind offen; Natura 2000 (EEA) nur privat nutzbar, Dienst lehnt Abrufe mit 403 ab; Luftbild DE, AT, IT und LI ungeklärt. Neue Anbieter erst nach Freigabe. Luftbild Schweiz, NASA-Nachtlichter und Schutzgebiete Schweiz sind mit P7 D2–D4 vorhanden |
| Weitergabe (Release) der fünf in P4 bestätigten Quellen | EXT-002 | `celestrak-gp`, `mpc-comet-elements`, `xml-schemas-gpx-kml`, `iers-eop-user-supplied`, `sony-equipment-specs`: bestätigt für private, nichtkommerzielle Nutzung; Weitergabe nicht geklärt, nicht im Release |
| Sony-Profilwerte gegen Datenblatt prüfen | CAM-001 (P2) | Erledigt am 23.12.2026: Werte vom Auftraggeber als korrekt bestätigt, Profile als «geprüft» gekennzeichnet. Bildkreis seit demselben Tag als optionales Objektivfeld mit Warnung. Weitergabe der Sony-Werte: siehe EXT-002 |
| Open-Meteo bei kommerzieller Nutzung | MET-001 (P4) | Abonnement nötig |
| Protomaps-Grundkarte und -Schriften | P2 Etappe 4/5 | im P2-Bericht als offen geführt; Register-Stand vor Release prüfen |
| Meteorstromliste erneuern | AST-007 (P4) | Tabelle ist der IMO-Kalender 2027 und gilt damit bis Ende 2027 (geprüft 23.12.2026: nichts fällig). Fällig, sobald die IMO den Kalender 2028 veröffentlicht (Herbst 2027); die Maxima hängen an der Sonnenlänge und bleiben auch in anderen Jahren gültig |
| Datensatzeigene Bedingungen der BAFU-Schutzgebiete auf geocat.ch prüfen | P7 D4, ADR-0047 | vor einem Release; bisher nur die allgemeinen Bedingungen der Geodienste gelesen |

## 4. Funktionsumfang, bewusst zurückgestellt

| Punkt | Herkunft | Hinweis |
|---|---|---|
| GPS auf dem Desktop | GEO-002 (P2) | auf Android mit P6 vorhanden |
| Versionen und Papierkorb für Einträge der Sammlung; Schlüsselwechsel des verschlüsselten Sync-Ordners | PRJ-003 (P9) | Umgesetzt und abgenommen (ADR-0058) |
| Satellitenblitze/-züge, Kometen mit Störungsrechnung und Schweiflänge, Mondrand nicht kugelförmig | AST-007 (P4) | Genauigkeit der Quellen |
| PDF/A mit eingebetteten Schriften; KML-Höhen beim Import | PRJ-002 (P4) | |
| Wetter: Klimatologie, Export, Wetterbild im Sucher, Geländehöhe statt Modellgelände | MET-001/004 (P4) | Entscheid 2026-12-18: nur Hinweis |
| Seeing-Datenquelle | MET-002 (P4) | bleibt «keine Angabe» |

## 5. Qualität und Betrieb

| Punkt | Herkunft | Hinweis |
|---|---|---|
| Secret-Scanning: Git-Vorgeschichte | NFR-07 | Mustersuche und `cargo audit` laufen in `npm run verify` |
| `chrono` und `chrono-tz` (RUSTSEC-2026-0543 und -0555, «nicht mehr gepflegt», keine Sicherheitslücke) | NFR-07 | Bewusst belassen (Entscheid 23.12.2026): `sgp4` 2.4.0 hängt fest von `chrono` ab und zeigt es in seinen Schnittstellen, ein Umbau unseres Codes beseitigt die Warnung also nicht; ein Ersatz von `chrono-tz` allein (z. B. durch `jiff`) brächte zwei Zeitbibliotheken nebeneinander. Neu prüfen, wenn eine `sgp4`-Version ohne `chrono` erscheint, `chrono` einen gepflegten Nachfolger bekommt oder eine Sicherheitslücke gemeldet wird |
| Performance: schwächere Grafik, Mehrmonitor-Last, Karte mit Linien und Flächen | P5-Messreihe | Suchkern, 3D, Karte und App-Start sind gemessen |
| Geländespeicher der App (swissALTI3D) | P9, 23.12.2026 | Gelöst durch eine grobe Stufe: fein (2 m) nur bis 5 km um den Vorladeort (Rahmen 240 MB), weiter weg Höchstwerte aus 4 × 4 Zellen (8 m, rund 16 KB je Kachel). Offen: bei sehr vielen Kacheln (über etwa 10 000) wachsen die groben Fassungen auf Hunderte MB; das Gelände jenseits 5 km liegt im Mittel 2,6 m zu hoch (Horizont in der Ferne bis etwa 0,1° zu hoch) |
| Neue Modelle und Kataloge: Gate-Prüfung vor dem Fixieren der Performancebudgets | NFR-03 | Benchmark vor Fixierung |
| Schwellen der fotografischen Chancen, Höhenwind, Transparenz mit eigenen Beobachtungen kalibrieren | MET-002/003 (P4) | heute Annahmen |
| Schwellen des Vertrauensindikators (Mobile) am Gerät prüfen | VIS-006 (P6) | heute gesetzt, nicht gemessen |
| Geoid-Umrechnung in der Android-App am Gerät prüfen | P7 D1 | bisher nur durch Tests im Kern und in der Desktop-App geprüft |
| LV95 gegen amtliche Kontrollpunkte (mm-Niveau) | HANDOVER | bisher ≈ 1 m gegen Näherungsformeln |
| Schaltsekundentabelle erneuern | Kern | Eingebaut ist IERS Bulletin C 72 (2026-07), gültig bis 2027-06-28 (geprüft 23.12.2026: nichts fällig). Fällig mit dem nächsten Bulletin C im Januar 2027 oder spätestens Juni 2027; die App aktualisiert sie auf Wunsch online (Daten, «Schaltsekunden aktualisieren») |
| Zeitplan für die Datensicherung (FreeFileSync) | HANDOVER | läuft nur von Hand |
| Eigener Abschlussbericht P2 | – | Erledigt am 23.12.2026: [p2-abschlussbericht.md](p2-abschlussbericht.md) |

## 6. Bewusst belassen (kein Backlog)

Milchstrasse schematisch (Band ±10°, Entscheid 2026-12-15); Pupillenmassstab, Fisheye und Zenit-/Nadir-Sonderaufnahmen (CAL-001/004);
keine Unterprojekte und keine Bildvorschau der Fotos (PRJ-001); Objektivverzeichnung nur aus eigenen Profilwerten (VIS-002).

**Gestrichen auf Entscheid des Auftraggebers (2026-12-21):** Lichtverschmutzung aus dem Falchi-Atlas (Kartenebene und Prüfung mit der echten Datei; der
vorhandene Import bleibt im Programm, ist aber weiterhin nur mit Testdaten geprüft); signierte Android-App (die App wird nur privat benutzt, die
Debug-APK genügt); macOS und iOS (NFR-01).
