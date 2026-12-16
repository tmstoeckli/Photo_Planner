# ADR-0018: Fotorechner – gemeinsame Rechenbasis, Formeln und Zubehörprofile

Status: **Vorgeschlagen** (P3 Etappe 1, 2026-12-15; Freigabe durch den Auftraggeber ausstehend)

Bezug: CAL-001…005, CAM-002; baut auf [ADR-0014](0014-kamera-objektivprofile.md) auf.

## Kontext

P3 Etappe 1 verlangt Rechner für Schärfentiefe und Fokus, Belichtung und ND, Astrobelichtung, Panorama,
Zeitraffer und Speicher. Sie sollen dieselbe Grundlage lesen (Projekt, Kamera, Standort, Zeit), damit ein
Objektivwechsel alle Ergebnisse gemeinsam ändert (CAL-005), und mehrere Kamera-Objektiv-Kombinationen
sollen im selben Projekt vergleichbar sein (CAM-002).

Entscheide des Auftraggebers vom 2026-12-15 (siehe [p3-uebersicht.md](../p3-uebersicht.md)):

- Zerstreuungskreis **Sensordiagonale ÷ 1500**, einstellbar;
- **vollständige NPF-Regel** als Vorgabe, 500er-Regel zum Vergleich, Sternpunkt-Toleranz einstellbar;
- Zubehör: Telekonverter, ND- und Polfilter, Filterhalter, Stativ und Kopf, Startracker, Adapter;
  generische Aufnahmeprofile je Fotoart, alles einstellbar.

## Entscheid

### 1. Ein Rechenkern, ein Aufruf

- Neuer Crate **`pp-calc`**. `calculate(PhotoCalcRequest)` rechnet **alle Rechner für alle Kombinationen** in
  einem Durchgang und liefert eine `CalculationResult`-Hülle (Methode, Unsicherheit, Version).
- Eingaben: je Kombination das `CameraRig` mit den Profilen, auf die es verweist; die Einstellungen
  `PhotoCalcSettings`; Breite des aktiven Standorts, Sucherausrichtung (Azimut/Höhe) und Zeit der Variante.
- Brennweite, Bildwinkel und Aufnahmefenster stammen aus `pp_photo::field_of_view` – derselben Funktion wie
  Sucher und Kamera-Panel. Daraus folgt die Konsistenz (CAL-005).
- Fehlt etwas, wird **nur der betroffene Rechner** als «nicht berechenbar» mit Grund gemeldet
  (`Section::Unavailable`). Fehlende, aber verzichtbare Daten erscheinen als Hinweis.
- Die Oberfläche rechnet nichts Fachliches; sie stellt Eingaben zusammen und zeigt die Ergebnisse.

### 2. Ablage

- **Zubehör und Aufnahmeprofile** sind neue Arten von `EquipmentProfile` v1 (additiv): `FILTER`,
  `FILTER_HOLDER`, `SUPPORT` (Stativ, Kopf, beides, Panoramakopf), `STAR_TRACKER`, `ADAPTER`,
  `SHOOTING_PROFILE`. Damit gelten Bibliothek, Import/Export, Kopie im Projekt und Schreibschutz für
  mitgelieferte Profile wie in ADR-0014.
- Kameraprofile erhalten optionale Felder für die Rechner: Gewicht, kürzeste/längste Zeit, Dynamikumfang,
  RAW-/JPEG-Grösse, Pause zwischen Aufnahmen. Objektiv, Konverter, Halter, Stativ, Tracker, Adapter: Gewicht.
- **`CameraRig`** (additiv): `accessoryIds` (höchstens 20, ohne Wiederholungen) und `shootingProfileId`.
  Ein Adapter-Faktor ist wie der Konverter bereits in `focalLengthMm` enthalten. `Project` prüft, dass jede
  ID als Kopie passender Art vorliegt.
- **`PhotoCalcSettings` v1** (neu) liegt als `Project.photoCalc` im Projekt und gilt für alle
  Kombinationen. Ein Aufnahmeprofil wird beim Wählen **als Kopie** in die Einstellungen übernommen
  (ISO, Zeit, Blende, Weissabgleich, Format, Intervall, Fokus) – wie Profile ins Rig.
- **Kombinationen** sind die `cameraRigs` des Projekts; die aktive steht zuerst. Varianten (`Scenario`)
  bleiben unverändert; verweist eine auf eine entfernte Kombination, verliert sie den Bezug.

### 3. Formeln, Einheiten, Grenzfälle

Distanzen an der Schnittstelle in Meter, Brennweiten und Sensormasse in Millimeter, Pixelabstand in µm,
Zeiten in Sekunden, Winkel in Grad.

**Schärfentiefe (CAL-001)** – dünne Linse, Distanzen ab der Sensorebene, Pupillenmassstab 1:

| Grösse | Formel |
|---|---|
| Zerstreuungskreis c | Diagonale des Aufnahmefensters (Sensor ÷ Crop, ohne Bildformat-Beschnitt) ÷ 1500, oder fester Wert |
| Hyperfokaldistanz H | f²/(N·c) + f |
| Nahpunkt | s·(H − f)/(H + s − 2f); bei Fokus ∞: H − f |
| Fernpunkt | s·(H − f)/(H − s) für s < H, sonst ∞ |
| Fokus-Stacking | Nahpunkt jeder Position = Fernpunkt der vorigen − Überlappung × Tiefe; s = d·(H − 2f)/(H − f − d); ab d ≥ H − f genügt H |
| Beugung | Airy-Scheibe 2,44·λ·N mit λ = 550 nm; Hinweis, wenn grösser als c |

- f ist die **wirksame** Brennweite (Konverter, Adapter, Fokus-Breathing).
- N ist die **eingestellte** Blende, wie die Kamera sie anzeigt. Mit Konverter ist das bereits die wirksame
  Blende; ist sie offener als Objektiv × Konverter × Adapter, kommt ein Hinweis.
- Fokus «wie Kamera» nimmt das Fokusfeld des Kamera-Panels; leer heisst ∞.
- Grenzfälle:
  - Fokus ≤ 1,05·f wird abgelehnt.
  - Ab einem Abbildungsmassstab von 1:10 erscheint ein Hinweis «Nahbereich, nur Richtwert».
  - Fokus-Stacking: höchstens 500 Positionen.

**Belichtung (CAL-002):**

| Grösse | Formel |
|---|---|
| Lichtwert | EV₁₀₀ = log₂(N²/t) − log₂(ISO/100) |
| Mit Filtern | t' = t · 2^(Summe der Stufen) |
| Gleichwertig | t' = t · (N'/N)² · (ISO/ISO') |
| HDR | tₖ = t' · 2^(k·Δ), k = −(n−1)/2 … (n−1)/2 |
| Empfohlene HDR-Anzahl | ⌈(Szene − Kamera)/Δ⌉ + 1 |

- Grauverlaufsfilter zählen nicht zur Zeit.
- Kamerazeiten werden in Drittelstufen (1/8000 … 30 s) angegeben, wenn die Zeit höchstens ⅙ Stufe abweicht.
- Länger als die längste Kamerazeit (Profil, sonst 30 s) heisst **Bulb**.
- Abnahme: 1/125 s × 2¹⁰ = **8,192 s**.

**Astro (CAL-003):**

| Grösse | Formel |
|---|---|
| NPF vollständig (Vorgabe) | t = k·(16,856·N + 0,0997·f + 13,713·p)/(f·cos δ) |
| NPF vereinfacht | (35·N + 30·p)/f |
| 500er-Regel | 500/f₃₅ mit f₃₅ = f · 43,27/Diagonale |
| Sternspur | ω·t·cos δ · f / p [px], ω = 2π/86 164,0905 s |
| Deklination aus dem Sucher | sin δ = sin φ·sin h + cos φ·cos h·cos A |
| Bildfeldrotation | ω·cos φ·cos A / cos h |
| Startracker | Drift π·PE/P [″/s]; zulässig ist die Sternbewegung, die NPF ohne Nachführung erlaubt |
| Sequenz | n·t + (n − 1)·Pause; Drehung 360°·Dauer/Sterntag |

- NPF nach F. Michaud (2010). p ist der Pixelabstand aus dem Kameraprofil (Sensorbreite ÷ Pixel), sonst aus
  den Einstellungen, sonst angenommen: p = √(Sensorbreite · Sensorhöhe ÷ 24 MP) (Vollformat 6,0 µm,
  MFT 3,1 µm). Die Annahme (Handtest 2026-12-16: generische Profile sollen NPF zeigen) wird gemeldet und als
  «Annahme 24 MP» gekennzeichnet; mehr Pixel ergäben eine kürzere Zeit.
- k ist die einstellbare Sternpunkt-Toleranz.
- |δ| wird für cos δ auf 89° begrenzt.
- Die Sucherausrichtung ist scheinbar, also mit Refraktion; der Fehler ist für die Rechner vernachlässigbar.
- Bildfeldrotation:
  - gilt für eine feste oder azimutal nachgeführte Kamera;
  - wird über |h| > 88° nicht ausgegeben;
  - über lange Sequenzen wird mit der Rate zum Startzeitpunkt gerechnet.
- Grenzfälle:
  - Ohne Pixelzahl im Profil und ohne Einstellung gelten die angenommenen 24 MP (Hinweis), auch für den Speicher.
  - Ohne Standort oder Ausrichtung gilt δ = 0° (kürzeste Zeit), mit Hinweis.

**Panorama, Zeitraffer, Speicher (CAL-004):**

| Grösse | Formel |
|---|---|
| Spalten bzw. Zeilen | 1, wenn der Bereich ins Einzelbild passt, sonst ⌈(W − w)/(w·(1 − ü))⌉ + 1; Ring 360°: ⌈360/(w·(1 − ü))⌉ |
| Ergebnisgrösse | Bereich × Pixel je Grad in der Bildmitte (zylindrisch, Schätzung) |
| Zeitraffer | Bilder = ⌈Videodauer·Bildrate⌉; Aufnahmedauer = (Bilder − 1)·Intervall + Belichtung |
| Speicher | Bilder × Dateigrösse |

- Zeitraffer, **unmöglich** (Rechner meldet «nicht berechenbar»):
  - Intervall < Belichtung;
  - Intervall < Belichtung + Speicherpause (wenn das Profil sie kennt).
- Speicher:
  - Dateigrösse aus dem Profil, sonst geschätzt: RAW 14 bit unkomprimiert, 1,75 Byte/Pixel (obere Grenze);
    JPEG 0,4 Byte/Pixel.
  - Ohne Dateigrösse und Pixelzahl wird mit den angenommenen 24 MP geschätzt (Hinweis).
  - 1 GB = 10⁹ Byte, wie bei Speicherkarten.

**Traglast (CAM-002):**

- Kamera-Paket = Kamera + Objektiv + Konverter + Adapter + Filterhalter.
- Ein Stativ trägt zusätzlich Köpfe und Startracker.
- Fehlende Gewichte werden aufgezählt; die Last ist dann eine Untergrenze.

### 4. Mitgelieferte Profile

Generisch und ohne Marken, schreibgeschützt, Herkunft «mitgeliefert, ungeprüft»:

| Art | Profile |
|---|---|
| Filter | ND 3, ND 6, ND 10 (Nennwert; ND1000 = 9,97 Stufen), Polfilter ≈ 1,5 Stufen, Grauverlauf 3 Stufen |
| Halter, Stativ, Kopf | Filterhalter 100 mm mit 3 Steckplätzen; Stativ mit Kugelkopf; Panoramakopf |
| Startracker | Traglast 3 kg, periodischer Fehler unbekannt |
| Adapter | ohne Optik (1,0×); Speedbooster 0,71× |
| Aufnahmeprofile | Landschaft, Mond (Looney-11), Milchstrasse, Sternspuren, Zeitraffer |

Die festen IDs sind `5a0e1c00-…-0000000000{40…74}`.

## Konsequenzen

- Ältere Projekte, Rigs und Profildateien bleiben gültig. Es gibt keine neue Schemaversion und keine
  Datenbankmigration, denn die Profile liegen als JSON in der bestehenden Tabelle.
- **Ältere Programmversionen** können Bibliotheken oder Projekte mit den neuen Profilarten nicht lesen
  (unbekannte Art).
- Faustregeln bleiben Faustregeln. NPF, 500er-Regel, c = d/1500 und Nennwerte von Filtern und Brennweiten
  liegen in der Praxis um einige Prozent daneben; die Oberfläche zeigt die Methode.
- Nicht abgebildet, später additiv möglich:
  - Pupillenmassstab und Abstand Sensor–Hauptebene;
  - Fisheye-Projektion;
  - Zenit/Nadir-Planung im Kugelpanorama;
  - Polausrichtungsfehler des Trackers;
  - Akkulaufzeit;
  - Rechner-Einstellungen je Variante statt je Projekt.
