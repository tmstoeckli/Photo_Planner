# P5 Etappe 2 – Bericht (3D-Szene: Relief und Licht, VIS-003)

Auftrag: «Nächste Etappe starten» (2026-12-19). Plan und Entscheide: [p5-uebersicht.md](p5-uebersicht.md). Methode: [ADR-0038](adr/0038-3d-szene-threejs.md) (**akzeptiert**).

## Entscheide

| Frage | Entscheid |
|---|---|
| 3D-Bibliothek (ADR-03) | **Three.js** (MIT), neue Bibliothek freigegeben |
| Umfang | **Relief und Licht** (Texturen, Atmosphäre, Kamerafahrten und Wege folgen später) |

Keine Daten-Downloads, kein neuer Anbieter. Neue Bibliothek: `three` 0.187.0 (MIT) und `@types/three` (Entwicklung), im Lizenzregister; `npm audit` ohne Funde.

## Was die Etappe kann

Arbeitsbereich **Plan**, Abschnitt «3D-Szene: Relief, Sonne und Mond»: Relief des Höhenmodells um den aktiven Standort (Radius 5 bis 80 km, wählbar feineres Gitter), Sonne und
Mond an ihren berechneten Orten, Himmelsfarbe und Licht nach Dämmerungsstufe (Tag, bürgerlich, nautisch, astronomisch, Nacht), Mondlicht bei Nacht.
Ansichten: **Wie der Sucher** (Blickrichtung, Roll, Bildwinkel und Seitenverhältnis des Suchers), **Frei umsehen**, **Vogelperspektive** mit Standortpunkt.
Aussehen: **Foto** (Licht, Dunst, Neigungsfarben) und **Präzision** (Silhouette).

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| VIS-003 Silhouette, Relief | Gitter aus dem Höhenmodell; Präzisionsaussehen = Silhouette | Kerntests `the_mountain_stands_where_the_terrain_is`, `missing_data_gives_nan_and_is_counted`; Handtest 1–2 |
| VIS-003 Tag/Nacht/Dämmerung, Mondlicht | `lighting()` nach Sonnen- und Mondhöhe | `terrain3d.test.ts` (Dämmerungsstufen, Tag/Nacht, Mondlicht nur bei Nacht und Mond über dem Horizont); Handtest 3 |
| VIS-003 frei bewegliche Kamera, Vogelperspektive | Ansichten «Frei umsehen», «Vogelperspektive» | Handtest 4 |
| VIS-003 Abnahme «Präzisions- und Fotomodus verwenden dieselben Koordinaten und Ephemeriden» | Gitterecken über `direction_to` (wie Sucher); Sonne/Mond aus der Sucher-Szene; beide Aussehen teilen Gitter und Gestirne | `vertices_follow_the_viewfinder_directions`, `refraction_raises_far_vertices`; Sichtprüfung: Mond erscheint im Sucherblick auf 0.89 der halben Bildhöhe, wie gerechnet |
| VIS-003 texturiertes Gelände, Satellitenoberfläche, Atmosphäre, Kamerafahrten, Wege | **nicht** in dieser Etappe | siehe Grenzen |

## Handtest

Voraussetzung: Höhenkachel importiert (Männlichen/Grindelwald), Standort gesetzt (Knopf «Beispiel laden» genügt).

| Nr. | Schritt | Erwartung |
|---|---|---|
| 1 | Plan → «3D-Szene» aufklappen, Ansicht «Wie der Sucher» | Relief erscheint; die Zeile darunter nennt Azimut, Höhe, Roll und Bildwinkel **wie der Sucher**; der Horizont verläuft wie die Horizontlinie im 2D-Sucher |
| 2 | Aussehen «Präzision» | dunkle Silhouette vor hellem Himmel, gleiche Kontur wie in 1 |
| 3 | Zeit auf Dämmerung/Nacht stellen (Zeitleiste) | Himmel wird dunkler, Sonne unter dem Horizont; die Zeile nennt die Dämmerungsstufe; Mond sichtbar, wenn über dem Horizont, Gelände schwach beleuchtet |
| 4 | «Frei umsehen»: Ziehen, Mausrad; «Vogelperspektive»: Ziehen, Mausrad | Kamera folgt; roter Punkt = Standort |
| 5 | Sucher-Ausrichtung ändern (Azimut) und zurück zur 3D-Ansicht «Wie der Sucher» | 3D-Bild dreht mit; Sonne/Mond stehen an denselben Stellen wie im 2D-Sucher |
| 6 | Radius 80 km, «feineres Gitter» | Szene wird neu gerechnet; weiter entferntes Gelände sichtbar |
| 7 | Standort ausserhalb der Kachel | Meldung statt Szene (kein erfundenes Gelände) |

Zu 1/5: Die Übereinstimmung mit dem Sucher ist von Hand zu beurteilen; es gibt keinen automatischen Bildvergleich.

## Grenzen und offene Punkte (ehrlich)

- Nicht umgesetzt: Satellitentextur, Atmosphäre im engeren Sinn (Streuung), Kamerafahrten und Wege, Bäume und Gebäude, Gelände-LOD.
- Die Farben von Himmel, Gelände und Licht sind eine Näherung; das Mondlicht ist fest (Phase fliesst nicht ein).
- Die Verzeichnung des Objektivprofils wird in der 3D-Ansicht nicht abgebildet (Hinweis in der Oberfläche).
- Auflösung: Gitter nahe 40 m am Standort bis grob in der Ferne (bei 20 km Radius, 96 Ringen), Höhenmodell 30 m; steile Nahzonen wirken kantig.
- Das Rendern prüfte ich nur im Browser mit nachgebildeten Daten (Gelände, Sucher-Szene, Mond am berechneten Bildort); das echte Höhenmodell in der App prüft der Handtest.
- Braucht WebGL der WebView; sonst Hinweis.

## Neue und geänderte Teile

- `crates/viewfinder/src/terrain3d.rs` (Gitter, 6 Tests); `apps/desktop/src-tauri/src/terrain_3d.rs` (Befehl `terrain_mesh_3d`).
- `apps/desktop/src/Terrain3DPanel.tsx`, `terrain3d.ts` (Binärformat, Dreiecke, Licht; 12 Tests), `api.ts` (`terrainMesh`), Abschnitt in `App.tsx`, Stil in `style.css`.
- Lizenzregister: `three`, `@types/three`.
