# P6 Etappe 4 – Gelände und Verdeckung (VIS-006, ADR-0043)

Stand: 2026-12-21. Umgesetzt und im Emulator geprüft, **Handtest vom Auftraggeber bestanden** (2026-12-21; Sichtweiten, Rechenzeit und Abweichungen nicht festgehalten).

## Entscheid

Datenweg (Auftraggeber, 2026-12-21): **Die App lädt die Höhenkacheln selbst**, von derselben Quelle wie der Desktop (Copernicus DEM GLO-30, AWS Open Data). Damit erhält die App die Berechtigung `INTERNET`.

## Was jetzt da ist

| Teil | Inhalt |
|---|---|
| Kern `terrain` (neu, dritte native Methode) | nennt die Kacheln eines Umkreises samt Adresse; rechnet aus den vorhandenen Dateien den Geländehorizont (alle 0,5°, Erdkrümmung und Geländerefraktion wie am Desktop). Er liest nur den Ausschnitt um den Standort und nur lesend. |
| Kern `camera_pose` | zeichnet den Horizont als Linie «Gelände» und meldet je Ziel und Linienpunkt, ob er verdeckt ist |
| Kern `sky_now` (Schnittstelle Version 3) | zusätzlich die beobachtete Höhe mit Refraktion (Standardatmosphäre); damit wird gezeichnet und verdeckt |
| App | Knopf «Gelände laden …»: Sichtweite 20, 40 oder 60 km, dann Rückfrage mit Menge, Quelle und Namensnennung. Nach Abbruch wird an der Stelle weitergeladen (bis 8 Versuche), halbe Dateien bleiben nie liegen. Ab 200 m Ortswechsel wird neu gerechnet. Verdecktes ist blass. |

Die Höhe des Standorts ist die **Geländehöhe aus dem Höhenmodell plus 1,6 m**, nicht die GPS-Höhe (die bezieht sich auf das Ellipsoid und liegt in der Schweiz rund 50 m daneben).

**Netz:** nur auf Wunsch, nur HTTPS ohne Weiterleitung, nur die Adressen aus dem Kern, nur in `TerrainStore.kt` (geprüft in `security_surface`). Der Anbieter sieht IP-Adresse und Kachelnamen, nicht den genauen Standort.

**Keine neue Bibliothek in der App** (Laden mit den Android-Bordmitteln). Im Rechenkern für Android kommt `pp-geo` mit `tiff` dazu, die der Desktop bereits verwendet.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-mobile` | Kachelliste (Standortkachel zuerst), Horizont an einer künstlichen Hochfläche (Ost rund 7,4°, West knapp unter 0°), fehlende Daten und ungültige Anfragen, Verdeckung von Zielen und Linienpunkten |
| `security_surface` | 10 Prüfungen, neu: Netzzugriff der Android-App nur an einer Stelle |
| Emulator, vorhandene Kacheln N46E007/E008 (vom Rechner kopiert) | Horizont bis 20 km bei 46,65 N / 7,85 O (Boden 996 m); Sonne danach «verdeckt»; nach Neustart von selbst wieder da |
| Emulator, Laden (Freigabe: eine Kachel, N46E006, 38,5 MB) | der erste Versuch brach mit einem TLS-Fehler ab (noch ohne Wiederaufnahme); mit Wiederaufnahme: eine Unterbrechung, danach vollständig; Horizont gerechnet (Boden 368 m) |
| Rechenzeit je Bild im Emulator, mit Gelände | 5 bis 34 ms, rund 18 Bilder pro Sekunde (Takt des Sensors) |

**Von der Umsetzung nicht geprüft:** echtes Telefon (Rechenzeit, Speicher), 40 und 60 km, Laden über Mobilfunk, Verlassen der App während des Ladens.

**Grenzen:** Nur das Gelände verdeckt, keine Gebäude und Bäume. Keine Kachel-Verwaltung (Löschen nur über «App-Daten löschen»). Wer auf einem Turm oder einer Brücke steht, bekommt den Horizont vom Boden.

## Handtest (durch den Auftraggeber, auf dem Telefon)

1. APK installieren (`apps/mobile/app/build/outputs/apk/debug/app-debug.apk`), App mit WLAN öffnen.
2. «Gelände laden …» → 20 km. Erwartet: Rückfrage mit Anzahl Kacheln und MB; nach «Laden» Fortschritt, dann «Gelände bis 20 km, Boden … m». Die Bodenhöhe mit der Karte vergleichen (etwa ±10 m).
3. Im Freien: Die grüne Linie soll den sichtbaren Bergkämmen folgen. Abweichung nach links/rechts (Kompass) und oben/unten getrennt schätzen.
4. 40 oder 60 km wählen: Ferne Berge kommen dazu; Rechenzeit und Flüssigkeit beurteilen.
5. Sonne oder Mond hinter einem Berg: blass und «verdeckt».
6. Flugmodus, App neu starten: Das Gelände ist ohne Netz wieder da.
