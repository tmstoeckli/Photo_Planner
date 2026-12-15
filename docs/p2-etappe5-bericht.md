# P2 Etappe 5 – Bericht (Ortssuche offline, Nachtmodus, Layouts)

Auftrag: «Offline aus den Paketen wie vorgeschlagen, starte Etappe 5» (2026-12-15). Etappenplan:
[p2-uebersicht.md](p2-uebersicht.md).

Entscheide des Auftraggebers vom 2026-12-15:

- **Ortssuche:** offline aus den Kartenpaketen mit Gipfeln, Orten und Hütten, dazu Koordinaten in WGS84, LV95 und
  Grad-Minuten-Sekunden. Kein Online-Dienst.
- **Umfang der Oberfläche:** Nachtmodus mit Rotlicht und Layouts (UX-001/002). Nicht dabei sind Sichtkegel und
  Rotation, die zweite Karte, Favoriten und Notizen.
- **GPS:** später.
- **Zweite Karte:** falls später gewünscht, als zweites Fenster (nur vorgemerkt).

Keine Downloads und keine neuen Anbieter in dieser Etappe. Getestet wurde mit dem Testauszug aus Etappe 4.

**Stand: abgeschlossen.** Handtest vom Auftraggeber am 2026-12-15 bestanden; Commit freigegeben. Methode in [ADR-0017](adr/0017-ortssuche-offline-und-ansicht.md) (Freigabe noch offen).

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis |
|---|---|---|---|
| GEO-002 (Ortssuche) | Orte und Gipfel finden, ohne Geocoding-Dienst | Namensindex `pp-places` aus den Grundkarten-Paketen; Suchfeld unter «Standorte und Ziele» mit «Zeigen», «+ Standort», «+ Ziel» | `index::tests`, `real_packages.rs`: im Testauszug 2533 Namen in etwa 0,2 s; Eiger 3970 m, Mönch, Kleine Scheidegg, Grindelwald und 8 Hütten gefunden |
| GEO-002 (Koordinaten) | WGS84, LV95 und Grad-Minuten-Sekunden eingeben | `coords.rs`: dezimal (Punkt oder Komma), Grad-Minuten-Sekunden und Grad mit Dezimalminuten, Halbkugel vor oder hinter der Zahl, LV95 mit Apostroph, LV03 genähert | `coords::tests`: 4 Testgruppen, darunter der Kontrollpunkt Zimmerwald und Fälle, die nicht erkannt werden dürfen |
| UX-002 | Hell/dunkel/Rotlicht; im Nachtmodus keine unkontrolliert hellen Dialoge | Farbvariablen, `color-scheme`, Rotlichtfilter auf der ganzen Seite samt Karte; Bestätigungen als eigener Dialog statt `window.confirm` | Im Browser geprüft: Dunkel- und Rotlicht-Darstellung, Filter aktiv; die Windows-Dateidialoge sind eine dokumentierte Grenze |
| UX-001 | Layout nach Neustart wiederhergestellt; 320 px ohne horizontales Scrollen | Seitenleiste ein-/ausblendbar, alle Abschnitte einklappbar, Speicherung in `localStorage`; einspaltig unter 760 px | `layout.test.ts` (4 Tests); im Browser bei 320 × 800: Seitenbreite 320 px, kein Panel breiter; Farbschema, Seitenleiste und Einklappen nach Neuladen wiederhergestellt |

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün.
  - Rust 188 von 188 (vorher 179).
  - Verträge 60 von 60.
  - Oberfläche 45 von 45 (vorher 41).
- App gebaut: `target\p2\debug\photoplanner-desktop.exe`.
- Die laufende App habe ich nicht bedient. Die Oberfläche habe ich nur im Browser ohne Tauri-Kern geprüft; das
  Suchen nach Orten braucht die App.

## Handtest

Vorher die laufende App schliessen und `target\p2\debug\photoplanner-desktop.exe` neu starten. Die Testpakete
aus Etappe 4 sollten installiert sein (Panel «Offline-Pakete»).

1. **Ortssuche nach Namen:**
   - Unter «Standorte und Ziele» `Eiger` eintippen. Erwartet als erster Treffer: «Eiger · Gipfel · 3970 m».
   - Auf «Zeigen» klicken: Die Karte springt zum Eiger.
2. **Ohne Akzente:**
   - `monch` eintippen. Erwartet: «Mönch» als Gipfel und darunter die «Mönchsjochhütte».
   - `kl sch` eintippen. Erwartet: «Kleine Scheidegg».
3. **Als Standort und Ziel übernehmen:**
   - Bei «Kleine Scheidegg» auf «+ Standort» klicken, dann bei «Eiger» auf «+ Ziel».
   - Erwartet: Beide erscheinen mit ihrem Namen in den Listen, die Geländehöhe ist gesetzt, und Sucher und
     Sichtlinie rechnen.
4. **Koordinaten:**
   - `46.5776, 8.0053`, `46,5776 8,0053` und `46°34'39"N 8°0'19"E` ergeben je «Koordinate (…)» beim Eiger.
   - `2'641'480 / 1'158'580` wird als LV95 erkannt.
   - `641480 158580` wird als LV03 erkannt, mit Hinweis auf die Genauigkeit.
5. **Nichts gefunden:** `Matterhorn` eintippen. Erwartet ist ein Hinweis, dass nichts gefunden wurde, mit der Zahl
   der Namen in den geladenen Gebieten; das Matterhorn liegt ausserhalb des Testauszugs.
6. **Ansicht Dunkel:** Oben links bei «Ansicht» die Einstellung «Dunkel» wählen. Erwartet: dunkle Seitenleiste,
   Panels und Eingabefelder, und eine gedämpfte Karte.
7. **Ansicht Rotlicht:** «Rotlicht» wählen. Erwartet: Alles ist nur noch rot, auch Karte, Horizont, Zeitleiste und
   Sucher; nirgends erscheint Weiss oder Blau.
8. **Dialog im Rotlicht:**
   - Bei «Offline-Pakete» ein Gebiet planen und auf «Herunterladen» klicken.
   - Erwartet: Der Bestätigungsdialog erscheint rot in der App, nicht als heller Windows-Dialog.
   - Mit «Abbrechen» schliessen; es wird nichts geladen.
9. **Einklappen und Ausblenden:**
   - Einige Abschnitte über ▾ einklappen, zum Beispiel «Projekt» und «Rückwärtssuche».
   - Die Seitenleiste mit ⇤ ausblenden und mit «⇥ Seitenleiste» wieder einblenden.
10. **Neustart:** Die Seitenleiste ausblenden, die App schliessen und neu starten. Erwartet: Das Farbschema, die
    eingeklappten Abschnitte und die ausgeblendete Seitenleiste sind wiederhergestellt.
11. **Schmales Fenster:**
    - Das Fenster so schmal wie möglich ziehen. Erwartet: Das Layout ist einspaltig, und die Seite scrollt nicht
      seitlich; breite Tabellen scrollen innerhalb ihres Panels.
    - Danach mit «Ansicht → System» zurückstellen.

## Offen und Grenzen

- **Windows-Dateidialoge:** Die Dialoge zum Öffnen und Speichern folgen dem Farbschema von Windows, nicht dem
  Rotlicht der App. Bei Nacht sollte Windows deshalb auf «Dunkel» stehen.
- **Gebiet:** Ortsnamen findet die Suche nur in heruntergeladenen Gebieten. Die Höhen stammen aus OSM und sind nicht
  amtlich.
- **Lizenz:** Der Lizenzentscheid zu `protomaps-basemap` und `protomaps-fonts` ist weiter offen und betrifft auch die
  Namen.
- **Nicht in dieser Etappe:**
  - Sichtkegel und Rotation, die zweite Karte, Favoriten und Notizen, GPS;
  - Tastaturkürzel und Mehrsprachigkeit (i18n) aus UX-002.
- **Freigaben:** ADR-0017 noch nicht ausdrücklich freigegeben. Commit freigegeben (2026-12-15); `git push origin main` nur auf ausdrückliche Anweisung.
