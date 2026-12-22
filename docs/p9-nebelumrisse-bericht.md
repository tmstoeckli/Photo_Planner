# P9: Echte Nebelumrisse (AST-006)

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Was neu ist
- Der Sucher zeichnet bei 182 Objekten (Orionnebel, Nordamerikanebel, Plejaden, Vela, …) die echten Umrisse statt der Ellipse. Jedes Objekt hat bis zu drei Helligkeitsstufen (aussen gestrichelt und blass, innen kräftiger) und teils mehrere Teile.
- Ohne Umriss in den Daten (zum Beispiel M 31), bei einem Umriss unter 6 px oder wenn ein Punkt hinter der Kamera liegt, bleibt die Ellipse aus den Katalogachsen.
- Das Ziel im Sucher (ausgerichtetes Objekt) zeigt dieselben Umrisse. Der Bildausschnitt (Framing: «passt», Brennweite für halbe Bildhöhe) rechnet weiter mit der Ellipse aus den Katalogachsen; er ist damit unverändert.

## Daten
- Quelle: OpenNGC, Ordner `outlines`, Datei `outlines_stellarium.dat` (755 KB) und `metodology.txt`, CC BY-SA 4.0, am 22.12.2026 mit Ihrer Freigabe von GitHub geladen und unverändert abgelegt (SHA-256 im Register). 513 Umrisse zu 193 Namen; 182 davon gehören zu einem Objekt im Katalogauszug, 11 (Sternbilder, Grossnebel ohne Eintrag) zu keinem.
- Die Umrisse sind in Aladin aus DSS2-Bildern von Hand gezeichnet und vereinfacht (`metodology.txt`). Sie sind eine Orientierung für die Komposition, keine Messung.
- Die Namen der Datei werden über denselben Suchschlüssel wie im Katalog zugeordnet (`NGC1976`, `M045` → Messier 45).

## Geprüft
- `crates/sky/src/outlines.rs`: 4 Tests (Lesen und Schliessen eines Beispiels, 7 Fehlerfälle, die eingebettete Datei vollständig gelesen: 513 = übernommen + ausgelassen, 193 Objekte, Zuordnung im Katalog inklusive M 45, 182 Objekte mit Umriss).
- `crates/viewfinder/tests/deep_sky_in_viewfinder.rs`: Orionnebel ausgerichtet bei 100 mm: mindestens 3 Umrisse, alle geschlossen und im Bild, die Bildmitte liegt in einem Umriss, die Fläche des grössten verhält sich zur Katalog-Ellipse wie (224′ × 173′) / (90′ × 60′) = 7,2 (gemessen 7,26; die 224′ × 173′ habe ich aus der Datei gerechnet), der kleinste Umriss ist unter 5 % des grössten; M 31 behält die Ellipse mit 48 Punkten.
- `apps/desktop/src/Viewfinder.test.tsx`: Markup mit drei Stufen, Rückfall auf die Ellipse bei leeren, zu kleinen oder fehlenden Umrissen (altes Format).

## Nicht geprüft
- Das Aussehen im laufenden Fenster (Lesbarkeit der drei Stufen auf Gelände und Luftbild).
- Die Lage der Umrisse gegen ein Himmelsbild: Die Genauigkeit der gezeichneten Konturen selbst ist die der Quelle.

## Rechenzeit (gemessen 22.12.2026)
Gemessen mit `cargo test -p pp-viewfinder --test contours_timing -- --ignored --nocapture` (Messung, kein Prüffall): `compose_sky` mit Grenzhelligkeit 16 mag, bester von 15 Läufen, mit den echten Umrissen gegen denselben Katalog ohne sie (`without_outlines`). Entwicklungsbau wie die App, Rechner des Auftraggebers:

| Fall | Objekte im Bild (mit Umriss) | ohne | mit | Differenz |
|---|---|---|---|---|
| Orion, 24 mm | 1090 (29) | 45,9 ms | 46,4 ms | 0,6 ms |
| Orion, 100 mm | 151 (2) | 25,2 ms | 26,2 ms | 1,0 ms |
| Nordamerikanebel, 24 mm | 849 (15) | 40,8 ms | 45,0 ms | 4,2 ms |
| Nordamerikanebel, 14 mm | 1500 (16) | 53,1 ms | 58,8 ms | 5,7 ms |

Die Umrisse kosten also höchstens rund 6 ms je Szene (gut 10 %); im Optimierungsbau (`--release`) liegt die Differenz im Rauschen der Messung (−4 bis +1 ms). Der Sucher bleibt damit bei den bekannten 0,3 s für eine Szene; die Zeit geht in Sterne und Katalogobjekte, nicht in die Umrisse. Die Messung gilt für diese vier Fälle und diesen Rechner; weitere Himmelsgegenden und die Übertragung der Umrisse an die Oberfläche (JSON) sind nicht gemessen.

## Lizenz
CC BY-SA 4.0 wie der Katalogauszug; die Datei kann keinen Kopf tragen (das Format kennt keine Kommentare), Quelle und Lizenz stehen in `THIRD_PARTY_NOTICES.md` und im Register.
