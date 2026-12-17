# ADR-0022: Gebäude und Bewuchs als getrennte Hindernis-Ebenen – OSM-Grundrisse, ETH-Vegetationshöhe, ausdrückliche Abdeckung

Status: **Akzeptiert** (P3 Etappe 5, Freigabe durch den Auftraggeber 2026-12-17)

Bezug: TER-004; baut auf [ADR-0016](0016-offline-pakete.md) (Offline-Pakete, Download-Manager) und der
Horizont- und Sichtlinienrechnung aus P1/P2 (TER-002, TER-003, TER-005) auf.

## Kontext

TER-004: «Optionale getrennte Hindernis-Layer für Gebäude und Bewuchs, wenn geeignete Daten vorhanden; unbekannte
Abdeckung explizit anzeigen.» Abnahme: «Ohne Layer wird nicht behauptet, die Sicht sei garantiert frei.»

Bisher prüft die App nur das Gelände (Copernicus GLO-30). Das ist ein Oberflächenmodell (DSM): Wald und grosse
Gebäude sind darin teilweise schon enthalten, aber mit 30 m Raster und ohne Trennung.

Entscheide des Auftraggebers:

- 2026-12-15: Gebäude aus **OSM** (vorhandene Pakete); Vegetation **ETH Global Canopy Height** (CC BY 4.0);
  ohne Daten «Abdeckung unbekannt».
- 2026-12-17: Download eines **Ausschnitts** der ETH-Kachel N45E006 um Interlaken für die Entwicklung; Gebäude
  **aus der Grundkarte** (keine swisstopo-Oberfläche); Vegetation als **Paket per Download**; Reichweite
  **Gebäude 2 km, Bewuchs 1 km**.

Geprüft am 2026-12-17 an der Quelle: Projektseite langnico.github.io/globalcanopyheight (CC BY 4.0, Zitierpflicht),
öffentliche Freigabe auf libdrive.ethz.ch (WebDAV, HEAD und Range-Anfragen ohne Anmeldung); Kachel N45E006:
407 025 206 Byte, Stand 2022-01-20, UInt8 in Metern, 255 = keine Daten, LZW, Kacheln 1024², 1/12000° Raster.

## Entscheidung

1. **Gebäude** (`pp-places::buildings`): Grundrisse der Ebene `buildings` aus der lokalen Protomaps-Grundkarte
   (Zoom 14, Polygone mit Aussenringen; Löcher ohne Belang für die Kante). Höhe aus `height`, sonst **10 m
   angenommen** und als «geschätzt» gekennzeichnet. Abdeckung = Anteil des Umkreises, den installierte Grundkarten
   decken (Pakete mit Zoom ≥ 14).
2. **Bewuchs** als Paket (`pp-offline::canopy`, Ebene `canopy`, Register `eth-canopy-height`): Gebietsauszug bis
   **0,5° × 0,5°**, per HTTP-Range-Anfragen aus den 3°-Kacheln gelesen (nur die nötigen Teilkacheln; Prognose aus
   dem Kachelverzeichnis der Datei), zusammengesetzt auf dem ETH-Raster, gespeichert als `canopy.bin` (Kopf
   «PPCANOP1», Werte unverändert in ganzen Metern). Ablauf wie die übrigen Pakete: Prognose, Bestätigung,
   Download-Manager, Prüfsumme.
3. **Rechnung** (`pp-geo::obstacles`), getrennt je Ebene, auf einer lokalen Tangentialebene mit Erdkrümmung und
   Refraktion wie der Geländehorizont (`atan2(Δh − d²/2R, d) + k·d/2R`):
   - Gebäude bis **2 km**: Kanten der Grundrisse gegen die Azimutstrahlen geschnitten (Schritt 0,1°), Höhe über dem
     Gelände am Schwerpunkt des Grundrisses. Ein Gebäude, in dem der Standort liegt, zählt nicht (Hinweis).
   - Bewuchs bis **1 km**: jede Rasterzelle ab **10 m** Höhe über ihre Winkelbreite. Zellen näher als **15 m**
     bleiben aus (Standort im Raster nicht auflösbar); Zellen näher als **50 m** sind «Lage unsicher».
   - Ergebnis je Ebene: Kante je Azimut (Höhenwinkel, Entfernung, Höhe, unsicher), Abdeckung `NONE`/`PARTIAL`/
     `COMPLETE` (Bewuchs vollständig ab 98 % Zellen mit Wert), Anzahl, Hinweis, Quelle.
   - **Aussage** (`view_statement`): nie «garantiert frei». Fehlt eine Ebene oder ist sie unvollständig: «… Freie
     Sicht nicht garantiert.» Sind beide vollständig: «… Die Sicht ist frei, soweit die Daten reichen (OSM-Gebäude
     können fehlen, Vegetationsstand 2020).»
   - **Sichtlinie** (`obstacles_on_line`): Abtastung alle 2 m bis zur jeweiligen Reichweite; die letzten 15 m vor
     dem Ziel zählen nicht (das Ziel selbst). Treffer mit Entfernung und Höhe über der Sichtlinie.
4. **Sucher** (`pp-viewfinder::obstacles`): Silhouetten beider Ebenen im Bild; Sonne und Mond mit Sicht gegen
   Gelände **und** Hindernisse und dem Verursacher (Gelände, Gebäude, Bewuchs).
5. **Tauri und Oberfläche**: `scene` und `line_of_sight` nehmen `obstacles` (Ebenen ein/aus) an; neues Kommando
   `obstacle_horizon` (Zwischenspeicher je Standort und Paketstand). Schalter «Gebäude» und «Bewuchs» unter dem
   Sucher (lokal gespeichert, Vorgabe ein), Abdeckung und Aussage; Silhouetten im Sucher und im 360°-Horizont (grau
   Gebäude, grün Bewuchs, Anzeige beim Überfahren); Spalte «Hindernis» in der Tabelle Sonne/Mond; Aussage bei der
   Sichtlinie; Option «Vegetationshöhe» im Download-Manager. Vertrag: nur eine neue Fixture
   `data-package.canopy.json`; das Schema bleibt.

## Nachweise

- Gebäudekante gegen exakte Ellipsoid-Geometrie (ECEF → ENU): Höhenwinkel < 0,001°, Azimut < 0,001°, Distanz < 0,5 m.
- Bewuchskante gegen dieselbe Referenz < 0,001°; Abdeckung voll/halb (0,5 ± 0,03).
- Sichtlinie: Treffer an der Mauer (302 m ± 2 m), «über der Sichtlinie» gegen die Referenz < 0,05 m; Wald hinter 400 m.
- Sucher: Sonne hinter einem Gebäude («verdeckt (Gebäude)»), Kante gegen ECEF < 0,01°.
- Paket: Prognose, Auszug über eine Kachelgrenze (9° O), Werte in Zellmitten, Prüfsumme, «installiert».
- Echtdaten Interlaken: 1 961 Gebäude im Umkreis, 22 ms (Release-Build); Auszug gegen direktes Lesen der Kachel
  6 von 6 Zellen gleich.

## Konsequenzen

- OSM-Höhen fehlen meist (Interlaken: rund 94 %); die Annahme 10 m ist für Wohnhäuser plausibel, für Hotels und
  Kirchen zu tief. Die Kante ist deshalb «geschätzt» gekennzeichnet.
- Die ETH-Daten haben Lücken (Seen, Ortskerne: 255), Fehler von einigen Metern und den Stand 2020. Auf offenen
  Flächen erscheinen flächig 5–8 m (darum die 10-m-Schwelle; Hecken und junge Bäume unter 10 m fehlen dadurch).
  Bewuchs nahe am Standort ist im 10-m-Raster ungenau.
- Copernicus ist ein Oberflächenmodell: Hindernisse können doppelt erscheinen (im Gelände und in der Ebene). Das
  verschiebt die Aussage zur sicheren Seite (eher verdeckt).
- Für die Schweiz bleibt swissSURFACE3D minus swissALTI3D (0,5 m) ein möglicher späterer Ausbau (eigener Anbieter).
