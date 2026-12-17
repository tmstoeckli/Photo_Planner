# ADR-0016: Offline-Pakete – Paketspeicher mit atomarer Übernahme, Protomaps-Auszug per Range-Anfragen, Relief lokal

- Status: **Akzeptiert** (P2 Etappe 4; Anbieterwahl und Freigabe durch den Auftraggeber 2026-12-15)
- Bezug: OFF-001, OFF-002, Backlog GEO-001 (Reliefkarte), TER-001 (Höhenlinien, Schummerung); ADR-0010

## Kontext
Bis P2 Etappe 3 war nur die Rechnung offline. Die Karte kam online von OpenFreeMap, Höhenkacheln musste der
Benutzer selbst importieren. OFF-001 verlangt, dass UC-01 ohne Netz durchläuft. OFF-002 verlangt eine
Gebietsauswahl, eine Speicherprognose, Prüfsummen und Fortsetzen. Ein unterbrochener Download darf nichts
Bestehendes verändern.

Entscheide des Auftraggebers vom 2026-12-15: Offline-Grundkarte als **Protomaps-Auszug**, Höhenmodell automatisch aus
**Copernicus auf AWS**, Geoid weiterhin **später**, Testauszug Berner Oberland laden **ja**.

## Entscheidung
1. **Neuer Crate `pp-offline`** mit vier Teilen: Paketspeicher (`store`), PMTiles lesen und Auszug schreiben
   (`pmtiles`), Downloads (`fetch`, `jobs`) sowie Schummerung und Höhenlinien (`relief`). Netz gibt es nur in `fetch`,
   hinter dem Trait `Net`; die Tests ersetzen es durch lokale Dateien.
2. **Paket = Ordner** `packages/<id>/` mit `manifest.json` nach dem Vertrag `DataPackage` v1. Der Vertrag wird additiv
   um `files`, `sourceUrl` und `maxZoom` erweitert. `checksum` ist SHA-256 über die sortierte Dateiliste, und jede Datei
   hat ihre eigene SHA-256.
3. **Atomare Übernahme:** Geladen wird in `.work/<id>/`. Danach werden die Prüfsummen gerechnet, das Manifest
   geschrieben und der Ordner umbenannt. Ein altes Paket gleicher ID wandert erst danach in `.trash/`. Abbruch oder
   Fehler lassen höchstens Arbeitsordner zurück; sichtbare Pakete und Projekte bleiben unverändert. Fortsetzen geht so:
   - Höhenkachel: über `*.part` mit einer HTTP-Range-Anfrage;
   - Grundkarte: über `plan.json`, `state.json` und `chunks.part`.
4. **Grundkarte:** Ein Gebietsauszug aus dem neuesten täglichen Protomaps-Build (PMTiles v3, rund 140 GB) wird nur
   über Range-Anfragen auf die benötigten Verzeichnisse und Kacheln geladen, wie bei «pmtiles extract».
   - Nahe Kacheln werden zu Blöcken zusammengefasst: höchstens 64 KiB Lücke, höchstens 8 MiB je Block.
   - Der Auszug ist eine eigenständige PMTiles-Datei; nach Pfad sortiert, mit Blattverzeichnissen ab 16 KiB.
   - Die Paket-ID hängt nur von Gebiet und Zoom ab, deshalb ersetzt ein neuerer Build das alte Paket.
   - Die Schriften (Noto Sans, 3 Schnitte × 3 Zeichenbereiche) sind ein eigenes Paket.
5. **Höhenmodell:** Copernicus GLO-30 wird als ganze 1°-Kachel aus `copernicus-dem-30m.s3.amazonaws.com` geladen.
   - Vor dem Download liefert eine HEAD-Anfrage Grösse und MD5 aus dem ETag; nach dem Download werden beide geprüft.
   - Selbst importierte Kacheln gleichen Namens werden nicht erneut geladen und haben Vorrang.
6. **Kein Netz ohne Bestätigung:**
   - «Prognose abrufen» fragt nur Kopfdaten und Verzeichnisse ab.
   - «Herunterladen» zeigt Grösse und Server und verlangt eine Bestätigung.
   - Online-Schritte tragen in der Oberfläche das Zeichen «online».
   - Im Modus «Offline aus Paketen» braucht die Karte keine Online-Zustimmung.
7. **Lokales Protokoll `pptiles`** (Tauri, eigener Thread je Anfrage) mit vier Pfaden:
   - `basemap/{z}/{x}/{y}.mvt`: entpackte Kacheln, ausserhalb der Pakete eine leere Kachel;
   - `glyphs/{font}/{range}.pbf`;
   - `relief/…png`;
   - `contours/…png`.

   Die CSP erlaubt zusätzlich nur `http://pptiles.localhost` (Windows) bzw. `pptiles://localhost`.
8. **Eigener Kartenstil** für das Protomaps-Schema in `offline.ts`, ohne Sprites. Gipfel erscheinen mit Höhe. Ohne
   Schriftenpaket gibt es keine Beschriftungsebenen.
9. **Schummerung und Höhenlinien** werden je Kachel aus dem geladenen Höhenmodell gerechnet, als PNG mit 256 px:
   - Schummerung: Licht aus Nordwest, 45°, bei kleinem Zoom leicht überhöht.
   - Höhenlinien: Abstand je Zoomstufe:

     | Zoom | Abstand | Zählkurve |
     |---|---|---|
     | 11 | 500 m | 1000 m |
     | 12 | 200 m | 1000 m |
     | 13 | 100 m | 500 m |
     | 14 | 50 m | 250 m |
     | ab 15 | 20 m | 100 m |

   - Beide wirken online wie offline, als schaltbare Ebenen (Standard: aus). Es entsteht keine weitere Datei.
10. **Speicherquote** standardmässig 10 GB, einstellbar ab 100 MB. Die Prognose prüft die Quote vor dem Download.
    «Bereinigen» entfernt nur Arbeitsordner und Papierkorb.

## Alternativen
- **OpenFreeMap-Kacheln zwischenspeichern:** Ihre Nutzungsbedingungen begrenzen Downloads (≤ 3000 Kacheln/50 MB),
  und Weitergabe ist «no». Verworfen.
- **Protomaps-API online:** braucht einen API-Schlüssel und läuft nicht offline. Online bleibt OpenFreeMap.
- **Ganze Regionsdateien (z. B. Geofabrik-Auszüge) und eigenes Kachel-Rendering:** viel grösser und mit eigener
  Toolchain. Verworfen.
- **Höhenlinien als Vektoren vorrechnen:** braucht mehr Speicher und Rechenzeit beim Download. Die Rasterlinien
  genügen für die Planung; Vektoren sind eine spätere Option.

## Folgen
- Die App spricht neu HTTPS selbst (ureq/rustls). Dazu kommen freizügige transitive Lizenzen (ISC, BSD-3, Zlib,
  CDLA-Permissive-2.0 für die Stammzertifikate), die im Register stehen.
- **Lizenzen offen:** Die Nutzungsbedingungen der Protomaps-Build-Ablage (`protomaps-basemap`) und der Schriften
  (`protomaps-fonts`) sind nicht abschliessend geprüft. Beide stehen auf «open» und werden nicht ausgeliefert, bis
  der Auftraggeber entscheidet. Nachtrag: Lizenzentscheid für beide am 2026-12-17 vom Auftraggeber bestätigt (Register
  «cleared»; weiterhin nur als Paket geladen, nicht mitgeliefert).
- Grosse Gebiete brauchen Zeit: Die Grundkarte bis Zoom 15 ist etwa viermal so gross wie bis Zoom 14. Die Prognose
  zeigt die Grösse vor dem Download.
- Ein Copernicus-Paket umfasst immer eine ganze 1°-Kachel (etwa 40 MB), auch für ein kleines Gebiet.
- Höhenlinien und Schummerung zeigen das Oberflächenmodell mit Wald und Gebäuden und keine amtliche Topografie.
