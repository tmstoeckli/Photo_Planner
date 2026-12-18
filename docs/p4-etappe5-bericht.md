# P4 Etappe 5 – Bericht (Satelliten, Kometen, Meteorströme, Mondkonstellationen, AST-007)

Auftrag: P4 Etappe 5 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0033](adr/0033-satelliten-kometen-meteore-mond.md) (**vorgeschlagen**).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfragen zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| SGP4 | **Bibliothek `sgp4` 2.4** (MIT, ohne Standardmerkmale; braucht nur `chrono`, das schon im Projekt ist) |
| Bahnelemente der Satelliten | **CelesTrak** «stations» + «visual», Laden nach Bestätigung, Kontingent 12/Tag; **veraltet ab 3 Tagen, abgelaufen ab 14 Tagen**; Import eigener TLE |
| Kometen und Meteorströme | **MPC `CometEls.txt`** als Paket (Warnung ab 1 Jahr nach der Epoche); **IMO-Liste** als eingebaute Tabelle |
| Umfang | **Überflüge, ISS-Transite vor Sonne und Mond, Mondkonstellationen**, Anzeige im Sucher und Horizont |
| Helligkeit der Satelliten | **eigene Eingabe der Standardhelligkeit je Satellit** |
| Supermond | **feste Abstände** (≤ 360 000 km / ≥ 405 000 km) |

Downloads zur Etappe (freigegeben), Testreferenzen unter `tests/reference/golden/P4-07_sky/`:

- CelesTrak `stations` (1848 Byte, 11 Objekte, jüngste Epoche 2026-12-18 05:41 UTC, SHA-256 `c011a943…f10a`);
  zusätzlich zur Prüfung `visual` (25 872 Byte, 154 Objekte; nicht im Repository);
- MPC `CometEls.txt` (167 487 Byte, 985 Kometen, Last-Modified 2026-12-18 08:15:49 GMT, SHA-256 `5b744b16…2d2e`);
- IMO Meteor Shower Calendar 2027 (`cal2027.pdf`, 837 985 Byte): nur als Quelle der eingebauten Tabelle, nicht im
  Repository;
- JPL Horizons (Register `jpl-horizons-de441`): ISS, drei Kometen und Mond → `P4-07_sky_horizons.json`
  (Skript `tests/reference/tools/fetch_horizons_p4_sky.py`).

Neue Bibliothek: `sgp4` 2.4.0 (MIT); `Cargo.lock` erhält nur diesen Eintrag. Register: neu `celestrak-gp` und
`mpc-comet-elements` (Status **open**, nicht ausgeliefert, Lizenzbestätigung offen), `imo-meteor-showers` (cleared,
eingebaut: nur Zahlenwerte mit Quellenangabe), `sgp4` bei den Abhängigkeiten. Neue Fehlercodes `E_ORBITS`,
`E_ORBITS_MISSING` ([fehlercodes.md](fehlercodes.md)).

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| ISS/Satelliten mit Datenalter (AST-007) | `pp_astro::satellites` (SGP4, Überflüge, Sonnenlicht/Erdschatten, Helligkeit mit Standardhelligkeit, Transite mit Mittellinie); Alter in Liste, Suche und Datenübersicht | `sgp4_matches_vallado_reference` (Vallado 00005, AFSPC < 1 mm); `p4_07_iss_against_horizons` (Bern, 7 Durchgänge: 0,002°–0,034°, Entfernung ≤ 0,05 km bei 0–9 Tage alten Elementen); `iss_solar_transit_and_centerline` |
| **veraltete TLE werden gewarnt** | Hinweis bei jeder Überflugsuche (veraltet ab 3 d, abgelaufen ab 14 d), Zustand in Satellitenliste und Datenübersicht | `tle_package_with_age_rules` (aktuell → veraltet am 22.12. → abgelaufen ab 01.01.2027); Handtest 3–4 |
| Kometen mit Bahnepochen | `pp_astro::comets` (Ellipse/Parabel/Hyperbel), Abstand zur Epoche je Komet, Warnung > 1 Jahr | `p4_07_comets_against_horizons` (2P/Encke, C/2025 A6, C/2025 B2: ≤ 3,5″ bis 120 d nach der Epoche, 13,3″ nach 1 Jahr) |
| Meteorströme mit Radiant / unsicherer Aktivität | `pp_astro::meteors` (13 Ströme, IMO 2027; Radiant mit Drift; Hinweis zur Unsicherheit) | `peaks_2027_fall_on_the_imo_dates`, `radiant_follows_the_drift_table` (83 Driftwerte gegen das PDF geprüft) |
| besondere Mondkonstellationen | `pp_astro::moon_specials` (Super-/Minimond, Blue Moon, Sichel, Plejaden/Regulus/Spica/Antares) | `p4_07_moon_against_horizons` (Richtung ≤ 3″, Abstand ≤ 5,9 km gegen DE441); `p4_07_occultation_contacts_are_on_the_limb` (< 0,1″); `blue_moon_may_2026` |
| **Ereignisdetails nennen Ephemeridenbasis und Aktualitätsgrenzen** | jeder Bericht (Überflüge, Kometen, Meteorströme, Mond) nennt Basis und Grenze | Handtest 3, 7, 8, 9 |
| Datenlebenszyklus (OFF-003) | Pakete `celestrak.tle` und `mpc.comets` mit Datenstand und Ablauf, «Aktualisieren» in der Datenübersicht | `tle_package_with_age_rules`, `comet_package`, `bad_files_are_refused_and_bad_lines_reported` |
| Dienste mit Kontingent (EXT-001) | `celestrak-gp` (12/Tag voreingestellt), `mpc-comet-elements` | Handtest 11 |
| Oberfläche ↔ Kern | Anfragen in camelCase | `requests_from_the_surface_are_read` (alle sechs Anfragen der Oberfläche) |

## Was neu ist

- **Bereich «Himmel»:** Abschnitte «Satelliten» (Bestand mit Alter, Laden/Import, Auswahl bis 20, Standardhelligkeit,
  Bahn im Sucher, Überflugsuche 1–10 Tage mit Mindesthöhe und Transiten), «Kometen» (Laden/Import, Tabelle nach
  Helligkeitsgrenze, Auswahl für den Sucher), «Meteorströme» (Jahrestabelle mit Maximum, ZHR, Radiant, bester Stunde
  und Mond) und «Besondere Mondkonstellationen» (Zeitraum bis 1 Jahr, Gruppen wählbar, Filter «am Standort zu sehen»,
  Kontaktzeiten der Bedeckungen). Jede Zeit stellt die App darauf.
- **Sucher und Horizont:** Bahn des gewählten Satelliten ± 10 min (Minutenpunkte, im Erdschatten grau, Kreis mit Name
  und Helligkeit zur eingestellten Zeit), Kometen und aktive Radianten als Kreuz.
- **Datenübersicht:** Satelliten- und Kometenelemente mit Zustand und «Aktualisieren online …».
- **Kern:** `pp_astro::{satellites, comets, meteors, moon_specials}`, `pp_offline::orbits`,
  `pp_viewfinder::skyobjects`; Befehle in `apps/desktop/src-tauri/src/skyobjects.rs`.

## Prüfungen

- `cargo fmt --all`, `npm run verify`: **alle 6 Prüfungen grün**, Rust 391 Tests, Vitest 94 + 177.
- Neue Tests: `reference_p4_sky.rs` (6), Einheitstests in `satellites.rs` (3), `comets.rs` (2), `meteors.rs` (2),
  `moon_specials.rs` (1), `orbits_p4.rs` (3), `skyobjects.rs` der App (1), Vitest `skyobjects.test.ts` (6).
- Laufzeit (Release): Überflüge der ISS über 10 Tage < 0,1 s; Mondkonstellationen eines Jahres rund 7–9 s;
  Meteorströme eines Jahres rund 1,3 s.

## Handtest

Sollwerte mit dem Kern gerechnet: Standort **Bern 46.9480 N, 7.4474 O**, 1.6 m über Grund; der Boden kommt aus der
Höhenkachel N46 E007 (552.9 m). Zahlen erscheinen mit Dezimalpunkt, Zeiten in Schweizer Zeit (Dezember/Januar MEZ,
Sommer MESZ); Sekunden werden abgeschnitten angezeigt. Damit die Werte genau stimmen, werden in den Schritten 1 und 7
die Referenzdateien vom 18.12.2026 importiert (ein Online-Abruf brächte neuere Bahnelemente). Vorher eine laufende App
schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.

**A. Satelliten**

1. Bereich «Himmel», Abschnitt «Satelliten» aufklappen. **Soll:** «Keine Bahnelemente geladen.» → «TLE-Datei …» →
   `C:\Projekte\Photo_Planner\tests\reference\golden\P4-07_sky\stations.tle`. **Soll:** «11 Satelliten übernommen;
   jüngste Epoche 2026-12-18T05:41.»; darüber «Satelliten-Bahnelemente (Datei stations.tle, 11 Objekte)»; in der Liste
   alle 11 Objekte (bei grossen Beständen wie «visual» nur Gewählte und Treffer der Suche), darunter **ISS (ZARYA) (25544)** angehakt, Alter in Stunden, ohne Zustandsvermerk (aktuell).
2. Bei der ISS als Standardhelligkeit **-1.8** eintragen.
3. Ab **19.12.2026**, **3 Tage**, Mindesthöhe **10°**, «Transite vor Sonne und Mond» angehakt → «Überflüge suchen».
   **Soll:** Hinweis «ISS (ZARYA): Bahnelemente bis 3.7 Tage alt (veraltet) – Zeiten können um einige Sekunden
   abweichen …»; **16 Überflüge**, keine Transite in Bern; unten «Ephemeridenbasis: SGP4 (Vallado 2006, Bibliothek
   sgp4 2.4) aus Satelliten-Bahnelemente (Datei stations.tle, 11 Objekte); Sonne und Mond SOFA (epv00, moon98).
   Aktualitätsgrenze: veraltet ab 3 Tagen, abgelaufen ab 14 Tagen nach der Epoche der Elemente.» Mit «nur sichtbare
   Überflüge und Transite» **6 Überflüge**:

   | Höchster Punkt | Höhe, Azimut | Sichtbar | Hellste |
   |---|---|---|---|
   | 19.12. 05:53:08 | 63°, 339° | 05:54:09 – 05:56:28 | -2.2 mag |
   | 19.12. 07:30:15 | 35°, 359° | 07:27:08 – 07:33:21 | -3.4 mag |
   | 20.12. 05:04:48 | 88°, 331° | 05:07:54 – 05:08:10 | 0.7 mag |
   | 20.12. 06:41:49 | 36°, 354° | 06:40:49 – 06:44:57 | -3.5 mag |
   | 21.12. 05:53:23 | 41°, 349° | 05:54:30 – 05:56:35 | -1.9 mag |
   | 21.12. 07:30:36 | 38°, 9° | 07:27:25 – 07:33:45 | -3.5 mag |

4. **Abgelaufene TLE (Abnahme AST-007):** ab **02.01.2027**, **1 Tag** → «Überflüge suchen». **Soll:** Hinweis
   «ISS (ZARYA): Bahnelemente bis 17 Tage alt (abgelaufen) – Zeiten können um Minuten, Orte um viele Kilometer
   abweichen. Bitte aktualisieren.» (Überflüge werden trotzdem gezeigt.)
5. **ISS-Transit vor der Sonne:** einen Standort bei **48.5000 N, 8.0000 O** setzen (keine Höhenkachel: Hinweis «Höhe
   0 m angenommen» ist erwartet), ab **20.12.2026**, **1 Tag**, Mindesthöhe 10°, Transite angehakt → suchen. **Soll:**
   in der Spalte «Transite» **09:58:36 Transit vor Sonne: 2.02 s, 7.7 km neben der Mittellinie (Sonne H 11°)**.
   Danach wieder Bern als Standort.
6. **Sucher:** bei der ISS «Sucher» wählen, Zeit der App auf **20.12.2026 06:41:49** stellen (Klick auf diese Zeit in der Überflugtabelle, oder von Hand im Zeitfeld oben: Datum/Zeit der App),
   Sucher auf Azimut **354°**, Höhe **36°** richten (Klick im Horizont 360°, dann Neigung). **Soll:** gestrichelte
   hellblaue Bahn mit Minutenmarken (der Überflug dauert von etwa −5 bis +5 min), Kreis an der ISS (gerechnet:
   Azimut 353.8°, Höhe 36.4°) mit «ISS (ZARYA) -3.3 mag»; im Horizont 360° die Bahn als gestrichelte Linie.
   «Keine Bahn im Sucher» entfernt sie.

**B. Kometen**

7. Abschnitt «Kometen»: «Datei …» → `…\tests\reference\golden\P4-07_sky\CometEls.txt`. **Soll:** «985 Kometen
   übernommen; Epoche der Elemente 2026-12-17.» Zeit **20.01.2027 19:00**, Bern, «Heller als 12 mag». **Soll:** genau
   **2P/Encke**: Azimut 248.1°, Höhe 19.3°, RA 22 h 24.8 min, Dek. 0.12°, 11.9 mag, Δ 0.736 AE, r 0.614 AE, Elongation
   38.6°, Schweif 56°, Epoche +35 d; «1 von 985 Kometen» und die Ephemeridenbasis («Zweikörperbahn aus den Elementen
   des MPC … ohne Störungen … Warnung ab 1 Jahr Abstand zur Epoche»). Mit 14 mag **4**, mit 16 mag **12** Kometen.
   Bei Encke «Sucher» anhaken und den Sucher auf Azimut 248°, Höhe 19° richten: grünes Kreuz «2P/Encke 11.9 mag».

**C. Meteorströme**

8. Abschnitt «Meteorströme», Jahr **2027**. **Soll:** 14 Zeilen (13 Ströme, dazu die Quadrantiden vom Januar 2028);
   Hinweise zur Ephemeridenbasis und zur Unsicherheit (Maxima etwa ±1 Tag). Stichproben:

   | Strom | Aktiv | Maximum | ZHR | Beste Stunde | Mond |
   |---|---|---|---|---|---|
   | Quadrantiden | 27.12. – 12.01. | 04.01.2027, 04:26 | 80+ | 04.01.2027, 06:56 · H 70° · ≈ 75/h | H 7°, 11 % |
   | Perseiden | 17.07. – 24.08. | 13.08.2027, 10:11 | 110+ | 13.08.2027, 04:41 · H 64° · ≈ 99/h | unter dem Horizont |
   | Geminiden | 04.12. – 20.12. | 14.12.2027, 20:54 | 150 | 15.12.2027, 02:24 · H 76° · ≈ 145/h | H 66°, 97 % (markiert) |

   «aktive Radianten im Sucher und Horizont» anhaken, Zeit 13.08.2027 04:41 (Klick auf die beste Stunde der
   Perseiden). **Soll:** drei aktive Radianten (gerechnet): «Perseiden» Azimut 51.0°, Höhe 63.7°; «Südliche
   Delta-Aquariiden» 200.0°, 28.7°; «Alpha-Capricorniden» 233.4°, 23.6°. Sucher auf Azimut 51°, Höhe 64° richten:
   rosa Kreuz «Perseiden ZHR 110+»; im Horizont 360° die Kreuze, soweit ihre Höhe im dargestellten Bereich liegt.

**D. Mondkonstellationen**

9. Abschnitt «Besondere Mondkonstellationen», 01.01.2027 bis 31.12.2027, alle Gruppen → «Suchen» (rund 10 s).
   **Soll:** **96 Ereignisse**, mit «nur am Standort zu sehen» **49**; unten die Ephemeridenbasis («Mond SOFA moon98 …,
   Mondrand als Kugel …») und die Definitionen. Stichproben:
   - 22.01.2027 13:17:16 **Supermond, 357’644 km** (Mond unter dem Horizont)
   - 20.05.2027 12:58:59 **Blue Moon (3. von 4 Vollmonden der Jahreszeit)**
   - 04.07.2027 05:02:07 **Super-Neumond, 358’805 km**; 18.07.2027 17:44:53 **Minimond, 405’973 km**
   - 14.11.2027 19:03:41 **Bedeckung durch den Mond: Plejaden (Alkyone)**, Mond Az 76°, H 20°, 99 %; «Details»:
     Verschwinden **18:51:13**, Wiedererscheinen **19:16:25**
   - 01.11.2027 03:34:06 Bedeckung von **Antares** (grau: Mond unter dem Horizont)

**E. Daten und Dienste**

10. Einstellungen › Daten. **Soll:** «Satelliten-Bahnelemente (Datei stations.tle, 11 Objekte)», Stand 2026-12-18,
    gültig bis 01.01.2027, **aktuell** («jünger als 3 Tage; abgelaufen ab 2027-01-01»), «Aktualisieren online …»;
    «Kometen-Bahnelemente (Datei CometEls.txt, 985 Kometen)», gültig bis 17.12.2027, **aktuell**. Unter «Online-Dienste»
    die neuen Dienste «CelesTrak – Bahnelemente von Satelliten (GP)» mit **Kontingent 12** und «Minor Planet Center –
    Bahnelemente der Kometen» ohne Grenze.
11. **Online laden (optional):** bei den Satelliten-Bahnelementen «Aktualisieren online …» → Rückfrage nennt
    `celestrak.org` und rund 30 KB → «Laden». **Soll:** «… Satelliten übernommen; jüngste Epoche …» mit der Zahl des
    Tages (rund 160); bei CelesTrak **2 von 12 Abrufen heute**; im Protokoll «ersetzt». (Danach gelten die Sollwerte
    aus A nicht mehr genau; für einen erneuten Vergleich die Datei aus Schritt 1 wieder importieren.)

## Offene Punkte

- Lizenzbestätigung für CelesTrak und MPC (Register «open», nicht ausgeliefert); IMO-Liste als Zahlenwerte mit
  Quellenangabe eingetragen (bitte bestätigen).
- Helligkeit von Satelliten nur mit eigener Standardhelligkeit; Iridium-/Starlink-Blitze und Satellitenzüge nicht
  modelliert.
- Kometen ohne Störungsrechnung und ohne Schweiflänge (nur Richtung); Helligkeit oft um 1–2 mag unsicher.
- Bedeckungskontakte mit kugelförmigem Mondrand (ohne Randprofil); keine streifenden Bedeckungen.
- Meteorstromliste gilt für 2027; spätere Jahre rechnen mit denselben Werten.

## Abnahme

- Handtest durch den Auftraggeber: Schritte 1–11 bestanden (2026-12-18).
- Freigabe ADR-0033: erteilt (2026-12-18).
