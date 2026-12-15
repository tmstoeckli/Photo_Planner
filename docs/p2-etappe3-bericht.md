# P2 Etappe 3 – Bericht (Rückwärtssuche UC-01)

Auftrag: «Starte Etappe 3» (2026-12-15). Etappenplan: [p2-uebersicht.md](p2-uebersicht.md).
Entscheide des Auftraggebers vom 2026-12-15:

- Suchmodi: **Termin- und Standortsuche**;
- Bedingungen: **Lage zum Ziel + Pflichtbedingungen** (Sichtlinie immer; Mondphase, Sonnenhöhe, Distanz,
  Bildfeld optional; keine Hangneigung);
- Wetter: **ohne Wetter** (Kriterium ausgewiesen, wirkt nicht).

Es gab keine Downloads und keine neuen Anbieter.

**Stand: abgeschlossen.** Handtest vom Auftraggeber am 2026-12-15 bestanden, ADR-0015 freigegeben; Commit und Push freigegeben.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis |
|---|---|---|---|
| SRCH-001 | «UC-01 findet Kandidaten und begründet auch Fälle ohne Lösung» | Terminsuche (fester Standort) und Standortsuche (Suchpolygon, Ausschlusszonen); Kompositionsziel in Scheibendurchmessern mit Toleranz; Zeitfenster je Treffer; Begründung bei null Treffern (wie nah, welche Bedingung) | `copernicus_uc01`: Männlichen → Eiger findet die Nacht 23./24.06.2027 (P1-Planung); Standortsuche findet Vollmond-Standorte; `synthetic_search`: konstruierter Zeitpunkt/Standort wird gefunden und unabhängig nachgerechnet |
| SRCH-002 | «Nicht erfüllbare Bedingungen werden als solche ausgewiesen, nicht durch erfundene Treffer ersetzt» | Jeder Kandidat wird exakt nachgerechnet; verworfene Kandidaten je Grund gezählt mit knappstem Wert (Lage, Beleuchtung, Sonnenhöhe, Distanz, Sichtlinie, Band, Gelände vor dem Körper, Bildfeld, Höhendaten) | `unsatisfiable_constraint_is_reported`, `impossible_geometry_yields_no_hits_with_reason` (T-08) |
| SRCH-003 | «Änderung eines Gewichts ändert Score deterministisch und nachvollziehbar» | Score = Σ wirksames Gewicht × Einzel-Score (Komposition, Sicht, Astronomie); Aufschlüsselung je Treffer; Erreichbarkeit/Wetter «nicht verfügbar» | `weight_change_changes_score_as_documented` (Summe stimmt exakt, Treffer gleich, Score anders), `criteria_weights_are_normalized…`, Ranking zweimal identisch |
| T-08 | «Suchauftrag mit unmöglicher Geometrie → keine Treffer; verständliche Ursache» | Erklärungstext im Bericht und in der Oberfläche | `impossible_geometry_yields_no_hits_with_reason` |

Entwurf der Methode: [ADR-0015](adr/0015-rueckwaertssuche.md).

## Verfahren (kurz)

1. **Vorauswahl:** Bahn von Mond/Sonne im Stundenraster exakt (SOFA, parallel), dazwischen interpoliert (< 30″).
2. **Terminsuche:** Sichtlinie Standort → Ziel einmal prüfen; nur Stunden, in denen der Körper nahe der
   Zielrichtung steht; 2-Minuten-Raster, Minima der Abweichung, exakte Verfeinerung, Zeitfenster der Toleranz.
3. **Standortsuche:** Für jede Minute die nötige Blickrichtung zum Ziel; Strahl vom Ziel rückwärts durch das
   Suchgebiet (ohne Ausschlusszonen) im Raster des Höhenmodells; wo der Höhenwinkel zum Ziel passt, entsteht ein
   Kandidat. Ausdünnen auf ein 150-m-Raster je Ereignis, Beleuchtung und Sonnenhöhe vorziehen, höchstens
   3000 genaue Prüfungen (sonst Warnung), Treffer je Ereignis mindestens 300 m auseinander.
4. **Prüfung jedes Kandidaten:** exakte Ephemeride am Standort, Sichtlinie (optional im ganzen Refraktionsband),
   Geländekante hinter dem Ziel (Körper nicht verdeckt), Beleuchtung, Sonnenhöhe, Distanz, Bildfeld.
5. **Bewertung und Ranking:** gewichtete Einzel-Scores, Gleichstand nach Zeit und Koordinaten.

Laufzeit (Debug-Build, lokale Copernicus-Kacheln): ein Jahr Terminsuche ≈ 1 s, ein Jahr Standortsuche über
≈ 4,5 × 5,4 km ≈ 1,5–2 s.

## Oberfläche

Neues Panel **«Rückwärtssuche (UC-01)»** unter der Karte:

- Modus (Termine am aktiven Standort / Standorte im Suchgebiet), Körper, Ziel, Zeitraum (lokale Tage).
- Suchgebiet und Ausschlusszonen werden mit Kartenklicks gezeichnet (violett bzw. grau gestrichelt).
- Lage zum Ziel: «sitzt auf dem Ziel», «Mitte auf dem Ziel», «eine Scheibe darüber» oder eigene Lage; Toleranz.
- Bedingungen: Mondbeleuchtung, Sonnenhöhe (Nacht, Dämmerungen, blaue/goldene Stunde, Tag, eigener Bereich),
  Distanz, Sichtlinie im Band, Bildfeld der gewählten Kamera.
- Gewichte als Schieber; Erreichbarkeit und Wetter gesperrt mit «keine Daten».
- Fortschrittsbalken mit Phase, **Abbrechen**.
- Rangliste mit Score (Klick öffnet die Aufschlüsselung), Zeit, Fenster, Standort, Distanz, Abweichung,
  Beleuchtung, Sonnenhöhe, Sicht. **Übernehmen** setzt Zeit und Ziel im Sucher; bei der Standortsuche entsteht
  zusätzlich ein Standort «Treffer N (Datum)», der aktiv wird. Treffer der Standortsuche stehen nummeriert auf der Karte.
- «Verworfene Kandidaten» und «Bewertung und Methode» als aufklappbare Abschnitte.
- Die Suchanfrage wird im Projekt gespeichert (`SearchJob.query`) und beim Öffnen wiederhergestellt; die Treffer
  nicht (gleiche Anfrage, gleiche Treffer).

## Technik

- Neuer Crate `crates/search` (`pp-search`): `path.rs` (Bahn, Interpolation, Goldener Schnitt), `lib.rs`
  (Anfrage, Bericht), `solver.rs` (Suche, Bewertung, Verwerfungen).
- Vertrag `SearchQuery` v1 (`packages/contracts/src/search-query.ts`), `SearchJob.query` optional; Fixtures
  2 gültig, 6 ungültig, 1 `SearchJob` mit Anfrage; Rust prüft dieselben Dateien (`crates/search/tests/contracts.rs`).
- Tauri-Befehle `search` (im Hintergrund-Thread), `search_progress`, `search_cancel`. Fehlercodes neu:
  `E_CANCELLED`, `E_SEARCH_BUSY`.
- Oberfläche: `SearchPanel.tsx`, `search.ts` (Formular ↔ Vertrag), `MapView.tsx` (Ebene «Suchgebiet und Treffer»),
  `App.tsx`, `project.ts` (Suchauftrag im Projekt), `api.ts`, `style.css`.

## Geänderte und neue Dateien

- Neu: `crates/search/**`, `packages/contracts/src/search-query.ts`, `packages/contracts/schemas/search-query.v1.schema.json`,
  `apps/desktop/src/SearchPanel.tsx`, `apps/desktop/src/search.ts`, `apps/desktop/src/search.test.ts`,
  `tests/contracts/valid/search-query.*.json`, `tests/contracts/valid/search-job.with-query.json`,
  `tests/contracts/invalid/search-query.*.json`, `docs/adr/0015-rueckwaertssuche.md`, dieser Bericht.
- Geändert: `Cargo.toml`, `Cargo.lock`, `crates/core/src/error.rs`, `apps/desktop/src-tauri/{Cargo.toml,src/main.rs}`,
  `packages/contracts/src/{index.ts,search-job.ts}`, `packages/contracts/schemas/{project,search-job}.v1.schema.json`,
  `apps/desktop/src/{App.tsx,MapView.tsx,api.ts,project.ts,style.css}`, `docs/{fehlercodes.md,p2-uebersicht.md,adr/README.md}`, `HANDOVER.md`.

## Prüfungen

Lokal am 2026-12-15 über den Endstand:

- `npm run verify`: **alle 6 Schritte grün**.
- **Rust: 169 bestanden, 0 fehlgeschlagen** (Etappe 2: 154). Neu in `pp-search`:
  - Einheitentests (5): Interpolationsfehler < 30″ über 30 Tage, Goldener Schnitt, Strahl im Polygon, Gewichtsnormierung, Lage in Durchmessern;
  - `synthetic_search` (6): Termin und Standort am konstruierten Kegelberg, T-08, unerfüllbare Bedingung, Gewichte, Abbruch;
  - `copernicus_uc01` (2): Männlichen → Eiger mit den lokalen Kacheln (ohne Kacheln übersprungen);
  - `contracts` (2): dieselben Fixtures wie Zod.
- **Verträge: Vitest 56/56** (vorher 47). **Desktop: Vitest 36/36** (vorher 30; `search.test.ts` 6 Tests).
- Alle Referenzfälle aus P1 und den Etappen 1–2 sind unverändert grün.
- **App gebaut:** `target/p2/debug/photoplanner-desktop.exe`.
- **Handtest:** vom Auftraggeber am 2026-12-15 bestanden gemeldet (Schritte unten).

## Handtest

Voraussetzung: Copernicus-Kacheln N46 E007 und N46 E008 importiert, Online-Karte aktiviert (für das Zeichnen).

1. Laufende App schliessen, dann `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.
   Ein Projekt mit Standort **Männlichen** (46,6122 / 7,9416) und Ziel **Eiger** (46,5775 / 8,0053) öffnen oder anlegen
   und Männlichen als aktiven Standort wählen.
2. Panel **«Rückwärtssuche»**: Termine am aktiven Standort, Mond, Ziel Eiger, Zeitraum **01.01.2027 – 31.12.2027**,
   «Scheibe sitzt auf dem Ziel», Toleranz 0,5. **Suche starten.**
   - Erwartung: nach ≈ 1–2 s **4 Treffer**; Rang 1 **24.06.2027 01:53**, Fenster 01:52–01:54, Abweichung ≈ 0,17 D,
     Mond 79 %, ganz frei. Ausserdem 13.09.2027 20:30 (96 %), 28.10.2027 07:41 (2 %), 03.09.2027 12:15 (11 %).
   - «Verworfene Kandidaten»: 2× «Lage zum Ziel ausserhalb der Toleranz (knappste Abweichung 0,62 D)».
3. Beim Rang 1 auf den **Score** klicken.
   - Erwartung: drei Zeilen Komposition/Sicht/Astronomie, jeweils «Score × Gewicht = Beitrag»; die Beiträge ergeben den Score.
4. **Übernehmen** beim Rang 1.
   - Erwartung: Zeit springt auf 24.06.2027 01:53, Sucher auf den Eiger; der Mond sitzt im Sucher auf dem Gipfel
     (wie im P1-Handtest).
5. Mondbeleuchtung mindestens **95** % eintragen, Suche erneut starten.
   - Erwartung: nur noch **13.09.2027 20:30** (96 %); bei den Verworfenen zusätzlich 3× «Mond zu wenig beleuchtet
     (höchste Beleuchtung 79,20 %)».
6. **Unmögliche Bedingung (T-08):** Körper **Sonne**, Sonnenhöhe **«Nacht (< −18°)»**, Suche starten.
   - Erwartung: **Keine Treffer** mit dem Text «4 Kandidat(en) verworfen: Sonnenhöhe ausserhalb des Bereichs
     (knappste Überschreitung 33,64°)». Danach Körper wieder Mond, Sonnenhöhe «beliebig».
7. **Ziel verdeckt:** einen Standort **Grindelwald** (46,6242 / 8,0414) anlegen, aktiv setzen, Suche starten.
   - Erwartung: keine Treffer; Text «Das Ziel ist vom Standort aus verdeckt (Hindernis ≈ 6,3 km vom Standort entfernt,
     Sichtlinie ≈ 28 m unter dem Gelände) …». Danach
     wieder Männlichen aktiv setzen.
8. **Standortsuche:** Modus «Standorte im Suchgebiet», **Suchgebiet zeichnen** und auf der Karte ein Rechteck etwa
   46,59–46,63 N / 7,90–7,97 O klicken (Männlichen bis Wengen), **Zeichnen beenden**. Mondbeleuchtung 95 %. Suche starten.
   - Erwartung: Fortschrittsbalken; nach ≈ 2–3 s 50 Treffer, nummeriert auf der Karte zwischen Wengen und
     Kleiner Scheidegg; Rang 1 um den **21.02.2027 21:16** bei ≈ 46,590 / 7,952, Score ≈ 0,91, Mond 99 %.
     Alle Treffer liegen im Rechteck. «Verworfene»: Mond zu wenig beleuchtet (höchste 94,75 %), Sichtlinie verdeckt.
     (Genaue Werte hängen von den geklickten Ecken ab.)
9. **Gewichte (SRCH-003):** Komposition 0,10, Sicht 0,10, Astronomie 1,00, erneut suchen.
   - Erwartung: Die Rangliste ändert sich; oben stehen jetzt Treffer mit fast 100 % Mond (z. B. 15.09.2027 ≈ 21:19),
     Score ≈ 0,97. Zweimal gleich suchen → identische Rangliste.
10. **Ausschlusszone:** **+ Ausschlusszone**, ein Dreieck um einige Treffer klicken, **Zone fertig**, erneut suchen.
    - Erwartung: in der grauen Zone liegt kein Treffer mehr.
11. Einen Treffer **übernehmen**.
    - Erwartung: neuer Standort «Treffer N (Datum)» wird aktiv, Zeit springt; Sichtlinie grün, Mond im Sucher am Eiger.
12. **Abbrechen:** Zeitraum auf 2027–2029 stellen, Suche starten und sofort **Abbrechen**.
    - Erwartung: «Suche abgebrochen.», keine Fehlermeldung, die App bleibt bedienbar.
13. **Speichern** → **Neu** → Projekt wieder öffnen.
    - Erwartung: Modus, Ziel, Zeitraum, Bedingungen, Gewichte, Suchgebiet und Zonen sind wiederhergestellt
      (Treffer müssen neu gesucht werden).

## Bekannte Einschränkungen

- **Erreichbarkeit** und **Wetter** fehlen (keine Daten); ihre Gewichte wirken nicht.
- Die **Sicht-Bewertung** ist einfach (frei im Band / nur im Modell, Freiheit in Metern).
- Das Oberflächenmodell (Copernicus) hat Gipfel bis ≈ 70 m zu tief und enthält Wald/Gebäude; Treffer nahe der
  Toleranzgrenze vor Ort prüfen.
- Die Standortsuche prüft höchstens 3000 Kandidaten genau; bei grossem Gebiet und langem Zeitraum ohne
  Bedingungen wird gleichmässig ausgedünnt (Warnung im Abschnitt «Bewertung und Methode»).
- Zeitfenster sind höchstens ± 3 h um den besten Zeitpunkt; für langsame Bildideen (Sonne über dem Horizont
  hinter einem fernen Ziel) ist das genug, sehr grosse Toleranzen werden abgeschnitten.
- Die Treffer werden nicht im Projekt gespeichert, nur die Anfrage; Kalender- und Vergleichsansicht (SRCH-003)
  folgen später.
- Die Suche hält während der Rechnung das Höhenmodell gesperrt; ein Kachel-Import wartet bis zum Ende.

## Offene Punkte für den Auftraggeber

1. ~~Handtest~~ – bestanden 2026-12-15.
2. ~~ADR-0015 freigeben~~ – freigegeben 2026-12-15.
3. Commit und Push freigegeben (2026-12-15).
4. Sony-Werte aus Etappe 2: werden später zusammen mit weiteren Daten geprüft (Entscheid 2026-12-15).

## Nächster Schritt

Etappe 4 (Offline-Pakete und Karten) gemäss [Etappenplan](p2-uebersicht.md#3-vorgeschlagene-etappen); sie braucht
vorher den Kartenentscheid. Start nur auf Auftrag.
