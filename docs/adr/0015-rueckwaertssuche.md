# ADR-0015: Rückwärtssuche – grob-zu-fein mit interpolierter Bahn, transparentem Score und Ausweis aller Verwerfungen

- Status: **Akzeptiert** (P2 Etappe 3; Umfang und Freigabe durch den Auftraggeber 2026-12-15)
- Bezug: SRCH-001, SRCH-002, SRCH-003, UC-01, T-08; Entwicklungskonzept §9

## Kontext
UC-01 verlangt die Umkehrung des Suchers: gegeben ein Ziel (Gipfel) und ein Bildwunsch (Mond sitzt auf dem
Gipfel), gesucht sind **Termine** an einem Standort oder **Standorte** in einem Gebiet. Eine exakte Ephemeride
kostet ≈ 0,4 ms; ein Jahr in Minutenschritten an tausenden Standorten wäre zu teuer. Treffer dürfen nicht
erfunden werden (SRCH-002, T-08), der Score muss nachvollziehbar sein (SRCH-003).

## Entscheidung
1. **Neuer Crate `pp-search`**, Vertrag `SearchQuery` v1 (Zod führend, Rust prüft dieselben Fixtures);
   `SearchJob.query` speichert die Anfrage im Projekt (additiv, alte Projekte bleiben gültig).
2. **Kompositionsziel in Scheibendurchmessern** relativ zum Ziel (rechts/oben) mit Toleranz; «sitzt auf dem
   Ziel» = 0,5 D oben. Abweichung = Abstand in der Bildebene (Azimut × cos Höhe).
3. **Himmelsbahn im Stundenraster** (exakt, parallel), dazwischen kubische Lagrange-Interpolation
   (Fehler < 30″, Test). Jeder Treffer wird mit der exakten Ephemeride am Standort nachgerechnet.
4. **Terminsuche:** Sichtlinie einmal prüfen; Stunden, in denen der Körper in die Nähe der Zielrichtung kommt;
   2-Minuten-Raster, lokale Minima, Goldener Schnitt, exakte Verfeinerung, Zeitfenster per Bisektion.
5. **Standortsuche:** für jede Minute die nötige Richtung Standort → Ziel (Körperrichtung minus Versatz,
   am Ziel gerechnet); Strahl rückwärts vom Ziel im Suchgebiet (ohne Ausschlusszonen) im DEM-Raster; wo der
   Höhenwinkel zum Ziel den nötigen Wert kreuzt, entsteht ein Kandidat. Ausdünnen (150 m je Ereignis),
   billige Bedingungen (Beleuchtung, Sonnenhöhe) vorziehen, höchstens 3000 genaue Prüfungen (gleichmässig,
   mit Warnung), räumlich verschiedene Treffer (≥ 300 m) je Ereignis, Schlussprüfung exakt.
6. **Bedingungen** (Entscheid «Lage + Pflichtbedingungen»): Lage zum Ziel; Sichtlinie (immer, optional im ganzen
   Refraktionsband); Körper nicht hinter der Geländekante; optional Mondbeleuchtung, Sonnenhöhe,
   Distanz, «passt ins Bildfeld». Keine Hangneigung.
7. **Score** = Σ wirksames Gewicht × Einzel-Score (Komposition, Sicht, Astronomie); Gewichte werden über die
   verfügbaren Kriterien auf 1 normiert. **Erreichbarkeit und Wetter** sind ausgewiesen, aber ohne Daten und
   ohne Wirkung (Entscheid «ohne Wetter»). Gleichstand: Zeit, dann Koordinaten – deterministisch.
8. **Verwerfungen** werden je Grund gezählt, mit dem knappsten Wert; bei null Treffern erklärt der Bericht,
   wie nah der Körper kam oder welche Bedingung scheiterte.
9. Abbruch über Fortschritts-Rückruf (`E_CANCELLED`); höchstens eine Suche gleichzeitig (`E_SEARCH_BUSY`).

## Folgen
- Ein Jahr Terminsuche ≈ 1 s, ein Jahr Standortsuche über ≈ 25 km² ≈ 1,5 s (Debug-Build, 16 Kerne).
- Interpolation und Vorauswahl können Grenzfälle am Toleranzrand übersehen (Grösse ≪ Toleranz); jeder
  ausgewiesene Treffer ist exakt nachgerechnet.
- Die Bewertung der Sicht ist grob (frei im Band / nur im Modell, Freiheit in m); Erreichbarkeit braucht ein
  Wegnetz (Offline-Pakete), Wetter einen Anbieterentscheid.
