# P6 – Abschlussbericht: Mobile AR (VIS-006, Android)

Stand: 2026-12-21. Etappen 1 bis 5 abgenommen. **P6 vom Auftraggeber abgenommen (2026-12-21)**, mit dem unten genannten Restumfang.

## Anforderung und Umsetzung

| Pflichtenheft VIS-006 | Umsetzung | Nachweis |
|---|---|---|
| Kamera-Livebild | Camera2, 3:4 Hochformat | [Etappe 3](p6-etappe3-bericht.md) |
| Himmelsoverlay | Sonne, Mond, Planeten, Milchstrasse, galaktisches Zentrum; Rechnung im Rust-Kern | [Etappe 3](p6-etappe3-bericht.md) |
| Geländeoverlay | Horizont aus Copernicus-Kacheln, Verdeckung | [Etappe 4](p6-etappe4-bericht.md) |
| GPS/IMU/Kompass | Standort, Rotationsvektor, Missweisung | [Etappe 2](p6-etappe2-bericht.md) |
| Manuelle Nachkalibrierung | Schieben auf Landmarken, Feinmodus | [Etappe 5](p6-etappe5-bericht.md) |
| Qualitätsindikator | gut / mittel / schlecht mit Gründen | [Etappe 5](p6-etappe5-bericht.md) |
| Geräte-Fallback | ohne Lagesensor, Standort, Kamera oder Geländedaten | [Etappe 5](p6-etappe5-bericht.md) |

Konzept-ADR-07 ist als [ADR-0043](adr/0043-mobile-ar-android.md) entschieden.

## Restumfang und Grenzen

- **iOS** fehlt (zurückgestellt, bis ein Mac zur Verfügung steht).
- Es gibt nur eine **Debug-APK**; Signatur und Verteilung sind nicht eingerichtet.
- Die Android-Oberfläche hat **keine automatischen Tests**; geprüft sind der Rechenkern (Tests) und die App von Hand im Emulator, auf einem Fairphone 4 (Android 15) und nach Angabe des Auftraggebers auf einem Samsung A9+ (Android 16).
- **Genauigkeit am Gerät ist nicht vermessen:** weder Kompassabweichung noch Lage der Marken nach der Nachkalibrierung. Die Linsenverzeichnung wird nicht korrigiert.
- **Querformat ist nicht unterstützt.** Die App verlangt Hochformat; ab Android 16 darf das System diese Vorgabe auf grossen Bildschirmen (Tablets) übergehen. Wie sich die Überlagerung dann verhält, ist nicht geprüft.
- Nur das Gelände verdeckt, keine Gebäude und Bäume. Keine Verwaltung der geladenen Kacheln.
- Die App kennt keine Projekte, Standorte oder Offline-Pakete des Desktops.
