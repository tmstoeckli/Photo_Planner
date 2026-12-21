# ADR-0045: Luftbild Schweiz (SWISSIMAGE) als Online-Ebene

Status: **Akzeptiert** (Freigabe 2026-12-21)

Bezug: GEO-001, GEO-005, SEC-001; P7 Etappe D2 (erster Teil). Zugriff vom Auftraggeber am 2026-12-21 freigegeben («Luftbild online»).

## Entscheidung

1. **Quelle:** WMTS von swisstopo, Ebene `ch.swisstopo.swissimage`, Web Mercator, Zoom bis 20, JPEG
   (`https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.swissimage/default/current/3857/{z}/{x}/{y}.jpeg`). Ohne Registrierung und ohne Schlüssel.
2. **Ebene, keine eigene Grundkarte:** Das Luftbild liegt über der Online-Karte; Beschriftungen, eigene Punkte und Linien, Schummerung und Höhenlinien
   bleiben darüber. Ausserhalb des Rechtecks 5,14…11,48° O, 45,40…48,23° N wird nichts angefragt.
3. **Zustimmung:** eigene, getrennt von der OpenFreeMap-Zustimmung; ohne sie entsteht keine Anfrage. Nur im Kartenmodus «online».
4. **Keine Speicherung:** Die Kacheln werden nicht offline abgelegt. Wahl und Zustimmung liegen lokal auf dem Gerät, nicht im Projekt.
5. **Quellenangabe:** «© swisstopo» in der Karte; in der Legende zusätzlich der Hinweis «Includes material © Planet» (swisstopo verlangt ihn für
   Seeflächen ab Aufnahmejahr 2018).

## Nutzungsbedingungen (gelesen am 2026-12-21)

Freie Geodaten dürfen laut swisstopo auch kommerziell genutzt werden, mit Quellenangabe. Die Dienste sind gratis und ohne Registrierung, mit
Fair-Use-Grenze (Desktop-Anwendungen mit im Mittel 20 000 Benutzern je Tag gelten als zulässig) und ohne Gewähr.
Quellen: <https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices>, <https://www.geo.admin.ch/en/general-terms-of-use-fsdi>.

## Folgen

- Zweiter Online-Kartenanbieter: swisstopo sieht den betrachteten Ausschnitt. Die Content Security Policy erlaubt zusätzlich `wmts.geo.admin.ch`.
- Höhenmodell swissALTI3D, Gebäude und Oberflächenmodell bleiben offen und brauchen je eine eigene Freigabe.
