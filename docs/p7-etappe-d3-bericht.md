# P7 Etappe D3 – Nachtlichter als Kartenebene (GEO-001)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden**, [ADR-0046](adr/0046-nachtlichter-nasa-gibs.md) freigegeben (2026-12-21).

Nach Entscheid des Auftraggebers die Nachtlichter der NASA («Black Marble» 2016). Sie zeigen Lichtquellen am Boden, **nicht** die
Himmelshelligkeit; eine Ebene aus dem Falchi-Atlas bleibt offen (Datei nur auf Anfrage bei der GFZ).

## Bedienung

Karte → «Ebenen und Legende» → «Nachtlichter 2016 (NASA, online)», beim ersten Mal «Nachtlichter aktivieren». Luftbild und Nachtlichter lassen
sich einzeln oder zusammen einschalten.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `onlineLayers.test.ts`, `security_surface.rs` | je Ebene nur der genannte Anbieter; Zustimmung je Ebene; CSP entsprechend |
| App (Testvariante) | vor der Zustimmung 0 Anfragen an die NASA, danach Ebene sichtbar, keine CSP-Verletzung |
| App, Neustart | Ebene bleibt eingeschaltet |
| App, beide Ebenen | zusammen und einzeln ein/aus, Quellenangaben passen, keine Skriptfehler |

Nicht geprüft: gelöstes Kartenfenster, Offline-Modus in der App, Verhalten ohne Netz.

## Handtest (durch den Auftraggeber)

1. Online-Karte, «Ebenen und Legende» → Nachtlichter anhaken: Hinweis zu NASA GIBS, noch keine Ebene.
2. «Nachtlichter aktivieren»: Die Karte wird dunkel mit Lichtern, Ortsnamen bleiben lesbar, unten rechts «NASA GIBS / ESDIS».
3. Nah heranzoomen: Die Lichter werden grob (500 m), Standorte und Linien bleiben sichtbar.
4. Luftbild dazu ein- und wieder ausschalten; im eigenen Kartenfenster ebenso.
