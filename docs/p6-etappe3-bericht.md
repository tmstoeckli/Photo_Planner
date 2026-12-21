# P6 Etappe 3 – Kamerabild mit Überlagerung (VIS-006, ADR-0043)

Stand: 2026-12-21. Umgesetzt und im Emulator geprüft, **Handtest vom Auftraggeber bestanden** (2026-12-21, Fairphone 4, Android 15, angezeigter Bildwinkel 47° × 60°; Abweichung der Marken nicht festgehalten).

## Was jetzt da ist

| Teil | Inhalt |
|---|---|
| Kern `sky_now` (Schnittstelle Version 2) | zusätzlich Merkur bis Neptun und das Milchstrassenband (Mittellinie, ±10°, galaktisches Zentrum) |
| Kern `camera_pose` | mit Kameradaten (`view`) die Bildkoordinaten aller Ziele und Linien sowie der Bildwinkel; Sensor auf 4:3 beschnitten; was hinter der Kamera liegt, wird nicht abgebildet |
| App | Live-Bild der Rückkamera (3:4, Hochformat) mit Horizont (Höhe 0°), Himmelsrichtungen, Sonne, Mond, Planeten, galaktischem Zentrum und Milchstrasse; unter dem Horizont blass; darunter die Messwerte |
| Fallback | ohne Kameraberechtigung: Überlagerung auf dunklem Grund mit Hinweis; ohne Kameradaten: keine Überlagerung, mit Hinweis |
| Berechtigungen | neu Kamera (nur Vorschau, nichts wird aufgenommen oder gespeichert). Weiterhin **kein** `INTERNET` |

**Keine neue Bibliothek.** CameraX 1.7.0 war freigegeben, zieht aber rund 60 Pakete nach (u. a. Guava, Dagger, Media3, Kotlin-Coroutines) samt der Berechtigung «Netzwerkstatus». Entscheid des Auftraggebers (2026-12-21): das Kamerabild mit der eingebauten **Camera2**-Schnittstelle. CameraX wurde nicht übernommen.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-mobile` | Bildkoordinaten gleich der Abbildung des Desktops (auf 10⁻⁹, mit Kippung und Missweisung), nichts hinter der Kamera, Beschnitt auf 4:3, ungültige Kameradaten, Planeten und Milchstrasse in der Antwort |
| Emulator `Medium_Phone`, simulierte Kamera und Sensorwerte | Kamerabild und Überlagerung deckungsgleich; Sonne 1° links und 3° tiefer erscheint an der daraus gerechneten Bildstelle; 30° gekippt: Horizont um 30° schräg; im Hintergrund keine Berechnung, Kamera nach Rückkehr wieder da; Kamera verweigert: Überlagerung mit Hinweis; kein Absturz |

**Von der Umsetzung nicht geprüft:** echtes Telefon. Ob die Überlagerung dort auf dem Bild sitzt, hängt von den Kameraangaben des Herstellers, der Linsenverzeichnung (nicht korrigiert) und vor allem vom Kompass ab. Der Emulator prüft die Rechnung gegen die gemeldeten Kameradaten, nicht gegen sein simuliertes Bild.

**Grenzen:** Das Gelände fehlt (Etappe 4): Der Horizont ist die mathematische Waagrechte, Berge verdecken nichts. Keine Nachkalibrierung (Etappe 5).

## Handtest (durch den Auftraggeber, auf dem Telefon)

1. APK installieren (`apps/mobile/app/build/outputs/apk/debug/app-debug.apk`).
2. App öffnen, Kamera und Standort erlauben. Erwartet: Live-Bild in voller Breite, darunter die Messwerte.
3. **Bild:** nicht verzerrt, nicht gedreht, Bewegungen folgen flüssig.
4. **Horizont:** Auf eine flache Fernsicht (See) zielen: Die weisse Linie liegt nahe am sichtbaren Horizont. Telefon kippen: Die Linie bleibt waagrecht zur Welt.
5. **Feste Lage im Bild:** Langsam schwenken: Die Marken wandern gleich schnell wie das Bild (bewegen sie sich deutlich schneller oder langsamer, stimmt der Bildwinkel nicht; bitte den angezeigten «Bildwinkel» nennen).
6. **Sonne oder Mond** (wenn am Himmel; nicht mit dem Auge in die Sonne sehen, die Kamera nur kurz darauf richten): Abstand zwischen Marke und Gestirn schätzen, waagrecht und senkrecht getrennt.
7. App in den Hintergrund und zurück: Das Bild läuft wieder.

Bitte Modell, Android-Version, «Bildwinkel» und die Abweichungen nennen.
