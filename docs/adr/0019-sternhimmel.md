# ADR-0019: Sternhimmel im Sucher – Hipparcos-Paket, Sternbilder, IAU-Namen, scheinbare Sternörter

Status: **Vorgeschlagen** (P3 Etappe 2, 2026-12-16; Freigabe durch den Auftraggeber ausstehend)

Bezug: AST-005; baut auf [ADR-0007](0007-ephemeriden.md) (SOFA), [ADR-0009](0009-sucher-2d.md) (Sucher) und
[ADR-0016](0016-offline-pakete.md) (Offline-Pakete) auf.

## Kontext

AST-005 verlangt Sternhimmel, Kataloge, Sternbilder und Grenzhelligkeit. Abnahme: «Katalogobjekte nach ID
suchbar und korrekt im Sucher projiziert». Entscheide des Auftraggebers:

- 2026-12-15: Sterne aus **Hipparcos** (CC BY-NC 3.0 IGO; die App ist nicht kommerziell), Sternbilder aus
  **d3-celestial** (BSD-3). NC-Daten nur als austauschbare Pakete mit Kennzeichnung «NC».
- 2026-12-16: Downloads freigegeben (hip_main.dat 53,3 MB vom CDS-Spiegel am CfA, drei d3-celestial-Dateien
  125 KB, IAU-Namensliste 72 KB); Sterne als **Paket in der App** (wie Karten und Höhenmodell); Eigennamen
  aus der **IAU-Namensliste** (WGSN).

## Entscheidung

1. **Neuer Crate `pp-sky`** (ohne Netz):
   - `hipparcos`: liest `hip_main.dat` nach den Bytepositionen des CDS-ReadMe (HIP, Vmag, RAdeg/DEdeg ICRS
     J1991.25, Parallaxe, Eigenbewegung, B−V). 262 Einträge ohne Astrometrie erhalten den gerundeten Ort aus
     RAhms/DEdms ohne Eigenbewegung; 1 Eintrag ohne V-Helligkeit entfällt → 118 217 Sterne.
   - **Paketformat `stars.bin`**: Kennung `PPSTAR01`, Anzahl (u32), dann je Stern 40 Byte Little Endian
     (HIP u32, RA f64, Dec f64, μα\* f32, μδ f32, Parallaxe f32, V f32, B−V f32; NaN = unbekannt).
     Nach Helligkeit sortiert, damit «alle Sterne bis zur Grenzhelligkeit» ein Präfix ist (Binärsuche).
     4 728 692 Byte. Beim Laden werden Kennung, Länge, Wertebereiche und Sortierung geprüft.
   - `constellations`: d3-celestial-Dateien eingebettet (89 Einträge: 88 IAU-Sternbilder, die Schlange
     zweigeteilt). Längen −180…180° werden zu RA = Länge mod 360. Linien und Grenzen gelten als J2000.
   - `names`: IAU-CSN-Datei eingebettet (451 Namen, Stand 2022-04-04). Spalten Name ASCII / Name mit
     Diakritika nach Zeichenposition, der Rest von rechts gelesen (Bezeichnungen mit Leerzeichen).
   - `search`: HIP-Nummer («HIP 32349», «32349»), IAU-Name (Anfang, ohne Gross-/Kleinschreibung und
     Diakritika), Bayer («α Ori», «alf Ori», «alpha Orionis») und Sternbild (Abkürzung, lateinisch,
     deutsch, Genitiv). Kennungen der Treffer: `HIP n`, `IAU Name`, `CON Abk`.
2. **Scheinbare Sternörter in `pp-astro::stars`** mit demselben Beobachtungsrahmen wie Sonne und Mond:
   Eigenbewegung linear in der Tangentialebene von der Katalogepoche bis zum Datum (TT), Aberration
   (`ab`, relativistisch), Himmel→Erde-Matrix `c2t06a`, lokales ENU. Vernachlässigt: jährliche Parallaxe
   (≤ 0,77″), Lichtablenkung an der Sonne (≤ 1,75″ am Sonnenrand), Radialgeschwindigkeit.
   Nachweis gegen SOFA `atco13` (3 Orte × 3 Daten × 7 helle Sterne): Abweichung < 0,1″; Schranke 1″.
   Eigenbewegung gegen SOFA `starpm` (1950–2100): < 0,05″.
3. **Sucher (`pp-viewfinder::sky`)**: `compose_sky` ergänzt die fertige Szene um Sterne bis zur
   Grenzhelligkeit (Vorgabe 6,0 mag, einstellbar −2…12), Sternbildlinien, Grenzen, Namen und ein
   gesuchtes Objekt. Refraktion aus dem gewählten Modell (TER-005), Projektion wie Sonne und Mond.
   - Sterne unter der Geländekante (aus den Horizontpunkten der Szene) und unter −1° entfallen; Linien
     werden an solchen Punkten und hinter der Kamera aufgetrennt.
   - Höchstens 6000 Sterne im Bild (hellste zuerst), sonst Hinweis.
   - Ziel: Azimut, Höhe mit und ohne Refraktion, RA/Dec des Datums, Geländekante in seiner Richtung (wie bei
     Sonne/Mond), sichtbar/verdeckt.
   - Ohne Paket: nur die benannten Sterne der IAU-Liste (J2000, ohne Eigenbewegung), mit Hinweis.
4. **Paket und Download**: `DownloadRequest.stars` (additiv, Vorgabe `false`) plant den Sternkatalog als
   eigenen Eintrag (Kopfdaten per HEAD, Bestätigung in der Oberfläche wie bei Karten). Die Rohdatei wird
   fortsetzbar in einen Arbeitsordner geladen, umgewandelt, als Paket `stars.hipparcos` übernommen
   (Manifest `crs: ICRS`, `layers: [stars]`, `licenceRegisterId: hipparcos`) und dann gelöscht.
   Alternativ importiert «hip_main.dat importieren …» eine lokale Datei. Unvollständige Dateien
   (< 100 000 Sterne) werden abgelehnt.
5. **Vertrag**: `DataPackage.crs` erlaubt zusätzlich `ICRS` (additive Lockerung in v1). Neue Fixture
   `data-package.stars.json`.
6. **Tauri**: `scene` nimmt optional `sky: {options, targetId}` an; `sky_search` und `sky_import` neu.
   Das Sternpaket wird beim ersten Bedarf geladen und nach Download, Import oder Löschen verworfen.
7. **Oberfläche**: Unter dem Sucher Schalter (Sterne, Linien, Grenzen, Namen), Grenzhelligkeit, Suche und
   das gewählte Objekt mit «Sucher ausrichten» (setzt den Schwenk so, dass der Sucher auf das Objekt zeigt).
   Sterngrösse nach Helligkeit, Farbe nach B−V; Namen für benannte Sterne bis 2,5 mag (höchstens 12).
   Die Einstellungen werden lokal gespeichert; das gewählte Objekt gilt nur in der Sitzung.

## Konsequenzen

- Die Sternörter erreichen Bogensekunden-Genauigkeit; begrenzend sind im Sucher Refraktion in
  Horizontnähe und die Darstellung, nicht die Astrometrie.
- Sternbildlinien verbinden J2000-Orte ohne Eigenbewegung: Bei Sternen mit grosser Eigenbewegung
  (Arktur, α Cen) weicht die Linie um bis zu rund 1′ vom Stern ab – im Sucher unsichtbar klein.
- Hipparcos endet bei etwa 9–12 mag; für schwächere Sterne wäre ein Gaia-Auszug nötig (später, optional).
- Bei kommerziellem Vertrieb entfällt der Hipparcos-Katalog (Paket löschen; der Sucher fällt auf die
  IAU-Liste zurück).
- «Ausrichten» setzt einen festen Schwenk relativ zur Grundausrichtung (Ziel bzw. Mond); ändert sich die
  Zeit, wandert der Stern aus der Mitte. Ein «Objekt folgen» ist nicht umgesetzt.
