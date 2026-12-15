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

## Offline-Pakete (P2 Etappe 4)

Die Offline-Grundkarte ist ein Gebietsauszug aus den **Protomaps-Basemap**-Builds
(Daten © OpenStreetMap-Mitwirkende, ODbL 1.0; Teile Natural Earth, gemeinfrei; Kachelschema
BSD-3-Clause). Die Beschriftung nutzt **Noto Sans** (© Google, SIL Open Font License 1.1).
Höhenkacheln **Copernicus DEM GLO-30** lädt der Download-Manager auf Wunsch aus dem öffentlichen
AWS-Open-Data-Bucket (© DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided
under COPERNICUS by the European Union and ESA). Keine dieser Daten wird mit der Anwendung ausgeliefert;
die Pakete entstehen erst auf dem Rechner des Benutzers.

Bibliotheken für Download und Pakete: `ureq`, `sha2`, `md-5`, `flate2`, `png` (je MIT OR Apache-2.0).
Darunter für HTTPS: `rustls` (Apache-2.0 OR ISC OR MIT), `ring` (Apache-2.0 AND ISC), `untrusted` und
`rustls-webpki` (ISC), `subtle` (BSD-3-Clause), `webpki-roots` (CDLA-Permissive-2.0, Liste der
Stammzertifikate), `zlib-rs` (Zlib) sowie ICU4X-Komponenten (Unicode-3.0).

## Referenzdaten

Die Testreferenzen in `tests/reference/golden/T-03_sun_moon_horizons.json` stammen aus
**NASA/JPL Horizons** (Ephemeride DE441). Sie werden nicht mit der Anwendung ausgeliefert.

Die vollständige Liste der Daten und Abhängigkeiten steht in `docs/register/data-sources.json`.
