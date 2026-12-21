# ADR-0046: Nachtlichter (NASA GIBS) als Online-Ebene

Status: **Akzeptiert** (Freigabe 2026-12-21)

Bezug: GEO-001, AST-008, SEC-001; P7 Etappe D3. Zugriff vom Auftraggeber am 2026-12-21 freigegeben («NASA-Nachtlichter online»).

## Entscheidung

1. **Quelle:** NASA Global Imagery Browse Services (GIBS), Ebene `VIIRS_Black_Marble`, Stand 2016-01-01, Web Mercator bis Zoom 8 (rund 500 m),
   PNG. Ohne Registrierung und ohne Schlüssel; die Capabilities nennen «Fees: none, AccessConstraints: none».
2. **Darstellung:** Ebene wie das Luftbild (ADR-0045), mit 85 % Deckung über der Online-Karte; Beschriftungen und eigene Objekte bleiben darüber.
   Über Zoom 8 hinaus werden die Kacheln vergrössert.
3. **Zustimmung:** eigene je Anbieter; ohne sie keine Anfrage. Nur im Kartenmodus «online», keine Speicherung.
4. **Ehrlichkeit:** Die Legende nennt, dass die Ebene Lichtquellen am Boden zeigt und **nicht** die Himmelshelligkeit. Die Bewertung der
   Himmelsqualität (ADR-0020) verwendet sie nicht; dafür bleibt der Falchi-Atlas massgebend.
5. **Quellenangabe:** «NASA GIBS / ESDIS» in der Karte, der von NASA erbetene Dank («We acknowledge the use of imagery …») in der Legende.

## Folgen

- Dritter Online-Kartenanbieter; NASA sieht den betrachteten Ausschnitt. Die Content Security Policy erlaubt zusätzlich `gibs.earthdata.nasa.gov`.
- Die Daten sind von 2016; neuere Aufhellung fehlt.
