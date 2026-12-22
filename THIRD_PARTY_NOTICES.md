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
Das wahlweise Luftbild ist **SWISSIMAGE** von swisstopo (© swisstopo; bei Seeflächen teils «Includes material © Planet»).
Die wahlweisen Nachtlichter stammen aus den **NASA Global Imagery Browse Services (GIBS)**: We acknowledge the use of imagery provided by services from
NASA's Global Imagery Browse Services (GIBS), part of NASA's Earth Science Data and Information System (ESDIS).
Die wahlweise Ebene der Schutzgebiete zeigt Daten von **BAFU und Kantonen** (© BAFU, Kantone), ausgeliefert von swisstopo.
Höhenkacheln von **Copernicus DEM** importiert der Benutzer selbst; sie werden nicht mitgeliefert.
GeoTIFF-Dateien liest die Bibliothek `tiff` (MIT); einzelne LZW-Blöcke von swissALTI3D entpackt `weezl` (MIT oder Apache-2.0) direkt.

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

## Sternhimmel (P3 Etappe 2)

**Sternbilder** (Namen, Linienfiguren, Grenzen) stammen aus **d3-celestial**, Copyright (c) 2015, Olaf Frohn,
unter der BSD-3-Clause-Lizenz; sie werden mit der Anwendung ausgeliefert. Lizenztext:

```
Copyright (c) 2015, Olaf Frohn
All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided
that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this list of conditions and the
  following disclaimer.
* Redistributions in binary form must reproduce the above copyright notice, this list of conditions and
  the following disclaimer in the documentation and/or other materials provided with the distribution.
* Neither the name of the copyright holder nor the names of its contributors may be used to endorse or
  promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED
WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR
OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH
DAMAGE.
```

**Sternnamen**: IAU Catalog of Star Names der IAU Working Group on Star Names (WGSN), Stand 2022-04-04,
Creative Commons Attribution; mitgeliefert.

**Sternkatalog**: The Hipparcos and Tycho Catalogues (ESA 1997, ESA SP-1200), über CDS Strasbourg
(VizieR I/239), Lizenz CC BY-NC 3.0 IGO – **nur nicht kommerzielle Nutzung**. Der Katalog wird nicht
ausgeliefert; die Anwendung lädt ihn auf Wunsch und erzeugt daraus ein lokales Paket.

## Lichtverschmutzung und Milchstrasse (P3 Etappe 3)

**Lichtverschmutzung**: Falchi, F.; Cinzano, P.; Duriscoe, D.; Kyba, C. C. M.; Elvidge, C. D.; Baugh, K.;
Portnov, B.; Rybnikova, N. A.; Furgoni, R. (2016): Supplement to: The New World Atlas of Artificial Night Sky
Brightness. GFZ Data Services, https://doi.org/10.5880/GFZ.1.4.2016.001 – Lizenz CC BY-NC 4.0,
**nur nicht kommerzielle Nutzung**. Der Atlas wird nicht ausgeliefert; der Benutzer importiert Ausschnitte
aus seiner eigenen Kopie.

Die **Milchstrasse** ist schematisch aus den galaktischen Koordinaten berechnet (IAU 1958, Hipparcos-Realisierung,
SOFA `g2icrs`); es werden keine Bilddaten verwendet.

## Deep-Sky-Objekte (P3 Etappe 4)

**Deep-Sky-Objekte** (Messier, NGC, IC und Ergänzungen) stammen aus **OpenNGC**, Credits: **Mattia Verga**,
https://github.com/mattiaverga/OpenNGC, Release v20260501, Lizenz **CC BY-SA 4.0**
(https://creativecommons.org/licenses/by-sa/4.0/). Mit der Anwendung wird ein Auszug ausgeliefert
(`crates/sky/data/openngc/openngc-extract.csv`): nur die benötigten Spalten, ohne nicht existierende Objekte,
Werte unverändert. Der Auszug steht unter derselben Lizenz (CC BY-SA 4.0); Quelle und Lizenz stehen im Dateikopf.
Die deutschen Objektnamen sind eine eigene Zusammenstellung.

Die **Umrisse** von rund 180 Nebeln und Sternhaufen (`crates/sky/data/openngc/outlines_stellarium.dat`, Methodik in
`metodology.txt`) stammen aus demselben Projekt (Ordner `outlines`), Lizenz **CC BY-SA 4.0**, und werden unverändert
mitgeliefert. Die Datei kennt keine Kommentarzeilen; Quelle und Lizenz stehen deshalb hier. This research has made use of
"Aladin sky atlas" developed at CDS, Strasbourg Observatory, France.

OpenNGC beruht unter anderem auf diesen Quellen, deren Danksagungen hier weitergegeben werden:
This research has made use of the NASA/IPAC Extragalactic Database (NED), which is operated by the Jet Propulsion
Laboratory, California Institute of Technology, under contract with the National Aeronautics and Space
Administration. This research has made use of the SIMBAD database, operated at CDS, Strasbourg, France.
We acknowledge the usage of the HyperLeda database (http://leda.univ-lyon1.fr). Weitere Quellen: HEASARC und die
NGC/IC-Notizen von Harold G. Corwin Jr.

## Gebäude und Bewuchs (P3 Etappe 5)

**Vegetationshöhe:** ETH Global Canopy Height 2020 (10 m), ETH Zürich, Lizenz **CC BY 4.0**
(https://creativecommons.org/licenses/by/4.0/). Zitat: Lang, N., Jetz, W., Schindler, K. & Wegner, J. D. (2023).
A high-resolution canopy height model of the Earth. *Nature Ecology & Evolution*.
https://doi.org/10.1038/s41559-023-02206-6 – Daten: https://langnico.github.io/globalcanopyheight.
Die App lädt auf Wunsch einen Gebietsauszug (Paket `canopy.bin`, Werte unverändert in ganzen Metern); nichts davon
wird mit der Anwendung ausgeliefert.

**Gebäude:** Grundrisse und Höhen aus OpenStreetMap (© OpenStreetMap-Mitwirkende, ODbL 1.0), gelesen aus der
lokalen Grundkarte (Protomaps); nur lokal ausgewertet.

## EXIF lesen (P3 Etappe 6)

**kamadak-exif 0.6.2** (Copyright (c) 2016-2023 KAMADA Ken'ichi) und **mutate_once 0.1.2** (Copyright (c) 2019
KAMADA Ken'ichi), Lizenz **BSD-2-Clause**. Lizenztext (für beide gleich):

```text
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE AUTHOR AND CONTRIBUTORS ``AS IS'' AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED.  IN NO EVENT SHALL THE AUTHOR OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.
```

## Referenzdaten

Die Testreferenzen in `tests/reference/golden/T-03_sun_moon_horizons.json` stammen aus
**NASA/JPL Horizons** (Ephemeride DE441). Sie werden nicht mit der Anwendung ausgeliefert.

Die vollständige Liste der Daten und Abhängigkeiten steht in `docs/register/data-sources.json`.

## Android-App (P6 Etappe 1)

Die native Android-App (`apps/mobile`) und ihre Brücke zum Rechenkern verwenden: **jni** 0.22.5 mit `jni-sys`, `jni-sys-macros`, `jni-macros`,
`simd_cesu8`, `simdutf8`, `windows-link` (je MIT OR Apache-2.0); als Bauwerkzeuge **Gradle** 9.9.4 und das **Android-Gradle-Plugin** 9.5.3 (Apache-2.0)
sowie das **Android-NDK** r27d (Apache-2.0, die Lizenzen der Werkzeugkette stehen in `NOTICE.toolchain` des NDK; nur zum Bauen, wird nicht ausgeliefert).
In der App selbst liegen die **Kotlin-Standardbibliothek** 2.2.10 und **JetBrains annotations** 13.0 (Apache-2.0).
Ab Etappe 4 enthält der Rechenkern der App auch `pp-geo` mit `tiff` und dessen Abhängigkeiten (dieselben wie am Desktop).
Die App lädt auf Wunsch Höhenkacheln **Copernicus DEM GLO-30** (© DLR e.V. 2010-2014 and © Airbus Defence and Space
GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA); sie werden nicht mitgeliefert.
