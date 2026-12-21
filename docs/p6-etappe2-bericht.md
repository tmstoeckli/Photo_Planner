# P6 Etappe 2 – Standort, Lagesensor und Blickrichtung (VIS-006, ADR-0043)

Stand: 2026-12-21. Umgesetzt und im Emulator geprüft, **Handtest vom Auftraggeber bestanden** (2026-12-21).

## Was jetzt da ist

| Teil | Inhalt |
|---|---|
| `pp-mobile`, Modul `pose` | `camera_pose(JSON) -> JSON`: aus der Rotationsmatrix des Telefons und der Missweisung die Blickrichtung der Rückkamera (Azimut geografisch, Höhe, Kippung mit demselben Vorzeichen wie am Desktop) und die Lage von Zielen dazu (Seiten- und Höhenunterschied, Winkelabstand). Matrizen, die keine Drehung sind, werden abgewiesen; ab 85° Neigung meldet der Kern «fast senkrecht». |
| `pp-mobile-jni` | Zweite native Methode `CoreBridge.cameraPose`; `security_surface` lässt genau zwei zu. |
| App | Standort (GPS und Netz, über die Android-Bordmittel), Rotationsvektor-Sensor, Missweisung aus `GeomagneticField`; Anzeige von Standort mit Genauigkeit, Sonne und Mond, Blickrichtung, Richtungsgenauigkeit laut Sensor, Kalibrierzustand des Kompasses und der Lage von Sonne und Mond zur Kamera. |
| Fallback | Ohne Berechtigung oder Standort rechnet die App mit Bern und schreibt das hin; ohne Lagesensor meldet sie, dass keine Blickrichtung möglich ist. |
| Berechtigungen | Nur Standort (genau oder ungefähr). **Kein** `INTERNET`, keine Kamera. Der Standort bleibt auf dem Gerät. |

Keine neuen Bibliotheken.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-mobile` | Blickrichtung und Kippung aus 150 bekannten Lagen zurückgerechnet (auf 10⁻⁹°), Hochformat nach Norden und flach liegend, Vorzeichen der Lageunterschiede, Vorzeichen der Kippung gegen die Abbildung des Desktops, ungültige Anfragen |
| Emulator `Medium_Phone`, simulierte Sensorwerte, Standort 46,6122 N / 7,9416 O | nach Osten: Azimut 93,75° (erwartet 93,7°); Norden und 30° nach oben: Höhe 30,09°, Azimut 3,1° (erwartet 3,7°); Querformat: Kippung −90,1°, Azimut 3,1°; Hochformat nach Norden: Azimut 3,5°, Höhe 0,0°, Kippung 0,0° |
| Berechtigungsfrage | erscheint beim ersten Start; vorher zeigt die App den Ersatzstandort Bern, danach den GPS-Standort |
| App im Hintergrund | keine Messungen und keine Berechnung mehr |

**Beobachtung:** Nach einer sprunghaften Änderung der simulierten Werte braucht der Lagesensor von Android **bis gegen 30 Sekunden**, bis der Azimut steht (Höhe und Kippung stimmen sofort). Beim Schwenken eines echten Telefons hilft der Kreiselsensor; wie schnell und wie genau es dort ist, zeigt erst der Handtest. Die verbleibende Abweichung von rund 0,5° in zwei Lagen kommt aus der Sensorfusion, nicht aus der Rechnung.

**Von der Umsetzung nicht geprüft** (der Handtest des Auftraggebers lief auf einem Telefon; Modell, Android-Version und Kompassabweichung sind nicht festgehalten): echtes Telefon, Genauigkeit des Kompasses, Verhalten ohne Lagesensor, nur «ungefährer» Standort.

## Handtest (durch den Auftraggeber, auf dem Telefon)

1. APK installieren (Datei `apps/mobile/app/build/outputs/apk/debug/app-debug.apk`, wie bei Etappe 1).
2. App öffnen, Standort «Bei Nutzung der App» mit «Genau» erlauben. Erwartet: eigener Standort mit Genauigkeit statt «Bern (fester Ersatzstandort)».
3. Telefon im Freien aufrecht halten, weg von Metall. In Achten bewegen, bis «Kompass-Kalibrierung: gut» steht.
4. **Kompassrichtung:** Die Rückkamera auf ein bekanntes Ziel richten (Gipfel, Kirchturm) und den angezeigten Azimut mit der Richtung dorthin am Desktop vergleichen. Die Abweichung notieren; einige Grad sind bei Telefonkompassen zu erwarten, deshalb kommt die Nachkalibrierung in Etappe 5.
5. **Höhe und Kippung:** Kamera waagrecht: Höhe nahe 0°. Senkrecht nach unten: «Fast senkrecht». Telefon nach rechts kippen: Kippung wird positiv.
6. **Sonne (nur mit der Rückseite zielen, nicht durch eine Kamera oder mit blossem Auge hineinsehen):** Mit dem Schatten ausrichten. Der Wert «Sonne: …° neben der Blickrichtung» soll klein werden, die Angaben «rechts/links» und «höher/tiefer» sollen in die richtige Richtung zeigen.

Bitte Modell und Android-Version des Telefons und die gemessene Abweichung aus Schritt 4 nennen.
