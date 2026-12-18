# P4 – Übersicht: Wetter, Ereignisse, Satelliten, Kometen, Projektworkflow, Exporte

Stand: 2026-12-18 (P4 abgenommen, alle acht Etappen; [Abschlussbericht](p4-abschlussbericht.md)). P3 ist abgeschlossen ([p3-abschlussbericht.md](p3-abschlussbericht.md)); die
Gestaltungs-Etappen G1 und G2 sind abgenommen und committet, G3 (gelöste Fenster) ist abgenommen (2026-12-18). Quelle der
Anforderungen: Pflichtenheft (Zielphase P4, alle MUSS). Ausgangskriterium P4 laut Pflichtenheft: **Datenalterung
und Lizenzprüfung funktionieren**.

## 1. Anforderungen in P4

| ID | Thema | Abnahmekriterium (Pflichtenheft) |
|---|---|---|
| AST-003 | Planeten und Konstellationen: Positionen, Helligkeiten, Entfernungen, Winkeldurchmesser, Oppositionen, Konjunktionen, Bedeckungen, Transite, frei definierte Winkelabstände | automatische Ereignisfindung mit dokumentierter numerischer Suchauflösung |
| AST-007 | Ereignisse: Finsternisse mit lokalen Kontaktzeiten, Meteorströme mit Radiant und unsicherer Aktivität, Kometen mit Bahnepochen, ISS/Satelliten mit Datenalter, besondere Mondkonstellationen | Ereignisdetails nennen Ephemeridenbasis und Aktualitätsgrenzen; veraltete TLE werden gewarnt |
| SRCH-004 | Suche im Hintergrund: mehrjährige Suchfenster, Fortschritt, Abbruch, Wiederaufnahme, Zwischenergebnisse, Auftragsverwaltung, Erinnerungen | Abbruch stoppt die Berechnung ohne Projektkorruption |
| MET-001 | Wetterdaten: konfigurierbare Quellen, Modellvergleich, Temperatur bis Nebelobergrenze, Prognosehorizont | Anbieter, Modelllauf, Gültigkeitszeit und Lizenzstatus sichtbar |
| MET-002 | Astrowetter: Seeing, Transparenz, Wolken, Wind getrennt; Unsicherheit | keine Scheingenauigkeit bei fehlenden Seeing-Daten |
| MET-003 | Fotografische Chancen: Nebelmeer, Alpenglühen, Wolkenlücken, Gegenlicht, dramatische Wolken | als Wahrscheinlichkeit/Chance mit Begründung gekennzeichnet |
| MET-004 | Zeitliche Verfügbarkeit: langfristig Astronomie/Klimatologie, mittelfristig Modelle, kurzfristig Prognosen; offline letzte Prognose mit Ablaufdatum | ausserhalb des Prognosehorizonts keine konkrete Wettervorhersage |
| PRJ-002 | Import und Export: JSON vollständig und versioniert; PDF, JPEG, PNG, GPX, KML, CSV, ICS mit eindeutigen CRS- und Zeitangaben | Export/Import-Roundtrip; GPS- und Kalenderdaten gegen Referenz geprüft |
| PRJ-003 | Synchronisation und Sicherung: lokal, Netzwerk, optional Cloud; Konflikterkennung, automatische Backups, Versionen, Wiederherstellung, Schutz vor versehentlichem Löschen | simulierter Konflikt und Backup-Restore ohne stillen Datenverlust |
| OFF-003 | Datenlebenszyklus: Versionen, Zeitstempel, Aktualisierungsprotokoll, Ersatzquellen, Warnungen für veraltete TLE/Wetter/Kometendaten, keine ungeprüften Lizenzverletzungen | abgelaufene Daten sind sichtbar und aktualisierbar |
| EXT-001 | API- und Kostenmanagement: Schlüssel im Schlüsselspeicher des Betriebssystems, Anbieterwechsel, Kontingente, Kostenwarnungen, Freigabe, Offline-Ersatz; keine Secrets im Code oder Export | Test mit erschöpftem Kontingent zeigt einen verständlichen Ersatz |

## 2. Entscheide des Auftraggebers (2026-12-18)

| Frage | Entscheid |
|---|---|
| Reihenfolge | **Ohne neue Daten zuerst**: Planeten, Import/Export, Suche im Hintergrund, Datenlebenszyklus und Schlüsselablage; danach die Etappen mit externen Diensten |
| Nutzung der App | **Privat, nicht-kommerziell**: Gratisangebote für nicht-kommerzielle Nutzung sind zulässig; die Bedingungen werden je Dienst geprüft und im Register festgehalten |
| Synchronisation (PRJ-003) | **Ordner-Sync**: automatische Sicherungen und Versionen lokal; Synchronisation über einen frei wählbaren Ordner (Netzlaufwerk oder Ordner eines Cloud-Clients) mit Konflikterkennung; kein eigener Cloud-Dienst, keine Konten |

## 3. Etappenplan (Vorschlag)

| Etappe | Inhalt | Anforderungen | Neue Daten / Bibliotheken |
|---|---|---|---|
| 1 | Planeten und Konstellationen: Positionen im Sucher und in Tabellen, Ereignisfindung (Opposition, Konjunktion, Bedeckung durch den Mond, Merkur-/Venustransit, frei definierte Winkelabstände) mit dokumentierter Suchauflösung | AST-003 | keine: SOFA `plan94` (Merkur–Neptun, ausgelegt für 1000–3000) ist in `sofars` schon vorhanden; Genauigkeit wird gegen JPL Horizons (Register: `jpl-horizons-de441`) geprüft |
| 2 | Import und Export: JSON (vollständig, versioniert, Roundtrip), GPX, KML, CSV, ICS, PDF-Bericht, Bilder | PRJ-002 | voraussichtlich keine; für PDF ggf. eine Bibliothek (Anfrage zu Etappenbeginn) |
| 3 | Suche im Hintergrund: Suchaufträge mit Fortschritt, Abbruch, Wiederaufnahme, Zwischenergebnissen, Verwaltung und Erinnerungen | SRCH-004 | keine |
| 4 | Datenlebenszyklus und Schlüsselablage: Datensätze mit Version, Zeitstempel und Ablauf, Aktualisierungsprotokoll, Ersatzquellen, Warnungen; API-Schlüssel in der Windows-Anmeldeinformationsverwaltung, Kontingente, Freigabe, Offline-Ersatz | OFF-003, EXT-001 | Bibliothek für die Windows-Anmeldeinformationsverwaltung (Anfrage zu Etappenbeginn) |
| 5 | Satelliten und Kometen, Meteorströme, besondere Mondkonstellationen | AST-007 | TLE/OMM (z. B. CelesTrak), Bahnelemente der Kometen (z. B. MPC oder JPL), Liste der Meteorströme (z. B. IMO); SGP4-Bibliothek – je Anfrage zu Etappenbeginn |
| 6 | Wetter: Quellen und Modellvergleich, Prognosehorizont, Offline-Prognose mit Ablaufdatum | MET-001, MET-004 | Wetterdienst(e), z. B. MeteoSchweiz Open Data, Open-Meteo – Lizenz und Bedingungen je Anfrage zu Etappenbeginn |
| 7 | Astrowetter und fotografische Chancen | MET-002, MET-003 | Seeing- und Transparenzdaten, falls verfügbar (sonst ausdrücklich «keine Angabe») |
| 8 | Synchronisation und Sicherung: automatische Sicherungen, Versionen, Wiederherstellung, Ordner-Sync mit Konflikterkennung, Schutz vor Löschen | PRJ-003 | keine |

Jeder Download, jeder neue Datenanbieter und jede neue Bibliothek wird zu Beginn der jeweiligen Etappe einzeln
beim Auftraggeber angefragt (mit Lizenz, Bedingungen und Grösse). Abschluss von P4 mit Nachweis, dass
Datenalterung (Etappe 4 mit 5 und 6) und Lizenzprüfung (Register, EXT-002) funktionieren.

### Stand der Etappen

| Etappe | Stand | Bericht |
|---|---|---|
| 1 Planeten und Konstellationen | abgenommen 2026-12-18 (Handtest bestanden, ADR-0029 freigegeben, committet) | [p4-etappe1-bericht.md](p4-etappe1-bericht.md) |
| 2 Import und Export | abgenommen 2026-12-18 (Handtest bestanden, ADR-0030 freigegeben, committet) | [p4-etappe2-bericht.md](p4-etappe2-bericht.md) |
| 3 Suche im Hintergrund | abgenommen 2026-12-18 (Handtest bestanden, ADR-0031 freigegeben, committet) | [p4-etappe3-bericht.md](p4-etappe3-bericht.md) |
| 4 Datenlebenszyklus und Schlüsselablage | abgenommen 2026-12-18 (Handtest bestanden, ADR-0032 freigegeben, committet) | [p4-etappe4-bericht.md](p4-etappe4-bericht.md) |
| 5 Satelliten, Kometen, Meteorströme, Mondkonstellationen | abgenommen 2026-12-18 (Handtest bestanden, ADR-0033 freigegeben, committet) | [p4-etappe5-bericht.md](p4-etappe5-bericht.md) |
| 6 Wetter | abgenommen 2026-12-18 (Handtest bestanden, ADR-0034 freigegeben, committet) | [p4-etappe6-bericht.md](p4-etappe6-bericht.md) |
| 7 Astrowetter und fotografische Chancen | abgenommen 2026-12-18 (Handtest bestanden, ADR-0035 freigegeben, committet) | [p4-etappe7-bericht.md](p4-etappe7-bericht.md) |
| 8 Synchronisation und Sicherung | abgenommen 2026-12-18 (Handtest bestanden, ADR-0036 freigegeben, committet) | [p4-etappe8-bericht.md](p4-etappe8-bericht.md) |
