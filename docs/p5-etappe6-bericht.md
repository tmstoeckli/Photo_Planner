# P5 Etappe 6 – Bericht (Plugins: Karten- und Rechner-Provider; im Plan «5c»)

Auftrag: «Nächste Etappe starten» (2026-12-19). Entscheide: Plugin-Arten **Karte** (Punkte und Linien für die Karte) und **Rechner** (mit Zugriff auf Planungswerte).
Methode: [ADR-0041](adr/0041-plugins-karte-rechner.md) (**angenommen**), Schnittstelle: [plugin-schnittstelle.md](plugin-schnittstelle.md). Keine neue Bibliothek, keine neuen Daten, kein Netzzugriff in Tests.

## Was neu ist

- **Karten-Plugin:** Im Plugin-Bereich «Objekte für den Kartenausschnitt holen» (nach Bestätigung, Ausschnitt höchstens 20° × 20°). Orte, Linien und Flächen erscheinen türkis auf der Karte, auch im gelösten Kartenfenster,
  mit Legende und Liste; «Von der Karte entfernen» nimmt sie weg. Ausschalten oder Entfernen des Plugins nimmt sie ebenfalls weg. Nicht Teil des Projekts.
- **Rechner-Plugin:** Die App baut die Eingabemaske aus dem Manifest (Name, Einheit, Bereich), prüft die Eingaben und zeigt die Ergebnisse mit Einheit und Herkunft.
- **Berechtigung «Planungswerte»:** Standort, Kamerahöhe, Zeit und Ziel der Planung. Nur wenn das Plugin sie anfragt **und** Sie sie im Plugin-Bereich freigeben (Standard aus). Ohne Freigabe bekommt das Plugin nichts,
  auch wenn die Oberfläche sie schickt: Der Kern entscheidet. Die Oberfläche sagt neben «Berechnen», ob Planungswerte mitgehen.

## Nachweise

| Anforderung | Nachweis (`crates/plugin/tests/plugin_sec002.rs`, `plugins.test.ts`) |
|---|---|
| Karten-Ergebnisse geprüft und mit Herkunft | `map_results_are_validated_and_stamped`, `nonsense_map_values_are_refused` (Koordinaten, Stützpunktzahl, unbekannte Art und Felder, leerer Name, zu viele Objekte, ungültige oder zu grosse Ausschnitte) |
| Rechner: Eingaben gegen das Manifest, Ergebnisse geprüft | `calculator_checks_inputs_against_the_manifest_and_validates_outputs` (fehlend, ausserhalb, nicht endlich, fremd; leere/doppelte/übergrosse Ergebnisse) |
| Planungswerte nur mit Anfrage und Freigabe | `planning_values_reach_a_calculator_only_with_request_and_grant` (alle vier Kombinationen; unsinnige Werte vor dem Plugin abgewiesen), `planning_grant_needs_the_request_and_is_off_by_default` (Standard aus, Katalog kann sie nicht bekommen, beschädigter Zustand nimmt sie zurück) |
| Manifeste der neuen Arten | `manifests_of_the_new_kinds_are_checked` (Eingaben, Schlüssel, Bereiche, `planning` und `calculator` nur bei Rechnern) |
| Beispiele verhalten sich wie dokumentiert | `the_committed_example_plugins_behave_as_documented` (Karte: Ort, Weg mit 4 Punkten, Gebiet mit 4 Punkten; Rechner: 12,5² = 156,25, Planungswerte 0 → 1 → 0 mit Freigabe) |
| Texte der Oberfläche | `plugins.test.ts` (Arten, Freigabetext der Planungswerte) |

Kern: 33 Tests der Plugin-Schnittstelle (bisher 27); die Abnahme «Fehlerhaftes Plugin beschädigt kein Projekt» gilt unverändert.

## Handtest

Plugins aus `tests/reference/plugins` installieren: `beispiel.karte`, `beispiel.rechner`. Beispielprojekt «Grindelwald → Eiger» laden (damit die Karte dort steht).

| Nr. | Schritt | Erwartung |
|---|---|---|
| 1 | Plugin-Bereich: `beispiel.rechner` installieren | Meldung «installiert, aber ausgeschaltet und ohne Freigaben»; Text «Möchte Planungswerte lesen … freigegeben ist nichts; kein Netz …»; Kontrollkästchen «Standort, Kamerahöhe, Zeit und Ziel der Planung an das Plugin geben» **nicht** angehakt |
| 2 | «eingeschaltet» anhaken | Maske «Zahl n» mit 3, Knopf «Berechnen», Text «Das Plugin bekommt keine Planungswerte.» |
| 3 | Berechnen (n = 3) | «Quadrat von n» 9,000; «Planungswerte erhalten (1 = ja)» 0,000; Zeile «Es wurden keine Planungswerte übergeben» |
| 4 | n = 12,5, Berechnen | Quadrat 156,250 |
| 5 | n = 2000 oder «abc» | Meldung «eine Zahl von 0 bis 1000 eingeben», kein Aufruf |
| 6 | Planungswerte freigeben (Standort gesetzt), Berechnen | Text «Dabei gehen Standort … an das Plugin»; Quadrat unverändert, «Planungswerte erhalten» 1,000; «Planungswerte wurden übergeben» |
| 7 | Freigabe wieder entfernen, Berechnen | wieder 0,000 |
| 8 | `beispiel.karte` installieren, einschalten (Karte sichtbar), «Objekte für den Kartenausschnitt holen», bestätigen | Rückfrage nennt den Ausschnitt; danach 3 Objekte türkis rund um Grindelwald (Ort, Weg Richtung Kleine Scheidegg, Gebiet bei der Eigernordwand), Legende «Objekte aus Plugins», Liste unter dem Knopf. Das Beispiel ignoriert den Ausschnitt; ausserhalb von Grindelwald erst nach Verschieben der Karte sichtbar |
| 9 | Karte als eigenes Fenster lösen | Objekte erscheinen auch dort; «Von der Karte entfernen» nimmt sie weg |
| 10 | Plugin ausschalten | Objekte verschwinden von der Karte |
| 11 | Karte weit herauszoomen (mehr als 20° Ausschnitt), Objekte holen | Meldung, zuerst hineinzoomen |

## Grenzen

- Kartenobjekte werden nicht gespeichert und nicht im Projekt abgelegt; nach Neustart muss man sie wieder holen.
- Der Ausschnitt wird beim Holen festgehalten; beim Verschieben der Karte werden die Objekte nicht automatisch nachgeladen.
- Keine Grundkarten (Kacheln) als Plugin; Rechner können keine Ergebnisse in die Planung schreiben.
- Bei einem Rechner mit Planungswerten **und** Netzfreigabe können die Planungswerte an die freigegebenen Hosts gehen; das steht in ADR-0041 und im Freigabetext.
- Handtest durch den Auftraggeber bestanden (2026-12-19).
- Signatur und Vertrieb von Plugins bleiben offen.
