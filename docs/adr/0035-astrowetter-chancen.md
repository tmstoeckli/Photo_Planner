# ADR-0035: Astrowetter und fotografische Chancen (MET-002, MET-003)

Status: **Akzeptiert** (Freigabe 2026-12-18, P4 Etappe 7)

Bezug: MET-002 «Astrowetter: Seeing, Transparenz, Wolken, Wind getrennt; Unsicherheit», Abnahme «keine Scheingenauigkeit bei
fehlenden Seeing-Daten»; MET-003 «Fotografische Chancen: Nebelmeer, Alpenglühen, Wolkenlücken, Gegenlicht, dramatische Wolken»,
Abnahme «als Wahrscheinlichkeit/Chance mit Begründung gekennzeichnet». Baut auf [ADR-0034](0034-wetter-modellvergleich-horizont.md) auf
(Modelle, Horizont, Nebelobergrenze).

## Kontext

Entscheide des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| Seeing und Transparenz | **«Keine Angabe» + Indikatoren**: Seeing bleibt ausdrücklich ohne Wert; kein neuer Anbieter (7Timer! wurde nicht abgefragt). Getrennt ausgewiesene Hinweise aus der vorhandenen Open-Meteo-Prognose |
| Chancen | **Alle fünf, Stufe + Begründung** (gering/mittel/hoch, Regeln offengelegt) |
| Zeitpunkte | **Ereignisse des Tages + Zeit der App**; jede Zeit anklickbar |

Die Lizenz von Open-Meteo und der Modelle wurde am 2026-12-18 bestätigt (Register `open-meteo`: «cleared», nichtkommerziell).

## Entscheidung

1. **Seeing wird nie geschätzt.** Es gibt in der gewählten Quelle keinen Seeing-Wert. `AstroHour::seeing` ist immer `None`, die Oberfläche
   schreibt «Seeing: keine Angabe». Wind in der Höhe ist **kein** Seeing und wird so nicht genannt.
2. **Astrowetter je Nachtstunde (`pp_weather::outlook::astro_hour`).** Getrennt, je als Spanne über die Modelle mit Übereinstimmung:
   - *Wolken* gesamt [%] (Übereinstimmung: Bewölkung ≤ 20 % → 3, ≤ 60 % → 2, sonst 1; Modelle einig, wenn sie höchstens eine Stufe auseinander liegen).
   - *Wind am Boden* [km/h]; Hinweis nach dem grössten Modellwert: ≤ 15 günstig, ≤ 30 mässig, darüber ungünstig.
   - *Höhenwind 250 hPa* [km/h] (nur ECMWF und GFS, Parameter `wind_speed_250hPa`; ICON liefert ihn nicht, dort «–»): Hinweis auf
     **Luftunruhe** (Jetstream) nach dem grössten Wert: ≤ 90 ruhig, ≤ 150 mässig, darüber unruhig. **Faustregel, nicht geprüft**, Schwellen als
     Konstanten `JET_CALM_KMH`, `JET_ROUGH_KMH`.
   - *Transparenz* je Modell: gut, wenn hohe Wolken ≤ 10 % und relative Feuchte in 700 hPa ≤ 50 %; mässig bei ≤ 40 % und ≤ 75 %; sonst
     ungünstig. Liefert ein Modell die Feuchte in 700 hPa nicht (ICON), zählen nur die hohen Wolken. Gesamt: gerundeter Mittelwert (Hälften
     zur schlechteren Stufe). Ein Hinweis aus Prognosewerten, kein Messwert.
   - *Mond*: Höhe und beleuchteter Anteil (`pp_astro`), *dunkel* bei Sonne ≤ −18°.
   - *Beste Stunde*: die dunkle Stunde mit der geringsten mittleren Bewölkung der Modelle (bei Gleichstand die frühere); als Indikator beschriftet.
   Nachtstunden: volle UTC-Stunden vom Sonnenuntergang des gewählten Tages bis zum nächsten Sonnenaufgang mit Sonne ≤ −12°.
3. **Chancen (`pp_weather::outlook::chances`).** Je Modell eine Stufe mit Begründung (mit den Werten), gesamt der gerundete Mittelwert der
   Modellstufen (Hälften nach unten), **Zuverlässigkeit** nach der Übereinstimmung: «Modelle einig» (höchstens eine Stufe auseinander),
   «Modelle uneinig» (zwei Stufen), «nur ein Modell», «keine Angabe». Kein Modell mit fehlenden Werten wird ersetzt: es zählt nicht
   und trägt «keine Angabe» mit Begründung. Es sind **keine statistischen Wahrscheinlichkeiten**.
   | Chance | Regel (Schwellen als Konstanten in `outlook.rs`) |
   |---|---|
   | Nebelmeer | `fog_top` (ADR-0034): ohne Daten (ICON) keine Angabe; ohne Nebel gering; Standort ≥ Obergrenze + 50 m hoch; Standort über der Untergrenze der Spanne mittel; im Nebel gering; geschlossene mittlere und hohe Wolken (> 80 %) senken eine Stufe |
   | Alpenglühen | Sonne −6° bis 3°, sonst gering; Niederschlag > 0,2 mm/h oder tiefe Wolken > 60 % gering; hoch bei mittleren/hohen Wolken 30–80 % und tiefen ≤ 30 %; mittel bei klarem Himmel mit freiem Horizont oder dünner/dichter Bewölkung |
   | Wolkenlücken | Niederschlag gering; Gesamtbewölkung 50–80 % hoch; 35–50 % und 80–92 % mittel; sonst gering |
   | Gegenlicht | Sonne −1° bis 25°; mit Blickrichtung muss die Sonne höchstens 60° daneben stehen, sonst gering; Bewölkung ≤ 30 % hoch, ≤ 60 % mittel; ohne Blickrichtung nur Wolken, mit Hinweis |
   | Dramatische Wolken | Niederschlag > 0,5 mm/h gering; Gesamt 40–85 % mit mittleren/hohen Wolken ≥ 40 % und tiefen ≤ 50 % hoch; Gesamt 25–95 % mit mittleren/hohen ≥ 20 % mittel |
   Die Schwellen sind Annahmen des Entwicklers, anhand der Prognosewerte plausibel, aber nicht gegen Beobachtungen geprüft. Sie sind in der
   Oberfläche über die Begründung sichtbar und hier festgehalten.
4. **Zeitpunkte (`pp_weather::day`).** Chancen für Sonnenaufgang, Sonnenuntergang (am glatten Horizont, Oberrand, Almanach-Refraktion; Berge
   bleiben unberücksichtigt) und die Zeit der App; Sonne und Mond aus `pp_astro`. Zeit der App ausserhalb des Horizonts der Modelle:
   die Modelle ohne Werte zählen nicht; ausserhalb aller Modelle «keine Angabe».
5. **Standort.** Nebelmeer vergleicht die Standorthöhe (Höhendaten + Kamerahöhe) mit der geschätzten Obergrenze; ohne Höhendaten «keine
   Angabe». Die Blickrichtung kommt vom Sucher (Gegenlicht).
6. **Daten.** Die Abfrage enthält neu `wind_speed_250hPa`; die Referenz `tests/reference/golden/P4-09_astroweather/` ersetzt für die Tests
   die Antwort von P4-08 (die alte bleibt als Nachweis der Etappe 6 liegen). Alte gespeicherte Prognosen ohne Höhenwind funktionieren; der
   Höhenwind erscheint dann als «–» bis zur nächsten Aktualisierung. Kein neuer Anbieter, keine neue Bibliothek.

## Folgen

- Positiv: Keine Scheingenauigkeit (Seeing «keine Angabe», Hinweise getrennt und beschriftet); jede Stufe ist begründet und nachrechenbar.
- Negativ: Schwellen nicht an Beobachtungen kalibriert; Gelände und Horizontverdeckung fehlen (Alpenglühen und Gegenlicht ohne Sucher-Horizont);
  das Modellgelände (Bern 511 m) ist nicht die Geländehöhe des Standorts.
- Offen: Kalibrierung mit eigenen Beobachtungen; Seeing aus einer Quelle, falls je eine freigegeben wird.
