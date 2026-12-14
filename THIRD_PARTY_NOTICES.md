# Hinweise zu Drittanbieter-Komponenten

## IAU SOFA (über sofars)

PhotoPlanner Pro verwendet Routinen und Berechnungen, die aus Software der **IAU SOFA**
(Standards of Fundamental Astronomy, www.iausofa.org) abgeleitet sind. Sie werden über die
Rust-Bibliothek **sofars** (MIT-Lizenz, © Astro XAO) eingebunden. PhotoPlanner Pro ist keine
Software der SOFA und wird von SOFA weder bereitgestellt noch unterstützt.

Verwendet werden unverändert: `moon98` (Mondephemeride), `epv00` (Erdephemeride),
`c2t06a` und `pnm06a` (IAU 2006/2000A Präzession/Nutation, Erdrotation) sowie `ab` (Aberration).

## SQLite und Tauri

Die lokale Projektspeicherung bindet **SQLite** (Public Domain) über `rusqlite` (MIT) ein.
Die Desktop-Shell verwendet **Tauri 2** (Apache-2.0 oder MIT) und **React** (MIT).

## Karte und Höhenmodell

Die Karte verwendet **MapLibre GL JS** (BSD-3-Clause) und Vektorkacheln von **OpenFreeMap**
(© OpenMapTiles, Daten © OpenStreetMap-Mitwirkende, ODbL). Die Namensnennung erscheint in der Karte.
Höhenkacheln von **Copernicus DEM** importiert der Benutzer selbst; sie werden nicht mitgeliefert.
GeoTIFF-Dateien liest die Bibliothek `tiff` (MIT).

## Referenzdaten

Die Testreferenzen in `tests/reference/golden/T-03_sun_moon_horizons.json` stammen aus
**NASA/JPL Horizons** (Ephemeride DE441). Sie werden nicht mit der Anwendung ausgeliefert.

Die vollständige Liste der Daten und Abhängigkeiten steht in `docs/register/data-sources.json`.
