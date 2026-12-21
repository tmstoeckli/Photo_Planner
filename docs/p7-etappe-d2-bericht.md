# P7 Etappe D2 – Luftbild Schweiz (SWISSIMAGE, GEO-001)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden**, [ADR-0045](adr/0045-luftbild-swissimage-online.md) freigegeben (2026-12-21).

Umfang nach Entscheid des Auftraggebers: nur das Luftbild online. swisstopo-Höhenmodell und -Gebäude sind nicht Teil dieser Etappe.

## Bedienung

Karte → «Ebenen und Legende» → «Luftbild Schweiz (swisstopo, online)». Beim ersten Mal nennt die Karte den Anbieter; erst «Luftbild aktivieren»
lädt Kacheln. Die Wahl bleibt nach einem Neustart erhalten. Im Kartenmodus «Offline aus Paketen» wird die Ebene nicht angeboten.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `aerial.test.ts`, `security_surface.rs` | nur `wmts.geo.admin.ch` als neue Adresse; CSP entsprechend |
| App (Testvariante) | vor der Zustimmung 0 Anfragen an swisstopo, danach Kacheln sichtbar, keine CSP-Verletzung |
| App, Neustart | Ebene bleibt eingeschaltet |
| App, Ausschalten | Karte wie vorher; abgewählte «Strassen und Wege» bleiben abgewählt; «© swisstopo» verschwindet |

Nicht geprüft: gelöstes Kartenfenster, Offline-Modus in der App, Verhalten ohne Netz.

## Handtest (durch den Auftraggeber)

1. «Beispiel laden», Online-Karte aktiv. «Ebenen und Legende» → Luftbild anhaken: Der Hinweis zu swisstopo erscheint, noch kein Luftbild.
2. «Luftbild aktivieren»: Luftbild erscheint, Namen und Punkte bleiben lesbar, unten rechts «© swisstopo».
3. Programm neu starten: Luftbild ist noch eingeschaltet. Ausschalten: normale Karte.
4. «↗ Eigenes Fenster» der Karte: Luftbild dort ein- und ausschalten.
