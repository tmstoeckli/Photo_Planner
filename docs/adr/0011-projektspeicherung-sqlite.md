# ADR-0011: Lokale Projektspeicherung in SQLite

- Status: Akzeptiert (technische Entscheidung, P1)
- Bezug: FR-001, Konflikt K-4, Masterprompt §5 (Datenbank SQLite), Konzept §3 `crates/storage`

## Kontext
Der Projektvertrag (`Project` v1) ist seit P0 verlustfrei als JSON definiert und wird von Zod geprüft
(ADR-0005). P1 verlangt, dass Projekte lokal gespeichert und wieder geöffnet werden.

## Entscheidung
1. `crates/storage` speichert Projekte in einer **SQLite-Datei** (`rusqlite`, SQLite eingebunden).
2. Das Projekt wird als **unveränderter JSON-Text** gespeichert. Lesen liefert exakt den
   gespeicherten Text zurück (verlustfrei, auch für Felder, die der Rust-Kern nicht kennt).
   Für Listen werden `id`, `title`, `schemaVersion` und `updatedAt` zusätzlich als Spalten geführt.
3. Vor dem Speichern prüft der Kern die Hülle: JSON-Objekt, unterstützte `schemaVersion`,
   UUID als `id`, Titel. Die vollständige Prüfung macht weiterhin Zod in der Oberfläche.
4. **Datenbank-Migrationen** sind nummeriert (`PRAGMA user_version`) und laufen in einer Transaktion.
   Eine Datenbank aus einer neueren Programmversion wird nicht geöffnet (Fehler statt stiller Änderung).
5. Schreibzugriffe laufen in Transaktionen; SQLite im WAL-Modus.

## Konsequenzen
- SQLite wird aus dem Quelltext mitkompiliert (C-Compiler nötig, unter Windows MSVC Build Tools).
- Assets (Bilder, Anhänge) folgen später als Dateien neben der Datenbank (P4).
