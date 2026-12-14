# Dokumentkonflikte und offene Klärungen (P0)

Masterprompt §3: Konflikte werden dokumentiert und mit Lösungsvorschlag versehen; fachliche
Anforderungen werden nicht eigenmächtig geändert. Punkte mit ★ brauchen eine Entscheidung des Auftraggebers.

| Nr. | Konflikt | Umgesetzte Lösung | Status |
|---|---|---|---|
| K-1 | Feldnamen des Observers: Konzept §5 nennt `latDeg/lonDeg`, Konzept §5.1 `latitudeDeg/longitudeDeg`. | `latitudeDeg/longitudeDeg` (eindeutiger). | gelöst |
| K-2 | Masterprompt §8.3: Winkel intern in Radiant; Konzept-Verträge in Grad. | Schnittstellen in Grad (Suffix `Deg`), intern Radiant; Umrechnung beim Validieren (ADR-0005). | gelöst |
| K-3 | Konzept §14 P0 enthält Plattform-Spikes (Gate A); Masterprompt §18 nennt sie nicht und schliesst UI in P0 aus. | Keine Spikes in P0. Auftraggeber hat am 2026-12-14 Tauri 2 gewählt (ADR-0008); Windows-Spike in P1 Etappe 1. Mobile/AR bleiben offen. | teilweise |
| K-4 | Pflichtenheft FR-001 (Speichern/Öffnen verlustfrei) hat Zielphase P0; Masterprompt ordnet die lokale Projektspeicherung P1 zu. | P0 liefert den verlustfreien, versionierten Projektvertrag inkl. Migration und Roundtrip-Test. P1 Etappe 1: SQLite-Speicherung, Speichern/Schliessen/Öffnen byte-genau getestet (ADR-0011). Wiederherstellen der *Ansichten*: P1 Etappe 3 (K-12), Roundtrip-Test in `apps/desktop/src/project.test.ts`. | gelöst |
| K-5 | Pflichtenheft P0 nennt Ephemeriden-Referenztests (T-03); das Konzept entscheidet die Astronomiebibliothek (ADR-02) erst vor P1. | Auf Auftrag vom 2026-12-14 nachgeholt: ADR-0007 (sofars) und T-03 gegen JPL DE441 (103 Fälle). | gelöst |
| K-6 | SEC-001 (Zielphase P0): keine Standortanfrage ohne Einwilligung. | Der Kern hat keine Netzwerkabhängigkeit; `ProviderCredential.allowLocationTransfer` modelliert die Freigabe. Ein automatischer Netzwerktest folgt mit der ersten netzwerkfähigen Komponente. | teilweise |
| K-7 | EXT-002 (P0): «Build/Release blockiert ungeklärte Datenweitergabe». | `scripts/check-data-register.mjs` in der CI: Fehler, wenn eine nicht geklärte Quelle ausgeliefert würde. | gelöst |
| K-8 | Konzept §4: Astronomie «validierte Bibliothek», Pflichtenheft AST-001 verlangt geometrische, scheinbare und beobachtete Koordinaten. | In P1-Vorstufe: scheinbar ohne Refraktion («airless») und RA/Dec des Datums. P1 Etappe 2: Für den Sucher zusätzlich eine Näherung der beobachteten Höhe (Sæmundsson, Standardatmosphäre, `pp_astro::refraction`) mit Warnung `APPROXIMATE_MODEL`. Das vollständige Modell folgt mit TER-005 (P2). | teilweise |
| K-9 | Vertrag `CameraRig` kennt `cropMode = APS_C`, legt den Faktor aber nicht fest (Sony/Nikon 1,5; Canon 1,6). | `APS_C` = 1,5 (Sony-Vollformatprofil im Konzept); andere Faktoren über `CUSTOM` (`pp_photo::camera::APS_C_CROP_FACTOR`). | gelöst |
| K-10 | Copernicus DEM liefert Höhen über EGM2008; der Vertrag `VerticalReference` kannte diesen Bezug nicht. | Bezug `EGM2008` in Rust und Zod ergänzt (Schemas neu erzeugt). Ohne Geoidmodell rechnen Sichtlinie und Horizont orthometrische Höhen als ellipsoidisch (Warnung `HEIGHT_NOT_TRANSFORMED`). | gelöst |
| K-11 | SEC-001 (keine Standortübermittlung ohne Einwilligung) vs. Online-Karte (GEO-001). | Die Karte lädt erst nach ausdrücklicher Zustimmung Kacheln von OpenFreeMap; ohne Zustimmung bleibt die App offline (Koordinaten von Hand). DEM-Kacheln importiert der Benutzer selbst. | gelöst |
| K-12 | FR-001 verlangt das Wiederherstellen von «Ansichten»; der Projektvertrag v1 hatte dafür kein Feld. | P1 Etappe 3: optionale, additive Felder `Project.view` (Kartenausschnitt, Ebenen) und `Scenario.viewfinder` (Ziel im Sucher, Schwenk). Ältere v1-Dokumente bleiben gültig, keine neue Schemaversion nötig; Querbezug Sucherziel ⊂ Ziele der Variante wird geprüft. | gelöst |
