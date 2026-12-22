# P9: Landeskarte als Online-Ebene und Formen einem Projekt zuordnen

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## 1. Landeskarte Schweiz (GEO-005)
- Neue Online-Ebene «Landeskarte Schweiz (swisstopo, online)»: Pixelkarte farbig (`ch.swisstopo.pixelkarte-farbe`, JPEG, Kacheln bis Stufe 18) vom bereits freigegebenen Host `wmts.geo.admin.ch`. Sie liegt unter dem Luftbild, deckt wie dieses die Flächen und Wege der Grundkarte ab und fragt nur im Gebiet der Schweiz an.
- Eigene Zustimmung je Ebene (`photoplanner.landmap`), ohne Zustimmung keine Anfrage; keine Speicherung der Kacheln. Quellenangabe «© swisstopo».
- Geprüft vor dem Einbau mit je einer Kachel (HTTP 200, `image/jpeg`; PNG wird abgewiesen) und den Capabilities (Ebene «Landeskarten (farbig)», Gebiet wie das Luftbild). Register-Eintrag `swisstopo-wmts` ergänzt; derselbe Anbieter, deshalb keine neue Freigabe nötig.
- Tests: `onlineLayers.test.ts` (Adresse, Gebiet, deckend, Reihenfolge unter dem Luftbild, eigener Schlüssel).
- Nicht geprüft: das Aussehen in der Karte im laufenden Fenster; die Zustimmungsabfrage und die Legende laufen über denselben Code wie die übrigen Ebenen.

## 2. Formen einem Projekt zuordnen (GEO-002)
Entscheid des Auftraggebers: je Form wählbar; löscht man ein Projekt, gelten seine Formen danach für alle Projekte.
- **Daten:** Datenbankversion 9 (`shapes.project_id`, leer = alle Projekte). Bestehende Formen bleiben unverändert für alle Projekte. Die Projektdatei und ihr Vertrag ändern sich nicht; die Zuordnung liegt bei der Form in der Bibliothek.
- **Karte:** Im geöffneten Projekt erscheinen die Formen für alle Projekte und die dieses Projekts, ebenso die Sichtlinien aus Linien. Formen anderer Projekte bleiben in der Liste, mit Namen des Projekts und dem Hinweis, dass sie nur dort auf der Karte stehen.
- **Bedienung:** Neue Formen gehören dem geöffneten Projekt; im Entwurf wählt «Gilt für» zwischen «Dieses Projekt» und «Alle Projekte». In der Liste schaltet ein Knopf zwischen «Diesem Projekt zuordnen» und «Für alle Projekte» um. Importierte Linien und Flächen aus GPX/KML gehören dem geöffneten Projekt. Die Sammel-Exporte («Alle dieses Projekts als KML/GPX») nehmen die Formen des Projekts und die für alle.
- **Projekt löschen:** Seine Formen werden «Alle Projekte»; nichts geht verloren. Ein Projekt aus dem Papierkorb zurückzuholen ordnet sie nicht wieder zu.
- **Sync und Sicherung:** Formen für alle Projekte werden ohne das neue Feld geschrieben, ihr Hash im Sync-Ordner bleibt also gleich; zugeordnete Formen tragen `projectId`. Eine Sicherung aus Version 8 oder älter lässt sich zurückspielen (Formen kommen dort als «alle Projekte»).
- **Tests (Rust):** Zuordnung speichern, umhängen, leeres Feld, ungültige ID; Projekt löschen macht Formen allgemein, andere bleiben; Serialisierung ohne Feld und altes Dokument lesbar; Sicherung vor Version 9 und eine mit Zuordnung; Weg über den Sync-Ordner in beide Richtungen. **Tests (TS):** `shapesProject.test.ts` (Sichtbarkeit, Besitzer, Karte mit Entwurf).
- Nicht geprüft: die Bedienung im laufenden Fenster; die Zuordnung zu einem Projekt, das nie gespeichert wurde (die ID bleibt an der Form, sie gilt dann, sobald das Projekt gespeichert ist; sonst steht «Anderes Projekt»).
