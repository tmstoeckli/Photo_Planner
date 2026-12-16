# P3 – Lizenzvergleich der Datenquellen

Stand: 2026-12-15. Recherchiert aus den Seiten der Anbieter und aus Metadaten; nichts heruntergeladen.
Lizenzentscheide liegen beim Auftraggeber. «Bestätigt» heisst: auf der Seite des Anbieters gelesen. «Unklar» heisst:
widersprüchliche oder fehlende Angaben, vor einer Auslieferung schriftlich klären.

## Entscheid des Auftraggebers (2026-12-15)

**Die App wird nicht kommerziell vertrieben.** Damit kommen auch Quellen mit «NC» (nur nicht-kommerziell) in Frage.
Folgen:

- **Bindung:** Wer NC-Daten verwendet, bindet die App an die nicht-kommerzielle Nutzung. Ein späterer Verkauf
  verlangt dann, diese Daten zu ersetzen oder eine Erlaubnis einzuholen. NC-Daten werden deshalb als eigene,
  austauschbare Pakete geführt und im Register mit «NC» gekennzeichnet.
- **Sterne:** Hipparcos wird zur einfachsten sauberen Grundlage. Die Lizenz ist bestätigt, und die hellen Sterne
  sind enthalten; die unklare Lage beim Yale-Katalog spielt keine Rolle mehr.
- **Himmelsqualität:** Der Falchi-Atlas kommt in Frage und ist fachlich genauer als VIIRS.

Überarbeitete Empfehlungen stehen in der Zusammenfassung unten.

## Vorfrage, die mehrere Entscheide beeinflusst

**Soll PhotoPlanner Pro später verkauft oder kommerziell verbreitet werden?** Zwei Quellen sind nur für
nicht-kommerzielle Nutzung frei: Hipparcos (CC BY-NC 3.0 IGO) und der Lichtverschmutzungsatlas von Falchi
(CC BY-NC 4.0). Bei einem kommerziellen Vertrieb fallen beide weg; bei Hipparcos ginge es nur mit einer schriftlichen
Erlaubnis der ESA.

**Bedingung «Weitergabe unter gleicher Lizenz» (CC BY-SA, ODbL):**

- **Was die Bedingung erfasst:** nur den Datensatz und daraus abgeleitete Daten, nicht den Programmcode.
- **Was das für die App heisst:**
  - Die Daten werden als eigenes Paket mit Lizenztext und Quellenangabe mitgeliefert.
  - Was wir an den Daten ändern (gefiltert, umgerechnet), steht wieder unter derselben Lizenz.
- **Bisherige Lage:** Für die OSM-Daten (ODbL) gilt das schon heute.

## 1. Sternkatalog (AST-005)

| Quelle | Umfang | Lizenz | Kommerziell | Bewertung |
|---|---|---|---|---|
| Yale Bright Star Catalogue (BSC5, Hoffleit & Warren 1991) | ≈ 9100 Sterne bis Grösse 6,5; < 1 MB | **unklar**: keine veröffentlichte Lizenz; laut Debian-Paket erlaubt das Datenzentrum ADC die Weitergabe mit Quellenangabe (Auskunft per E-Mail, aus zweiter Hand) | unklar | klein, genau richtig für Sternbilder und Weitwinkel; Rechtslage nur aus zweiter Hand |
| Hipparcos (ESA 1997) | ≈ 118 000 Sterne | **bestätigt CC BY-NC 3.0 IGO**, Nennung der ESA | **nein** ohne Erlaubnis der ESA | nur bei nicht-kommerzieller App |
| Gaia DR3 (ESA/Gaia/DPAC) | > 1 Mrd. Sterne; Auszug bis Grösse 9–10 wenige MB | **bestätigt**: «open and free to use», Nennung «ESA/Gaia/DPAC» (für Bilder und Karten zusätzlich CC BY-SA 3.0 IGO) | ja | freizügigste Grundlage; **die hellsten Sterne fehlen** (Gaia ist bei ihnen übersättigt), daher eine Ergänzung durch BSC nötig |
| HYG-Datenbank v4 (Astronexus) | ≈ 120 000 Sterne, aufbereitet (Hipparcos, Yale, Gliese) | **bestätigt CC BY-SA 4.0** | ja | einfachste Lösung, aber Weitergabe unter gleicher Lizenz; stammt teilweise aus Hipparcos (NC), Restrisiko |

**Empfehlung:** Gaia-DR3-Auszug bis etwa Grösse 9, ergänzt um die hellsten Sterne aus dem BSC, mit Nennung von
ADC sowie Hoffleit & Warren. Als einfachere Alternative die HYG-Datenbank, wenn CC BY-SA für dich in Ordnung ist.

## 2. Sternbilder: Linien und Grenzen

| Quelle | Inhalt | Lizenz | Bewertung |
|---|---|---|---|
| d3-celestial (Olaf Frohn) | Linien, Grenzen (nach IAU), Namen als GeoJSON | **BSD-3-Clause** (laut Repository; die IAU-Grundlage hat eigene Bedingungen) | freizügig, direkt verwendbar |
| Stellarium, Himmelskultur «western» | Linien, Namen, Bilder | **bestätigt CC BY-SA** (Text und Daten), Bilder Free Art License | gut, aber Weitergabe unter gleicher Lizenz |
| IAU-Grenzen, CDS-Katalog VI/49 (Davenhall & Leggett) | amtliche Grenzen | **unklar**: Die CDS-Bedingungen gelten je Katalog, die Lizenzseite war nicht erreichbar; Nutzung «im Wesentlichen wissenschaftlich», Quellenangabe verlangt | nur, wenn CDS die Weitergabe bestätigt |

**Empfehlung:** d3-celestial (BSD-3) für Linien und Grenzen.

## 3. Deep-Sky-Katalog (AST-006, UC-03)

| Quelle | Inhalt | Lizenz | Bewertung |
|---|---|---|---|
| OpenNGC (Mattia Verga) | NGC, IC, Messier mit Grösse, Helligkeit, Typ | **bestätigt CC BY-SA 4.0** | einzige vollständige freie Quelle; Weitergabe unter gleicher Lizenz |
| Nur Messier (110 Objekte, aus OpenNGC) | Teilmenge | CC BY-SA 4.0 (gleiche Quelle) | zu wenig für UC-03 |

**Empfehlung:** OpenNGC; es gibt keine freizügigere Alternative gleicher Qualität.

## 4. Milchstrasse (AST-004)

| Weg | Daten | Lizenz | Bewertung |
|---|---|---|---|
| Schematisch, gerechnet | keine: galaktischer Äquator und Zentrum aus Koordinaten (IAU-Definition) | – | genügt für Lage, Bogen, Auf- und Untergang, Dunkelheitsfenster |
| Bild der Gaia-Himmelskarte (ESA) | Bild | **CC BY-SA 3.0 IGO** (ESA-Bildlizenz) | realistisch; Weitergabe unter gleicher Lizenz |
| NASA SVS «Deep Star Maps 2020» | Bild | **unklar**: Die Seite verlangt eine Quellenangabe, eine Lizenz war nicht zu finden | nur nach Klärung |

**Empfehlung:** zuerst schematisch, ohne Daten. Ein realistisches Bild nur bei Bedarf, dann von der ESA.

## 5. Lichtverschmutzung und Bortle-Klasse (AST-008)

| Quelle | Inhalt | Lizenz | Kommerziell | Bewertung |
|---|---|---|---|---|
| Ohne Daten | Dunkelheit (Sonnenhöhe) und Mondstörung | – | – | Bortle-Klasse «nicht verfügbar» |
| VIIRS Nighttime Lights VNL v2 (Earth Observation Group, Colorado School of Mines) | gemessene Nachtlichter, jährlich, ≈ 500 m Raster | **teilweise unklar**: EOG nennt «viele» Produkte CC BY 4.0 und verweist für Einzelheiten auf ein eigenes PDF; der Google-Earth-Engine-Katalog nennt die Daten gemeinfrei | ja (unter CC BY 4.0) | gute Grundlage; die Bortle-Klasse ist nur eine **Schätzung** (Modell der Himmelshelligkeit nötig) |
| Falchi et al. 2016, «New World Atlas» (GFZ) | modellierte künstliche Himmelshelligkeit im Zenit, 30″-Raster, 2,9 GB | **bestätigt CC BY-NC 4.0** | **nein** | fachlich am besten geeignet; nur nicht-kommerziell; gross |

**Empfehlung:**

- **Lizenzfrei geklärt:** VIIRS VNL v2, regional zugeschnitten. Vorher die Lizenz-PDF der EOG für das konkrete Produkt
  lesen. Die App zeigt das Ergebnis als Schätzung mit Einzelkriterien, wie AST-008 es verlangt.
- **Wenn die App nicht kommerziell wird:** Falchi ist genauer.

## 6. Gebäude und Vegetation (TER-004)

| Quelle | Inhalt | Lizenz | Bewertung |
|---|---|---|---|
| OSM-Gebäude (in den Protomaps-Paketen schon enthalten) | Grundrisse, teils Höhe oder Geschosse | **ODbL** | sofort ohne Download; Höhen lückenhaft; hängt am offenen Protomaps-Entscheid |
| swisstopo swissBUILDINGS3D 3.0 | 3D-Gebäude der ganzen Schweiz | **bestätigt**: freie Geodaten der swisstopo, auch kommerziell; **Quellenangabe Pflicht** («© swisstopo») | sehr gut, nur Schweiz; neuer Anbieter |
| swisstopo swissSURFACE3D (Oberflächenmodell) | Gelände samt Gebäuden und Bäumen | wie oben (freie swisstopo-Geodaten) | erfasst Gebäude **und** Vegetation in einem Datensatz; gross |
| ETH Global Canopy Height 2020 (Lang et al. 2023) | Vegetationshöhe weltweit, 10 m | **bestätigt CC BY 4.0** | frei, weltweit; Stand 2020, Unsicherheit ± einige m |

Nebenbefund: Die seit P1 offene «swisstopo-Lizenzprüfung» lässt sich für die **freien** swisstopo-Daten schliessen.
Nutzung, Weitergabe und kommerzielle Nutzung sind erlaubt, die Quellenangabe ist Pflicht. Ausnahmen mit eigener
Quellenangabe sind swissALTIRegio und swissEO. Zusätzlich gelten die allgemeinen Bedingungen von geo.admin.ch;
diese habe ich nicht gelesen.

**Empfehlung:** OSM-Gebäude aus den vorhandenen Paketen als Grundlage. Für die Schweiz optional swisstopo
(swissBUILDINGS3D oder swissSURFACE3D), ausserhalb die ETH-Vegetationshöhe. Wo keine Daten vorliegen, zeigt die App
«Abdeckung unbekannt».

## Zusammenfassung der Empfehlungen

Nach dem Entscheid «nicht kommerziell» (2026-12-15):

| Bereich | Empfehlung | Lizenz | Download |
|---|---|---|---|
| Sterne | **Hipparcos** (≈ 118 000 Sterne, mit den hellen); Gaia-Auszug für schwache Sterne optional später | CC BY-NC 3.0 IGO, Nennung ESA (bestätigt) | ja, einige MB |
| Sternbilder | d3-celestial | BSD-3 | ja, < 1 MB |
| Deep-Sky | OpenNGC | CC BY-SA 4.0 | ja, < 2 MB |
| Milchstrasse | schematisch | – | nein |
| Himmelsqualität | **Falchi-Atlas**, regional zugeschnitten; Bortle-Klasse als Schätzung | CC BY-NC 4.0 (bestätigt) | ja: 2,9 GB weltweit über ein Anfrageformular der GFZ, in der App nur Ausschnitte |
| Gebäude/Vegetation | OSM aus den Paketen; Schweiz optional swisstopo; Vegetation ETH | ODbL / swisstopo frei / CC BY 4.0 | teilweise |

## Quellen

- Yale BSC: [Debian copyright](https://sources.debian.org/src/yale/5.0.95-3/debian/copyright), [CDS V/50](https://vizier.u-strasbg.fr/viz-bin/ftp-index?V/50), [HEASARC BSC5P](https://heasarc.gsfc.nasa.gov/W3Browse/catalog/bsc5p.html)
- Hipparcos: [ESA Kataloge](https://www.cosmos.esa.int/web/hipparcos/catalogues), [ESDC Bedingungen](https://cosmos.esa.int/web/esdc/terms-and-conditions)
- Gaia: [Gaia-Lizenz](https://cosmos.esa.int/web/gaia-users/license), [Zitieranleitung DR3](https://gea.esac.esa.int/archive/documentation/GDR3/Miscellaneous/sec_credit_and_citation_instructions/)
- HYG: [Astronexus HYG](https://www.astronexus.com/hyg/964), [AT-HYG](https://github.com/astronexus/ATHYG-Database)
- OpenNGC: [GitHub](https://github.com/mattiaverga/OpenNGC), [GAVO](https://dc.zah.uni-heidelberg.de/browse/openngc/q)
- d3-celestial: [GitHub](https://www.github.com/ofrohn/d3-celestial), [celestial_data (Ableitung, BSD-3)](https://github.com/dieghernan/celestial_data)
- Stellarium: [stellarium-skycultures](https://github.com/Stellarium/stellarium-skycultures), [western/description.md](https://github.com/Stellarium/stellarium-skycultures/blob/master/western/description.md)
- IAU-Grenzen: [CDS VI/49 ReadMe](https://cdsarc.cds.unistra.fr/viz-bin/ReadMe/VI/49), [IAU The Constellations](https://www.iau.org/Iau/Science/What-we-do/The-Constellations), [VizieR Nutzungsregeln](https://vizier.cds.unistra.fr/viz-bin/cite/IX/56)
- NASA SVS: [Deep Star Maps 2020](https://svs.gsfc.nasa.gov/4851)
- VIIRS: [EOG VNL](https://eogdata.mines.edu/products/vnl), [Earth Engine VNL v2.2](https://developers.google.com/earth-engine/datasets/catalog/NOAA_VIIRS_DNB_ANNUAL_V22)
- Falchi: [GFZ-Datensatz (b2find)](https://b2find.eudat.eu/dataset/df8cd562-df6a-51bf-ad64-7421cf8c8623), [GFZ-Meldung](https://www.gfz.de/en/press/news/details/new-atlas-of-light-pollution)
- swisstopo: [Nutzungsbedingungen freie Geodaten](https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices), [swissBUILDINGS3D 3.0](https://www.swisstopo.admin.ch/en/landscape-model-swissbuildings3d-3-0-beta)
- ETH Canopy Height: [Projektseite](https://langnico.github.io/globalcanopyheight), [ETH Research Collection](https://research-collection.ethz.ch/handle/20.500.11850/636572?show=full)
