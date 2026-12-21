# P8 Etappe V4 – Atmosphäre in 3D (VIS-003, ADR-0052)

Stand: 2026-12-21. Umgesetzt und abgenommen (Handtest i.O.).

## Geprüft

- Oberflächentests: 2 % Kontrast bei der Sichtweite, Hof um die Sonne, Abendrot auf der Sonnenseite, Angleichung bei Nebel, Stelle im Shader.
- Testvariante der App, Grindelwald, «Frei umsehen», 60, 20 und 5 km: keine Fehlermeldung; dabei den Fehler mit dem Boden unter der Kamera gefunden
  (seit P5 vorhanden), behoben und erneut angesehen.

## Nicht geprüft

Taghimmel mit Sonne und Nachthimmel am Bildschirm, abgelöstes 3D-Fenster.

## Handtest

App neu starten, «Beispiel laden», Abschnitt «3D-Szene», Aussehen «Foto».

1. Ansicht «Frei umsehen»: nach unten ziehen; überall unter dem Horizont ist Boden, kein Durchblick.
2. Sichtweite 150, 60, 20 und 5 km durchschalten: ferne Berge verblassen zunehmend, der Himmel wird bei 5 km grau.
3. Zeit so schieben, dass die Sonne knapp über oder unter dem Horizont steht, und zur Sonne drehen: warmer Horizont dort, kühler auf der Gegenseite.
4. Tagsüber zur Sonne schauen: heller Hof um die Sonne.
5. Aussehen «Präzision»: weisser Himmel wie bisher, Sichtweite ausgegraut.
6. App neu starten: Die gewählte Sichtweite ist noch eingestellt.
