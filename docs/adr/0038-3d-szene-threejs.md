# ADR-0038: 3D-Szene mit Three.js (VIS-003)

Status: **Akzeptiert** (Freigabe 2026-12-19, P5 Etappe 2)

Bezug: VIS-003 «3D-Szenen und Licht: Silhouette, Relief, texturiertes Gelände, Satellitenoberfläche, Tag/Nacht/Dämmerung, Mondlicht, Atmosphäre, frei bewegliche Kamera,
Vogelperspektive, Kamerafahrten und Wege. Fotorealismus ist Näherung», Abnahme «Präzisionsmodus und Fotomodus verwenden dieselben Koordinaten und Ephemeriden»;
Konzept ADR-03 «CesiumJS vs. Three.js, Offline-Terrain»; [ADR-0009](0009-sucher-2d.md) (2D-Sucher), [ADR-0010](0010-geodaten-osm-copernicus.md) (Geodaten).

## Kontext

Entscheide des Auftraggebers vom 2026-12-19:

| Frage | Entscheid |
|---|---|
| 3D-Bibliothek (ADR-03) | **Three.js** (MIT); neue Bibliothek freigegeben |
| Umfang Etappe 1 der 3D-Szene | **Relief und Licht**: Gelände aus dem Höhenmodell, frei bewegliche Kamera und Vogelperspektive, Sonne/Mond/Dämmerung als Licht. Texturen, Atmosphäre im engeren Sinn, Kamerafahrten und Wege folgen in einer späteren Etappe |

## Entscheidung

1. **Three.js statt CesiumJS.** Die App arbeitet offline mit dem eigenen Höhenmodell; Three.js bringt nur die Zeichnung mit und lässt Kamera und Koordinaten unter eigener
   Kontrolle. CesiumJS wäre auf Globus und Kachel-Streaming ausgelegt (Fremddienste, Offline-Betrieb aufwendig) und würde einen zweiten Koordinatenrahmen einführen.
   Version 0.187.0 (`three`, MIT) und `@types/three` (Entwicklung), im Lizenzregister.
2. **Dieselben Koordinaten wie der Sucher.** Der Kern (`pp_viewfinder::terrain3d`) legt ein Polargitter um den Standort (Ringe von 40 m geometrisch bis zum Radius, gleich grosse
   Azimutschritte) und rechnet jede Ecke mit **derselben Richtungsfunktion wie der Sucher** (`direction_to`: Azimut, scheinbare Höhe mit Refraktionskoeffizient, Schrägdistanz).
   Die Oberfläche setzt daraus die Lage `(Ost, oben, Nord)` relativ zur Kamera. Sonne und Mond kommen als Azimut und scheinbare Höhe aus der Sucher-Szene. Die 3D-Szene rechnet
   keine Geodäsie und keine Ephemeride selbst.
3. **Präzision und Foto.** Beide Aussehen zeigen dasselbe Gitter und dieselben Gestirne. Präzision: einfarbige Silhouette, kein Licht, kein Dunst, weisser Himmel. Foto: Licht aus
   Sonne (und festem schwachem Mondlicht bei Nacht), Himmelsfarbe nach Dämmerungsstufe, Dunst, Vertexfarben nach Neigung. Die Farben sind eine Näherung (nicht
   kalibriert); die Mondphase fliesst in das Mondlicht nicht ein.
4. **Ansichten.** «Wie der Sucher» (Kamera am Standort, Blickrichtung, Roll und vertikaler Bildwinkel aus der Sucher-Szene, Seitenverhältnis des Aufnahmefensters), «Frei umsehen»
   (Ziehen, Mausrad für den Bildwinkel) und «Vogelperspektive» (Umkreisen mit Standortpunkt). Die Verzeichnung des Objektivprofils wird nicht abgebildet; die Oberfläche sagt es.
5. **Datenübergabe.** Befehl `terrain_mesh_3d` liefert das Gitter binär (Kopf mit Ringen, Schritten, Anzahl fehlender Ecken, Kamerahöhe; dann Ringabstände und Lagen als `f32`);
   Ecken ohne Höhendaten sind `NaN` und bleiben leer. Das Loch unter der Kamera füllt ein Dreiecksfächer.
6. **Grenzen.** Rasterweite des Höhenmodells (Copernicus 30 m) und Gitterweite (bei 20 km Radius und 96 Ringen nahe 40 m, fern grob) begrenzen die Schärfe; Bäume und Gebäude fehlen;
   Radius höchstens 100 km (die Oberfläche bietet bis 80 km); nur Rendern auf der GPU der WebView (WebGL nötig).

## Folgen

- Neue Bibliothek `three` (MIT) im Lizenzregister. Keine neuen Daten, kein Download, kein Fremddienst.
- Keine neuen Fehlercodes: ohne Höhendaten `E_DEM_NO_DATA`, ungültige Angaben `E_OUT_OF_RANGE`.
- Prüfung: Kerntests (Ringe, Übereinstimmung mit `direction_to`, Berg am richtigen Ort, fehlende Daten, Refraktion, Eingabegrenzen), Oberflächentests (Binärformat, Dreieckswicklung nach oben,
  Naht, Lücken, Licht, Dämmerungsstufen) und Sichtprüfung der Szene im Browser mit nachgebildeten Daten (Mond am berechneten Bildort).
- Offen für spätere Etappen: Satellitentextur, Atmosphäre, Kamerafahrten und Wege, Gelände-LOD, Hindernisse (Gebäude, Bewuchs) in 3D.
