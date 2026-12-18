# P4 Etappe 7 – Bericht (Astrowetter und fotografische Chancen, MET-002, MET-003)

Auftrag: P4 Etappe 7 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0035](adr/0035-astrowetter-chancen.md) (**akzeptiert**).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfragen zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| Seeing und Transparenz | **«Keine Angabe» + Indikatoren** (Seeing ohne Wert; Hinweise aus der Open-Meteo-Prognose; kein neuer Anbieter) |
| Chancen | **Alle fünf, Stufe + Begründung** (gering/mittel/hoch, keine statistische Wahrscheinlichkeit; Regeln offengelegt) |
| Zeitpunkte | **Ereignisse des Tages + Zeit der App**, jede Zeit anklickbar |

Freigabe der Lizenz von Open-Meteo und der Modelle durch den Auftraggeber am 2026-12-18: Register-Eintrag `open-meteo` von «open» auf «cleared»
(nichtkommerzielle Nutzung; bei kommerzieller Nutzung Abonnement nötig); die Hinweise «Bestätigung offen» in der Oberfläche sind angepasst.

Download zur Etappe (im Rahmen der Freigabe von Open-Meteo): erneute Prognose für Bern mit zusätzlich `wind_speed_250hPa`
(`forecast_bern.json`, 287 054 Byte, `models.json`, `request.txt`), abgerufen 2026-12-18 ~20:10 UTC, abgelegt unter
`tests/reference/golden/P4-09_astroweather/`; Skript `tests/reference/tools/fetch_openmeteo_p4_weather.py`. Keine neue Bibliothek, kein neuer Anbieter.

Beobachtungen: Höhenwind 250 hPa liefern nur ECMWF und GFS (ICON nicht). Die Feuchte in 700 hPa liefern ECMWF und GFS. Seeing liefert keine
der Quellen.

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| MET-002 getrennt: Wolken, Wind, Transparenz; Unsicherheit | je Nachtstunde Spannen über die Modelle mit Übereinstimmung; Hinweise getrennt für Bodenwind, Höhenwind (Luftunruhe) und Transparenz | `indicators_follow_the_documented_thresholds`, `the_night_hours_with_clouds_wind_jet_wind_and_moon`; Handtest 4 |
| MET-002 **keine Scheingenauigkeit bei fehlenden Seeing-Daten** | Seeing ist immer «keine Angabe»; Höhenwind ist ausdrücklich nur ein Hinweis auf Luftunruhe; ohne Höhenwind (ICON) «–» | `seeing_is_never_estimated`; Handtest 4–5 |
| MET-003 fünf Chancen | Nebelmeer, Alpenglühen, Wolkenlücken, Gegenlicht, dramatische Wolken | 5 Regeltests, `sun_events_and_chances_of_19_december`, `the_fog_sea_depends_on_the_standing_height_…`; Handtest 2–3 |
| MET-003 **als Chance mit Begründung gekennzeichnet** | Stufe + Begründung mit den Wetterwerten je Modell, Zuverlässigkeit nach Modellübereinstimmung; Hinweis «keine statistische Wahrscheinlichkeit» | `models_are_combined_with_their_agreement`; Handtest 2–3 |
| Zeitpunkte | Sonnenaufgang, Sonnenuntergang, Zeit der App; Nachtstunden; jede Zeit stellt die App | Handtest 1, 6 |

## Was neu ist

- **`pp_weather::outlook`:** die Regeln (Chancen, Hinweise) als reine Funktionen mit den Schwellen als Konstanten; **`pp_weather::day`:** verbindet sie mit
  Sonne und Mond (`pp_astro`: Auf-/Untergang am glatten Horizont, Stand von Sonne und Mond).
- **Befehl `weather_outlook`** und Oberfläche `OutlookSection` im Abschnitt «Wetter» (über der Modelltabelle): drei Chancen-Tabellen, Astrowetter-Tabelle
  der Nacht, Hinweise. Die Blickrichtung des Suchers und die Kamerahöhe fliessen ein.
- Abfrage erweitert um Höhenwind 250 hPa (neuer Wert im Modellvergleich und Tagesverlauf).

## Prüfungen

- `cargo fmt --all`, `npm run verify`: **alle 6 Prüfungen grün**, Rust 428 Tests, Vitest 94 + 183.
- Neue Tests: `outlook.rs` 9 Einheitstests, `outlook_fixture.rs` 4 Referenztests auf der echten Antwort, Desktop 1, Vitest 2.
- Die Sollwerte unten sind mit dem Code gerechnet (Sonnen-/Mondstand aus `pp_astro`, Wetterwerte aus der gespeicherten Antwort).

## Handtest

Standort **Bern 46.9480 N, 7.4474 O**. Vorher eine laufende App schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.
Zeiten in Schweizer Zeit (MEZ = UTC + 1). Die Prognose-Werte stammen aus der gespeicherten Antwort und sind darum jederzeit gleich.

1. **Prognose laden (offline).** Abschnitt «Wetter». «Datei …» → `C:\Projekte\Photo_Planner\tests\reference\golden\P4-09_astroweather\forecast_bern.json`
   (ersetzt die Prognose aus Etappe 6). **Soll:** «Prognose für 46.95 N 7.45 O übernommen: 4 Modelle, Stand 2026-12-18 18:00 …» (UTC; jüngster Lauf ICON-CH1
   18:00 UTC), unter dem Modellvergleich eine neue Zeile «Höhenwind 250 hPa [km/h]». Der Lizenzhinweis spricht jetzt von «bestätigt (nichtkommerziell, 2026-12-18)».
   Zeit der App auf **19.12.2026 07:00** stellen.
2. **Chancen zu den Ereignissen.** Über «Modelle» erscheint «Fotografische Chancen · 19.12.2026» mit drei Tabellen. **Soll:**
   - **Sonnenaufgang 08:11** · Sonne −0.8° hoch, Azimut 125°; **Sonnenuntergang 16:42** · −0.8° hoch, Azimut 235°; **Zeit der App 07:00** · −11.6° hoch, Azimut 112°;
     jeweils «Kurzfrist».
   - **Sonnenuntergang:** Alpenglühen **gering** (Modelle einig; ICON-CH1/ICON-CH2/ECMWF «gering» wegen Niederschlag 1.1/0.6/0.4 mm/h, GFS «mittel»);
     Wolkenlücken **gering** (3× gering, GFS mittel, «Lücken möglich» bei Wolken 84 %); Dramatische Wolken **gering**, aber **«Modelle uneinig»** (GFS «hoch»: gegliederter
     Himmel, Wolken 84 %, mittel 81 %; die anderen gering); Gegenlicht **gering**.
   - **Sonnenaufgang:** alle fünf Chancen **gering** (Himmel zu 100 % bedeckt, mittlere und hohe Wolken 100 %).
   - **Zeit der App 07:00:** Alpenglühen und Gegenlicht **gering** mit der Begründung «Sonne nicht am Horizont (Höhe −11.6°, …)» / «Sonne nicht tief genug …».
   - Nebelmeer: ICON-CH1 und ICON-CH2 «keine Angabe» («liefert keine Druckflächen»), GFS «kein Nebel oder Hochnebel erwartet … Ohne Nebel kein Nebelmeer», gesamt
     **gering** (2 Modelle). ECMWF hängt von der Höhe Ihres Standorts ab (am Sonnenuntergang: Nebelobergrenze mindestens 625 m).
   Ein Klick auf die Zeit in der Titelzeile einer Tabelle (z. B. «Sonnenuntergang 16:42») stellt die Zeit der App auf diesen Zeitpunkt; die Begründung je Modell
   steht aufgeklappt unter «Modelle einig …/uneinig …».
3. **Gegenlicht mit Blickrichtung.** Am **Sonnenuntergang** dreht der Sucher: ist die Sonne (Azimut 235°) mehr als 60° neben der Blickrichtung, steht bei jedem Modell
   «Sonne …° neben der Blickrichtung (Gegenlicht bis 60°)» mit **gering**; ohne Blickrichtung (im Test nicht gesetzt) «Blickrichtung nicht bekannt (nur Wolken bewertet)».
   Der Satz «Blickrichtung des Suchers: …°» über den Tabellen zeigt den berücksichtigten Wert.
4. **Astrowetter der Nacht.** «Astrowetter · Nacht auf 19.12.2026»: **«Seeing: keine Angabe.»** und der Hinweis, dass es keine Datenquelle gibt. Die Tabelle hat
   13 Zeilen (18:00 bis 06:00; 18:00 «Dämmerung», danach «ja» (dunkel)). **Soll** (Zeit | Wolken | Wind Boden | Höhenwind | Transparenz | Mond):

   | MEZ | Wolken [%] | Wind Boden [km/h] | Höhenwind [km/h] | Transparenz | Mond |
   |---|---|---|---|---|---|
   | 18:00 | 100 (Modelle einig) | 3.4–6.2 (günstig) | 176 (Luftunruhe: unruhig) | ungünstig | 47° hoch, 75 % |
   | 19:00 | 100 | 3.1–6.5 (günstig) | 171–184 (unruhig) | ungünstig | 54° hoch, 76 % |
   | 20:00 | 99–100 | 2.2–9.2 (günstig) | 180–191 (unruhig) | ungünstig | 58° hoch, 76 % |
   | **21:00** | 98–100 | 4.7–13.5 (günstig) | 184–197 (unruhig) | ungünstig | 57° hoch, 76 % |
   | 22:00 | 98–100 | 4.6–15.7 (**mässig**) | 188–201 (unruhig) | ungünstig | 52° hoch, 76 % |
   | 23:00 | 98–100 | 1.8–13.5 (günstig) | 195–208 (unruhig) | ungünstig | 45° hoch, 77 % |
   | 00:00 | 99–100 | 3.6–9.2 (günstig) | 189–212 (unruhig) | ungünstig | 36° hoch, 77 % |
   | 01:00 | 100 | 5.0–9.5 (günstig) | 170–211 (unruhig) | ungünstig | 26° hoch, 77 % |
   | 02:00 | 100 | 0.4–13.5 (günstig) | 148–201 (unruhig) | ungünstig | 16° hoch, 78 % |
   | 03:00 | 100 | 5.9–10.4 (günstig) | 139–187 (unruhig) | ungünstig | 7° hoch, 78 % |
   | 04:00 | 100 | 3.8–10.0 (günstig) | 123–171 (unruhig) | ungünstig | unter Horizont |
   | 05:00 | 100 | 3.4–5.7 (günstig) | 113–156 (unruhig) | ungünstig | unter Horizont |
   | 06:00 | 100 | 2.4–4.5 (günstig) | 112–140 (**mässig**) | **mässig** | unter Horizont |

   Die Zeile **21:00** ist hervorgehoben (wolkenärmste dunkle Stunde nach dem Mittel der Modelle, «Indikator, kein Messwert»; die Nacht ist fast ganz bedeckt, bei gleichem Mittel zählt die frühere Stunde).
   Jede Zeit in der ersten Spalte stellt die Zeit der App auf diese Stunde. Der Höhenwind von ICON fehlt (nicht in der Spanne). ICON-CH1 hat
   Werte bis 20.12.2026 04:00; ab 05:00 liegen die Wolken- und Windwerte nur noch von den übrigen drei Modellen vor (in den Spannen oben bereits berücksichtigt).
5. **Ohne Höhenwind und Modelle ausserhalb.** Datum auf **22.12.2026** (Zeit der App 22.12.2026 05:00). **Soll:** Sonnenaufgang 08:13 («Mittelfrist»); beim Alpenglühen
   ICON-CH1 «keine Angabe» («ausserhalb des Prognosehorizonts»), die übrigen drei bewertet, gesamt **gering** (Niederschlag bzw. tiefe Wolken 100 %); Nebelmeer
   bei ECMWF ohne Nebelobergrenze-Zeile für ICON (keine Angabe). Datum auf **03.01.2027**: «keine Angabe (kein Modell liefert die nötigen Werte)» bei allen Chancen; die
   Nachttabelle zeigt bei den Wolken «–».
6. **Ohne Prognose.** Anderen Standort (Zürich, 47.3769 N, 8.5417 O) wählen. **Soll:** statt der Tabellen «Keine gespeicherte Prognose für diesen Standort (Umkreis 15 km): keine
   Chancen und kein Astrowetter.» Zurück zu Bern: die Tabellen sind sofort wieder da (offline).
7. **Hinweise.** Unter der Nachttabelle stehen die Hinweise: Chancen sind Stufen und keine Wahrscheinlichkeiten (ADR-0035); Seeing «keine Angabe», Höhenwind/Bodenwind/Transparenz
   getrennt und ohne Ersatz für Seeing; Auf-/Untergang am glatten Horizont; Namensnennung «Open-Meteo.com (CC BY 4.0)».
8. **Datenübersicht und Dienste.** Einstellungen › Daten: unverändert zu Etappe 6 (die Prognose mit neuem Stand 2026-12-18). Das Register zeigt Open-Meteo als bestätigt.

## Offene Punkte

- Die Schwellen der Regeln (Chancen, Höhenwind, Transparenz) sind Annahmen und nicht an Beobachtungen kalibriert; sie stehen in ADR-0035 und als Konstanten im Code.
- Höhenwind-Schwellen (Luftunruhe) sind eine Faustregel; Seeing bleibt ohne Datenquelle «keine Angabe».
- Alpenglühen und Gegenlicht berücksichtigen den Horizont aus dem Gelände nicht (Auf-/Untergang am glatten Horizont).
- Alte gespeicherte Prognosen (aus Etappe 6) enthalten keinen Höhenwind; er erscheint nach «Prognose laden» oder dem Import der neuen Datei.

## Abnahme

- Handtest durch den Auftraggeber: Schritte 1–8 bestanden (2026-12-18).
- Freigabe ADR-0035: erteilt (2026-12-18).
