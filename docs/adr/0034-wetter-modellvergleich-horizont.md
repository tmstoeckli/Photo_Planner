# ADR-0034: Wetter – Modellvergleich, Prognosehorizont, Offline-Prognose (MET-001, MET-004)

Status: **Akzeptiert** (Freigabe 2026-12-18, P4 Etappe 6)

Bezug: MET-001 «Wetterdaten: konfigurierbare Quellen, Modellvergleich, Temperatur bis Nebelobergrenze,
Prognosehorizont», Abnahme «Anbieter, Modelllauf, Gültigkeitszeit und Lizenzstatus sichtbar»; MET-004 «Zeitliche
Verfügbarkeit … offline letzte Prognose mit Ablaufdatum», Abnahme «ausserhalb des Prognosehorizonts keine konkrete
Wettervorhersage»; OFF-003 (Datenlebenszyklus, [ADR-0032](0032-datenlebenszyklus-dienste-schluessel.md)); EXT-001
(Dienste mit Kontingent). Astrowetter und fotografische Chancen (MET-002, MET-003) folgen in Etappe 7.

## Kontext

Die App rechnete bisher nur Astronomie und Gelände. Wetter braucht einen neuen Datenanbieter, dessen Daten schnell
altern, der den Standort erfährt und dessen Modelle nicht übereinstimmen. Entscheide des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| Wetterdienst | **Open-Meteo** (ein Abruf liefert mehrere Modelle als JSON, ohne Schlüssel) |
| Modelle | **ICON-CH1 und ICON-CH2 (MeteoSchweiz), ECMWF IFS, GFS (NOAA)** |
| Nebelobergrenze | **Schätzung aus Druckflächen**, klar als Schätzung mit Unsicherheit gekennzeichnet |
| Langfrist (MET-004) | **Nur Hinweis, keine Prognose**; keine Klimadaten in dieser Etappe |

## Entscheidung

1. **Quelle und Datenschutz.** Ein Abruf `api.open-meteo.com/v1/forecast` mit allen vier Modellen, 16 Tage, stündlich,
   UTC (rund 280 KB), dazu je Modell die `meta.json` (Lauf, Zeitschritt, Abstand der Läufe): 5 Abrufe je Aktualisierung.
   Übertragen wird nur der Standort, **auf 0,01° (rund 1 km) gerundet**; der Abruf erfolgt nur nach Bestätigung, in der die
   gerundeten Koordinaten stehen. Der Dienst steht in der Dienstliste (`open-meteo`, Kontingent voreingestellt
   60 Abrufe/Tag; der Anbieter erlaubt 10 000/Tag). Bedingungen laut Anbieter (gelesen 2026-12-18): kostenlos nur für
   nichtkommerzielle Nutzung, Daten CC BY 4.0 mit Namensnennung (steht im Wetterabschnitt). Die Lizenzen der einzelnen
   Modelle sind nicht schriftlich geprüft; Register-Status «open», die Oberfläche zeigt «Bestätigung offen».
2. **Modelle (`pp_weather::MODELS`).** `meteoswiss_icon_ch1` (1 km, Kurzfrist bis rund 33 h), `meteoswiss_icon_ch2` (2 km,
   rund 5 Tage), `ecmwf_ifs025` (0,25°, 3-stündlich, rund 15 Tage), `gfs_global` (16 Tage). Der Horizont jedes Modells ist die
   letzte Stunde mit Temperaturwert in der Antwort; Lauf und Zeitschritt kommen aus der `meta.json`
   (`gfs_global` → `ncep_gfs025`; fehlt sie, bleibt «unbekannt» und der Horizont folgt aus den Werten).
3. **Werte (`PARAMETERS`).** Temperatur, relative Feuchte, Bewölkung gesamt/tief/mittel/hoch, Niederschlag, Wind, Böen, Sichtweite,
   Nullgradgrenze. **Modellvergleich:** Wert je Modell, Streuung (grösster minus kleinster Wert), «Modelle einig» innerhalb einer
   Schwelle je Wert (z. B. 1,5 K, 20 Prozentpunkte Bewölkung, 8 km/h Wind), sonst «Modelle uneinig»; ein einzelner Wert ist
   «nur ein Modell». Keine Mittelwerte und keine Wahrscheinlichkeiten: Vier Modelle sind kein Ensemble.
4. **Zeitliche Verfügbarkeit (MET-004).** `Forecast::regime(t, jetzt)`: *Vor der Prognose* (vor der ersten gespeicherten Stunde),
   *Vergangenheit* (Werte des gespeicherten Laufs, keine Messung), *Kurzfrist* (bis 48 h ab jetzt), *Mittelfrist* (bis zur letzten
   Stunde des längsten Modells), und danach **«Ausserhalb des Prognosehorizonts: keine konkrete Wettervorhersage»**, mit dem
   Hinweis, dass Mond, Dämmerung und Sonne unabhängig davon gelten (Astronomie). Klimatologie gibt es in dieser Etappe nicht.
5. **Offline-Prognose.** Die Antwort wird als Paket `open-meteo.forecast.<ort>` gespeichert (Ort = gerundete Breite/Länge;
   eine Prognose je Ort, die neue ersetzt die alte). Datenstand = Beginn des jüngsten Modelllaufs, **«veraltet» ab 12 h,
   «abgelaufen» 48 h danach**; abgelaufene Prognosen bleiben als Rückblick sichtbar, mit Warnung. Ein Standort verwendet die
   nächste gespeicherte Prognose im Umkreis von 15 km. Eine gesicherte Antwort lässt sich als Datei importieren.
6. **Nebelobergrenze (`pp_weather::fog`).** Kein Modell der Abfrage liefert sie. Nur ECMWF und GFS liefern Druckflächen
   (ICON-CH: «keine Angabe», nicht geschätzt). Annahme: Nebel oder Hochnebel (tiefe Wolken ≥ 60 % oder Feuchte am Boden ≥ 95 %) reicht von unten
   lückenlos so weit, wie die relative Feuchte auf den Druckflächen über dem Gelände mindestens 90 % beträgt. Ergebnis ist eine **Spanne**
   (oberste feuchte Fläche bis nächste trockenere); Flächen unter dem Gelände des Modells (extrapoliert) zählen nicht; unter zwei
   Flächen über dem Gelände keine Angabe. Das Temperaturprofil vom Boden bis zur ersten Fläche über der Obergrenze wird mitgezeigt
   («Temperatur bis Nebelobergrenze»).
7. **Oberfläche.** Abschnitt «Wetter» im Himmelsbereich: Prognose laden (online, nach Bestätigung) oder Datei; Modelltabelle (Anbieter,
   Lizenz, Lauf, Zeitschritt, Horizont), Modellvergleich zur Zeit der App, Nebelobergrenze, Tagesverlauf je Wert und Modell (jede
   Stunde stellt die Zeit der App); Datenübersicht mit Stand, Ablauf und Zustand.

## Nachweise

- Echte Antwort von Open-Meteo (Bern, 2026-12-18, `tests/reference/golden/P4-08_weather/`, 279 KB): Läufe, Zeitschritte und
  Horizonte der vier Modelle, Vergleichswerte und Nebelspannen sind in `crates/weather/tests/fixture.rs` festgehalten und mit einer
  unabhängigen Python-Rechnung gegen die Rohdaten gegengeprüft (z. B. ECMWF 2026-12-18 06:00 UTC: 925 hPa auf 689 m mit 94 %, 850 hPa
  auf 1381 m mit 53 % → Spanne 689–1381 m; 1000 hPa auf 53 m liegt unter dem Gelände von 511 m und zählt nicht).
- Die Adresse der App ist die Adresse der Referenz (`request.txt` gegen `request_url`); der abgerufene Standort ist gerundet.
- Paket: Stand, Ablauf, Zuordnung nach Ort, Altersregeln (`crates/offline/tests/weather_p4.rs`).

## Folgen und Grenzen

- Die Prognose gilt für das **Modellgelände** (hier 511 m), nicht für die Höhe des Standorts; im Gebirge kann das Hunderte Meter
  ausmachen. Der Hinweis steht im Wetterabschnitt.
- Open-Meteo stellt die Modelle auf eigene Gitter und Stundenwerte um; der Zeitschritt des Modells selbst (ECMWF: 3 h) steht in
  der Tabelle, die Stundenwerte dazwischen liefert Open-Meteo. In der Antwort liefert nur GFS die Sichtweite und nur
  ICON-CH1, ICON-CH2 und GFS die Nullgradgrenze (in der Oberfläche «–»).
- Die Nebelobergrenze ist grob (4 bis 8 Druckflächen, oft über 500 m Abstand) und kann Nebel verpassen, der flacher ist als der
  Abstand zur ersten Fläche; deshalb Spanne und «Schätzung».
- Die Schnittstelle `meta.json` ist bei Open-Meteo nicht als stabile Schnittstelle dokumentiert; ohne sie arbeitet die App weiter.
- Kommerzielle Nutzung der App bräuchte ein Abonnement des Anbieters (Register: `commercialUse: no`).
- Astrowetter (Seeing, Transparenz) und fotografische Chancen folgen in Etappe 7 auf dieser Grundlage.
