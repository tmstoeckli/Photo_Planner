# P4 Etappe 6 – Bericht (Wetter: Quellen, Modellvergleich, Prognosehorizont, Offline-Prognose, MET-001, MET-004)

Auftrag: P4 Etappe 6 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0034](adr/0034-wetter-modellvergleich-horizont.md) (**akzeptiert**).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfragen zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| Wetterdienst | **Open-Meteo** (neuer Datenanbieter; der gerundete Standort wird übertragen) |
| Modelle | **ICON-CH1, ICON-CH2 (MeteoSchweiz), ECMWF IFS, GFS (NOAA)** |
| Nebelobergrenze | **Schätzung aus Druckflächen** |
| Langfrist (MET-004) | **Nur Hinweis, keine Prognose** (keine Klimadaten) |

Downloads zur Etappe (freigegeben): Open-Meteo-Prognose für Bern (`forecast_bern.json`, 278 802 Byte) und die `meta.json`
der Modelle (`models.json`, 1176 Byte), abgerufen 2026-12-18 ~19:45 UTC, abgelegt unter
`tests/reference/golden/P4-08_weather/`; Skript `tests/reference/tools/fetch_openmeteo_p4_weather.py`. Keine neue Bibliothek
(neuer Crate `pp-weather` nutzt nur `serde`/`serde_json`). Register: `open-meteo` (Status **open**, nicht ausgeliefert, keine
kommerzielle Nutzung), Fehlercode `E_WEATHER`.

Beobachtungen beim Abruf, die den Umfang bestimmen (alle in der Antwort vom 2026-12-18 gemessen):

- **ICON-CH1/CH2 liefern keine Druckflächen**, ECMWF nur 1000/925/850/700 hPa, GFS alle acht. Die Nebelobergrenze gibt es deshalb nur für
  ECMWF und GFS; bei ICON steht ausdrücklich «keine Angabe», es wird nichts geschätzt.
- Sichtweite liefert nur GFS, die Nullgradgrenze ICON-CH1, ICON-CH2 und GFS.
- Horizonte (aus den Werten): ICON-CH1 bis 20.12. 00:00 UTC, ICON-CH2 bis 23.12. 06:00, ECMWF bis 02.01. 00:00, GFS bis 02.01. 23:00.

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| MET-001 konfigurierbare Quellen | Dienstliste `open-meteo` (Freigabe, Kontingent 60/Tag, Ersatz), Modelle in `pp_weather::MODELS` | Handtest 8; `providers`-Tests |
| MET-001 Modellvergleich | `Forecast::compare`: Wert je Modell, Streuung, «einig/uneinig/nur ein Modell» | `comparison_reports_spread_and_agreement`, `models_differ_in_the_morning_fog_of_18_december` |
| MET-001 Temperatur bis Nebelobergrenze | `pp_weather::fog` (Spanne aus Druckflächen) mit Temperaturprofil | 5 Einheitstests, `the_fog_top_is_an_estimate_…` (gegen Python-Rechnung auf den Rohdaten geprüft) |
| MET-001 Prognosehorizont | Horizont je Modell und insgesamt | `runs_and_horizons_of_the_four_models`, `every_model_ends_at_its_own_horizon` |
| **Anbieter, Modelllauf, Gültigkeitszeit, Lizenzstatus sichtbar** | Modelltabelle (Anbieter, Lizenz, Lauf, Zeitschritt, Horizont), Paketstand und Ablauf, Lizenzhinweis | Handtest 2–3, 8 |
| MET-004 Zeitliche Verfügbarkeit | `Forecast::regime`: Vor der Prognose, Vergangenheit, Kurzfrist (48 h), Mittelfrist, danach **keine konkrete Wettervorhersage** | `beyond_the_last_model_there_is_no_concrete_forecast`; Handtest 6 |
| **Offline letzte Prognose mit Ablaufdatum** | Paket `open-meteo.forecast.<ort>` mit Datenstand (jüngster Lauf), veraltet ab 12 h, abgelaufen nach 48 h; Zuordnung nach Ort (15 km) | `the_forecast_is_stored_with_stand_expiry_and_age_rules`; Handtest 3, 7 |
| Datenschutz | Standort auf 0,01° gerundet, Abruf nur nach Bestätigung mit Anzeige der Koordinaten | `the_update_asks_for_the_rounded_place_…`; Handtest 9 |

## Was neu ist

- **Neuer Crate `pp-weather`:** Lesen der Antwort (`Forecast::parse`), Vergleich, Horizont und Einordnung, Nebelobergrenze; ohne Netz und ohne Uhr.
- **`pp_offline::weather`:** Abruf (Prognose und Modellangaben), Übernahme als Paket, Zuordnung zum Ort, Regel in der Datenübersicht
  (`Update::Weather`).
- **App:** Abschnitt «Wetter» (vor «Satelliten»): Prognose laden/Datei, Zustand und Ablauf, Einordnung zur Zeit der App, Modelltabelle,
  Modellvergleich, Nebelobergrenze mit Profil, Tagesverlauf mit Wertwahl (jede Stunde stellt die Zeit der App); Datenübersicht zeigt die Prognose.
  Namensnennung «Open-Meteo.com (CC BY 4.0)» im Abschnitt.

## Prüfungen

- `cargo fmt --all`, `npm run verify`: **alle 6 Prüfungen grün**, Rust 414 Tests, Vitest 94 + 181.
- Neue Tests: `pp-weather` 11 Einheits- und 6 Referenztests (echte Antwort), `weather_p4.rs` 5, Desktop 1, Vitest `weather.test.ts` 4.

## Handtest

Standort **Bern 46.9480 N, 7.4474 O** (Zahlen mit Dezimalpunkt; Zeiten in Schweizer Zeit, im Winter MEZ = UTC + 1). Die Werte stammen aus der
gespeicherten Antwort vom 18.12.2026 und sind darum jederzeit gleich; nur «Alter» und «Zustand» hängen vom heutigen Zeitpunkt ab. Datum und Uhrzeit erscheinen mit Komma («18.12.2026, 16:00»). Vorher eine
laufende App schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.

1. **Import (offline).** Abschnitt «Wetter» (Himmel) aufklappen. **Soll:** «Keine Prognose für diesen Standort gespeichert.»; unter
   «Prognose für diesen Standort» erscheint nichts. «Datei …» → `C:\Projekte\Photo_Planner\tests\reference\golden\P4-08_weather\forecast_bern.json`.
   **Soll:** «Prognose für 46.95 N 7.45 O übernommen: 4 Modelle, Stand 2026-12-18 15:00, Horizont bis 2027-01-02 23:00.» (UTC); darüber
   «Wetterprognose 46.95 N 7.45 O (Datei forecast_bern.json, 4 Modelle) · Stand 18.12.2026 16:00 · …».
2. **Zustand und Ablauf.** **Soll:** «abgelaufen ab 20.12.2026 16:00». Zustand: bis 19.12.2026 04:00 «aktuell», danach «veraltet, Modelllauf vor … h»
   mit Warnhinweis «veraltet (Modelllauf älter als 12 Stunden)», ab 20.12.2026 16:00 «abgelaufen» mit Warnhinweis «abgelaufen (älter als 48 Stunden …)».
3. **Modelle** (Tabelle, Zeiten MEZ):

   | Modell | Anbieter | Lizenz | Modelllauf | Zeitschritt | Horizont bis |
   |---|---|---|---|---|---|
   | ICON-CH1 (1 km) | MeteoSchweiz | CC BY 4.0 | 18.12.2026 16:00 | 1 h | 20.12.2026 01:00 |
   | ICON-CH2 (2 km) | MeteoSchweiz | CC BY 4.0 | 18.12.2026 07:00 | 1 h | 23.12.2026 07:00 |
   | ECMWF IFS (0,25°) | ECMWF | CC BY 4.0 | 18.12.2026 07:00 | 3 h | 02.01.2027 01:00 |
   | GFS (global) | NOAA NCEP | Public Domain (US-Regierung) | 18.12.2026 13:00 | 1 h | 03.01.2027 00:00 |

   Darunter der Lizenzhinweis («Bestätigung … noch offen»); beim Zeigen auf die Lizenz der Registerstatus.
4. **Modellvergleich bei Nebel.** Zeit der App auf **18.12.2026 07:00** stellen (im Zeitfeld oben). **Soll** (Modellreihenfolge wie in der Tabelle; Einordnung
   «Vergangenheit: Werte des gespeicherten Modelllaufs»):

   | Wert | ICON-CH1 | ICON-CH2 | ECMWF | GFS | Streuung | |
   |---|---|---|---|---|---|---|
   | Temperatur 2 m [°C] | 3.5 | 3.5 | 0.5 | 5.2 | 4.7 | Modelle uneinig |
   | Relative Feuchte [%] | 100 | 100 | 97 | 78 | 22 | Modelle uneinig |
   | Bewölkung gesamt [%] | 100 | 100 | 100 | 100 | 0 | Modelle einig |
   | Wolken tief [%] | 100 | 100 | 86 | 0 | 100 | Modelle uneinig |
   | Wind 10 m [km/h] | 3.8 | 4.1 | 1.9 | 3.1 | 2.2 | Modelle einig |
   | Sichtweite [m] | – | – | – | 24’140 | 0 | nur ein Modell |
   | Nullgradgrenze [m] | 2’370 | 2’400 | – | 2’440 | 70 | Modelle einig |

5. **Nebelobergrenze (Schätzung).** Zur selben Zeit. **Soll:** ICON-CH1 und ICON-CH2 «liefert keine Druckflächen: keine Angabe zur Nebelobergrenze»;
   ECMWF **«zwischen 689 und 1’381 m ü. M.»** mit Profil: Boden 511 m, 0.5 °C, 97 % · 925 hPa 689 m, 3.4 °C, 94 % · 850 hPa 1’381 m, 6.5 °C, 53 %
   (die Fläche 1000 hPa bei 53 m liegt unter dem Gelände und fehlt); GFS «kein Nebel oder Hochnebel erwartet (tiefe Wolken 0 %, Feuchte am Boden 78 %)».
   Zeit auf **22.12.2026 05:00**: ECMWF **«zwischen 652 und 1’330 m ü. M.»** (Boden 511 m −0.8 °C 99 % · 925 hPa 652 m 0.8 °C 95 % · 850 hPa 1’330 m −0.4 °C 69 %),
   GFS «kein Nebel …».
6. **Horizont und Tagesverlauf.** Zeit der App **22.12.2026 05:00**: Modelle-Tabelle zeigt bei ICON-CH1 «ausserhalb» (Horizont 20.12.), bei den anderen «Werte»;
   im Vergleich ICON-CH1 überall «–». Einordnung «Mittelfrist» (bei Test bis 20.12.2026 05:00, danach «Kurzfrist»). Tagesverlauf mit Wert «Wolken tief (bis 3 km)»,
   22.12.2026: um 05:00 **– | 96 | 81 | 5**, um 07:00 – | 100 | 53 | 100 (Reihenfolge ICON-CH1, ICON-CH2, ECMWF, GFS); ein Klick auf eine Uhrzeit stellt die App auf diese Stunde.
   Zeit der App auf **03.01.2027 13:00**: **«Keine Vorhersage: Ausserhalb des Prognosehorizonts (bis 2027-01-02 23:00 UTC): keine konkrete Wettervorhersage. Mond,
   Dämmerung und Sonne gelten unabhängig davon (Astronomie).»**; alle Werte «–»/«keine Angabe». Zeit auf **17.12.2026 12:00**: «Vor der Prognose …».
7. **Anderer Ort.** Einen Standort in Zürich (47.3769 N, 8.5417 O) wählen. **Soll:** «Keine gespeicherte Prognose für diesen Standort (Umkreis 15 km) …
   Ohne Prognose gibt es keine konkrete Wettervorhersage …». Zurück zu Bern: die Prognose steht ohne Netz sofort wieder da.
8. **Datenübersicht und Dienste.** Einstellungen › Daten. **Soll:** «Wetterprognose 46.95 N 7.45 O (Datei forecast_bern.json, 4 Modelle)», Stand 2026-12-18,
   gültig bis 2026-12-20, Zustand wie in Schritt 2, «Aktualisieren unter Wetter». Unter «Online-Dienste» «Open-Meteo – Wetterprognose (ICON-CH, ECMWF, GFS)»
   mit **Kontingent 60** und dem Standort «Breite und Länge, auf 0,01° (rund 1 km) gerundet».
9. **Online laden (optional).** «Prognose laden online …». **Soll:** Rückfrage nennt `api.open-meteo.com`, «5 Abrufe, zusammen rund 280 KB» und **«46.95 N 7.45 O»**
   (nicht 46.948/7.4474). Nach «Laden»: Meldung «Prognose für … übernommen: 4 Modelle, Stand …»; bei Open-Meteo steht «5 von 60 Abrufen heute»; die Tabellen
   zeigen den neuen Stand (die Werte aus 4–6 gelten dann nicht mehr; zum Vergleich die Datei aus Schritt 1 erneut importieren). Ohne Netz: verständliche
   Fehlermeldung, die gespeicherte Prognose bleibt.

## Offene Punkte

- Lizenzbestätigung für Open-Meteo und die Modelle (Register «open»); bei kommerzieller Nutzung wäre ein Abonnement nötig.
- Keine Klimatologie (Langfrist nur Hinweis, wie entschieden); keine Wahrscheinlichkeiten und keine Ensemble-Spanne.
- Nebelobergrenze nur für ECMWF und GFS und nur als grobe Spanne; Seeing, Transparenz und fotografische Chancen folgen in Etappe 7.
- Die Prognose gilt für das Modellgelände (Bern: 511 m), nicht für die Höhe des Standorts.
- Kein Export des Wetters (CSV/ICS) und kein Wetterbild im Sucher.

## Abnahme

- Handtest durch den Auftraggeber: Schritte 1–9 bestanden (2026-12-18).
- Freigabe ADR-0034: erteilt (2026-12-18).
