# ADR-0056: swissALTI3D als Höhenmodell der Schweiz

Status: **Entwurf** (Freigabe des Auftraggebers steht aus)

Bezug: GEO-005 (P1), Backlog «swisstopo-Höhenmodell», «Umrechnung LN02/LHN95». Der Auftraggeber hat am 2026-12-22 «2 m, Region laden» gewählt.

## Was gelesen wurde (22.12.2026, öffentliche Beschreibungen, nichts heruntergeladen)

| Punkt | Befund |
|---|---|
| Produkt | swissALTI3D, 1-km-Kacheln (rund 43 500), 0,5 m oder 2 m |
| Format | Cloud Optimized GeoTIFF, LZW; Koordinaten EPSG:2056 (LV95), Höhen **LN02** |
| Grösse | 2 m: rund 1 MB je Kachel (30 × 30 km ≈ 0,9 GB); 0,5 m: rund 26 MB je Kachel (≈ 23 GB) |
| Lizenz | STAC-Collection: «proprietary»; OGD-Nutzungsbedingungen von swisstopo erlauben freie Nutzung mit Quellenangabe («©swisstopo»), nennen swissALTI3D aber nicht ausdrücklich. **Widerspruch ungelöst** |
| Dateiadressen | in der Collection nicht aufgeführt (keine Items gefunden); der Host für Downloads ist nicht bestätigt |
| Geoid CHGeo2004 | Seite nicht gefunden (HTTP 404); Quelle, Format und Lizenz offen |

## Vorschlag (noch nicht umgesetzt)

1. **Etappe H1 – Leser:** GeoTIFF in LV95 lesen (heute nur WGS84), mit den strengen LV95-Formeln aus `pp-core`. Das Raster wird beim Einlesen auf ein
   Breiten-/Längengitter von 2 m umgerechnet; die Rechnung wird an Passpunkten gegen die swisstopo-Referenz geprüft. Test mit einer Mustergrösse, die ich
   selbst erzeuge; kein Download.
2. **Etappe H2 – Ebenen und Speicher:** Das Höhenmodell kennt heute einen Höhenbezug und eine Quelle je Satz und sucht linear. Neu: eine Ebene mit
   Vorrang (swissALTI3D vor Copernicus) und eigener Höhenbezug je Ebene; Kacheln werden nach Bedarf um die Standorte geladen und nicht alle im Speicher
   gehalten (900 Kacheln wären rund 900 MB).
3. **Etappe H3 – Download:** Regionswahl (Rechteck auf der Karte, Anzahl Kacheln und Grösse vorab), Download als Paket mit Prüfsumme und Quellenangabe
   «©swisstopo». **Vor dem ersten Download** frage ich Sie nach Host, Gebiet und Grösse.
4. **Höhenbezug:** LN02 gilt als Höhe über Meer. Ohne CHGeo2004 lässt sich LN02 nicht streng in ellipsoidische Höhen umrechnen; als Näherung würde das
   vorhandene EGM2008-Gitter dienen. Der Fehler dieser Näherung ist **nicht bekannt**; ich würde ihn nach dem Download an Stichproben gegen Copernicus
   (EGM2008) messen und ausweisen, nicht schätzen. Reicht er nicht, muss CHGeo2004 beschafft werden.

## Umsetzung H2 (22.12.2026)

- `pp_geo::LayeredDem`: Ebenen mit Vorrang, alle mit demselben Höhenbezug (sonst Fehler); `pp_geo::LazyTiles`: Index aus den Dateiköpfen, Kacheln werden bei
  der ersten Abfrage geladen und nach Budget (100 Mio. Zellen, rund 400 MB) wieder verdrängt; ein Ladefehler gilt als «keine Daten».
- **Höhenbezug:** swissALTI3D-Höhen (LN02) werden als EGM2008 genommen (Näherung); der Fehler ist seit dem 23.12.2026 **gemessen: höchstens 0,81 m** ([ADR-0059](0059-chgeo2004-ln02-lhn95.md)). Quelle und Version in jedem Ergebnis nennen das.
- **Abtastung:** Die Sichtlinie tastet höchstens alle 10 m ab, auch wenn die Ebene 2 m hat (sonst brauchen 30 km Sichtlinie 15 000 Proben).
- **Ablage:** `dem/swissalti3d/*.tif` im App-Datenordner (LV95-GeoTIFF); die App liest beim Start nur die Köpfe.
- Grenze: Ein Horizont über 25 km Radius berührt mehr Kacheln als das Budget fasst und kann durch Neuladen langsam werden; mit echten Daten messen.

## Umsetzung H3 (Download, 22.12.2026)

- **Katalog:** Die Kachelliste kommt aus dem STAC-Katalog von `data.geo.admin.ch` (Abfrage mit dem Rechteck des Gebiets, mehrere Seiten). Je Blatt gilt die
  neueste Ausgabe; Adresse und SHA-256 (Multihash `1220…`) stammen aus dem Katalog; Adressen auf fremden Servern werden verworfen.
- **Plan und Bestätigung:** «swissALTI3D» ist ein Haken in der Gebietsprognose (nur Schweiz). Die Prognose zeigt Anzahl der Kacheln und eine **geschätzte**
  Grösse (1,2 MB je Kachel; der Katalog nennt keine Grösse); höchstens 1500 Kacheln. Geladen wird erst nach der Bestätigung.
- **Download:** Je Kachel Grösse per HEAD, fortsetzbarer Download, SHA-256 gegen den Katalog; bei Abweichung wird die Datei verworfen, fertige Kacheln bleiben.
  Jede Kachel ist ein eigenes Paket `swissalti3d.<Blatt>` (Ebene `swissdem`, EPSG:2056, LN02, Register `swisstopo-geodata`).
- **Einbindung:** Nach dem Start, nach einem Download und nach dem Löschen baut die App den Kachelindex aus `dem/swissalti3d/*.tif` und den Paketen neu auf.
  In der Paketliste stehen die Kacheln als eine Zeile mit «Alle löschen».
- **Dienst:** `swisstopo-geodata` (Host `data.geo.admin.ch`) als eigener Dienst mit Zählung, abschaltbar unter Einstellungen › Online-Dienste.
- **Echte Kachel (22.12.2026):** `swissalti3d_2019_2646-1163_2_2056_5728.tif` (1 112 249 Byte): SHA-256 gleich dem Katalog; Kopfangaben gleich der Katalog-Ausdehnung;
  Lesen und Umrechnen 236 ms. Gegen Copernicus an 704 Punkten: Mittel −1,14 m, Median −0,58 m, 10 %/90 % −3,57/+1,20 m (enthält den Unterschied
  Oberflächen- gegen Geländemodell, ist also eine obere Grenze für den Fehler der Näherung LN02 ≈ EGM2008).

## Leistung (22.12.2026)

Gemessen mit den 475 geladenen Kacheln des Auftraggebers (Grindelwald, Eiger, 60 km Suchdistanz), im selben Profil wie die Debug-App:

| | Erste Szene | Folgende Szenen |
|---|---|---|
| nur Copernicus (vorher) | 0,12 s | 0,12 s |
| swissALTI3D, wie ausgeliefert | **34 s** | 0,5 s |
| mit Optimierung der TIFF-Pakete (`tiff`, `weezl`, `pp-core`) | 6,8 s | 0,44 s |
| zusätzlich Prüfung des Speicherbudgets nur beim Laden | 6,8 s | 0,26 s |
| zusätzlich Vorladen der 300 nächsten Kacheln auf mehreren Threads | **2,1 s** | **0,26–0,31 s** |

- Ursachen: Bei jedem einzelnen Höhenabruf prüfte die Kachelverwaltung das Speicherbudget (Schreibsperre, Gang durch alle geladenen Kacheln); die TIFF-Pakete liefen im Entwicklungsprofil ohne Optimierung (200 ms statt 19 ms je Kachel); die Kacheln wurden nacheinander geladen.
- Rest: Folgende Szenen brauchen etwa das Zweifache von Copernicus allein (Kachelsuche je Abruf). Ein Zwischenspeicher der zuletzt benutzten Kachel je Thread würde das weiter senken, ist aber nicht gebaut.
- **Unlesbare Kacheln (behoben 22.12.2026):** Beim Durchlesen aller 475 Kacheln des Auftraggebers waren **69** (rund 14,5 %, nicht 8 wie zuerst gemeldet) mit «no lzw end code found» nicht lesbar: Bei einzelnen Randblöcken (je 128 × 128 Zellen) bricht die Bibliothek `tiff` ab, obwohl der Strom alle Daten enthält (die Dateien haben die richtige Prüfsumme). Mit Freigabe des Auftraggebers ist `weezl` (MIT oder Apache-2.0, ohnehin schon Teil von `tiff`) direkte Abhängigkeit von `pp-geo`: Bricht ein Block nur wegen dieser Meldung ab, liest `pp-geo` seine rohen Bytes und entpackt sie selbst; nur 32-Bit-Fliesskomma, LZW ohne Prädiktor, und nur, wenn der Strom mindestens so viele Werte liefert, wie der Block braucht (sonst bleibt es ein Fehler, es wird nichts ergänzt). Danach sind **alle 475** Kacheln lesbar. Naht geprüft an Kachel 2646-1157 (Block 3 gegen den lesbaren Block 2): mittlerer Höhenunterschied benachbarter Zellen über die Naht 0,54 m, im lesbaren Block 0,58 m, im Randblock 0,73 m; Höhen bis 2638 m. Dort, wo vorher Copernicus (30 m) galt, gilt jetzt swissALTI3D (2 m).

## Offene Entscheide für den Auftraggeber

- Lizenz: ist die OGD-Nutzung für swissALTI3D für Sie ausreichend geklärt, oder soll ich bei swisstopo rückfragen (nur privater Gebrauch ist bisher
  vorgesehen)?
- Reihenfolge H1 → H2 → H3 wie vorgeschlagen, mit Handtest und Freigabe je Etappe.

## Nachtrag 22.12.2026: swissSURFACE3D als Höhe über Grund (TER-004, Zwischenstand)

- **Entscheid des Auftraggebers:** swissSURFACE3D Raster (0,5 m, Gebäude, Bäume, Brücken) statt swissBUILDINGS3D (Beta); Download für einen Umkreis von 10 km um den Standort mit Anzeige von Anzahl und Grösse vor dem Laden.
- **Umsetzung:** Die 0,5-m-Datei (rund 14,6 MB je Kachel, gemessen) wird nicht aufbewahrt. Nach dem Laden und der Prüfsumme gegen den Katalog liest `pp-geo` sie auf das 2-m-Gitter der Geländekachel (bilinear), zieht swissALTI3D ab und speichert die Höhe über Grund in ganzen Metern (1 Byte je Zelle, `surface.bin`, rund 0,25 MB je Kachel). Das Oberflächenmodell braucht das Gelände im selben Auftrag (`swissSurface` verlangt `swissDem`); Kacheln ohne Geländekachel werden übersprungen und gemeldet.
- **Gemessen** (Kachel 2646-1163, Grindelwald): 253 512 Zellen, 2 % ohne Daten, höchste Höhe über Grund 45 m; die Silhouette über das ganze Quadrat im 2-m-Raster dauert 6 ms (Optimierungsbau). Offen: Messung im Entwicklungsbau und für mehrere Kacheln.
- **Grenzen:** Die Ablesung ist bilinear, schmale Hindernisse (Masten, Leitungen) werden geglättet; ein fehlender Wert nimmt auch den Nachbarzellen die Daten. Die Lizenz steht im Katalog nur als «proprietary» (OGD-Bedingungen: freie Nutzung mit Quellenangabe «© swisstopo»); die Bestätigung durch den Auftraggeber steht aus.
- **Ebene «Oberfläche» (22.12.2026):** `pp-geo` rechnet die Kacheln als Mosaik (`obstacle_horizon_with_surface`): jede Zelle ab 3 m über Grund schiebt die Kante ihres Azimutbereichs nach oben, Zellen ohne Wert zählen nicht als bekannt. Umkreis 1,5 km (vorläufig, vor einer Messung im Entwicklungsbau gewählt), Zellen näher als 5 m werden ausgelassen, näher als 20 m gelten als unsicher. Die Ebene steht als dritte neben Gebäude und Bewuchs (`surface`), gewinnt dort, wo sie höher ist (`edge_at`), und ersetzt die beiden anderen nicht: Gebäude und Bäume sind in ihr nicht getrennt. Die App liest die Kacheln um den Standort aus den Paketen (Zwischenspeicher für 64 Kacheln), Schalter «Oberfläche (swisstopo, 1,5 km)» im Hindernis-Panel, Download mit Schalter und «Gebiet auf 10 km um den Standort setzen» im Offline-Panel (verlangt swissALTI3D im selben Auftrag).
- **Sichtlinie:** `obstacles_on_line_with_surface` tastet die Sichtlinie alle 2 m gegen die Kacheln ab (ab 5 m Entfernung, Zellen ab 3 m über Grund) und meldet das erste Hindernis über der Linie, den kleinsten Abstand und die Abdeckung entlang der Strecke (`SightObstacles.surface`); die Aussage nennt die Oberfläche mit. Reichweite wie die Silhouette (1,5 km).
- **Rechenzeit im Entwicklungsbau (23.12.2026, `cargo run -p pp-offline --example surface_scene_timing`, echte Pakete, nur lesend):** Grindelwald, Umkreis 1,5 km, 16 Kacheln: Laden von der Platte 7–12 ms, Silhouette (3600 Azimute) 36–41 ms je Lauf, Sichtlinie 1,3 km unter 1 ms. Mit 81 Kacheln im Umkreis von 4 km 29 ms, weil die Rechnung ohnehin bei 1,5 km endet. Der erste Aufruf von `near()` baut den Paketindex auf (0,5–0,95 s bei 900 Paketen), der zweite braucht 0,4 ms. Der Umkreis von 1,5 km bleibt; ein grösserer wäre rechnerisch möglich, aber ein Entwurf, den die Szene alle paar Sekunden neu rechnet, würde damit teurer.
- **Noch nicht:** Die 3D-Ansicht kennt die Oberfläche nicht; der Export für das Telefon nimmt sie in die grobe Silhouette auf.
