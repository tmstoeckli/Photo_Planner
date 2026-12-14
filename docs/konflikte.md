# Dokumentkonflikte und offene Klärungen (P0)

Masterprompt §3: Konflikte werden dokumentiert und mit Lösungsvorschlag versehen; fachliche
Anforderungen werden nicht eigenmächtig geändert. Punkte mit ★ brauchen eine Entscheidung des Auftraggebers.

| Nr. | Konflikt | Umgesetzte Lösung | Status |
|---|---|---|---|
| K-1 | Feldnamen des Observers: Konzept §5 nennt `latDeg/lonDeg`, Konzept §5.1 `latitudeDeg/longitudeDeg`. | `latitudeDeg/longitudeDeg` (eindeutiger). | gelöst |
| K-2 | Masterprompt §8.3: Winkel intern in Radiant; Konzept-Verträge in Grad. | Schnittstellen in Grad (Suffix `Deg`), intern Radiant; Umrechnung beim Validieren (ADR-0005). | gelöst |
| K-3 ★ | Konzept §14 P0 enthält Plattform-Spikes (Gate A); Masterprompt §18 nennt sie nicht und schliesst UI in P0 aus. | Keine Spikes in P0. Gate A (Tauri-Fenster, Mobile, AR) als erster Schritt vor P1 empfohlen. | offen |
| K-4 | Pflichtenheft FR-001 (Speichern/Öffnen verlustfrei) hat Zielphase P0; Masterprompt ordnet die lokale Projektspeicherung P1 zu. | P0 liefert den verlustfreien, versionierten Projektvertrag inkl. Migration und Roundtrip-Test. Die Persistenz (SQLite/Datei) folgt in P1. | teilweise |
| K-5 | Pflichtenheft P0 nennt Ephemeriden-Referenztests (T-03); das Konzept entscheidet die Astronomiebibliothek (ADR-02) erst vor P1. | Auf Auftrag vom 2026-12-14 nachgeholt: ADR-0007 (sofars) und T-03 gegen JPL DE441 (103 Fälle). | gelöst |
| K-6 | SEC-001 (Zielphase P0): keine Standortanfrage ohne Einwilligung. | Der Kern hat keine Netzwerkabhängigkeit; `ProviderCredential.allowLocationTransfer` modelliert die Freigabe. Ein automatischer Netzwerktest folgt mit der ersten netzwerkfähigen Komponente. | teilweise |
| K-7 | EXT-002 (P0): «Build/Release blockiert ungeklärte Datenweitergabe». | `scripts/check-data-register.mjs` in der CI: Fehler, wenn eine nicht geklärte Quelle ausgeliefert würde. | gelöst |
| K-8 | Konzept §4: Astronomie «validierte Bibliothek», Pflichtenheft AST-001 verlangt geometrische, scheinbare und beobachtete Koordinaten. | In P1-Vorstufe: scheinbar ohne Refraktion («airless») und RA/Dec des Datums. Rein geometrische und refraktionskorrigierte (beobachtete) Werte folgen mit TER-005 (P2). | teilweise |
