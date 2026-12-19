# ADR-0040: Weitere gelöste Fenster: 3D-Szene, Foto-Overlay, Wetter, Karte (P5, Mehrmonitor)

Status: **Angenommen** (P5 Etappe 5, Handtest bestanden und Freigabe des Auftraggebers am 2026-12-19)

Bezug: «Erweiterte Mehrmonitor-Unterstützung» (Master-Prompt P5); baut auf [ADR-0028](0028-geloeste-fenster.md) (gelöste Fenster, G3) auf.

## Kontext

Entscheide des Auftraggebers vom 2026-12-19: Umfang **Weitere Ansichten lösen**; Ansichten **3D-Szene, Foto-Overlay, Wetter und Karte**.
ADR-0028 hat die Karte bewusst im Hauptfenster gelassen und die gelösten Fenster auf Ereignisse beschränkt («keine Commands des Kerns»).

## Entscheidung

1. **Vier neue Arten** gelöster Fenster (`pane-scene`, `pane-photo`, `pane-weather`, `pane-map`) mit denselben Wegen wie in G3: Lösen per Knopf «↗ Eigenes Fenster» (bei der Karte oben über der Karte) oder durch Ziehen der Kopfzeile über den Rand
   (nur Sucher, Sichtlinie, Horizont und Zeitleiste haben eine Kopfzeile zum Ziehen; die neuen Bereiche nur den Knopf), Lage und Grösse gespeichert, beim Start wiederhergestellt, Schliessen holt die Ansicht zurück.
   Im Hauptfenster steht an der Stelle «… ist in einem eigenen Fenster. Zurückholen».
2. **Eine Quelle der Wahrheit bleibt das Hauptfenster** für die Planung (Standort, Ziele, Zeit, Ebenen, Kartenansicht): Es schickt jedem Fenster seinen Zustand als Ereignis; Bedienungen kommen als Aktion zurück
   (Karte: Klick, Punkt ziehen, Ebenen, Ansicht, Ausschnitt, Zustimmung zur Online-Karte; Wetter: Zeit setzen). Die Karte wird im Haupt- und im gelösten Fenster von derselben Komponente (`MapArea`) gezeichnet.
3. **Selbst holende Ansichten:** 3D-Szene, Foto-Overlay und Wetter holen ihre Daten (Gelände, Bildberechnung, Prognose) im gelösten Fenster selbst vom Kern; der Kern hält dafür ohnehin den gemeinsamen Zustand
   (Höhenmodell, Wetterpaket). Das Hauptfenster schickt nur, was nur es kennt (Standort, Kamera, Zeit, Blick, Sonne und Mond).
4. **Berechtigung:** Gelöste Fenster brauchen zusätzlich den Dialog «Datei öffnen» (`dialog:allow-open`: Foto, Wetterdatei). Mehr Rechte gibt es nicht.
   **Klarstellung zu ADR-0028:** Dass gelöste Fenster «keine Commands des Kerns» aufrufen, war eine Absicht, die Tauri nicht erzwingt: Eigene Befehle der App sind für alle lokalen Fenster aufrufbar,
   solange die App kein eigenes Berechtigungsmanifest hat (im Tauri-Quelltext geprüft, `webview/mod.rs`); die Capability-Dateien beschränken nur Plugins und Kernfunktionen. Das ist unverändert und gilt für Haupt- und gelöste Fenster gleich;
   es laden nur lokale App-Seiten, keine fremden Inhalte (CSP unverändert).
5. **Zustand der Fenster:** Foto und gesetzte Landmarken des Foto-Overlays leben im gelösten Fenster und gehen beim Schliessen des Fensters verloren (wie beim Beenden der App; sie sind nicht Teil des Projekts).
   Die Kartenansicht dagegen bleibt in der Planung. Die Lupe/Kamera der 3D-Szene bleibt je Fenster.

## Folgen

- Keine neue Bibliothek, keine neuen Daten, keine Vertragsänderung.
- Mehr Ereignisverkehr bei gelöster Karte (Ansicht wird bei jedem Schwenk ans Hauptfenster gemeldet und zurückgeschickt; lokal).
- Im Browser (Entwicklung ohne Tauri) gibt es keine gelösten Fenster, die Knöpfe fehlen dort.
- Nicht Teil dieser Etappe: benannte Fensteranordnungen, Vollbild auf gewähltem Monitor, Fenster auf anderen Monitoren bei fehlendem Bildschirm (die G3-Regel «neben das Hauptfenster» gilt weiter).
