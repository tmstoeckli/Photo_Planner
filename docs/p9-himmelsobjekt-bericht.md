# Himmelsobjekt im Projekt speichern (AST-006)

Stand: 21.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

- Das im Sucher gewählte Objekt (Deep-Sky, Stern, Sternbild oder aus einem Plugin) wird je Variante mit dem Projekt gespeichert und beim Öffnen wieder gesetzt.
  Gespeichert werden Art, Kennung und Name (`skyObject` im Vertrag `Scenario`, optional).
- Ein neues Projekt beginnt ohne Objekt. Bisher blieb die Wahl beim Wechsel des Projekts stehen und ging beim Beenden verloren.
- Lässt sich die Kennung auf einem Rechner nicht auflösen (z. B. Stern ohne Hipparcos-Paket), zeigt der Sucher einen Hinweis statt eines Fehlers.

## Geprüft

- Speichern, Laden und Varianten (`projectSky.test.ts`), Vertrag (`scenario.with-sky-object.v1.json`), unbekannte Kennung (`sky_in_viewfinder.rs`).
- Testvariante mit eigenem Datenordner: M 31 gewählt, gespeichert, neues Projekt, wieder geöffnet.

## Grenze

- Ältere Fassungen der App lehnen ein Projekt mit gespeichertem Objekt ab (der Vertrag erlaubt keine unbekannten Felder).

## Handtest

1. Beispiel laden, unter «Himmelsobjekt suchen» «M 31» eingeben und den Treffer wählen.
2. «Speichern», dann «Neu»: Das Objekt ist weg.
3. Das gespeicherte Projekt öffnen: M 31 ist wieder gewählt, auch unter «Folgen» wählbar.
