# P7 Etappe C2 – Linien und Flächen (GEO-002, GEO-001 eigene Annotationen)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden** (2026-12-21).

## Was jetzt da ist

Neuer Abschnitt «Linien und Flächen» unter «Standorte und Ziele»:

- **Zeichnen:** «Linie zeichnen» oder «Fläche zeichnen», Punkte in der Karte anklicken (auch im gelösten Kartenfenster), «Punkt zurück», Name, «Speichern» oder «Abbrechen». Während des Zeichnens setzt ein Klick keine Standorte oder Ziele.
- **Messen:** Linie mit Länge, Fläche mit Inhalt und Umfang, dazu Länge und Richtung (ab geografisch Nord) des letzten Abschnitts. Kreuzen sich die Seiten einer Fläche, wird kein Inhalt genannt.
- **Liste:** «Zeigen», «Bearbeiten» (Punkte anfügen oder zurücknehmen, Name ändern), «Löschen» mit Rückfrage.
- **Karte:** eigene Ebene «Linien und Flächen», in «Ebenen und Legende» abschaltbar.

Gerechnet wird im Rust-Kern: Längen als Geodäten auf WGS84, Flächen auf der flächentreuen Kugel (Vergleich mit dem Ellipsoidwert einer Gradzelle besser als 0,01 %). Gespeichert nur lokal (Datenbank Version 8), in den Sicherungen enthalten, nicht im Ordner-Sync. Keine neue Bibliothek.

## Grenzen

- Einzelne Punkte lassen sich nicht verschieben; korrigiert wird von hinten mit «Punkt zurück».
- Längen sind Strecken auf der Karte (Ellipsoid), ohne Höhenunterschiede: ein Zustieg am Berg ist in Wirklichkeit länger.
- Die Formen gelten programmweit, nicht je Projekt, und werden nicht exportiert.
- Höchstens 500 Punkte je Form.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-geo --test shapes` | Summe der Abschnitte, kleine Fläche gegen Seitenprodukt, Gradzelle, Umlaufrichtung, gekreuzte Seiten, ungültige Eingaben |
| `cargo test -p pp-storage` | Speichern, Ersetzen, Löschen, Mindest- und Höchstzahl |
| Vitest `shapes.test.ts` | Entwurf, Anzeige, Einheiten |
| App (Testvariante mit eigenem Datenordner) | Fläche zeichnen und speichern, Neustart, Löschen mit Rückfrage, keine Standorte beim Zeichnen |

Nicht in der App geprüft: Linie zeichnen, gelöstes Kartenfenster, Offline-Grundkarte.

## Handtest (durch den Auftraggeber)

1. «Linie zeichnen», zwei Punkte klicken: Länge erscheint; mit dem Massstab der Karte vergleichen. Speichern.
2. «Fläche zeichnen», vier Punkte: Fläche und Umfang. Einen Punkt so setzen, dass sich die Seiten kreuzen: Hinweis statt Fläche. «Punkt zurück», speichern.
3. App schliessen und öffnen: beide sind da und auf der Karte.
4. «Bearbeiten», Punkt anfügen, speichern. «Zeigen» springt hin.
5. Karte mit «Eigenes Fenster» lösen und dort weiterzeichnen.
6. Ebene «Linien und Flächen» aus- und einschalten; eine Form löschen.
