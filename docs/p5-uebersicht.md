# P5 – Übersicht: 3D, KI, Plugins, Mobile AR, Plattform- und Sicherheitsabnahme

Stand: 2026-12-20 (**P5 abgenommen** mit dokumentiertem Restumfang, siehe [Abschlussbericht](p5-abschlussbericht.md)). Quelle der Anforderungen: Pflichtenheft (Zielphase P5, MUSS). P4 ist abgenommen ([Abschlussbericht](p4-abschlussbericht.md)).
Exit-Kriterium P5 laut Pflichtenheft: **plattformspezifische Abnahme und Sicherheitsprüfung**.

## 1. Anforderungen in P5

| ID | Thema | Abnahmekriterium (Pflichtenheft) | Stand |
|---|---|---|---|
| VIS-005 | Foto-Overlay und Kalibrierung: Import eigener Bilder, EXIF, Landmarken, Registrierung, Overlay, Abweichungen in Pixeln/Grad | mindestens drei nicht kollineare Referenzpunkte erlauben prüfbare Kalibrierung; Fehler wird angezeigt | **Etappe 1 umgesetzt** ([Bericht](p5-etappe1-bericht.md)) |
| VIS-003 | 3D-Szenen und Licht | Präzisions- und Fotomodus verwenden dieselben Koordinaten und Ephemeriden | **Etappe 2 teilweise umgesetzt** (Relief und Licht, [Bericht](p5-etappe2-bericht.md)); Texturen, Atmosphäre, Kamerafahrten offen |
| SEC-002 | Plugins: versionierte Schnittstellen für Karten-, Wetter-, Katalog-, Rechnerprovider; Rechtebeschränkung und Fehlerisolation | fehlerhaftes Plugin beschädigt kein Projekt | **Etappen 3 und 4 umgesetzt** für Katalog und Wetter ([Bericht 3](p5-etappe3-bericht.md), [Bericht 4: Einbindung in Suche und Wetter](p5-etappe4-bericht.md)); Karten- und Rechner-Provider in Etappe 6 ([Bericht](p5-etappe6-bericht.md)) |
| SRCH-005 / AI-001 | Natürlichsprachliche Planung, Hybrid-KI (KI erfindet keine Ephemeriden) | – | Wunsch → Suchfilter mit lokalem Modell umgesetzt ([Bericht](p5-etappe7-bericht.md)); offen: Online-Anbieter, Erklärung der Ergebnisse |
| VIS-006 | Mobile AR | Sensorgenauigkeit, Landmarken-Kalibrierung | offen; **ADR-07**; Android zuerst, iOS erst mit Mac |
| (Exit) | Mehrmonitor (**umgesetzt**, [Bericht](p5-etappe5-bericht.md)), plattformspezifische Abnahme, Sicherheitsprüfung | – | Mehrmonitor abgenommen, übrige Abnahmen offen |

## 2. Entscheide des Auftraggebers (2026-12-19)

| Frage | Entscheid |
|---|---|
| Erste Etappe | **Foto-Overlay (VIS-005)**: baut auf Sucher, EXIF und Landmarken auf, braucht keine neue Bibliothek und keinen Download |
| Mobile AR (VIS-006) | **zuletzt, Android zuerst**; iOS wird zurückgestellt, bis ein Mac zur Verfügung steht |
| Landmarken im Foto | **im Foto anklicken, Gipfel aus den Kartenpaketen wählen** (oder Koordinaten eingeben) |

Entscheide vom 2026-12-19 zu Etappe 2: **Three.js** (ADR-03), Umfang **Relief und Licht**.
Entscheide vom 2026-12-19 zu Etappe 3: **WebAssembly (wasmtime)**, Providerarten **Katalog und Wetter**.

## 3. Etappenplan

| Etappe | Inhalt | Vorab nötig |
|---|---|---|
| 1 | VIS-005 Foto-Overlay und Kalibrierung | – (ADR-0037) |
| 2 | VIS-003 3D-Szene: Relief und Licht (Three.js, ADR-0038) | erledigt; Folgeetappe Texturen/Atmosphäre/Kamerafahrten offen |
| 3 | SEC-002 Plugins: WebAssembly, Katalog und Wetter (ADR-0039) | erledigt; Folgeetappe Karten-/Rechner-Provider und Einbindung in die App offen |
| 3b | Plugins in die App einbinden (Himmelssuche, Wetterbereich) | erledigt ([Bericht](p5-etappe4-bericht.md), als vierte Arbeitsetappe gezählt) |
| 4 | SRCH-005 und AI-001 | umgesetzt mit lokalem Modell (ADR-0042, als Etappe 7 gezählt), Handtest bestanden ([Bericht](p5-etappe7-bericht.md)); Online-Anbieter und Erklärungen offen |
| 5 | VIS-006 Mobile AR (Android) | ADR-07; Android-Toolchain, Freigabe |
| 5b | Mehrmonitor: 3D-Szene, Foto-Overlay, Wetter und Karte als gelöste Fenster (ADR-0040) | erledigt, Handtest bestanden ([Bericht](p5-etappe5-bericht.md)) |
| 5c | Plugins: Karten- und Rechner-Provider (ADR-0041) | erledigt, Handtest bestanden ([Bericht](p5-etappe6-bericht.md)) |
| 6 («8») | Plattform- und Sicherheitsabnahme, Abschlussbericht | Windows und Sicherheitsprüfung durchgeführt, `cargo audit` ohne Schwachstellen, Messreihe, abgenommen 2026-12-20 ([Abschlussbericht](p5-abschlussbericht.md)); macOS/Android/iOS, Mobile AR, NSIS offen (Backlog) |

Die Reihenfolge nach Etappe 1 kann der Auftraggeber ändern.
