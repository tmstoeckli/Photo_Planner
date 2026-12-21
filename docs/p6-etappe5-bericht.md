# P6 Etappe 5 – Nachkalibrierung, Vertrauensindikator, Geräte-Fallback (VIS-006, ADR-0043)

Stand: 2026-12-21. Umgesetzt und im Emulator geprüft, **Handtest vom Auftraggeber bestanden** (2026-12-21); nach seiner Angabe läuft die App auch auf einem Samsung A9+ mit Android 16.

## Was jetzt da ist

| Teil | Inhalt |
|---|---|
| Nachkalibrierung | «Ausrichten»: Marken oder Bergkamm mit dem Finger auf das Bild schieben (Landmarke: Gipfel, Kirchturm am Horizont, Sonne, Mond). «Fein» verschiebt mit einem Fünftel, «Zurücksetzen» hebt alles auf. Der Kern rechnet daraus die Korrektur (seitlich und Höhe); die Kippung liefert der Schwerkraftsensor. |
| Vertrauensindikator | Feld oben im Bild: **gut / mittel / schlecht** mit dem wichtigsten Grund, alle Gründe unten. «Gut» gibt es erst nach der Nachkalibrierung. |
| Fallback | ohne Lagesensor: Ausrichten nur durch Schieben; ohne Standort: Ersatzstandort Bern (Stufe schlecht); ohne Kamera: Überlagerung auf dunklem Grund; ohne Geländedaten: mathematischer Horizont |

**Stufen.** Schlecht: kein Standort, Kamera fast senkrecht, Magnetfeld weicht mehr als 25 % vom erwarteten ab, Kompass nicht kalibriert, Sensor meldet über 15° Unsicherheit, kein Lagesensor ohne Ausrichtung. Mittel: nur Kompass, Standort ungenauer als 100 m, Nachkalibrierung älter als 15 Minuten oder mehr als 200 m entfernt, Magnetfeld gestört trotz Nachkalibrierung, von Hand ausgerichtet ohne Lagesensor. Die Schwellen sind gesetzt, nicht am Gerät gemessen.

Die Nachkalibrierung gilt, bis die App beendet wird; sie wird nicht gespeichert, weil der Kompassfehler von Ort und Umgebung abhängt. Keine neue Bibliothek.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-mobile` | Nach dem Schieben liegt das Ziel auf 10⁻⁶ unter dem Finger (auch gekippt und geneigt), Korrektur verschiebt die Richtung, Grenze am Zenit, ungültige Werte; alle Stufen des Vertrauensindikators |
| Emulator | Fingerstrich um 300 × 300 Pixel verschiebt die Marke genau um diesen Betrag; «Fein» ein Fünftel; «Zurücksetzen»; Stufe wechselt von mittel auf gut und zurück |
| Emulator ohne Lagesensor (vorübergehend im Bau abgeschaltet) | Stufe schlecht, nach dem Schieben mittel, Richtung folgt dem Finger |

**Von der Umsetzung nicht geprüft:** echtes Telefon; die Erkennung eines gestörten Magnetfelds im Emulator.

## Handtest (durch den Auftraggeber, auf dem Telefon)

1. APK installieren (`apps/mobile/app/build/outputs/apk/debug/app-debug.apk`). Erwartet nach dem Start im Freien: «Ausrichtung: mittel – Nur Kompass».
2. Gelände laden, eine markante Bergspitze ins Bild nehmen, «Ausrichten», grüne Linie auf den Kamm schieben, «Fein» zum Nachstellen. Erwartet: «Ausrichtung: gut».
3. Um sich drehen und zurück: Die Linie bleibt auf den Bergen. Abweichung nach einer vollen Drehung schätzen.
4. Telefon nahe an ein Auto oder eine grosse Metallfläche halten: Warnung «Magnetfeld gestört».
5. Kamera senkrecht nach unten: «schlecht».
6. «Zurücksetzen»: zurück auf «mittel».
