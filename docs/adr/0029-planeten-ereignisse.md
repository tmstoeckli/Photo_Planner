# ADR-0029: Planeten und Planetenereignisse mit SOFA plan94 (AST-003)

Status: **Akzeptiert** (Freigabe 2026-12-18; P4 Etappe 1)

Bezug: AST-003 «Planeten und Konstellationen: Positionen, Helligkeiten, Entfernungen, Winkeldurchmesser,
Oppositionen, Konjunktionen, Bedeckungen, Transite, frei definierte Winkelabstände»; Abnahme «automatische
Ereignisfindung mit dokumentierter numerischer Suchauflösung». Baut auf dem Ephemeriden-Port und der
topozentrischen Kette von Sonne und Mond ([ADR-0007](0007-astronomiebibliothek.md) und folgende), dem Sucher
und dem 360°-Horizont auf.

## Kontext

Die App rechnet Sonne und Mond mit SOFA (`sofars` 0.6.3: `epv00`, `moon98`) in einer geprüften scheinbaren Kette
(Lichtlaufzeit, Aberration, Präzession-Nutation, Erdrotation, Parallaxe, Refraktion). Für die Planeten bietet
dieselbe Bibliothek `plan94` (Simon et al. 1994, Merkur–Neptun, ausgelegt für 1000–3000) – keine neue Bibliothek,
keine Daten. Entscheide des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| Konjunktion | **gleiche geozentrische ekliptikale Länge** (wie in Jahrbüchern), dazu **Zeit und Wert des engsten Abstands am Standort**; Bedeckungen durch den Mond immer am Standort mit Kontaktzeiten |
| Darstellung | **Sucher** (Punkte mit Namen, Grösse nach Helligkeit, Scheibe sobald grösser als ein Bildpunkt, Bahn ± 3 h für einen gewählten Planeten), **Horizont 360°** (Marken), Bereich **«Himmel»** (Tabelle und Ereignisliste mit anklickbaren Zeiten) |
| Helligkeit | **Mallama & Hilton (2018)**, Astronomy and Computing 25, 10–24 (Grundlage des Astronomical Almanac) |
| Referenzen | Download aus **JPL Horizons** (Register `jpl-horizons-de441`) und der **NASA-Transitseite** (Espenak) als Testreferenz |

## Entscheidung

1. **Ephemeride:** `plan94` liefert heliozentrische Örter im mittleren J2000-System (dynamisch); sie werden mit der
   transponierten Rahmenverschiebung (`bp06` bei J2000) ins GCRS gedreht und zur baryzentrischen Sonne aus `epv00`
   addiert. Danach dieselbe Kette wie Sonne und Mond (`ObserverFrame::sight`: Lichtlaufzeit iterativ, Aberration,
   Äquinoktium des Datums, topozentrisch). `Body` hat dafür sieben neue Werte; der Vertrag der Rückwärtssuche
   (`SearchQuery` v1) bleibt auf Sonne und Mond beschränkt.
2. **Geprüfte Genauigkeit und Gültigkeit:** 1972–2100 (UTC-Schaltsekundentabelle ab 1972; Prüfdaten bis 2100).
   Richtungsschranke je Planet aus dem grössten Fehler von `plan94` gegen Horizons-Vektoren alle 61 d
   1972–2100 (P4-03), auf die kleinste Erdentfernung umgerechnet, mit Reserve: Merkur 4″, Venus 16″, Mars 100″,
   Jupiter 65″, Saturn 95″, Uranus 80″, Neptun 13″. Ausserhalb erscheint eine Warnung wie bei Sonne und Mond.
3. **Erscheinung:** Durchmesser aus dem Äquatorradius (IAU 2015); Phase und Phasenwinkel aus der Geometrie
   Sonne–Planet–Erde; Helligkeit nach Mallama & Hilton (2018) mit allen Zweigen nach Phasenwinkel, Saturn mit
   Ringen (Ringneigung als geometrisches Mittel der Breiten von Erde und Sonne über der Ringebene, 0 bei
   entgegengesetzten Seiten, wie Horizons), Uranus mit Breite des Subpunkts, Neptun zeitabhängig. Mars **ohne** die
   Korrekturtabellen für Rotation und Jahreszeit (bis 0,08 mag). Ausserhalb des Gültigkeitsbereichs der Formel
   (Merkur > 173°, Venus > 179° Phasenwinkel) keine Helligkeit.
4. **Ereignisfindung** (`pp_astro::planet_events`), jede mit grober Abtastung fester Schrittweite und Verfeinerung
   mit der vollen Kette:

   | Ereignis | Bedingung | Abtastung | Verfeinerung |
   |---|---|---|---|
   | Opposition, Konjunktion mit der Sonne (untere/obere) | geozentrische scheinbare ekliptikale Länge Planet − Sonne = 180° bzw. 0° | 1 d | regula falsi auf 1 s |
   | grösste Elongation (Merkur, Venus) | Maximum des geozentrischen Abstands zur Sonne | 1 d | goldener Schnitt auf 60 s |
   | Konjunktion Planet–Planet | gleiche geozentrische ekliptikale Länge | 1 d | 1 s |
   | Konjunktion Mond–Planet | gleiche geozentrische ekliptikale Länge | 6 h | 1 s |
   | engster Abstand am Standort | Minimum des topozentrischen scheinbaren Abstands | 30 min in ± 12 h (Mond), 6 h in ± 5 d | goldener Schnitt auf 1 s |
   | Bedeckung durch den Mond, Merkur-/Venustransit | Abstand der Mittelpunkte = R ± r am Standort (Kontakte I–IV, Maximum) | Kandidat aus der Konjunktion | 0,1 s |
   | frei definierter Winkelabstand | topozentrischer Abstand ≤ θ (0,01°–90°) | 1 h (Mond), 6 h (Sonne, Merkur, Venus), 1 d | 1 s |

   Garantie: Ein Ereignis aus Nullstellen der Längendifferenz geht nur verloren, wenn zwei gleichartige näher als
   ein Abtastschritt beieinander liegen. Beim Winkelabstand werden die Kandidatenfenster mit einer Schranke der
   Abstandsänderung (0,75°/h mit Mond, 0,15°/h sonst) und der grössten Parallaxe erweitert. Geprüft durch eine
   Suche mit vierfach feineren Schritten (2026–2029, über 300 Ereignisse, gleiche Liste).
5. **Unsicherheit je Ereignis:** Richtungsunsicherheit der beiden Körper (Summe der Schranken) und daraus die
   Zeitunsicherheit = Richtungsschranke / Annäherungsgeschwindigkeit; bei Kontakten aus der Geschwindigkeit des
   Abstands, beim Maximum aus der Krümmung. Die Liste zeigt sie als «± …». Die Abnahmetests prüfen, dass die
   Referenzzeiten innerhalb dieser Angabe liegen – so wird auch die Angabe selbst geprüft.
6. **Oberfläche:** Bereich «Himmel» mit den Abschnitten «Planeten» (Tabelle zur eingestellten Zeit mit Azimut,
   Höhe, RA/Dek. des Datums, Helligkeit, Entfernung, Durchmesser, Elongation, Phase, Auf-/Untergang und
   Kulmination am lokalen Tag) und «Planetenereignisse» (Zeitraum 1–10 Jahre, Filter, «nur über dem Horizont»,
   frei definierter Winkelabstand, Abbrechen; jede neue Suche ersetzt die laufende). Sucher und Horizont 360°
   zeigen die Planeten, Schalter und Bahnwahl im Bereich des Suchers (lokal gespeichert).

## Prüfung

| Test | Referenz | Ergebnis |
|---|---|---|
| P4-01 Örter, Helligkeit, Entfernung, Durchmesser | Horizons, 7 Planeten × Zeitpunkte 1972–2097 × Bern/Lissabon | Richtung innerhalb der Schranke (grösste Abweichung Uranus 70″), Helligkeit ≤ 0,02 mag (Mars 0,08) |
| P4-02 Ereigniszeiten | aus Horizons-Reihen unabhängig in Python gerechnet (nur Standardbibliothek) | alle innerhalb der ausgewiesenen Unsicherheit |
| P4-03 Schranken von plan94 | Horizons, heliozentrische Vektoren alle 61 d 1972–2100 | Schranken gelten |
| P4-04 Transite | NASA (Espenak), geozentrische Kontakte 2004–2039 auf die Minute | innerhalb Unsicherheit + 90 s |

## Folgen

- Ereigniszeiten äusserer Planeten sind wegen `plan94` nur auf Minuten bis etwa eine halbe Stunde genau
  (Opposition Saturn ± 29 min); die App zeigt das an. Für Bedeckungen durch den Mond und Merkurtransite reicht die
  Genauigkeit für die Planung auf Sekunden bis wenige Minuten; Venustransit ± 5 min (nächster 2117, ausserhalb).
- Eine genauere Ephemeride (z. B. VSOP87 oder JPL DE) kann später hinter denselben Port treten; Tests und
  Schranken bleiben die Messlatte.
- Die Rückwärtssuche kennt weiterhin nur Sonne und Mond.
