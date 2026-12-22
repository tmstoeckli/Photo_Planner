# swissALTI3D, Etappe H2: Ebenen mit Vorrang, Kacheln nach Bedarf (ADR-0056)

Stand: 22.12.2026. Umgesetzt und abgenommen; ohne echte swissALTI3D-Daten geprüft.

## Umgesetzt

- **Ebenen:** Das Höhenmodell der App besteht aus Ebenen mit Vorrang: swissALTI3D (2 m) zuerst, darunter Copernicus (30 m). Wo die feine Ebene Daten hat,
  gilt sie, sonst die grobe. Alle Ebenen müssen denselben Höhenbezug melden, verschiedene werden abgelehnt.
- **Laden nach Bedarf:** Die App liest beim Start nur die Köpfe der Dateien in `dem/swissalti3d/` (Ausdehnung der Kachel). Eine Kachel wird beim ersten
  Zugriff geladen und umgerechnet (rund 11 ms); über das Budget von 100 Mio. Zellen (rund 400 MB) hinaus fliegen die am längsten unbenutzten wieder raus.
  Kachel kaputt = «keine Daten» (grobe Ebene springt ein), ohne Wiederholung.
- **Höhenbezug:** LN02 wird als EGM2008 genommen (Näherung; der Fehler ist nicht gemessen). Die Quelle in jedem Ergebnis sagt es: «swissALTI3D 2 m, ©swisstopo;
  Höhen LN02, als EGM2008 genähert (Fehler nicht gemessen); darunter copernicus-dem …».
- **Abtastung der Sichtlinie** höchstens alle 10 m.
- Die Datenübersicht der App kennt jetzt `swissTiles` und `swissResident` (noch nicht in der Oberfläche angezeigt).

## Geprüft

- Einheitentests: Laden nur bei Bedarf und nur einmal; Verdrängung der am längsten unbenutzten Kachel; Ladefehler; Vorrang fein vor grob mit Auffüllen; Ablehnung
  gemischter Höhenbezüge; acht Threads laden jede Kachel nur einmal.
- Testvariante der App (eigener Datenordner, synthetische 1-km-Kachel in `dem/swissalti3d/` um Grindelwald, Höhe 2222 m): Index 1 Kachel, vor der ersten
  Abfrage 0 im Speicher; Höhe am Standort 2222 m, danach 1 im Speicher; 200 m ausserhalb der Kachel 1027 m und 2 km weiter 1243 m aus Copernicus.
- `npm run verify`: 8 von 8 Prüfungen grün.
- **Nicht geprüft:** echte swissALTI3D-Dateien; die Leistung eines grossen Horizonts über viele Kacheln (Neuladen bei zu kleinem Budget).

## Grenzen

- Ohne Dateien in `dem/swissalti3d/` ändert sich nichts. Es gibt noch keinen Download und keine Regionswahl (H3).
- Importierte WGS84-Kacheln und Pakete (Copernicus) laufen wie bisher in der unteren Ebene.
- Die Karte der geladenen Höhenkacheln zeigt swissALTI3D noch nicht.
