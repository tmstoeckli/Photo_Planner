# swissALTI3D, Etappe H3: Regionswahl und Download (ADR-0056)

Stand: 22.12.2026. Umgesetzt und abgenommen.

## Umgesetzt

- **Auswahl:** In «Offline-Pakete» gibt es den Haken «Höhenmodell swissALTI3D» neben den anderen Daten. Das Gebiet ist dasselbe Rechteck wie bei den übrigen Paketen.
- **Prognose:** Sie fragt nur den Katalog (`data.geo.admin.ch`) ab und zeigt die Anzahl der Kacheln, wie viele schon da sind, und eine **geschätzte** Grösse
  (1,2 MB je Kachel; der Katalog nennt keine). Mehr als 1500 Kacheln werden abgelehnt.
- **Download:** Nach der Bestätigung Kachel für Kachel, fortsetzbar, mit SHA-256 gegen den Katalog. Eine falsche Prüfsumme verwirft die Datei und bricht ab;
  die bis dahin geladenen Kacheln bleiben als Pakete (`swissalti3d.<Blatt>`).
- **Nutzung:** Die App baut den Kachelindex nach dem Download, dem Start und dem Löschen neu auf; swissALTI3D gilt dann vor Copernicus (H2).
- **Paketliste:** Eine Zeile «swissALTI3D 2 m, N Kacheln» mit «Alle löschen».
- **Register/Dienste:** `swisstopo-geodata` im Register ergänzt; Dienst mit Zählung in den Online-Diensten.

## Geprüft

- Einheiten: Katalogleser (echter Eintrag, zwei Seiten, fremde Server und kaputte Prüfsummen), Plan und Download mit zwei Katalogseiten, falsche Prüfsumme,
  zu grosses Gebiet. `cargo test -p pp-offline` grün.
- **Echte Kachel:** Die von Ihnen freigegebene Kachel 2646-1163 (1 112 249 Byte) durchlief Plan, Prüfsumme und Übernahme als Paket: Prüfsumme gleich dem Katalog,
  Ausdehnung 46,6166–46,6257 N / 8,0392–8,0523 O, Paketprüfung bestanden.

## Nicht geprüft

- Ein Download mit dem Netz (nur die eine Testkachel wurde geladen, von Hand).
- Die Grösse je Kachel in anderen Gebieten (Schätzwert); Kataloganfragen mit mehr als einer Seite am echten Server.
- Die Oberfläche im laufenden Fenster (siehe Handtest).
- Höhenbezug LN02 ≈ EGM2008: Der Unterschied zu Copernicus (Median −0,58 m) enthält die Differenz Oberfläche/Gelände; ein reiner Bezugsfehler ist nicht getrennt gemessen.
- Lizenz: swissALTI3D wird in den Nutzungsbedingungen von swisstopo nicht einzeln genannt (offen, ADR-0056).

## Handtest

Zuerst alle Fenster mit der App schliessen. Dann starten und unter «Offline-Pakete»:

1. Haken «Höhenmodell swissALTI3D» setzen, Gebiet klein halten (z. B. 2 × 2 km um Grindelwald), «Prognose abrufen»: Anzahl Kacheln und Grösse erscheinen, Host `data.geo.admin.ch`.
2. Bestätigen: Der Download läuft; danach steht in der Paketliste eine Zeile «swissALTI3D 2 m, N Kacheln».
3. Im Sucher am Standort auf einer Kachel: Die Quelle der Höhe nennt «swissALTI3D 2 m, ©swisstopo».
4. «Alle löschen»: Das Gelände fällt auf Copernicus zurück.
