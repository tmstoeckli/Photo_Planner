# P5 Etappe 5 – Bericht (Mehrmonitor: weitere gelöste Fenster; im Plan «5b»)

Auftrag: «Nächste Etappe starten» (2026-12-19). Entscheide: Umfang **Weitere Ansichten lösen**; Ansichten **3D-Szene, Foto-Overlay, Wetter und Karte**. Methode: [ADR-0040](adr/0040-weitere-geloeste-fenster.md) (**angenommen**),
aufbauend auf [ADR-0028](adr/0028-geloeste-fenster.md). Keine neue Bibliothek, keine neuen Daten.

## Was neu ist

Zu Sucher, Sichtlinie, Horizont 360° und Zeitleiste (G3) lassen sich vier weitere Ansichten als eigenes Fenster lösen, etwa auf einen zweiten Monitor:

| Ansicht | Wo der Knopf «↗ Eigenes Fenster» ist | Was im Fenster passiert |
|---|---|---|
| 3D-Szene | Kopfzeile des Bereichs «3D-Szene» | Gelände holt das Fenster selbst; Sonne, Mond, Blick und Kamera kommen aus dem Hauptfenster; Ansicht, Radius, Aussehen, Mausbedienung im Fenster |
| Foto-Overlay | Kopfzeile «Foto-Overlay und Kalibrierung» | Foto öffnen, Landmarken klicken, Kalibrierung und Overlay im Fenster |
| Wetter | Kopfzeile «Wetter» | Prognose laden, Modellvergleich, Plugin-Prognosen; ein Klick auf eine Stunde setzt die Zeit im Hauptfenster |
| Karte | kleine Zeile über der Karte | Klick setzt Standort/Ziel, Punkte ziehen, Ebenen, Ansicht; alles landet in der Planung des Hauptfensters |

Im Hauptfenster steht an der Stelle «… ist in einem eigenen Fenster. Zurückholen». Lage, Grösse und welche Fenster gelöst sind, werden gespeichert und beim Start wiederhergestellt (wie in G3).

## Nachweise

| Anforderung | Nachweis |
|---|---|
| Neue Fensterarten, Titel, Labels, Grössen, Anordnung lesen | `paneWindows.test.ts` (2 neue Tests; alte Anordnung bleibt gültig) |
| Typen: Zustand und Aktionen jeder Ansicht | Typprüfung (`PaneStates`, `PaneAction`, `MapAreaState`) |
| Karte im Haupt- und Kartenfenster gleich | gemeinsame Komponente `MapArea` |
| Rechte | `panes.json`: nur zusätzlich `dialog:allow-open`; im Tauri-Quelltext geprüft, dass App-Befehle lokalen Fenstern offenstehen (ADR-0040 Ziffer 4) |

## Handtest

Voraussetzung: Standort gesetzt, Höhenkachel vorhanden. Zweiter Monitor ist nicht nötig; ein gelöstes Fenster lässt sich auch auf demselben Bildschirm prüfen.

| Nr. | Schritt | Erwartung |
|---|---|---|
| 1 | Bereich «3D-Szene» → «↗ Eigenes Fenster» | Neues Fenster «3D-Szene – PhotoPlanner Pro» mit Himmel und Relief wie im Hauptfenster; im Hauptfenster «3D-Szene ist in einem eigenen Fenster. Zurückholen» |
| 2 | Im Fenster «Frei umsehen», ziehen; Radius ändern | Bedienung wie im Hauptfenster; Sonne/Mond bleiben an derselben Stelle |
| 3 | Im Hauptfenster Zeit ändern | 3D-Fenster folgt (Sonne, Lichtstimmung) |
| 4 | Foto-Overlay lösen, Foto öffnen, Landmarke klicken | Dialog «Foto öffnen» funktioniert im Fenster; Overlay und Kalibrierung wie im Hauptfenster |
| 5 | Wetter lösen; Prognose laden/Datei öffnen; Stunde im Tagesverlauf anklicken | Anzeige wie im Hauptfenster; Zeit im Hauptfenster springt auf die Stunde |
| 6 | Karte lösen; auf die Karte klicken, einen Punkt ziehen, Ebene ausschalten | Hauptfenster nimmt Standort/Punkt/Ebene an (Liste links, Sucher und Berechnungen ändern sich); Karte im Fenster bleibt an derselben Ansicht |
| 7 | Alle vier lösen, App beenden, neu starten | Alle vier öffnen wieder an ihrer Lage |
| 8 | In jedem Fenster «Zurückholen» im Hauptfenster oder Fenster schliessen | Ansicht erscheint wieder im Hauptfenster; Karte zeigt dieselbe Ansicht |
| 9 | Zweiter Monitor (falls vorhanden): Fenster dorthin ziehen, App neu starten; dann Monitor abstecken, neu starten | Fenster öffnet auf dem Monitor; ohne Monitor neben dem Hauptfenster |

## Grenzen

- Foto und Landmarken des Foto-Overlays gehören zum gelösten Fenster und gehen beim Schliessen verloren; sie sind (wie bisher) nicht Teil des Projekts. Beim Wiederöffnen beim Start ist das Fenster leer.
- Die vier neuen Bereiche lassen sich nicht durch Ziehen der Kopfzeile lösen, nur per Knopf.
- Nicht umgesetzt: benannte Fensteranordnungen, Vollbild auf gewähltem Monitor.
- Handtest durch den Auftraggeber bestanden (2026-12-19).
