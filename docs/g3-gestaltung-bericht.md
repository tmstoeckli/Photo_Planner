# Gestaltungs-Etappe G3 – Gelöste Fenster (freie Fensteranordnung)

Auftrag (2026-12-18): «Starte G3 und P4». G3 setzt den in G2 verschobenen Wunsch um: einzelne Ansichten als
eigenes Fenster neben dem Hauptfenster, frei verschieb- und veränderbar (nur Desktop). Architektur:
[ADR-0028](adr/0028-geloeste-fenster.md) (freigegeben 2026-12-18). P4 folgt nach der Abnahme von G3.

## Entscheide des Auftraggebers (2026-12-18)

| Frage | Entscheid |
|---|---|
| Ansichten | **Sucher, Sichtlinie, Horizont 360°, Zeitleiste**; Karte und Seitenleiste bleiben im Hauptfenster |
| Lösen und zurückholen | **Knopf «↗ Eigenes Fenster»** und **Kopfzeile über den Rand des Hauptfensters ziehen**; zurück durch Schliessen des Fensters oder «Zurückholen» im Hauptfenster |
| Bedienung im gelösten Fenster | **Alles wie im Hauptfenster** (gerechnet wird nur im Hauptfenster) |
| Lage merken | **Ja, mit Wiederherstellen** beim Start (nur wenn der Bildschirm noch vorhanden ist) |

## Was neu ist

- **Knopf «↗ Eigenes Fenster»** in den Kopfzeilen von Sucher und Sichtlinie und in den Überschriften von Zeitleiste
  und Horizont. Das Fenster öffnet an der zuletzt gespeicherten Lage, sonst rechts neben dem Hauptfenster (oder,
  wenn dort kein Platz ist, rechts im Hauptfenster). Ein zweiter Klick holt das offene Fenster nach vorne.
- **Kopfzeile ziehen** (Sucher, Sichtlinie): Mit gedrückter Maustaste über den Rand des Hauptfensters hinausziehen
  und loslassen → das Fenster öffnet an dieser Stelle. Knöpfe und Auswahlfelder in der Kopfzeile reagieren wie
  bisher.
- **Im Hauptfenster** steht an Stelle der gelösten Ansicht «… ist in einem eigenen Fenster» mit «Zurückholen». Sind
  Sucher und Sichtlinie beide gelöst, entfällt ihre Höhe und die untere Trennlinie.
- **Im gelösten Fenster** dieselbe Bedienung: Sucher mit Schwenk/Neigung/Roll, Lupe, Umgebung, Beschnittrahmen
  (Kennzahlen aus dem Hauptfenster), das Fenster selbst lässt sich maximieren; Sichtlinie mit Zoom; Horizont mit Zoom und
  Klick zum Ausrichten; Zeitleiste mit Zoom, Klick, Schritten und Wiedergabe. Lupe und Ausschnitt gelten je Fenster.
- **Lage und Grösse** jedes gelösten Fensters werden beim Verschieben und Ändern gespeichert. Beim Start öffnen die
  zuletzt gelösten Fenster wieder (nur wenn ihre Titelleiste auf einem vorhandenen Bildschirm liegt, sonst neben
  dem Hauptfenster).
- **Schliessen des Hauptfensters** beendet die App mitsamt den gelösten Fenstern.
- **Export** des Suchers nimmt das Bild weiterhin aus dem Hauptfenster (ganzes Bildfeld, ohne Lupe und Umgebung),
  auch wenn der Sucher gelöst ist.
- **Berechtigungen:** Das Hauptfenster darf Fenster öffnen, nach vorne holen und schliessen; die gelösten Fenster
  dürfen nur Ereignisse austauschen und ihre eigene Lage lesen (keine Kern-Befehle, keine Dialoge).

## Prüfungen

- `npm run verify`: alle 6 Prüfungen grün (Vitest Verträge 94, Desktop 141).
- Neu: `paneWindows.test.ts` (gespeicherte Lage lesen und Unsinn verwerfen, öffnen/schliessen merken, Lage auf
  zweitem Bildschirm behalten, fehlender Bildschirm → neben das Hauptfenster, Titelleiste muss sichtbar sein,
  Adresse `#pane=…`, Ziehen über den Rand).
- Im Browser ohne Tauri gesehen: Hauptfenster wie bisher (ohne Knöpfe zum Lösen); `#pane=viewfinder` zeigt «Warte
  auf das Hauptfenster …». **Nicht gesehen:** das Öffnen, Bedienen und Wiederherstellen echter Fenster – das geht
  nur in der App; der Handtest deckt es ab.
- App gebaut: `target/p2/debug/photoplanner-desktop.exe` (die Berechtigungen prüft der Tauri-Build).

## Handtest

1. **Sucher lösen per Knopf:** In «Planen» beim Sucher «↗ Eigenes Fenster» → neues Fenster «Sucher – PhotoPlanner
   Pro» rechts neben dem Hauptfenster (bzw. rechts darin) mit demselben Bild. Im Hauptfenster steht «Sucher ist in
   einem eigenen Fenster · Zurückholen», die Sichtlinie nutzt die Breite.
2. **Bedienen im gelösten Sucher:** Ziehen → Schwenk/Neigung ändern sich auch in den Feldern des Hauptfensters;
   Shift + Ziehen → Roll; Mausrad → Lupe und Umgebung; Beschnitt wählen und Rahmen ziehen; Doppelklick → Bildfeld.
3. **Planung im Hauptfenster ändern:** Zeitpunkt oder Brennweite im Hauptfenster ändern → der gelöste Sucher zeigt
   das neue Bild.
4. **Export:** Mit gelöstem Sucher in «Komposition und Export» exportieren → ganzes Bildfeld wie bisher.
5. **Kopfzeile ziehen:** Sichtlinie: Kopfzeile (nicht auf einem Knopf) greifen, über den Rand des Hauptfensters
   ziehen, loslassen → Fenster «Sichtlinie» öffnet etwa an dieser Stelle.
6. **Zeitleiste und Horizont:** Je «↗ Eigenes Fenster» → eigene Fenster; in der Zeitleiste klicken und ▶▶ → der
   Zeitpunkt im Hauptfenster läuft mit; im Horizont klicken → der Sucher richtet sich aus.
7. **Zurückholen:** Ein Fenster schliessen → die Ansicht steht wieder im Hauptfenster. Bei einem anderen
   «Zurückholen» im Hauptfenster → das Fenster schliesst.
8. **Wiederherstellen:** Zwei Ansichten lösen, Fenster verschieben und vergrössern (z. B. auf den zweiten
   Bildschirm), Hauptfenster schliessen → alle Fenster gehen zu. App neu starten → die beiden Fenster öffnen wieder
   an derselben Stelle und Grösse.
9. **Fehlender Bildschirm:** (falls möglich) Fenster auf den zweiten Bildschirm legen, App schliessen, zweiten
   Bildschirm trennen, App starten → das Fenster erscheint neben dem Hauptfenster.

## Abnahme

- Handtest durch den Auftraggeber: bestanden (2026-12-18).
- [ADR-0028](adr/0028-geloeste-fenster.md) freigegeben (2026-12-18).
- Committet und gepusht auf Anweisung (2026-12-18).
