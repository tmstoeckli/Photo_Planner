# P7 Etappe D4 – Schutzgebiete als Kartenebene (GEO-001)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden**, [ADR-0047](adr/0047-schutzgebiete-bafu.md) freigegeben (2026-12-21).

## Bedienung

Karte → «Ebenen und Legende» → «Schutzgebiete Schweiz (BAFU, online)», beim ersten Mal «Schutzgebiete aktivieren». Die Legende zeigt die Farben
von Wildruhezonen, Jagdbanngebieten, Wasser- und Zugvogelreservaten, Nationalpark und Moorlandschaften.

Die Ebene zeigt, wo Regeln gelten **können**, nicht welche, und sie ist nicht vollständig (z. B. ohne kantonale Naturschutzgebiete).

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| Kachelangebot (Capabilities) | alle fünf Ebenen in Web Mercator als PNG |
| `onlineLayers.test.ts`, `security_surface.rs` | nur `wmts.geo.admin.ch`; keine neue Adresse in CSP |
| App (Testvariante) | vor der Zustimmung 0 Anfragen, danach alle fünf Ebenen geladen, Gebiete im Berner Oberland sichtbar, keine CSP-Verletzung |

Nicht geprüft: Farben von Nationalpark und Vogelreservaten in der App (nur aus Kacheln bestimmt), Bedeutung von Rot und Gelb bei den
Wildruhezonen, datensatzeigene Bedingungen auf geocat.ch, gelöstes Kartenfenster, Verhalten ohne Netz.

## Handtest (durch den Auftraggeber)

1. «Beispiel laden», zwei- bis dreimal herauszoomen. Schutzgebiete anhaken: Hinweis, noch keine Flächen.
2. «Schutzgebiete aktivieren»: farbige Flächen rund um Grindelwald, unten rechts «© BAFU, Kantone».
3. Zum Nationalpark (Zernez) verschieben: grüne Fläche.
4. Zusammen mit dem Luftbild einschalten; im eigenen Kartenfenster ein- und ausschalten.
