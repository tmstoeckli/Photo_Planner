# P4 Etappe 1 – Bericht (Planeten und Konstellationen, AST-003)

Auftrag: P4 Etappe 1 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0029](adr/0029-planeten-ereignisse.md) (**akzeptiert**, Freigabe 2026-12-18).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfrage zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| Konjunktion | **gleiche geozentrische ekliptikale Länge** (vergleichbar mit Jahrbüchern), dazu **Zeit und Wert des engsten Abstands am Standort**; Bedeckungen durch den Mond immer am Standort mit Kontaktzeiten |
| Darstellung | **Sucher, Horizont, Tabellen**: Punkte mit Namen, Grösse nach Helligkeit, Scheibe sobald grösser als ein Bildpunkt, Bahn ± 3 h für einen gewählten Planeten; Marken im Horizont 360°; Tabelle und Ereignisliste im Bereich «Himmel» |
| Helligkeit | **Mallama & Hilton (2018)** |
| Referenzen | **Beides holen**: JPL Horizons (Register `jpl-horizons-de441`) und NASA-Transitseite (Espenak), dazu eine unabhängige Rechnung in Python (nur Standardbibliothek) |

Keine neue Bibliothek: `plan94` ist Teil von `sofars` 0.6.3. Kein neuer Fehlercode, keine Vertragsänderung
(`SearchQuery` v1 bleibt auf Sonne und Mond beschränkt; der Kern weist Planeten dort mit `E_INVALID_CONTRACT` ab).

**Abnahmefall (mit dem Handtest vom Auftraggeber abgenommen, 2026-12-18):** Bern 46,948° N, 7,4474° O; Planetentabelle am
19.2.2027 23:00 MEZ (Marsopposition am selben Tag), Ereignisliste 2027, Merkurtransit 13.11.2032.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis (Test) |
|---|---|---|---|
| AST-003 | Positionen, Helligkeiten, Entfernungen, Winkeldurchmesser | `pp_astro::planets` (plan94 in der Kette von Sonne und Mond, Mallama & Hilton 2018) | `p4_01_planets_against_horizons_de441` (Bern, Lissabon, 1972–2097); `p4_03_plan94_orbit_error_bounds_the_sky_direction` |
| AST-003 | Oppositionen, Konjunktionen, Elongationen | `pp_astro::planet_events` (Länge, Abtastung 1 d / 6 h, Verfeinerung 1 s) | `p4_02_events_2027_against_horizons`, `search_finds_known_events_over_ten_years` |
| AST-003 | Bedeckungen durch den Mond, Transite | Kontakte I–IV und Maximum am Standort auf 0,1 s | Bedeckung in `p4_02_events_2027_against_horizons`, `p4_02_mercury_transit_2019_at_bern_against_horizons`, `p4_02_geocentric_transit_contacts_against_horizons`, `p4_04_transit_catalog_nasa` |
| AST-003 | frei definierte Winkelabstände | Zeiträume mit topozentrischem Abstand ≤ θ, Schranke der Abstandsänderung | `p4_02_free_separation_moon_venus_against_horizons`, `separation_windows_are_complete` |
| AST-003 | **Abnahme:** automatische Ereignisfindung mit dokumentierter numerischer Suchauflösung | Tabelle der Auflösung im Modul, in ADR-0029 und in der App unter der Liste; Unsicherheit je Ereignis | `default_steps_find_the_same_events_as_four_times_finer_steps` (2026–2029, > 300 Ereignisse) |

## Suchauflösung

| Ereignis | Bedingung | Abtastung | Verfeinerung |
|---|---|---|---|
| Opposition, Konjunktion mit der Sonne | geozentrische scheinbare ekliptikale Länge Planet − Sonne = 180° bzw. 0° | 1 d | 1 s |
| grösste Elongation (Merkur, Venus) | Maximum des geozentrischen Abstands zur Sonne | 1 d | 60 s |
| Konjunktion Planet–Planet | gleiche geozentrische ekliptikale Länge | 1 d | 1 s |
| Konjunktion Mond–Planet | gleiche geozentrische ekliptikale Länge | 6 h | 1 s |
| engster Abstand am Standort | Minimum des topozentrischen scheinbaren Abstands | 30 min in ± 12 h (Mond), 6 h in ± 5 d | 1 s |
| Bedeckung, Transit | Abstand der Mittelpunkte = R ± r am Standort | Kandidat aus der Konjunktion | 0,1 s |
| Winkelabstand | topozentrischer Abstand ≤ θ (0,01°–90°) | 1 h (Mond), 6 h (Sonne, Merkur, Venus), 1 d | 1 s |

Eine Suche über 1 Jahr mit allen Ereignissen dauert im Test rund 1,3 s; Zeitraum höchstens 30 Jahre (Oberfläche:
1–10 Jahre), Abbruch jederzeit.

## Referenz und Genauigkeit

Abweichungen gegen JPL Horizons (DE441) und NASA:

| Prüfung | Ergebnis |
|---|---|
| P4-01 Richtung (RA/Dek.), 26 Fälle je Planet 1972–2097 | Merkur 0,5″, Venus 2,2″, Mars 12″, Jupiter 44″, Saturn 64″, Uranus 70″, Neptun 10″ |
| P4-01 Helligkeit | ≤ 0,02 mag; Mars 0,08 mag (ohne Korrekturtabellen für Rotation und Jahreszeit) |
| P4-03 Schranken aus heliozentrischen Vektoren alle 61 d 1972–2100 | Merkur 4″, Venus 16″, Mars 100″, Jupiter 65″, Saturn 95″, Uranus 80″, Neptun 13″ (mit Reserve) |
| P4-02 Ereigniszeiten (eigene Zeit − Horizons) | Opposition Mars −84 s (± 29 min ausgewiesen), Jupiter −600 s, Saturn +925 s; untere Konjunktion Merkur +10 s (± 52 s); Venus–Jupiter −471 s; Mond–Mars −0,7 s; Bedeckung Merkur 28.12.2027 Bern I +9 s, Max −4 s, IV −17 s (streifend); Merkurtransit 2019 Bern ≤ 0,2 s; Winkelabstand Mond–Venus 5° −2,8 s |
| P4-04 NASA (geozentrische Kontakte, Minuten) | alle innerhalb Unsicherheit + 90 s; grösste Differenz 62–68 s (Merkur 2039 I, Venus 2012 I) |

Ehrlich festgehalten:

- **Genauigkeit von plan94:** Ereigniszeiten äusserer Planeten sind nur auf Minuten bis etwa eine halbe Stunde
  genau (die App zeigt jeweils «± …»); der Venustransit 2012 liegt rund 50 s neben NASA/Horizons (± 5 min
  ausgewiesen). Für Bedeckungen durch den Mond und Merkurtransite reicht es auf Sekunden bis eine Minute.
- **Gültigkeit:** 1972–2100. Vor 1972 rechnet die App wegen der UTC-Schaltsekundentabelle nicht; danach erscheint
  eine Warnung.
- **Downloads:** grösser als zu Beginn angegeben – aus Horizons zusammen rund 0,7 MB (P4-01 114 KB, P4-02 290 KB,
  P4-03 301 KB), dazu die NASA-Seiten zu sechs Transiten (von Hand auf die Minute übertragen, P4-04). Register
  ergänzt (`jpl-horizons-de441`, neu `nasa-transit-catalog`, beide nur Testreferenz).

## Was neu ist

- **Kern:** `pp_astro::planets` (Örter, Entfernung, Lichtlaufzeit, Durchmesser, Phase, Elongation, Helligkeit,
  Ringneigung), `pp_astro::planet_events` (Ereignisfindung, Winkelabstand, Unsicherheit), `Body` mit sieben
  Planeten; `pp_viewfinder::planets` (Planeten und Bahn im Sucher).
- **Tauri:** `planet_table` (Tabelle und Auf-/Untergang am lokalen Tag; ohne Höhendaten Höhe 0 m mit Hinweis),
  `planet_events_search` (Ereignisse und Winkelabstand; jede neue Suche ersetzt die laufende),
  `planet_events_cancel`; `scene` mit dem Feld `planets`.
- **Oberfläche:** Bereich «Himmel» mit den Abschnitten «Planeten» und «Planetenereignisse»; im Bereich des
  Suchers Schalter «Planeten» und Auswahl «Bahn»; Marken im Horizont 360°.
- **Referenzen:** `tests/reference/golden/P4-01…P4-04`, Abrufskripte und `make_planet_events_p4.py`.

Prüfstand 2026-12-18: siehe unten (Abschnitt Prüfungen). Die Oberfläche habe ich nicht selbst am Bildschirm
angesehen; das leistet der Handtest.

## Prüfungen

Prüfstand 2026-12-18: `cargo fmt --all`, `npm run verify` alle 6 Prüfungen grün (Rust 319 Tests, Vitest 94 + 149),
App gebaut (`target/p2/debug/photoplanner-desktop.exe`). Neue Tests: `planet_events_p4.rs` (6),
`reference_p4_planets.rs`, `reference_p4_plan94.rs`, Einheitstests in `planets.rs` und `planet_events.rs` (4),
Vitest `planets.test.ts` (8).

## Handtest

Sollwerte mit dem Kern gerechnet (Standort Bern 46.948° N, 7.4474° O, Höhe 600 m über dem Ellipsoid; die App nimmt
die Höhe aus der Höhenkachel, Abweichungen in der letzten Stelle sind möglich). Zahlen erscheinen mit
Dezimalpunkt, Zeiten in Schweizer Zeit. Vorher eine laufende App schliessen und
`C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.

**Ausgangslage:** Standort **Bern 46.9480 N, 7.4474 O** (Höhenkachel geladen), Zeit **19.02.2027 23:00** (MEZ),
Refraktion Standard.

**A. Planetentabelle**

1. Bereich «Himmel», Abschnitt «Planeten» aufklappen. Tabelle für 23:00 (Azimut, Höhe ohne Refraktion, RA, Dek.,
   Helligkeit, Entfernung, Durchmesser, Elongation, Phase):

   | Planet | Azimut | Höhe | RA | Dek. | Hell. | Entf. | Durchm. | Elong. | Phase |
   |---|---|---|---|---|---|---|---|---|---|
   | Merkur | 326.7° | −47.2° | 21 h 57.1 min | −8.54° | 5.0 mag | 0.639 AE | 10.5″ | 4.5° W | 1 % |
   | Venus | 33.2° | −60.5° | 19 h 21.3 min | −20.76° | −4.1 mag | 1.023 AE | 16.3″ | 42.1° W | 70 % |
   | Mars | 135.2° | 51.2° | 10 h 17.4 min | 15.40° | −1.3 mag | 0.678 AE | 13.8″ | 175.5° O | 100 % |
   | Jupiter | 150.9° | 55.7° | 9 h 34.4 min | 15.55° | −2.5 mag | 4.375 AE | 45.1″ | 169.8° O | 100 % |
   | Saturn | 290.6° | −14.8° | 0 h 48.0 min | 2.67° | 0.8 mag | 10.114 AE | 16.4″ | 41.1° O | 100 % |
   | Uranus | 268.3° | 30.0° | 3 h 58.6 min | 20.38° | 5.7 mag | 19.377 AE | 3.6″ | 90.7° O | 100 % |
   | Neptun | 296.1° | −22.4° | 0 h 12.7 min | −0.09° | 7.8 mag | 30.710 AE | 2.2″ | 31.9° O | 100 % |

   Planeten unter dem Horizont erscheinen grau. Mauszeiger auf «0.8 mag» bei Saturn: «Ringneigung −8.2°».
2. Auf-/Untergang am 19.02.2027 (Spalten Aufgang, Kulmination mit Höhe, Untergang):

   | Planet | Aufgang | Kulmination | Untergang |
   |---|---|---|---|
   | Merkur | 07:06 | 12:32 (34.7°) | 17:57 |
   | Venus | 05:24 | 09:52 (22.2°) | 14:20 |
   | Mars | 17:38 | 00:54 (58.3°) | 08:04 |
   | Jupiter | 16:54 | 00:10 (58.6°) | 07:21 |
   | Saturn | 09:07 | 15:20 (45.7°) | 21:34 |
   | Uranus | 10:54 | 18:31 (63.4°) | 02:11 |
   | Neptun | 08:43 | 14:45 (43.0°) | 20:47 |

   Klick auf «17:38» bei Mars stellt die Zeit der App darauf; die Tabelle zeigt Mars dann knapp am Horizont.
   Zeit zurück auf 23:00.

**B. Sucher und Horizont**

3. Im Bereich des Suchers (Arbeitsbereich «Planen») unter den Sternhimmel-Einstellungen: «Planeten» ist
   angehakt (Vorgabe). Zeit **19.02.2027 23:00**, Sucher mit kurzer Brennweite (z. B. 14 mm) nach Südosten, etwa 50°
   hoch richten (Ziehen mit der Maus): **Mars** (Az 135.2°, Höhe 51.2°) und **Jupiter** (Az 150.9°, Höhe 55.7°)
   erscheinen als warmweisse Punkte mit Namen, Jupiter grösser als Mars (−2.5 gegen −1.3 mag). Mauszeiger auf den
   Punkt: Name, Helligkeit, Durchmesser.
4. «Bahn» = **Jupiter**: gestrichelte Bahn ± 3 h mit Stundenmarken «−3 h» … «+3 h»; Lagen (ohne Refraktion):
   −3 h Az 100.1° / 30.5°, −2 h 113.2° / 40.4°, −1 h 129.6° / 49.1°, jetzt 150.9° / 55.7°, +1 h 177.3° / 58.6°,
   +2 h 204.3° / 56.6°, +3 h 226.7° / 50.7°. «Bahn» = keine: die Bahn verschwindet.
5. Lange Brennweite (z. B. 2000 mm) auf Jupiter: sobald der Durchmesser grösser als etwa drei Bildpunkte ist,
   erscheint eine Scheibe statt des Punkts (Grösse nicht von mir am Bildschirm geprüft).
6. Zeit **21:00** (MEZ): Bereich «Horizont 360°» zeigt die Marke **Saturn** bei Az 268.2°, Höhe 5.4° (ohne
   Refraktion) über dem Westhorizont; Neptun (−2.7°) ist unter dem Rand und fehlt. Planeten höher als der obere
   Rand des Horizonts (hier Mars 33.3°, Jupiter 40.4°, Uranus 49.8°) werden dort nicht gezeichnet – sie zeigt der
   Sucher. Mauszeiger auf die Marke: «Saturn: Azimut …, Höhe …, 0.8 mag»; liegt sie hinter dem Gelände, ist sie
   blass.
7. «Planeten» abhaken: Punkte im Sucher und Marken im Horizont verschwinden; wieder anhaken.

**C. Ereignisliste**

8. Bereich «Himmel», Abschnitt «Planetenereignisse»: «ab» = **01.01.2027**, Zeitraum **1 Jahr**, alle vier Gruppen
   angehakt, «nur über dem Horizont» aus. Nach rund 1–2 s (debug-Build ggf. länger) erscheint die Liste
   (128 Ereignisse im Test für 1.1.2027–1.1.2028; die App sucht 365.25 Tage). Unter der Liste die Suchauflösung.
   Zeilen (Zeit, Ereignis, Abstand, Unsicherheit):

   | Zeit | Ereignis | Abstand | Unsicherheit |
   |---|---|---|---|
   | 11.02.2027, 01:18:47 | Jupiter: Opposition | 1.05° | ± 23 min |
   | 18.02.2027, 17:39:11 | Merkur: untere Konjunktion | 3.71° | ± 51 s |
   | 19.02.2027, 16:49:31 | Mars: Opposition | 4.46° | ± 29 min |
   | 17.03.2027, 07:50:05 | Merkur: grösste westliche Elongation (Morgen) | 27.63° | (leer) |
   | 26.08.2027, 04:51:50 | Venus – Jupiter: Konjunktion | 29.7′ | ± 32 min |
   | 28.12.2027, 17:45:05 | Merkur: Konjunktion mit dem Mond | 14.9′ | ± 21 s |
   | 28.12.2027, 19:11:32 | Merkur: Bedeckung durch den Mond | 14.9′ | (leer; je Kontakt) |
   | 29.12.2027, 12:58:02 | Mars: Konjunktion mit dem Mond | 19.5′ | ± 4 min |

   Bei Konjunktionen steht in «Abstand» der engste Abstand am Standort, bei der Elongation der Winkel zur Sonne,
   bei der Opposition der Abstand zur Gegenrichtung der Sonne.
9. Klick auf «▸ Venus – Jupiter: Konjunktion»: «Engster Abstand am Standort: 29.7′ um 26.08.2027, 04:47:07»;
   darunter Azimut/Höhe beider Planeten (Venus 48.4° / −19.7°, Jupiter 48.8° / −20.0°; also unter dem Horizont –
   die Zeile ist grau) und die Richtungsunsicherheit.
10. Klick auf «▸ Merkur: Bedeckung durch den Mond»: Kontakttabelle **I 19:09:38 (± 6 min), Max 19:11:32 (± 20 s),
    IV 19:13:20 (± 6 min)**, Höhen −16.8°, −17.1°, −17.4° «(unter dem Horizont)». Die Bedeckung ist in Bern fast
    streifend (engster Abstand 14.9′ bei Mondradius ≈ 15′); daher die grosse Unsicherheit von I und IV. Klick auf
    eine Zeit stellt die Zeit der App darauf.
11. «nur über dem Horizont» anhaken: die grauen Zeilen (z. B. Venus – Jupiter, Bedeckung Merkur) verschwinden;
    wieder abhaken.
12. **Winkelabstand:** «Mond», «Venus», unter **5**, «suchen». Neue Zeile **04.03.2027, 21:37:30 «Mond – Venus:
    Abstand unter 5.00°»**, Abstand **2.34°**; aufgeklappt: «Abstand unter der Schwelle von 04.03.2027, 13:30:34 bis
    05.03.2027, 06:06:44 (± 58 s / ± 67 s)» (auf die Sekunde ± 1; gerechnet für Januar–März, weitere Zeilen im Jahr
    möglich). «Abstand entfernen» nimmt die Zeilen wieder weg.
13. **Merkurtransit:** «ab» = **01.11.2032**, nur «Transite» angehakt. Eine Zeile **13.11.2032, 09:54:39 «Merkur:
    Durchgang vor der Sonne»**, Abstand **9.5′**. Aufgeklappt (Kontakt, Zeit, Unsicherheit, Höhe):
    I **07:41:28** (± 56 s, 1.1°), II **07:43:32** (± 56 s, 1.4°), Max **09:54:39** (± 45 s, 17.8°),
    III **12:05:43** (± 56 s, 24.9°), IV **12:07:48** (± 56 s, 24.9°). Sonnenbeobachtung nur mit geeignetem Filter.
14. **Abbrechen:** Zeitraum **10 Jahre**, alle Gruppen: während «rechnet …» auf «Abbrechen» klicken – die Rechnung
    endet mit dem grauen Hinweis «Suche abgebrochen; die Liste zeigt den vorigen Stand.», die Liste des vorigen
    Zeitraums bleibt stehen, die App bleibt bedienbar. Wird während der Rechnung eine Einstellung geändert, ersetzt die neue Suche die alte.

## Abnahme

- Handtest durch den Auftraggeber: **bestanden** (2026-12-18), einschliesslich des Abnahmefalls Bern.
- [ADR-0029](adr/0029-planeten-ereignisse.md): **freigegeben** (2026-12-18).
- Commit und Push auf Anweisung des Auftraggebers (2026-12-18).
