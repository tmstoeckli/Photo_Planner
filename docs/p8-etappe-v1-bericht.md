# P8 Etappe V1 – Luftbild auf dem Gelände (VIS-003, ADR-0049)

Stand: 2026-12-21. Umgesetzt und abgenommen (Handtest i.O.).

## Geprüft

- Tests: Kern (Breite und Länge je Gitterecke), Oberfläche (Zoomwahl, nur Kacheln im Gebiet, Ausrichtung Norden/Osten, Teilung nah/fern).
- In der Testvariante der App (Beispiel Grindelwald): vor der Zustimmung keine Anfrage an swisstopo; danach 98 Anfragen (Zoom 12 und 15), keine
  Verstösse gegen die Inhaltsrichtlinie; Bild in Vogelperspektive und Sucherblick.

## Nicht geprüft

Abgelöstes 3D-Fenster, Verhalten ohne Netz, Radius 80 km am Bildschirm.

## Handtest

Mit geschlossener App neu starten, «Beispiel laden», Karte «Online», Abschnitt «3D-Szene».

1. Ansicht «Vogelperspektive»: Ankreuzen «Luftbild auf dem Gelände». War das Luftbild noch nie aktiviert, erscheint zuerst die Rückfrage zu swisstopo.
2. Nach dem Laden: Luftbild auf dem Relief; die Häuser und die Strasse von Grindelwald liegen beim roten Punkt im Talboden, Norden und Süden nicht vertauscht.
3. Ansicht «Wie der Sucher»: Azimut 208,0°, Höhe 26,1°, Bildwinkel vertikal 2,3° (Eiger). Die Schattenseite ist dunkel.
4. Aussehen «Präzision»: kein Luftbild, Ankreuzfeld ausgegraut.
5. Haken entfernen: das Gelände erscheint wieder in den bisherigen Farben.
6. App neu starten: der Haken ist noch gesetzt.
