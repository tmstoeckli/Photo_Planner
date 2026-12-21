# P7 Etappe C3 – «Objekt folgen» im Sucher (AST-005)

Stand: 2026-12-21. Umgesetzt und geprüft, **Handtest vom Auftraggeber bestanden** (2026-12-21).

## Was jetzt da ist

Im Abschnitt «Sucher» (links), über «Schwenk Azimut», die Auswahl **Folgen**:

- **aus**, **Sonne**, **Mond**, das im Sternhimmel **gewählte Objekt** (Stern, Deep-Sky, Sternbild) und bei eingeblendeten Planeten die **Planeten**.
- Beim Ändern von Zeit oder Standort bleibt der Sucher auf den Körper gerichtet (scheinbare Lage, mit Refraktion).
- Unter dem Horizont wird weiter gefolgt, mit dem Hinweis «unter dem Horizont».
- Schwenken von Hand, «Sucher ausrichten», ein anderes Ziel oder ein anderes Projekt beenden das Folgen.

Die Lagen kommen aus der Szene des Rust-Kerns; die Oberfläche bildet nur den Schwenk daraus (`followPosition` in `sky.ts`).

## Grenzen

- Kometen, Satelliten und Meteorradianten lassen sich nicht verfolgen.
- Die Auswahl wird nicht mit dem Projekt gespeichert; der zuletzt gesetzte Schwenk schon.
- Die Auswahl steht im Hauptfenster, nicht im gelösten Sucherfenster (das Folgen wirkt dort).

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| Vitest `sky.test.ts` | Lage von Sonne, Planet, gewähltem Objekt; Schwenk daraus |
| App (Testvariante, Beispiel Grindelwald → Eiger, 2026-12-21) | Sonne 10:00: Blick 146.04° / 12.64°; 14:00: Blick 202.48° / 16.83° (gleich wie die Tabelle). Mond 14:00: 54.44° / −0.13°. Schwenk von Hand und Zielwechsel beenden das Folgen |

Nicht in der App geprüft: Planeten, gewähltes Objekt, gelöstes Sucherfenster.

## Handtest (durch den Auftraggeber)

1. «Beispiel laden» (oder eigener Standort mit Höhenkachel), Zeit 21.12.2026 10:00, «Folgen: Sonne»: «Blick» zeigt 146.04° / 12.64°.
2. Zeit auf 14:00: «Blick» 202.48° / 16.83°, die Sonne bleibt in der Bildmitte.
3. Zeitleiste ziehen: der Sucher läuft mit.
4. Im Sucher mit der Maus schwenken: «Folgen» steht wieder auf «aus».
5. Einen Planeten und einen Stern (über «Sternhimmel») wählen und verfolgen.
6. Sucher mit «Eigenes Fenster» lösen, Zeit ändern.

Die Werte in 1 und 2 gelten für das Beispiel Grindelwald → Eiger.
