# ADR-0049: Luftbild auf dem Gelände der 3D-Szene (VIS-003, P8 V1)

Status: **Akzeptiert** (Handtest und Freigabe 2026-12-21)

Bezug: VIS-003 «texturiertes Gelände, Satellitenoberfläche»; [ADR-0038](0038-3d-szene-threejs.md) (3D-Szene), [ADR-0045](0045-luftbild-swisstopo.md) (Luftbild der Karte).

## Kontext

Freigabe des Auftraggebers vom 2026-12-21: Die 3D-Szene darf SWISSIMAGE von swisstopo (`wmts.geo.admin.ch`) verwenden, mit der bestehenden Zustimmung zum
Luftbild der Karte. Kein neuer Anbieter, keine neue Bibliothek.

## Entscheidung

1. **Zwei Bilder.** Fern für den gewählten Radius, nah (bis 2,5 km) schärfer. Je Bild der feinste Zoom, der mit höchstens 12 × 12 Kacheln auskommt. Bei
   Grindelwald sind das je 7 × 7 Kacheln: rund 26 m je Bildpunkt fern (20 km Radius), rund 3 m nah; zusammen 98 Anfragen.
2. **Lage aus dem Kern.** Das Geländegitter liefert neu je Ecke Breite und Länge (`geo_deg`); die Oberfläche rechnet daraus nur die Bildkoordinaten
   (Web-Mercator). Die Lage des Geländes und der Gestirne ändert sich nicht.
3. **Zustimmung und Netz.** Ankreuzfeld «Luftbild auf dem Gelände», nur bei Online-Karte sichtbar und anfangs aus. Ohne Zustimmung keine Anfrage; die
   Zustimmung gilt gemeinsam mit dem Luftbild der Karte (die Ebene der Karte wird dadurch nicht eingeschaltet). Ausserhalb des Gebiets von SWISSIMAGE wird
   nichts angefragt. Kacheln werden nicht gespeichert (nur der Zwischenspeicher der WebView).
4. **Darstellung.** Nur im Aussehen «Foto»; das Bild wird um den Faktor 1,8 aufgehellt, Licht und Dunst wirken darauf. «Präzision» bleibt unverändert.

## Folgen und Grenzen

- Schatten, Schnee und Jahreszeit stammen vom Aufnahmetag und passen nicht zum geplanten Zeitpunkt.
- Schattenhänge bei tiefer Sonne sind sehr dunkel.
- Das Gelände bleibt so grob wie bisher (Etappe V2); auf steilen Flanken ist das Bild verzerrt.
- Ausserhalb der Schweiz und des Grenzgebiets bleibt die Fläche ohne Bild (einfarbig).
