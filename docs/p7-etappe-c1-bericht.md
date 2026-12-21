# P7 Etappe C1 – Orte merken (GEO-002)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden** (2026-12-21).

## Was jetzt da ist

Alles im Bereich «Standorte und Ziele», unter der Ortssuche:

- **Gemerkte Orte:** «☆ Merken» bei einem Suchtreffer oder einer Koordinate, «☆» bei einem Standort oder Ziel. Je Ort Name und Notiz (bis 2000 Zeichen), «Zeigen», «+ Standort», «+ Ziel», «Bearbeiten», «Löschen» (mit Rückfrage). Ab sechs Orten mit Filter über Name und Notiz. Derselbe Punkt wird nicht zweimal gemerkt.
- **Zuletzt verwendet:** die letzten 20 Orte, die über die Suche oder die Listen gezeigt oder übernommen wurden, mit «Verlauf löschen». Suchtexte selbst werden nicht gespeichert.

Gespeichert wird nur in der lokalen Datenbank (Version 7, zwei neue Tabellen). Gemerkte Orte sind in den Sicherungen enthalten; beim Wiederherstellen werden fehlende ergänzt, vorhandene nicht überschrieben. Der Ordner-Sync überträgt sie **nicht**. Keine neue Bibliothek, kein Netzzugriff.

**Hinweis:** Beim ersten Start wird die Datenbank auf Version 7 umgestellt. Eine ältere Programmversion öffnet sie danach nicht mehr.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-storage` | Speichern, Ändern, Sortieren, Löschen; ungültige Angaben; Verlauf ohne Doppel und auf 20 begrenzt; Wiederherstellen aus Sicherung |
| Vitest `places.test.ts` | Übernahme eines Punkts, «derselbe Ort», Filter |
| App (Testvariante mit eigenem Datenordner) | Merken, Bearbeiten, Neustart, Stern bei einem Standort, Verlauf löschen, Löschen mit Rückfrage |

Die Ortsnamen-Suche mit Kartenpaketen war in der Testvariante nicht geladen; geprüft wurde mit einer Koordinate.

## Handtest (durch den Auftraggeber)

1. App starten, im Suchfeld «Eiger» eingeben (geladenes Kartenpaket) und beim Treffer «☆ Merken». Erwartet: «★ gemerkt», unter «Gemerkte Orte» ein Eintrag.
2. «Bearbeiten», Notiz eintragen, «Speichern». App schliessen und neu öffnen: Eintrag und Notiz sind da.
3. «+ Standort» beim gemerkten Ort: Standort erscheint in der Liste und auf der Karte; «Zuletzt verwendet» nennt ihn.
4. Bei einem Standort oder Ziel «☆» klicken. Erwartet: Meldung «Ort gemerkt» bzw. «Ort ist schon gemerkt».
5. «Verlauf löschen»: Liste leer, gemerkte Orte bleiben.
6. «Löschen» bei einem Ort: Rückfrage, danach ist er weg.
