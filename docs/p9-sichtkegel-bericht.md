# Sichtkegel und Kartendrehung (GEO-004)

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

- **Sichtkegel:** Die Karte zeigt am aktiven Standort einen Kegel in Blickrichtung des Suchers. Der Öffnungswinkel ist der waagrechte Bildwinkel von Kamera und Objektiv
  (derselbe Wert wie im Sucher und im Export), die Reichweite die Entfernung zum Ziel im Sucher, ohne Ziel 10 km. Eine gestrichelte Achse zeigt die Blickrichtung.
  Der Kegel folgt Schwenk, Objektiv und Standort sofort; er gehört zur Ebene «Sichtlinien» (dort ein- und ausschaltbar) und steht in der Legende.
- **Kartendrehung:** Die Karte liess sich schon drehen (rechte Maustaste ziehen, Kompass-Knopf oben rechts setzt Norden nach oben, die Drehung wird mit dem Projekt gespeichert).
  Neu sind zwei Knöpfe unter den Kartenknöpfen: «Norden oben» und «Blickrichtung oben» (dreht die Karte so, dass die Blickrichtung der Kamera nach oben zeigt).
- **Blickrichtung auf der Karte setzen:** Am Ende der gestrichelten Achse sitzt ein weisser Griff mit blauem Rand. Wer ihn mit der Maus zieht, dreht den Kegel mit; beim Loslassen
  richtet sich der Sucher auf diese Richtung aus (Azimut; der Höhenwinkel bleibt). Während des Ziehens wird nur die Karte neu gezeichnet, der Sucher rechnet erst beim Loslassen.
  Das gilt auch im gelösten Kartenfenster (gleicher Weg wie beim Ziehen von Standorten und Zielen).
- Der Kegel erscheint auch im gelösten Kartenfenster; die Kegeldaten gehören zum Kartenzustand.
- **Nicht geändert:** Projektdatei und Verträge (der Kegel wird aus dem Sucher gerechnet, nicht gespeichert).

## Geprüft

- Vitest `mapGeometry.test.ts` (7 Fälle, darunter `bearingDeg` als Umkehrung von `destination` und das Mitdrehen des Kegels beim Ziehen), mit unabhängiger Gegenrechnung (Haversine und Anfangsrichtung auf der Kugel): Der Bogen liegt auf 10 km Reichweite (3 Nachkommastellen),
  die Ränder liegen bei Blickrichtung ∓ halber Bildwinkel (70°/90°/110° auf 4 Nachkommastellen), über den Nordsprung (350°→20°) ohne Lücke; unsinnige Bildwinkel werden begrenzt.
- Typprüfung und `npm run verify` (siehe unten).

## Nicht geprüft

- Die Darstellung im laufenden Fenster (Farbe, Lesbarkeit über Relief und Luftbild, Lage der Knöpfe auf kleinen Fenstern).
- Die Kugelnäherung für die Darstellung (bis 10 km Abweichung zur Ellipse im Zehntelprozentbereich); sie dient nur der Zeichnung, nicht der Berechnung.

## Handtest

Zuerst alle Fenster mit der App schliessen. Dann starten (Beispiel laden, Standort Grindelwald, Ziel Eiger):

1. Auf der Karte erscheint ein blauer Kegel vom Standort Richtung Eiger. Im Sucher schwenken (Azimut ändern): Der Kegel dreht mit. Objektiv wechseln (z. B. 24 mm → 200 mm): Der Kegel wird schmaler.
2. «Blickrichtung oben»: Die Karte dreht sich, die gestrichelte Achse zeigt nach oben. «Norden oben»: zurück.
3. Den weissen Griff am Ende der Achse ziehen und loslassen: Der Sucher dreht sich auf diese Richtung (Azimut im Sucher stimmt mit der Richtung des Griffs überein).
4. Unter «Ebenen und Legende» «Sichtlinien» abwählen: Kegel und Sichtlinien verschwinden.
