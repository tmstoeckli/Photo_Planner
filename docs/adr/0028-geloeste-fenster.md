# ADR-0028: Gelöste Fenster für Sucher, Sichtlinie, Horizont und Zeitleiste (Gestaltung G3)

Status: **Akzeptiert** (Freigabe durch den Auftraggeber 2026-12-18; Gestaltungs-Etappe G3)

Bezug: Wunsch des Auftraggebers «freie Fensteranordnung (nur Desktop)» aus der Liste vom 2026-12-18, in G2 auf
später verschoben. Baut auf der Tauri-Architektur ([ADR-0012](0012-lokale-entwicklung.md) für die Arbeitsweise)
und den Arbeitsbereichen aus G1 auf.

## Kontext

Sucher, Sichtlinie, Horizont 360° und Zeitleiste sollen sich aus dem Hauptfenster lösen lassen, z. B. auf einen
zweiten Bildschirm. Entscheide des Auftraggebers vom 2026-12-18: diese **vier Ansichten**; Lösen per **Knopf und
durch Ziehen der Kopfzeile über den Fensterrand**; im gelösten Fenster ist **alles bedienbar wie im
Hauptfenster**; **Lage, Grösse und gelöste Ansichten werden gespeichert und beim Start wiederhergestellt**.

## Entscheidung

1. **Ein Rechenort:** Nur das Hauptfenster ruft den Kern auf und hält die Planung. Gelöste Fenster sind eigene
   Tauri-Fenster (`pane-viewfinder`, `pane-los`, `pane-horizon`, `pane-timeline`), die dieselbe Oberfläche mit
   `index.html#pane=…` laden und nur die eine Ansicht zeigen.
2. **Ereignisse statt geteiltem Zustand:** Das Hauptfenster schickt jeder gelösten Ansicht ihre Daten
   (`pane-state`, nur bei Änderung); die Fenster melden Bedienungen zurück (`pane-action`: Schwenk/Neigung als
   Änderung, Roll, Beschnitt, Umgebung, Ausrichten am Horizont, Zeitpunkt, Zeitschritt). Begrenzungen (Neigung
   ±88,99°) wendet das Hauptfenster an. Ein Fenster meldet beim Start `pane-ready` und bekommt dann den Stand.
3. **Gleiche Bedienung:** Der Sucher ist eine eigene Komponente (`ViewfinderPane`) mit Zustand und Bedienungen als
   Schnittstelle; Hauptfenster und gelöstes Fenster verwenden sie gleich. Lupe und Ausschnitt bleiben je Fenster.
4. **Export** nimmt das Bild immer aus einer unsichtbaren, ungezoomten Kopie im Hauptfenster, auch wenn der
   Sucher gelöst ist.
5. **Lage merken:** Jedes gelöste Fenster schreibt Lage und Grösse (logische Pixel) in den lokalen Speicher. Beim
   Start öffnet das Hauptfenster die zuletzt gelösten wieder, an der gespeicherten Lage, wenn deren Titelleiste
   auf einem vorhandenen Bildschirm liegt, sonst neben dem Hauptfenster.
6. **Schliessen:** Schliessen eines gelösten Fensters holt die Ansicht ins Hauptfenster zurück. Schliessen des
   Hauptfensters beendet die App (die gelösten Fenster öffnen beim nächsten Start wieder).
7. **Berechtigungen** (Tauri-Capabilities):
   * Hauptfenster zusätzlich `core:webview:allow-create-webview-window`, `core:window:allow-set-focus`,
     `core:window:allow-close` (Fenster öffnen, nach vorne holen, schliessen).
   * Gelöste Fenster (`pane-*`): nur `core:event:default` und `core:window:default` (Ereignisse, eigene Lage und
     Grösse lesen). Keine Commands des Kerns, keine Dialoge, kein Dateisystem.

## Folgen

- Keine neue Bibliothek (`@tauri-apps/api` ist schon da), keine Vertragsänderung, keine neuen Daten.
- Im Browser (Entwicklung ohne Tauri) gibt es keine gelösten Fenster; die Knöpfe fehlen dort.
- Ein gelöstes Fenster zeigt Änderungen einen Ereignis-Umlauf später als das Hauptfenster (lokal, Millisekunden).
- Die Karte bleibt im Hauptfenster. *(Seit P5 gelöst: [ADR-0040](0040-weitere-geloeste-fenster.md); dort auch die Klarstellung, dass «keine Commands des Kerns» von Tauri nicht erzwungen wird.)*
