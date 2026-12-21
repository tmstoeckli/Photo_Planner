# P7 – Übersicht: Bedienung und Planung, Daten und Karten

Stand: 2026-12-21, Etappen C1 und C2 abgenommen, C3 abgenommen, C4 abgenommen: Block C ist abgeschlossen. Auftrag des Auftraggebers: die Blöcke «C. Bedienung und Planung» und «D. Daten und Karten» aus dem [Backlog](backlog.md) sind die nächsten Schritte; **erst C, dann D**, erste Etappe **Orte merken**. Die Bezeichnung «P7» ist eine Arbeitsbezeichnung; das Pflichtenheft kennt diese Phase nicht.

## Teil C – Bedienung und Planung (keine Downloads, keine neuen Anbieter vorgesehen)

| Etappe | Inhalt | Anforderung |
|---|---|---|
| C1 | **Orte merken:** Favoriten und Notizen für Orte, Suchhistorie (lokal, löschbar). **Abgenommen (2026-12-21)** | GEO-002 |
| C2 | Linien und Flächen auf der Karte zeichnen und messen, als eigene Ebene gespeichert. **Abgenommen (2026-12-21)** ([Bericht](p7-etappe-c2-bericht.md)) | GEO-002, GEO-001 (eigene Annotationen) |
| C3 | «Objekt folgen» im Sucher. **Abgenommen (2026-12-21)** ([Bericht](p7-etappe-c3-bericht.md)) | AST-005 |
| C4 | Profil-Sync: Ausrüstung, Vorlagen, Korrekturprofile, Orte, Linien und Flächen zwischen Geräten. **Abgenommen (2026-12-21)** ([Bericht](p7-etappe-c4-bericht.md)) | PRJ-003 |

## Teil D – Daten und Karten (vor jeder Etappe Freigabe mit Quelle, Lizenz und Grösse)

| Etappe | Inhalt | Stand der Quelle |
|---|---|---|
| D1 | Geoidgitter EGM2008; die Warnung `HEIGHT_NOT_TRANSFORMED` entfällt, wo das Gitter gilt. **Abgenommen (2026-12-21)** ([Bericht](p7-etappe-d1-bericht.md)) | Download freigegeben 2026-12-21 |
| D2 | swisstopo: Höhenmodell, Landeskarte, Luftbild (SWISSIMAGE), Gebäude. **Luftbild online abgenommen (2026-12-21)** ([Bericht](p7-etappe-d2-bericht.md)); übrige Teile offen | Luftbild-Zugriff freigegeben 2026-12-21; Downloads nicht freigegeben |
| D3 | Lichtverschmutzung als Kartenebene. **NASA-Nachtlichter online abgenommen (2026-12-21)** ([Bericht](p7-etappe-d3-bericht.md)); Ebene aus dem Falchi-Atlas offen | NASA-Zugriff freigegeben 2026-12-21; Falchi nur auf Anfrage bei der GFZ (durch den Auftraggeber) |
| D4 | Schutzgebiete als Kartenebene. **Schweiz (BAFU) online abgenommen (2026-12-21)** ([Bericht](p7-etappe-d4-bericht.md)) | Gewählt 2026-12-21 |
| D5 | Gaia-Auszug (Sterne schwächer als Hipparcos). **Zurückgestellt** (Entscheid 2026-12-21: Nutzen fast nur bei langen Brennweiten) | Kein Download |

Luftbild ausserhalb der Schweiz braucht einen weiteren Anbieter und ist nicht eingeplant. Die Reihenfolge in D ist ein Vorschlag und wird zu Beginn von D bestätigt.

## Ablauf je Etappe

Wie bisher: Umsetzung, `npm run verify`, Bericht mit Handtest, Handtest durch den Auftraggeber, Commit und Push auf Anweisung.
