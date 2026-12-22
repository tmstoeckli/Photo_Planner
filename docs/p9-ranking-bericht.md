# Kalender und Vergleich in der Rangliste (SRCH-003)

Stand: 21.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Umgesetzt

Über der Trefferliste der Rückwärtssuche wählt man die Ansicht: **Liste**, **Kalender**, **Vergleich**. Gerechnet wird nichts Neues; die Ansichten ordnen die Treffer der Suche nur anders an.

- **Kalender:** ein Monatsraster (ab Montag) für jeden Monat mit mindestens einem Treffer. Jeder Treffer steht als Marke «Rang Uhrzeit» an seinem
  lokalen Tag, je höher der Score, desto kräftiger. Ein Klick wählt den Treffer wie in der Liste (Karte und Sucher folgen). Der Tag gilt in der Anzeigezone
  Europe/Zurich, nicht in UTC.
- **Vergleich:** in der Liste bis zu vier Treffer unter «Vergleich» ankreuzen; die Ansicht stellt sie nebeneinander (Score, Zeitpunkt, Fenster, Standort,
  Distanz, Abweichung, Körper, Sonnenhöhe, Sicht und die Einzel-Scores). Der beste Wert je Zeile ist fett.

## Geprüft

- Einheitentests für Monatsraster (Wochentage, Schaltjahr, Tageswechsel zwischen UTC und Ortszeit), Auswahl und beste Werte (`searchViews.test.ts`).
- Darstellung mit Beispieltreffern in der App (Kalender mit drei Monaten, Vergleich mit drei Treffern).
- **Nicht geprüft:** der Ablauf mit einer echten Suche in der App. Im Beispielprojekt verdeckt das Gelände das Ziel, die Suche liefert dort keinen Treffer.
  Das ist ein Teil des Handtests.

## Grenzen

- Die Auswahl für den Vergleich wird nicht im Projekt gespeichert.
- «Erreichbarkeit als Suchbedingung» bleibt offen.

## Handtest

1. Rückwärtssuche mit einem Ziel, das vom Standort aus frei sichtbar ist, über ein paar Monate, mit grosszügiger Toleranz, damit mehrere Treffer entstehen.
2. «Kalender»: Die Treffer stehen am richtigen Tag (Zeit mit der Liste vergleichen); ein Klick wählt den Treffer.
3. In der Liste zwei bis vier Treffer ankreuzen (ein fünfter ist gesperrt), dann «Vergleich»: Werte stimmen mit der Liste überein.
