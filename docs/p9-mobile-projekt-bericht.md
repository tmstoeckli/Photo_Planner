# Mobile AR: Projekte vom Desktop, Verdeckung durch Gebäude und Bäume (VIS-006, ADR-0055)

Stand: 2026-12-21. Umgesetzt und abgenommen (Handtest i.O.).

## Geprüft

- Rust-Tests in `pp-mobile`: Verdichten des Umrisses, Abstandsregel, Richtung und Höhenwinkel eines Ziels, Ablehnen fremder Dateien, Verdeckung durch
  Hindernisse zusätzlich zum Gelände.
- Desktop (Testvariante): Export mit zwei Probestandorten (Bern, Interlaken) und zwei Zielen, 20 KB. Bern: Gebäude erfasst, Bäume ohne Daten;
  Interlaken: Gebäude erfasst, Bäume teilweise. Der Knopf steht unter «Projekt» → «Import und Export».
- Telefon-Emulator: Datei über die Dateiauswahl geladen, Umriss als orange Linie, Ziele in der Liste als verdeckt; 222 m neben dem Standort
  «nicht angewandt»; Dialog «Andere Datei laden / Projekt entfernen» erscheint.

## Nicht geprüft

Echtes Gerät, Querformat, die Zielmarken im Kamerabild (im Emulator lagen beide Ziele ausserhalb des Bildes), Zusammenspiel mit geladenem Gelände.

## Handtest

Vorher auf dem Desktop: für Ihren Standort das Grundkarten-Paket (Gebäude) und, für Bäume, das Vegetationspaket laden.

1. Desktop: Projekt mit einem Standort, an dem Sie tatsächlich stehen können, und mindestens einem sichtbaren Ziel. «Projekt» → «Import und Export» →
   «Für das Telefon exportieren …». Die Meldung nennt die Abdeckung je Standort.
2. Datei aufs Telefon kopieren (USB oder wie gewohnt), neue APK installieren, «Projekt …» und die Datei wählen.
3. Am Standort: «Standort «…»: … m entfernt» und «Verdeckung: …». Die orange Linie folgt den Dachkanten und Baumkronen (vorher «Ausrichten»).
4. Die Zielmarke «◎ …» liegt am Ziel; Azimut (oben angezeigter Az plus «rechts» bzw. minus «links») und Entfernung entsprechen der Tabelle
   «Vergleich Standorte × Ziele» am Desktop.
5. Mehr als 60 m weggehen: «Gebäude/Bäume: nicht angewandt», die Ziele bleiben.
