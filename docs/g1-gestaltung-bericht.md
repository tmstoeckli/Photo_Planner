# Gestaltungs-Etappe G1 – Navigationsleiste, Karte gross, Sucher und Sichtlinie zoombar

Auftrag (2026-12-17, nach dem Abschluss von P3): Darstellung vor P4 überarbeiten, erster Schritt: Navigationsleiste
oben, Karte gross oben, Sucher grösser und wie die Karte mit der Maus vergrösser- und verschiebbar, Sichtlinie gleich.
Rechnungen, Verträge und gespeicherte Projekte bleiben unverändert.

## Entscheide des Auftraggebers (2026-12-17)

| Frage | Entscheid |
|---|---|
| Navigationsleiste | **Arbeitsbereiche**: Planen, Himmel, Rückwärtssuche, Rechner, Projekt, Offline-Pakete; die Seitenleiste links (Projekt, Standorte und Ziele, Zeit, Kamera, Höhenmodell) bleibt in allen Bereichen |
| Anordnung «Planen» | **Karte oben** über die volle Breite, darunter **Sucher und Sichtlinie nebeneinander** (Sucher breiter); Trennlinie mit der Maus verschiebbar, wird gespeichert |
| Mausrad und Ziehen | **Nur Darstellung**: Mausrad vergrössert um den Mauszeiger, Ziehen verschiebt, Doppelklick oder «1:1» setzt zurück; Brennweite, Ausrichtung und alle Werte bleiben |
| Grösse des Suchers | **Füllt den Platz** unter der Karte (Seitenverhältnis des Sensors bleibt), Knopf «Vollbild» |
| Nach dem ersten Handtest | **Zweite Trennlinie unter Sucher und Sichtlinie**, damit Karte und Sucher beide gross sein können; **gesetzte Standorte und Ziele mit der Maus ziehen** |

## Was neu ist

- **Navigationsleiste oben:** Knopf für die Seitenleiste, Titel, sechs Arbeitsbereiche, Status, Farbschema. Der
  gewählte Bereich wird gespeichert (wie Farbschema und eingeklappte Abschnitte).
- **Bereiche:**
  - *Planen*: Karte, darunter Sucher und Sichtlinie; unterhalb (Seite scrollt) die Sucher-Einstellungen
    (Ausrichtung, Himmel, Komposition und Export, Hindernisse, Sonne/Mond-Tabelle), die Einzelheiten der
    Sichtlinie, Zeitleiste und Horizont 360° mit Milchstrasse.
  - *Himmel*: Sonne und Mond, Finsternisse, Himmelsqualität.
  - *Rückwärtssuche*: Karte oben (zum Zeichnen von Gebiet und Ausschlüssen), Suche darunter.
  - *Rechner*: Fotorechner. *Projekt*: Varianten, Fotoeinsätze, Vergleich. *Offline-Pakete*: Pakete.
- **Sucher:** füllt den Platz; Kopfzeile mit Blickrichtung und Bildwinkel, Knöpfe «+», «−», «1:1», Massstab und
  «Vollbild» (ganzes Fenster, Esc beendet). Beim Vergrössern folgen Lagen und echte Grössen (Sonne, Mond, Erdschatten)
  dem Massstab; Schrift, Sternpunkte, Zeichen und Linien behalten ihre Grösse. Der **Export** nutzt immer die ganze
  Zeichnung ohne Zoom.
- **Sichtlinie:** Kurzbefund (sichtbar/verdeckt, Distanz, Azimut, Höhenwinkel) und Profil, das den Platz füllt und
  sich gleich bedienen lässt; die Achsen zeigen den sichtbaren Ausschnitt (Distanz und Höhe).
- **Zwei Trennlinien:** unter der Karte (Höhe der Karte) und unter Sucher/Sichtlinie (deren Höhe), je in Prozent der
  Fensterhöhe (15–150 %), gespeichert. Zusammen dürfen sie grösser als das Fenster sein; die Seite scrollt dann.
- **Karte:** passt sich den Trennlinien und dem Bereichswechsel an; sie bleibt beim Wechsel geladen.
- **Punkte ziehen:** Über einem Standort oder Ziel wird der Mauszeiger zum Verschiebekreuz. Maustaste drücken und
  ziehen: Punkt, Sichtlinien und Richtungen von Sonne/Mond folgen; beim Loslassen übernimmt die App die neue Lage
  (auf 6 Nachkommastellen) und liest die Geländehöhe neu. Danach rechnen Sucher, Sichtlinie und Vergleich neu. Ein
  Klick direkt nach dem Ziehen setzt keinen neuen Punkt.

Technik: `zoom.ts` (reine Rechnung: Massstab 1–40, Punkt unter dem Mauszeiger bleibt stehen, Ausschnitt bleibt in
der Zeichnung), `ZoomPan.tsx` (Maus, Knöpfe), `useElementSize.ts`, `layout.tsx` (Bereich, Trennlinie),
`Viewfinder.tsx` und `Profile.tsx` (Zoom), `MapView.tsx` (Grössenänderung, Ziehen), `mapDrag.ts` (vorläufige Lage
beim Ziehen), `App.tsx`, `style.css`.

## Prüfungen (2026-12-17)

- `npm run verify`: alle 6 Prüfungen grün; Vitest Verträge 94/94, Desktop 115/115 (neu: `zoom.test.ts` 4 Tests,
  `mapDrag.test.ts` 3 Tests, `layout.test.ts` mit Bereich und beiden Höhen). Rust unverändert.
- Im Browser (ohne Programmkern) angesehen: Navigationsleiste, Bereichswechsel, Karte oben, Sucher und Sichtlinie
  darunter, Trennlinie (Karte nach dem Ziehen 38 % der Höhe, gespeichert). **Nicht gesehen:** Sucher und Profil mit
  echten Daten, Zoom mit der Maus, Vollbild und Export – das leistet der Handtest.

## Handtest

App neu starten (`target\p2\debug\photoplanner-desktop.exe`). Ein Projekt mit Standort, Ziel und Höhenkachel öffnen,
z. B. Männlichen → Eiger.

1. Oben die Leiste: «Planen» ist hervorgehoben. Karte oben, darunter links der Sucher (breiter), rechts die Sichtlinie.
2. Die obere Trennlinie (kleiner Balken zwischen Karte und Sucher) nach unten ziehen: nur die Karte wird höher, der
   Sucher behält seine Höhe und rutscht nach unten. Die untere Trennlinie (unter Sucher und Sichtlinie) nach unten
   ziehen: Sucher und Sichtlinie werden höher; die Seite scrollt, wenn beides nicht mehr ins Fenster passt. Die Karte
   bleibt scharf und ohne graue Ränder. App schliessen und neu starten: beide Höhen und der Bereich bleiben.
3. **Sucher:** Mausrad über dem Eigergipfel nach vorn: der Gipfel bleibt unter dem Mauszeiger, alles wird grösser,
   Schrift und Sternpunkte bleiben gleich gross; Massstab z. B. «2×». Mit gedrückter Maustaste ziehen: Ausschnitt
   wandert. Doppelklick: ganze Zeichnung («1×»). Die Werte (Blick, Bildwinkel, Tabelle Sonne/Mond) ändern sich nie.
4. Mond oder Sonne im Bild: beim Vergrössern wächst die Scheibe mit (echte Grösse), die Bahnpunkte nicht.
5. «Vollbild»: der Sucher füllt das ganze Fenster; Zoom geht dort ebenso. Esc beendet.
6. Vergrössert lassen und unter «Sucher: Ausrichtung, Himmel, Komposition und Export» ein PNG exportieren: das Bild
   zeigt die **ganze** Zeichnung, nicht den Ausschnitt.
7. **Sichtlinie:** Profil füllt die rechte Spalte; Mausrad über der Abschattung vergrössert dort, die Beschriftung
   unten links/rechts zeigt die sichtbare Distanz (z. B. «3.10 km» … «4.25 km»), links die Höhen; Doppelklick zurück.
8. Bereiche durchklicken: «Himmel», «Rückwärtssuche» (Karte oben, Gebiet zeichnen geht), «Rechner», «Projekt»,
   «Offline-Pakete»; zurück zu «Planen»: Karte an derselben Stelle, Zoom des Suchers wie verlassen.
9. **Punkte ziehen:** auf der Karte den Standort (blau) mit gedrückter Maustaste etwas verschieben und loslassen: in
   der Seitenleiste ändern sich Breite und Länge, Sucher und Sichtlinie rechnen neu. Ebenso das Ziel (rot). Während des
   Ziehens bewegt sich die Karte nicht, und es entsteht kein neuer Punkt, auch wenn «+ Standort» gewählt ist.
10. Knopf ⇤ links oben blendet die Seitenleiste aus, ⇥ wieder ein. Farbschema «Rotlicht»: Leiste, Sucher und
   Sichtlinie rot.

## Abnahme

- Handtest durch den Auftraggeber: bestanden (2026-12-18, zusammen mit G2).
- Committet und gepusht auf Anweisung (2026-12-18, ein Commit mit G2).
