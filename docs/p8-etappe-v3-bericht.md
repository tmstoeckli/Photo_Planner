# P8 Etappe V3 – Gebäude und Bewuchs in 3D (VIS-003, ADR-0051)

Stand: 2026-12-21. Umgesetzt und abgenommen (Handtest i.O.).

## Geprüft

- Kerntests (Gebäude am richtigen Ort mit richtiger Höhe, Standort im Grundriss und zu weit weg ausgelassen; Bewuchs mit Dach und Randwänden) und
  Oberflächentests (Binärformat, Wände und Dach, Norden).
- Testvariante der App mit den vorhandenen Paketen: Grindelwald und Interlaken (Bilder in der Vogelperspektive, keine Fehlermeldung).

## Nicht geprüft

Rechenzeit der Hindernisse einzeln, abgelöstes 3D-Fenster, Präzisionsaussehen mit Hindernissen am Bildschirm, Umschalten der Ebenen am Bildschirm.

## Handtest

App neu starten, «Beispiel laden», Abschnitt «3D-Szene».

1. Ansicht «Vogelperspektive», mit dem Mausrad nah heranzoomen: Häuser stehen um den roten Punkt; unter dem Bild «873 Gebäude bis 2 km (859 mit
   angenommener Höhe)».
2. Beim Standort Breite 46.68630 und Länge 7.86320 eintragen (Interlaken): Häuser und Bäume, die Höhematte bleibt als freie Wiese erkennbar; «1'924
   Gebäude bis 2 km (1'809 mit angenommener Höhe). Bewuchs ab 10 m bis 1 km».
3. Aussehen «Präzision»: Gebäude und Bäume sind Teil der dunklen Silhouette.
4. Im Sucher eine der Ebenen ausschalten: In der 3D-Szene verschwindet sie ebenfalls.
