# Gestaltungs-Etappe G2 – Einstellungen, Seitenleiste, Sucher mit der Maus, Beschnitt, Zoom für Horizont und Zeitleiste

Auftrag (2026-12-18, Liste des Auftraggebers): Einstellungen bündeln, Breite der Seitenleiste mit der Maus,
Kamera im Sucher mit der Maus ausrichten, Ausschnitt kleiner als das Bildfeld, Horizont und Zeitleiste zoombar.
Rechnungen, Verträge und gespeicherte Projekte bleiben unverändert. Baut auf G1 auf (beide noch nicht committet).

## Entscheide des Auftraggebers (2026-12-18)

| Frage | Entscheid |
|---|---|
| Bereich «Einstellungen» | **Verwaltung und Vorgaben**: Farbschema, Geräteprofile (direkt, kein eigenes Fenster mehr), Höhenmodell/GeoTIFF, Refraktion, Offline-Pakete. In der Seitenleiste bleiben Projekt, Standorte und Ziele, Zeit, Kamera-Kombination. «Offline-Pakete» ist kein eigener Bereich mehr. |
| Sucher mit der Maus | **Ziehen = Kamera**: Ziehen ändert Schwenk (Azimut) und Neigung so, dass das Bild der Maus folgt; Shift + Ziehen dreht (Roll); Mausrad = Lupe wie bisher; Ausschnitt verschieben mit der rechten Maustaste oder Leertaste + Ziehen |
| «Ausschnitt verkleinern» | **Beschnittrahmen** im Sucher (frei oder fest 1:1, 4:5, 5:4, 3:2, 2:3, 16:9, 9:16), mit der Maus verschieb- und veränderbar; Anzeige der Brennweite mit gleichem Bildwinkel und der Pixelzahl; Export wahlweise nur den Beschnitt |
| Freie Fensteranordnung | **Spätere Etappe G3** (Sucher usw. als eigenes Fenster); in G2 nicht umgesetzt |

## Was neu ist

- **Einstellungen** (oben, letzter Bereich): Farbschema, Kamera- und Objektivprofile (die Bibliothek steht direkt
  im Bereich), Höhenmodell mit «GeoTIFF importieren …», Refraktionsmodell, Offline-Pakete. «Profile verwalten …» in
  der Kamera-Kombination springt dorthin. Ein früher gespeicherter Bereich «Offline-Pakete» öffnet «Einstellungen».
- **Seitenleiste:** Die Linie rechts davon lässt sich ziehen (220–640 px); die Breite wird gespeichert, Doppelklick
  setzt sie auf 320 px zurück. Auf schmalen Fenstern (Seitenleiste über dem Inhalt) gibt es keine Linie.
- **Sucher mit der Maus:**
  - Ziehen: Schwenk und Neigung. Gerechnet in der Bildebene (gnomonisch, mit Roll): Ziehen vom Bildmittelpunkt an den
    rechten Rand schwenkt um den halben horizontalen Bildwinkel nach links; bei Neigung *h* zählt eine waagrechte
    Bewegung im Azimut 1/cos *h*-fach.
  - Shift + Ziehen: Roll, um den Bildmittelpunkt; die Drehung folgt dem Winkel der Maus.
  - Die Felder Schwenk, Neigung und Roll zeigen die Werte sofort (auf 0,01° gerundet). Bis der Kern die Szene neu
    gerechnet hat (Verzögerung 250 ms), verschiebt bzw. dreht die App das bestehende Bild als Vorschau.
  - Mausrad: Lupe wie in G1. Rechte Maustaste oder Leertaste + Ziehen: vergrösserten Ausschnitt verschieben.
  - **Umgebung** (nach dem zweiten Handtest): Mausrad nach hinten oder «−» ohne Lupe zeigt mehr als das Bildfeld. Die
    App rechnet dafür eine zweite Szene mit kürzerer Brennweite und derselben Ausrichtung (ohne Verzeichnung und
    Breathing); ein weisser Rahmen mit abgedunkelter Umgebung zeigt das Bildfeld der gewählten Brennweite, z. B.
    «600 mm (Umgebung wie 24 mm)». Je Mausradschritt wird die Brennweite um den Faktor 1,25 kürzer, bis höchstens 120°
    horizontalem Bildwinkel (Kleinbild: 10,4 mm). Mausrad nach vorne führt zurück bis zum Bildfeld, danach greift
    die Lupe. Nur Anzeige: Kamera-Kombination, Export, Tabellen und Kennzahlen bleiben bei der gewählten Brennweite;
    Drittel- und Gestaltungslinien sind in der Umgebung ausgeblendet, der Beschnittrahmen liegt im Bildfeld.
  - Doppelklick: zurück auf das Bildfeld der gewählten Brennweite, ohne Lupe und ohne Umgebung (1:1). Die Kamera bewegt sich erst ab 3 px Mausweg, ein Klick oder
    Doppelklick verstellt sie also nicht.
  - Die Neigung bleibt beim Ziehen zwischen −88,99° und 88,99°; der Kern rechnet nur −89° bis 89°. *Korrektur nach
    dem ersten Handtest:* Vorher liess sich weiter ziehen, die Rechnung schlug fehl und der Sucher wurde weiss. Eine
    bereits zu steil gespeicherte Neigung setzt die App beim Rechnen auf die Grenze.
- **Beschnittrahmen** (Kopfzeile des Suchers, «Beschnitt»): Rahmen mit abgedunkelter Umgebung. «Rahmen bearbeiten»:
  Rahmen ziehen = verschieben, Ecken = Grösse (festes Verhältnis bleibt), «Rahmen fertig» = wieder Kamera ziehen.
  Unter dem Sucher: Grösse in Prozent des Bildfelds, **Brennweite mit gleichem Bildwinkel** (Brennweite ÷ Anteil der
  Breite), Bildwinkel des mittigen Beschnitts und **Pixel** aus dem Kameraprofil (Hochformat vertauscht). Der
  Rahmen wird auf dem Rechner gespeichert (nicht im Projekt). In «Komposition und Export» exportiert «nur Beschnitt»
  den Rahmeninhalt; Rahmen und Abdunkelung erscheinen nie im Export.
- **Zeitleiste:** Mausrad vergrössert die Zeitachse um den Mauszeiger (bis 30 min), rechte Maustaste + Ziehen
  verschiebt, Knöpfe «+», «−», «ganz» und Anzeige des Fensters (z. B. 08:00–12:00). Die Teilstriche passen sich an
  (ganzer Tag alle 2 h, bei 4 h alle 30 min, bis 5 min). Klicken und Ziehen setzen den Zeitpunkt wie bisher.
- **Horizont 360°:** Mausrad vergrössert den Azimut um den Mauszeiger (bis 10°), Ziehen verschiebt, ein Klick ohne
  Ziehen richtet den Sucher aus. Die Höhenachse passt sich dem Gelände im sichtbaren Ausschnitt an; die Teilstriche
  zeigen Himmelsrichtungen und Grade (bis 1°).

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün (Vitest Verträge 94, Desktop 135).
- Neue Tests: `viewfinderDrag.test.ts` (Schwenk am Bildrand = halber Bildwinkel, Neigung, 1/cos *h*, Roll 90°,
  Drehsinn, Vorschau ist genau die Umkehrung), `crop.test.ts` (Verhältnis 4:5 in 3:2, Anpassen an das Bild, Ecke
  ziehen, Brennweite/Bildwinkel/Pixel, Speichern), `axisZoom.test.ts` (Zeitfenster 08–12 h, Grenzen, Teilstriche), `wideView.test.ts` (Rahmen 600 mm in 24 mm = 1/25,
  kürzeste Brennweite bei 120°, Mausradschritte, Kamera ohne Verzeichnung, Beschnitt im Rahmen),
  `layout.test.ts` (Breite der Seitenleiste, «offline» → «Einstellungen»).
- Im Browser ohne Programmkern gesehen: Bereich «Einstellungen» mit Farbschema und Geräteprofilen; Seitenleiste mit
  der Maus von 320 auf 440 px gezogen (gespeichert), Doppelklick zurück auf 320 px; Auswahl «Beschnitt» und
  Bedienhinweis im Sucher. **Nicht gesehen:** Kamera ziehen, Beschnittrahmen bearbeiten, Export, Zoom von Zeitleiste
  und Horizont – sie brauchen Szene und Tagesdaten des Kerns; das deckt der Handtest ab.
- App gebaut: `target/p2/debug/photoplanner-desktop.exe`.

## Handtest

1. **Einstellungen:** Bereich «Einstellungen» öffnen: Farbschema, Kamera- und Objektivprofile, Höhenmodell (mit
   «GeoTIFF importieren …»), Refraktion, Offline-Pakete. In der Seitenleiste stehen nur noch Projekt, Standorte und
   Ziele, Zeit und Kamera. In «Planen» bei der Kamera «Profile verwalten …» → springt zu «Einstellungen».
2. **Seitenleiste:** Linie rechts der Seitenleiste ziehen → Breite ändert sich; App neu starten → Breite bleibt;
   Doppelklick auf die Linie → zurück auf die Vorgabe.
3. **Sucher, Schwenk und Neigung:** Im Sucher einen Gipfel von der Bildmitte nach rechts ziehen → der Gipfel folgt
   der Maus, «Schwenk» im Feld wird kleiner (nach links). Nach unten ziehen → «Neigung» steigt. Ziehen von der
   Mitte bis an den rechten Rand: Schwenk ändert sich um den halben horizontalen Bildwinkel (Kopfzeile).
4. **Roll:** Shift gedrückt halten und im Kreis um die Bildmitte ziehen → Bild dreht mit, «Roll» ändert sich; eine
   Vierteldrehung im Uhrzeigersinn ergibt −90° (Wasserwaage dreht mit).
5. **Steil nach oben:** Mehrmals nach unten ziehen, bis die Neigung nicht mehr steigt → sie bleibt bei 88,99°
   (gesamt, Kopfzeile «Neigung»), das Bild bleibt sichtbar. Doppelklick → ganze Zeichnung (1:1), Schwenk und
   Neigung unverändert.
6. **Umgebung:** Brennweite 600 mm wählen. Im Sucher das Mausrad nach hinten drehen → das Bild zeigt mehr
   Umgebung, in der Mitte ein weisser Rahmen «600 mm (Umgebung wie … mm)», in der Kopfzeile «Umgebung wie … mm».
   Weiter drehen bis etwa 24 mm: Der Rahmen ist dann 24/600 = 4 % so breit und hoch wie der Sucher. Kopfzeile
   «Bildwinkel» und die Kamera-Kombination zeigen weiterhin 600 mm. Mausrad nach vorne → zurück bis zum Bildfeld,
   danach Lupe. Doppelklick → Bildfeld 600 mm ohne Rahmen. Export in der Umgebung → Bild der 600 mm.
7. **Lupe und Verschieben:** Mausrad vergrössert wie bisher; mit der rechten Maustaste (oder Leertaste + linke
   Maustaste) ziehen verschiebt den vergrösserten Ausschnitt, ohne Schwenk oder Neigung zu ändern.
8. **Beschnitt:** «Beschnitt» auf «frei» → Rahmen mit dunkler Umgebung, Bearbeiten ist an. Rahmen auf etwa die
   halbe Breite ziehen: die Zeile unter dem Sucher zeigt ca. 50 % und «wie» die doppelte Brennweite (z. B. 24 mm →
   48 mm) sowie die halbe Pixelbreite des Kameraprofils. Auf «4:5» wechseln → Rahmen hochformatig, Ecken behalten
   das Verhältnis. «Rahmen fertig» → Ziehen schwenkt wieder die Kamera.
9. **Export mit Beschnitt:** In «Komposition und Export» «nur Beschnitt» anhaken und exportieren → das Bild zeigt
   genau den Rahmeninhalt, ohne Rahmen und Abdunkelung. Ohne Haken → ganzes Bild, ebenfalls ohne Rahmen.
10. **Zeitleiste:** Mausrad über 10 Uhr → Fenster wird enger, die Anzeige rechts nennt das Fenster; bis etwa
   08:00–12:00 vergrössern → Teilstriche alle 30 min mit Uhrzeit. Rechte Maustaste + Ziehen verschiebt das Fenster.
   Klick setzt den Zeitpunkt (Sucher folgt). «ganz» → wieder der ganze Tag.
11. **Horizont:** Mausrad über einem Gipfel → Azimut wird gedehnt, Höhenachse passt sich an, Teilstriche in Grad.
   Ziehen verschiebt; ein Klick ohne Ziehen richtet den Sucher auf diesen Azimut aus. «ganz» → 0°–360°.

## Abnahme

- Handtest durch den Auftraggeber: bestanden (2026-12-18).
- Committet und gepusht auf Anweisung (2026-12-18, zusammen mit G1).
- Offen für später: freie Fensteranordnung (G3).
