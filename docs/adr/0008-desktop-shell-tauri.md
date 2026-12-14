# ADR-0008: Desktop-Shell Tauri 2 (Konzept ADR-01)

- Status: Akzeptiert (Entscheid des Auftraggebers vom 2026-12-14, Start P1)
- Bezug: Masterprompt §5 (Technologietabelle), Konzept §3 und Gate A, Konflikt K-3

## Kontext
P1 verlangt eine erste Oberfläche (Karte, Standort, Ziel, Sucher). Der Rechenkern ist Rust,
die Oberfläche laut Konzept React/TypeScript. Kandidaten waren Tauri 2 und Electron.

## Entscheidung
1. **Tauri 2** ist die Desktop-Shell. Die Oberfläche ist eine React/TypeScript-Web-App
   (`apps/desktop`), der Rust-Kern läuft im Tauri-Prozess und wird über Tauri-Commands aufgerufen.
2. Die Commands nehmen und liefern nur die versionierten Verträge (JSON). Die Oberfläche rechnet
   nichts Fachliches selbst (ADR-0001: Renderer erhält fertige Ergebnisse).
3. **Spike zuerst (Gate A):** Windows-Build mit einem Fenster, einem Command in den Kern und
   Offline-Start (keine Netzwerkressource beim Start). Zwei synchronisierte Fenster und Mobile folgen
   als eigener Spike, sobald die Oberfläche sie braucht (GEO-004, P2).

## Konsequenzen
- WebView2 ist unter Windows Voraussetzung (in Windows 11 enthalten).
- Electron entfällt. Der Rust-Kern bleibt ohne Node-Bindings.
- Tauri und seine Abhängigkeiten werden im Register der Softwareabhängigkeiten geführt.
