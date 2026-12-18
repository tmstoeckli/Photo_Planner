# ADR-0033: Satelliten, Kometen, Meteorströme und besondere Mondkonstellationen (AST-007)

Status: **Akzeptiert** (Freigabe 2026-12-18, P4 Etappe 5)

Bezug: AST-007 «Meteorströme mit Radiant/unsicherer Aktivität, Kometen mit Bahnepochen, ISS/Satelliten mit Datenalter,
besondere Mondkonstellationen», Abnahme «Ereignisdetails nennen Ephemeridenbasis und Aktualitätsgrenzen; veraltete TLE
werden gewarnt»; OFF-003 (Datenlebenszyklus, [ADR-0032](0032-datenlebenszyklus-dienste-schluessel.md)); EXT-001
(Dienste mit Kontingent); Planetenrechnung [ADR-0029](0029-planeten-ereignisse.md).

## Kontext

Bis Etappe 4 rechnete die App Sonne, Mond, Planeten und Sterne. Satelliten, Kometen und Meteorströme brauchen neue
Datenquellen, deren Daten altern; die Datenübersicht, Zählung und Ablaufregeln aus Etappe 4 stehen dafür bereit.
Entscheide des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| SGP4 | **Bibliothek `sgp4` 2.4** (MIT; nutzt nur `chrono`, das schon im Projekt ist) |
| Bahnelemente der Satelliten | **CelesTrak** (Gruppen «stations» und «visual»), Laden nur nach Bestätigung, Kontingent 12/Tag; **veraltet ab 3 Tagen, abgelaufen ab 14 Tagen**; Import eigener TLE-Dateien |
| Kometen und Meteorströme | **MPC `CometEls.txt`** als Paket, Zweikörperbahn, Warnung ab 1 Jahr nach der Epoche; **eingebaute Tabelle nach der IMO Working List** (Kalender 2027) |
| Umfang | **Überflüge, ISS-Transite vor Sonne und Mond, Mondkonstellationen**; Bahn, Kometen und Radianten im Sucher und Horizont |
| Helligkeit der Satelliten | **eigene Eingabe der Standardhelligkeit je Satellit** (keine neue Quelle) |
| Supermond | **feste Abstände**: ≤ 360 000 km Supermond, ≥ 405 000 km Minimond (Voll- und Neumond) |

## Entscheidung

1. **Satelliten (`pp_astro::satellites`):** TLE (zwei- oder dreizeilig, Prüfsumme je Zeile) → `sgp4` 2.4 im
   Normalmodus (Vallado 2006; der AFSPC-Modus weicht davon um rund 20 m ab und dient nur dem Test gegen Vallados
   Referenzwerte). TEME → erdfest mit GMST 1982 (`sofars::gmst82`), Lichtlaufzeit berücksichtigt. Überflüge: Abtastung
   20 s, Auf-/Untergang und höchster Punkt auf 0,5 s; «sichtbar» = Satellit im Sonnenlicht (Kernschatten- und
   Halbschattenkegel der Erde) bei Sonne unter −6°, Abschnitte auf 5 s. Helligkeit nur mit eingetragener
   Standardhelligkeit (1000 km, halb beleuchtet; diffuse Kugel, Unsicherheit etwa ±1 mag). Fenster höchstens 10 Tage.
2. **Transite vor Sonne und Mond:** bei Durchgängen näher als 2° an Sonne oder Mond: engster Abstand auf 0,01 s,
   Ein- und Austritt, Dauer, Entfernung; dazu die **Mittellinie**: Abstand und Richtung, in die man sich am Boden
   verschieben muss, damit der Satellit durch die Scheibenmitte geht (Gauss-Newton über zwei Ortsverschiebungen).
3. **Kometen (`pp_astro::comets`):** MPC-Format (Spalten wie `CometEls.txt`), Ellipse, Parabel (Barker) und Hyperbel,
   J2000-ekliptikal (ε₀ = 84381,448″) → ICRS; scheinbarer Ort am Standort mit Lichtlaufzeit über dieselbe Kette wie
   die Planeten. Ausgegeben: Azimut/Höhe, RA/Dek. (Datum und ICRS), Δ, r, Elongation, Positionswinkel des Schweifs,
   Helligkeit m = H + 5 log Δ + 2,5·G log r, Abstand zur Epoche.
4. **Meteorströme (`pp_astro::meteors`):** 13 Ströme der IMO-Liste (Radiant, Drift, ZHR, v, r, Aktivität und Maximum
   als Sonnenlänge J2000.0). Maximum = Zeit der Sonnenlänge im Jahr; Radiant linear in der Sonnenlänge; beste Stunde in
   der Nacht des Maximums (Sonne unter −12°, höchste Rate ZHR·sin h) mit Mondhöhe und -phase.
5. **Mondkonstellationen (`pp_astro::moon_specials`):** Super-/Minimond und Super-/Mini-Neumond (geozentrischer
   Mittelpunktsabstand bei der Phase), Blue Moon (zweiter Vollmond im Kalendermonat der Ortszeit; dritter von vier
   Vollmonden einer astronomischen Jahreszeit), junge/alte Sichel bis 48 h (bei Sonnenuntergang bzw. -aufgang am
   Standort, Oberrand −0,833°), Nähe ≤ 3° und Bedeckungen von Alkyone (Plejaden), Regulus, Spica und Antares am
   Standort mit Kontaktzeiten auf 0,1 s (Mondrand als Kugel). Zeitraum höchstens 1 Jahr.
6. **Daten (`pp_offline::orbits`):** Pakete `celestrak.tle` (Datenstand = jüngste Epoche, Ablauf +14 Tage, eigene
   Regel «veraltet» ab 3 Tagen) und `mpc.comets` (Ablauf +1 Jahr). Jede Datei wird vor der Übernahme mit dem Kern
   gelesen; unlesbare Datensätze werden übersprungen und gemeldet, eine Datei ohne lesbaren Datensatz wird abgewiesen
   (`E_ORBITS`). Neue Dienste `celestrak-gp` (Kontingent voreingestellt 12/Tag) und `mpc-comet-elements` in der
   Dienstliste; die Datenübersicht bietet «Aktualisieren» an.
7. **Oberfläche:** Bereich «Himmel» mit den Abschnitten «Satelliten», «Kometen», «Meteorströme» und «Besondere
   Mondkonstellationen»; jede Zeit stellt die App darauf. Sucher: Satellitenbahn ± 10 min (Punkte jede Minute, im
   Erdschatten grau), Kometen und aktive Radianten als Kreuz; Horizont 360° ebenso. Jeder Bericht nennt die
   Ephemeridenbasis und die Aktualitätsgrenze; veraltete und abgelaufene TLE erscheinen in der Satellitenliste, bei
   jeder Überflugsuche und in der Datenübersicht.

## Nachweise

- `sgp4`: Vallados Referenzfall 00005 nach 360 min (AFSPC-Modus < 1 mm).
- JPL Horizons (`P4-07_sky_horizons.json`, Abfrage 2026-12-18): ISS in Bern 0,002° bis 0,034° (Elemente 0–9 Tage
  alt), Entfernung ≤ 0,05 km; Kometen 2P/Encke, C/2025 A6, C/2025 B2 ≤ 3,5″ bis 120 Tage nach der Epoche, 13,3″ nach
  einem Jahr; Mond in Bern ≤ 3″, Durchmesser ≤ 0,02″; Super-/Minimondabstände ≤ 5,9 km (moon98 gegen DE441).
- Bedeckungskontakte liegen auf dem Mondrand (< 0,1″); Transit-Mittellinie: verschobener Standort → Abstand < 0,002°.
- Meteorströme: Maxima 2027 auf den Daten des IMO-Kalenders, Drift gegen Tabelle 6.

## Folgen

- Satellitenbahnen altern schnell: Ohne Aktualisierung gelten Überflüge nach 3 Tagen als «veraltet», nach 14 Tagen als
  «abgelaufen» (mit Warnung, nicht gesperrt). Transite verschieben sich mit dem Alter um Kilometer.
- Kometen ohne Störungsrechnung: Für Zeiten weit von der Epoche (> 1 Jahr) sind Örter auf Bogenminuten unsicher;
  Helligkeiten oft um 1–2 mag.
- Die Meteorstromliste ist eingebaut und gilt für den Kalender 2027; spätere Jahre rechnen mit denselben Werten.
- Lizenzbestätigung für CelesTrak und MPC steht aus (Register «open», nicht ausgeliefert).
