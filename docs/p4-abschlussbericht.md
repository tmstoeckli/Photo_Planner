# P4 – Abschlussbericht und Abnahmeprotokoll

Auftrag: «Abschlussbericht erstellen» (2026-12-18). P4 laut Pflichtenheft: **Wetter, Ereignisse, Satelliten, Kometen, Projektworkflow, Exporte**,
alle Anforderungen der Zielphase P4 als MUSS. Ausgangskriterium: **Datenalterung und Lizenzprüfung funktionieren**.
Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).

**Stand:** Alle acht Etappen sind abgenommen (Handtests bestanden, ADR-0029 bis ADR-0036 freigegeben, committet und gepusht, 2026-12-18).
Dieser Bericht fasst zusammen und belegt das Ausgangskriterium. **P4 abgenommen am 2026-12-18** (Abschnitt 6).

## 1. Abnahmematrix der P4-Anforderungen

| ID | Abnahmekriterium (Pflichtenheft) | Erfüllt durch | Nachweis | Status |
|---|---|---|---|---|
| AST-003 | automatische Ereignisfindung mit dokumentierter numerischer Suchauflösung | Planeten (SOFA `plan94`), Oppositionen, Konjunktionen, Bedeckungen, Transite, frei definierte Winkelabstände (Etappe 1) | [Etappe 1](p4-etappe1-bericht.md), [ADR-0029](adr/0029-planeten-ereignisse.md); Referenz gegen JPL Horizons | erfüllt |
| AST-007 | Ereignisdetails nennen Ephemeridenbasis und Aktualitätsgrenzen; veraltete TLE werden gewarnt | Satelliten (SGP4 mit Altersregeln 3/14 Tage), Kometen, Meteorströme, Mondkonstellationen (Etappe 5; Finsternisse stammen aus P3) | [Etappe 5](p4-etappe5-bericht.md), [ADR-0033](adr/0033-satelliten-kometen-meteore-mond.md); `tle_package_with_age_rules` | erfüllt |
| SRCH-004 | Abbruch stoppt die Berechnung ohne Projektkorruption | Aufträge in eigener Tabelle, Abschnitte mit Transaktion je Abschnitt, Fortsetzen, Erinnerungen (Etappe 3) | [Etappe 3](p4-etappe3-bericht.md), [ADR-0031](adr/0031-suchauftraege-hintergrund.md) | erfüllt |
| MET-001 | Anbieter, Modelllauf, Gültigkeitszeit und Lizenzstatus sichtbar | Open-Meteo mit ICON-CH1/CH2, ECMWF IFS, GFS; Modellvergleich, Horizont je Modell, Nebelobergrenze als Spanne (Etappe 6) | [Etappe 6](p4-etappe6-bericht.md), [ADR-0034](adr/0034-wetter-modellvergleich-horizont.md) | erfüllt |
| MET-002 | keine Scheingenauigkeit bei fehlenden Seeing-Daten | Seeing immer «keine Angabe»; Wolken, Wind, Höhenwind, Transparenz getrennt und als Hinweis beschriftet (Etappe 7) | [Etappe 7](p4-etappe7-bericht.md), [ADR-0035](adr/0035-astrowetter-chancen.md); `seeing_is_never_estimated` | erfüllt |
| MET-003 | als Wahrscheinlichkeit/Chance mit Begründung gekennzeichnet | fünf Chancen als Stufe mit Begründung je Modell und Modellübereinstimmung (Etappe 7) | `sun_events_and_chances_of_19_december`, `models_are_combined_with_their_agreement` | erfüllt |
| MET-004 | ausserhalb des Prognosehorizonts keine konkrete Wettervorhersage | Einordnung Vor der Prognose / Kurzfrist / Mittelfrist / Keine Vorhersage; Offline-Prognose mit Ablaufdatum (Etappe 6) | `beyond_the_last_model_there_is_no_concrete_forecast`, `the_forecast_is_stored_with_stand_expiry_and_age_rules` | erfüllt, **mit Abweichung** (Abschnitt 3) |
| PRJ-002 | Export/Import-Roundtrip; GPS- und Kalenderdaten gegen Referenz geprüft | JSON mit Hülle und SHA-256, GPX, KML, CSV, ICS, PDF, PNG/JPEG (Etappe 2) | [Etappe 2](p4-etappe2-bericht.md), [ADR-0030](adr/0030-import-export.md) | erfüllt |
| PRJ-003 | simulierter Konflikt und Backup-Restore ohne stillen Datenverlust | Versionen, Papierkorb, tägliche Sicherung mit Wiederherstellung, Ordner-Sync mit Dreiwegevergleich (Etappe 8) | [Etappe 8](p4-etappe8-bericht.md), [ADR-0036](adr/0036-sicherung-sync-versionen.md); `safety_sync.rs` (16 Tests) | erfüllt |
| OFF-003 | abgelaufene Daten sind sichtbar und aktualisierbar | Datenübersicht mit Alter, Gültigkeit, Ersatz, Aktualisierung und Protokoll (Etappe 4; TLE, Kometen, Wetter ab Etappe 5/6) | siehe Abschnitt 4 | erfüllt |
| EXT-001 | Test mit erschöpftem Kontingent zeigt einen verständlichen Ersatz | Dienste mit Freigabe, Tageskontingent, Kostenwarnung, Schlüssel in der Windows-Anmeldeinformationsverwaltung (Etappe 4) | [ADR-0032](adr/0032-datenlebenszyklus-dienste-schluessel.md); `exhausted_quota_names_the_fallback` | erfüllt |

## 2. Etappen und Commits

| Etappe | Inhalt | ADR | Commit |
|---|---|---|---|
| 1 | Planeten und Planetenereignisse | [0029](adr/0029-planeten-ereignisse.md) | `d8b3bcf` |
| 2 | Import und Export | [0030](adr/0030-import-export.md) | `325c047`, `845c64b` |
| 3 | Suche im Hintergrund | [0031](adr/0031-suchauftraege-hintergrund.md) | `e1ee4f3` |
| 4 | Datenlebenszyklus und Schlüsselablage | [0032](adr/0032-datenlebenszyklus-dienste-schluessel.md) | `70139b9` |
| 5 | Satelliten, Kometen, Meteorströme, Mondkonstellationen | [0033](adr/0033-satelliten-kometen-meteore-mond.md) | `9601898` |
| 6 | Wetter | [0034](adr/0034-wetter-modellvergleich-horizont.md) | `d0c41e1` |
| 7 | Astrowetter und fotografische Chancen | [0035](adr/0035-astrowetter-chancen.md) | `4af560a` |
| 8 | Synchronisation und Sicherung | [0036](adr/0036-sicherung-sync-versionen.md) | `46f4991` |

**Neue Daten in P4** (alle nach Freigabe des Auftraggebers, im Lizenzregister): XML-Schemas für GPX/KML (4 Dateien, Etappe 2), IERS `Leap_Second.dat`
(Etappe 4), CelesTrak-GP-Elemente und MPC-Kometenbahnen, IMO-Meteorstromliste 2027 als Zahlenwerte (Etappe 5), Open-Meteo-Prognosen (Etappe 6 und 7). Referenzen
zur Prüfung unter `tests/reference/golden/P4-*`. **Neue Bibliothek:** nur `sgp4` 2.4.0 (MIT, Etappe 5); alle weiteren Etappen kamen ohne neue Bibliothek aus
(PDF-Schreiber und Schlüsselablage über `windows-sys` im Bestand; `sha2` und `tempfile` nur in weiteren Crates). **Neue Online-Dienste:** `open-meteo`,
`celestrak-gp`, `mpc-comet-elements`, jeweils mit Freigabe und Tageskontingent.

**Umfang der Prüfung (Stand dieses Berichts):** `npm run verify` mit allen 6 Prüfungen grün; Rust 446 Tests, Vitest 94 + 188.

## 3. Abweichungen und bekannte Einschränkungen

Die Abnahmekriterien sind erfüllt. Folgende Punkte gehen über die Kriterien hinaus oder sind bewusst vereinfacht; Einzelheiten in den Etappenberichten.

| ID | Nicht umgesetzt oder vereinfacht | Grund | Vorschlag |
|---|---|---|---|
| MET-004 | Langfristig keine Klimatologie, nur Hinweis «keine konkrete Wettervorhersage»; keine Wahrscheinlichkeiten und keine Ensemble-Spanne | Entscheid 2026-12-18 («nur Hinweis, keine Prognose»); vier Modelle sind kein Ensemble | belassen oder eigene Klimadaten später anfragen |
| MET-001 | Nebelobergrenze nur für ECMWF und GFS (ICON liefert keine Druckflächen) und nur als grobe Spanne; Prognose gilt für das Modellgelände, nicht für die Geländehöhe | Datenlage der Modelle | belassen |
| MET-002/003 | Schwellen der Chancen, des Höhenwind- und des Transparenz-Hinweises sind Annahmen, nicht an Beobachtungen kalibriert; Seeing hat keine Datenquelle; Alpenglühen und Gegenlicht ohne Horizont aus dem Gelände | Entscheid «keine Angabe + Indikatoren»; Schwellen offengelegt (ADR-0035) | mit eigenen Beobachtungen kalibrieren |
| PRJ-003 | Abgeglichen werden nur Projekte (Profile, Vorlagen über die Sicherungen geschützt); Abgleich auf Knopfdruck; Dateien unverschlüsselt | Entscheid 2026-12-18; Umfang | Profil-Sync als Backlog |
| AST-007 | Satellitenhelligkeit nur mit eigener Standardhelligkeit, keine Blitze/Züge; Kometen ohne Störungsrechnung (Helligkeit 1–2 mag unsicher); Bedeckungen mit kugelförmigem Mondrand; Meteorströme für 2027, danach dieselben Werte | Genauigkeit der Quellen, Umfang | belassen; Stromliste jährlich erneuern |
| PRJ-002 | PDF ohne eingebettete Schriften (nicht PDF/A); KML-Höhen werden beim Import nicht übernommen; XML-Schemas nur als Testreferenz | Umfang; Lizenzbestätigung steht aus | belassen |
| SRCH-004 | Keine Benachrichtigung im Windows-Infocenter (keine neue Bibliothek); Erinnerung nur in der App und über den Kalender | keine neue Bibliothek | bei Bedarf anfragen |
| EXT-001 | Schlüsselablage nur unter Windows; derzeit braucht kein Dienst einen Schlüssel; Online-Karte (OpenFreeMap) wird nicht gezählt | Umfang | belassen |
| aus P3 | AST-005 Sterne schwächer als Hipparcos, AST-006 echte Nebelumrisse, TER-004 swisstopo-Gebäude (P4-Backlog aus P3) | Daten, eigene Freigaben | nicht in P4 begonnen; für P5 oder später vormerken |

## 4. Nachweis des Ausgangskriteriums

### 4.1 Datenalterung funktioniert

Jeder Datensatz mit Verfallsdatum erscheint in **einer** Datenübersicht (Einstellungen › Daten) mit Version, Zeitstempel, Gültigkeit, Zustand und Aktualisierung;
Regeln je Schicht in `pp_offline::lifecycle::assess` (ADR-0032), Aktualisierungsprotokoll in `datalog`.

| Datenart | Regel | Zustand sichtbar | Nachweis |
|---|---|---|---|
| Satelliten-TLE (CelesTrak) | Warnung ab 3 Tagen, abgelaufen ab 14 Tagen | aktuell / veraltet / abgelaufen, Altersangabe im Überflug | `tle_package_with_age_rules`; Handtest Etappe 5 |
| Kometenbahnen (MPC) | abgelaufen 1 Jahr nach der jüngsten Epoche (Störungen werden nicht gerechnet) | Zustand in der Datenübersicht, Epoche je Komet in der Tabelle | `comet_package`; Handtest Etappe 5 |
| Wetterprognose (Open-Meteo) | veraltet ab 12 h, abgelaufen nach 48 h nach dem Modelllauf; Zuordnung nach Ort (15 km) | Zustand und Warnhinweis im Wetterabschnitt und in der Datenübersicht; im Test: «abgelaufen ab …» | `the_forecast_is_stored_with_stand_expiry_and_age_rules`; Handtest Etappe 6, Schritt 2, 8 |
| Schaltsekunden (IERS) | läuft ab laut `File expires on`, eingebaute Tabelle auf neuen Stand | Zustand in der Datenübersicht, aktualisierbar | Tests `leap_seconds_package`; Handtest Etappe 4 |
| Offline-Pakete (Karten, Gelände, Sterne …) | je Paket Ablaufdatum aus dem Manifest | Zustand «läuft bald ab»/«abgelaufen», Aktualisieren füllt den Download-Manager | `lifecycle::tests::states_follow_the_rules`; Handtest Etappe 4 |
| Sicherungen (PRJ-003) | tägliche Sicherung, Aufbewahrung 7 Tage; Papierkorb 30 Tage | Liste mit Datum; Aufräumen beim Start | `the_daily_backup_is_written_once_and_old_ones_are_pruned` |

Abgelaufene Daten werden **nicht stillschweigend weiterverwendet**: Prognosen und Bahnen tragen ihre Altersangabe in jedem Ergebnis, abgelaufene Sätze lösen eine Warnung aus
und sind per Knopf aktualisierbar (online nach Bestätigung) oder ersetzbar (Datei).

### 4.2 Lizenzprüfung funktioniert

- **Register** `docs/register/data-sources.json`: 28 Quellen, **alle «cleared»**. Die fünf bis dahin offenen Einträge (`xml-schemas-gpx-kml`, `iers-eop-user-supplied`,
  `sony-equipment-specs`, `celestrak-gp`, `mpc-comet-elements`) hat der Auftraggeber am 2026-12-18 bestätigt (private, nichtkommerzielle Nutzung); die Weitergabe ist bei
  ihnen nicht geklärt, darum ist keiner davon im Release enthalten (`bundledInRelease` false).
- **Sperre im Build (EXT-002):** `scripts/check-data-register.mjs` ist Teil von `npm run verify`. Es prüft Pflichtfelder, dass keine Quelle mit Status ≠ «cleared» ausgeliefert
  wird, dass jede im Kern verwendete Quellen-ID im Register steht und dass jede Vertrags-Fixture ein Registereintrag hat. **Gegenprobe (2026-12-18):** `celestrak-gp` testweise auf
  «ausgeliefert» gestellt: das Skript meldet «wird ausgeliefert, Lizenzstatus ist aber 'open' – Release blockiert» (und «Weitergabe/Offline-Recht ist nicht 'yes'»);
  danach zurückgesetzt, Register unverändert, Prüfung grün.
- **Laufzeit:** Jeder Abruf im Kern läuft durch `providers::admit`; ein Server ohne Eintrag im Register wird abgewiesen (`hosts_map_to_register_ids`, Fehlercode `E_PROVIDER_UNKNOWN`).
  Online-Dienste brauchen eine Freigabe je Dienst, haben ein Tageskontingent und zeigen bei erschöpftem Kontingent den Ersatz (`exhausted_quota_names_the_fallback`).
- **Anzeige:** Die Modelltabelle des Wetters nennt Anbieter, Lizenz und Stand der Prüfung je Modell; Daten tragen ihre Namensnennung (Open-Meteo CC BY 4.0).
- **Bestätigungen in P4:** Lizenz von Open-Meteo und der Modelle am 2026-12-18 bestätigt (Register «cleared», nichtkommerzielle Nutzung; bei kommerzieller Nutzung wäre ein Abonnement nötig).

## 5. Offene Punkte (aus P2, P3 und P4)

1. ~~Lizenzregister, Status «open»~~: die fünf offenen Einträge am 2026-12-18 vom Auftraggeber bestätigt (Register «cleared»); die IMO-Meteorstromliste war schon freigegeben.
   Für eine Weitergabe (Release) wären `celestrak-gp`, `mpc-comet-elements`, `xml-schemas-gpx-kml` und `iers-eop-user-supplied` nochmals zu prüfen.
2. **Geoidgitter:** Entscheid «später» (aus P2/P3).
3. **Falchi-Atlas** (AST-008): Prüfung mit der echten Datei, sobald der Auftraggeber sie erhalten hat.
4. **Backlog aus P3** (AST-005 Gaia-Sterne, AST-006 Nebelumrisse, TER-004 swisstopo-Gebäude): nicht in P4 bearbeitet.
5. **Kalibrierung der Chancen-Schwellen** (MET-002/003) mit eigenen Beobachtungen; Profil-Sync zwischen Geräten (PRJ-003).

## 6. Abnahme

- Etappen 1–8: abgenommen am 2026-12-18 (Handtests und ADR-Freigaben, siehe die Etappenberichte).
- Förmliche Abnahme P4 durch den Auftraggeber: erteilt (2026-12-18).
