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

## Offene Entscheide für den Auftraggeber

- Lizenz: ist die OGD-Nutzung für swissALTI3D für Sie ausreichend geklärt, oder soll ich bei swisstopo rückfragen (nur privater Gebrauch ist bisher
  vorgesehen)?
- Reihenfolge H1 → H2 → H3 wie vorgeschlagen, mit Handtest und Freigabe je Etappe.
