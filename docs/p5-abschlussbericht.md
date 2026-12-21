# P5 – Abschlussbericht: Plattform- und Sicherheitsabnahme (Etappe 8)

Auftrag: «Nächste Etappe starten» (2026-12-19), Entscheid «Plattform- und Sicherheitsabnahme». Exit-Kriterium P5 laut Pflichtenheft: **plattformspezifische Abnahme und Sicherheitsprüfung**.
Etappenplan und Entscheide: [p5-uebersicht.md](p5-uebersicht.md).

**Stand:** Windows-Abnahme und Sicherheitsprüfung sind durchgeführt (Abschnitte 3 und 4). **P5 ist damit nicht vollständig erfüllt:** Mobile AR (VIS-006) ist nicht begonnen,
macOS, Android und iOS konnten nicht geprüft werden, und mehrere Anforderungen sind nur teilweise umgesetzt (Abschnitt 1). Ob P5 so abgenommen wird, entscheidet der Auftraggeber (Abschnitt 6).

## 1. Stand der P5-Anforderungen

| ID | Abnahmekriterium (Pflichtenheft) | Umgesetzt | Nachweis | Status |
|---|---|---|---|---|
| VIS-005 | mindestens drei nicht kollineare Referenzpunkte erlauben prüfbare Kalibrierung; Fehler wird angezeigt | Foto-Overlay, EXIF, Landmarken, Registrierung, Abweichung in Pixeln und Grad (Etappe 1) | [Etappe 1](p5-etappe1-bericht.md), [ADR-0037](adr/0037-foto-kalibrierung.md) | erfüllt; offen: Speichern im Projekt, Ausrichtung in die Planung übernehmen |
| VIS-003 | Präzisions- und Fotomodus verwenden dieselben Koordinaten und Ephemeriden | 3D-Szene mit Relief und Licht aus denselben Richtungen wie der Sucher (Etappe 2) | [Etappe 2](p5-etappe2-bericht.md), [ADR-0038](adr/0038-3d-szene-threejs.md) | **teilweise**: Texturen, Atmosphäre, Kamerafahrten, Gelände-LOD, Hindernisse in 3D offen |
| SEC-002 | fehlerhaftes Plugin beschädigt kein Projekt | WebAssembly-Sandbox, Rechte nur nach Freigabe; Katalog, Wetter, Karte, Rechner; in Suche, Wetter, Karte eingebunden (Etappen 3, 4, 6) | [Etappe 3](p5-etappe3-bericht.md), [4](p5-etappe4-bericht.md), [6](p5-etappe6-bericht.md); `faulty_plugins_leave_the_project_untouched` | erfüllt; offen: Signatur und Vertrieb |
| SRCH-005 | Provider, Modelllauf, Gültigkeitszeit und Lizenzstatus sichtbar (Pflichtenheft zu SRCH-005) | Wunsch → Suchfilter mit lokalem Modell; Interpretation zur Korrektur sichtbar; Modellname angezeigt (Etappe 7) | [Etappe 7](p5-etappe7-bericht.md), [ADR-0042](adr/0042-ki-lokal-wunsch-zu-suchfiltern.md) | **teilweise**: nur lokaler Weg; kein Online-Modell |
| AI-001 | KI nennt fehlende Daten als fehlend und gibt keine unvalidierten Winkel als Fakten aus | Fehlendes bleibt leer, Feld «Unklar»; die KI kann keine Winkel liefern (ignoriert und gemeldet) | `what_the_wish_does_not_say_stays_missing`, `the_ai_cannot_deliver_angles_…` | **teilweise**: Erklärung der Ergebnisse und Online-Modelle mit Kosten- und Datenschutzkontrolle offen |
| VIS-006 | Sensorgenauigkeit, Landmarken-Kalibrierung (Mobile AR) | – | – | **offen** (ADR-07, Android-Werkzeuge, Freigabe) |
| (Exit) Mehrmonitor | Layouts, gelöste Fenster | Sucher, Sichtlinie, Horizont, Zeitleiste (G3) und 3D-Szene, Foto-Overlay, Wetter, Karte (Etappe 5) | [Etappe 5](p5-etappe5-bericht.md), [ADR-0040](adr/0040-weitere-geloeste-fenster.md) | erfüllt |

## 2. Etappen und Commits

| Etappe | Inhalt | ADR | Commit |
|---|---|---|---|
| 1 | Foto-Overlay und Kalibrierung | [0037](adr/0037-foto-kalibrierung.md) | `fc874c0` |
| 2 | 3D-Szene mit Relief und Licht | [0038](adr/0038-3d-szene-threejs.md) | `79943fe` |
| 3 | Plugins als WebAssembly-Module (Katalog, Wetter) | [0039](adr/0039-plugins-webassembly.md) | `436f986` |
| 4 («3b») | Plugins in Himmelssuche und Wetterbereich | – | `2568f85` |
| 5 («5b») | Mehrmonitor: weitere gelöste Fenster | [0040](adr/0040-weitere-geloeste-fenster.md) | `1e48421` |
| 6 («5c») | Plugins: Karten- und Rechner-Provider | [0041](adr/0041-plugins-karte-rechner.md) | `66c5473` |
| 7 | KI-Assistent: Wunsch → Suchfilter, lokales Modell | [0042](adr/0042-ki-lokal-wunsch-zu-suchfiltern.md) | `b3fd9b6` |
| 8 | Plattform- und Sicherheitsabnahme (dieser Bericht) | – | dieser Commit |

**Neue Bibliotheken in P5:** Three.js (Etappe 2, ADR-0038) und wasmtime (Etappe 3, ADR-0039); sonst keine. **Neue Datenanbieter in P5:** keine. Die KI spricht nur mit dem eigenen Rechner.

## 3. Sicherheitsprüfung

### 3.1 Festgeschriebene Angriffsfläche (neu, dauerhaft)

`apps/desktop/src-tauri/tests/security_surface.rs` (9 Tests, laufen in `cargo test --workspace` und damit in `npm run verify`) liest Quelltext und Konfiguration und schlägt an,
sobald etwas Neues dazukommt, das hier nicht bewusst eingetragen ist:

| Prüfung | Festgeschrieben |
|---|---|
| Netzverbindungen in Rust | nur `crates/offline/src/fetch.rs` (Datenpakete), `plugins.rs` (freigegebene Hosts), `ai.rs` (eigener Rechner); sonst weder `ureq`, `reqwest`, `hyper`, `std::net`, Sockets |
| HTTP-Bibliothek | nur in den Cargo.toml von `offline` und der Desktop-App |
| Sandbox, Provider, Manifest, KI-Kern | weder Netz noch Prozesse, Dateien, Umgebung noch `unsafe`; die Plugin-Ablage öffnet keine Verbindung und startet nichts |
| Plugin-Importe | genau zwei Funktionen (`pp.log`, `pp.http_get`), keine WASI-Anbindung |
| Oberfläche | kein `fetch`, `XMLHttpRequest`, `WebSocket`, `EventSource`, `sendBeacon`, `eval`, `new Function`, `dangerouslySetInnerHTML`; Web-Adressen nur zu OpenFreeMap (Karte), OSM/Protomaps (Namensnennung), eigenes Kartenprotokoll, Vorgabe `127.0.0.1` |
| Inhaltsrichtlinie (CSP) | `default-src 'self'`; `connect-src` und `img-src` genau mit den bekannten Quellen; keine `unsafe-eval`, keine Skriptquellen ausser `'self'`; Modellserver und Plugin-Hosts stehen nicht darin |
| Fensterrechte | weder Dateisystem, Shell, HTTP, Prozess, Öffner, Zwischenablage noch Benachrichtigung; gelöste Fenster dürfen keine Fenster erzeugen |
| `unsafe` | verboten in allen Crates ausser `pp-keystore` (vier Systemaufrufe, ADR-0032, `deny` statt `forbid`); `unsafe` steht in genau einer Quelldatei |
| KI-Adresse | beide KI-Befehle prüfen die Adresse vor jeder Verbindung; keine Weiterleitungen |

Beim ersten Lauf hat die Prüfung den Sonderfall `pp-keystore` gemeldet (keine geerbten Lint-Regeln). Das ist eine bekannte, dokumentierte Ausnahme und jetzt ausdrücklich festgeschrieben.

### 3.2 SEC-001 zur Laufzeit (Handmessung 2026-12-19)

Debug-App ohne Projekt gestartet (30 s), danach Verbindungen der App und ihrer WebView2-Unterprozesse gelesen und Prozesse beendet:
Der Prozess `photoplanner-desktop.exe` selbst hatte **keine** Verbindung nach aussen; im DNS-Zwischenspeicher fanden sich keine Namen von OpenFreeMap, Open-Meteo, CelesTrak oder Copernicus.
Nach aussen sprach nur der Browserprozess der Microsoft-WebView2-Laufzeit (Microsoft-Adressen im Bereich 40.99.x und 40.101.x, Port 443); das ist Verhalten der Laufzeitkomponente und nicht von App-Code, und die App kann es nicht abstellen. Wohin genau, lässt sich ohne Netzmitschnitt nicht belegen.
Hinweis: Die Einstellung der Grundkarte (online oder offline) steht im Profil des Benutzers; bei dieser Messung wurde keine Karte geladen.

### 3.3 Plugin-Isolation (SEC-002)

Unverändert gültig und getestet (`plugin_sec002.rs`, 33 Tests): Endlosschleife, Absturz, Speicher, grosse Antworten, Dateizugriff im Modul, fremde Importe, manipulierte Module, beschädigter Zustand, Pfade ausserhalb der Ablage,
Antworten ausser Bereich, falsche Art, Rechte nur nach Freigabe, Planungswerte nur nach Anfrage und Freigabe. Das Projekt bleibt in allen Fällen unverändert.

### 3.4 Befunde

| Nr. | Befund | Bewertung | Umgang |
|---|---|---|---|
| S-1 | Eigene Befehle der App sind für alle lokalen Fenster erreichbar (Tauri 2 ohne App-Manifest); gelöste Fenster haben dadurch mehr Befehle als nötig | mittel, nur lokale Fenster der App | angenommen, [ADR-0040](adr/0040-weitere-geloeste-fenster.md); Schutz über Inhaltsrichtlinie, keine fremden Quellen, kein `eval` (3.1) |
| S-2 | Ein Rechner-Plugin mit Planungswerten **und** Netzfreigabe kann Standort, Kamerahöhe, Zeit und Ziel an die freigegebenen Hosts senden | bewusst, Freigabe ist ausdrücklich | angenommen, [ADR-0041](adr/0041-plugins-karte-rechner.md); Freigabetext nennt es |
| S-3 | Plugins sind nicht signiert; die Prüfsumme im Manifest schützt vor versehentlicher Veränderung, nicht vor einem böswilligen Autor | mittel | offen (Signatur und Vertrieb); Rechte begrenzen den Schaden |
| S-4 | `style-src 'unsafe-inline'` in der Inhaltsrichtlinie (Kartenbibliothek und React brauchen Inline-Stile) | gering | angenommen; Skripte bleiben auf `'self'` |
| S-5 | **Rust-Abhängigkeiten gegen RustSec geprüft** (`cargo audit` 0.23.0, 1663 Hinweise, 517 Pakete in `Cargo.lock`, 2026-12-19): **0 Schwachstellen**, 2 Warnungen «nicht mehr gepflegt»: `chrono` 0.4.46 (RUSTSEC-2026-0543) und `chrono-tz` 0.10.4 (RUSTSEC-2026-0555), kein Ersatz verfügbar. `npm audit` meldet 0 Schwachstellen | niedrig | **erledigt**; Warnungen im Backlog beobachten |
| S-6 | KI-Adresse `localhost` wird vom Betriebssystem aufgelöst; ein manipulierter Rechner (Hosts-Datei) könnte sie umlenken | gering, setzt lokalen Zugriff voraus | angenommen; `127.0.0.1` ist die Vorgabe |
| S-7 | Die WebView2-Laufzeit verbindet sich selbst mit Microsoft (3.2) | gering | angenommen; nicht beeinflussbar |

## 4. Plattformabnahme Windows

| Prüfung | Ergebnis |
|---|---|
| System | Windows 11 Pro 10.0.26300, WebView2 159.0.4402.70 |
| Gesamtprüfung `npm run verify` | **6 von 6 grün** (Bau, Format, Clippy mit `-D warnings`, Rust-Tests, Typen und Vitest und Schema-Drift und Lizenzregister, `npm audit`) |
| Debug-App | gebaut und gestartet (3.2); Handtests aller Etappen 1 bis 7 vom Auftraggeber bestanden |
| Release-App (`tauri build --no-bundle`) | gebaut in 11 min 22 s; `photoplanner-desktop.exe` 36,7 MB (35 MiB) |
| Installationspaket (NSIS) | **nicht gebaut**: Tauri müsste dafür das NSIS-Werkzeug herunterladen (Freigabe nötig); `tauri.conf.json` ist auf `nsis` eingestellt |
| macOS, Android, iOS | **nicht geprüft**: kein Gerät, kein Mac, keine Android-Werkzeuge in dieser Umgebung |

### Release-Check (Pflichtenheft 17)

| Punkt | Nachweis |
|---|---|
| Offline-Test | `uc01_runs_from_offline_packages_only` (Rückwärtssuche aus Offline-Paketen); SEC-001-Messung 3.2; Pakete mit Prüfsumme und Fortsetzen (`interrupted_download`) |
| Datenmigration | `version_1_database_is_migrated_without_loss`, `newer_database_is_not_opened` |
| Backup-Restore | `safety_sync.rs` (16 Tests; P4 Etappe 8) |
| Performanceprofil | **Messreihe Windows, Release-Build, 2026-12-19/20** (Grafikkarte NVIDIA RTX 2060 SUPER, Bildschirm 60 Hz, App über den Debug-Anschluss von WebView2 gesteuert, Beispiel «Grindelwald → Eiger»). **Suchkern** (Copernicus-Kacheln, Release): 12 Monate Mond 0,61 s; 120 Monate einzeln gerechnet (wie der Auftrag in der App) Mond 7,2 s, Sonne 4,0 s, längster Monat 0,12 s; Suite `synthetic_search` 0,45 s. **3D-Szene:** Geländegitter je Aufruf 21 bis 28 ms (normal, 5 bis 80 km) und 53 bis 62 ms (feines Gitter); beim Ziehen in Vogelperspektive und «Frei umsehen», auch bei feinem Gitter, 80 km und Präzisionsansicht, 60,0 Bilder/s, 95. Perzentil 16,8 ms (gleich wie im Leerlauf; durch die 60 Hz des Bildschirms begrenzt, die Grenze der Szene ist damit nicht ermittelt). **Karte:** 60 Bilder/s bei Ziehen und Zoomen, 95. Perzentil 16,8 ms, ohne Plugin-Objekte. **App-Start** (3 Läufe): Hauptfenster nach 47 bis 656 ms (erster Lauf kalt; Fensterhandle, nicht erstes Bild); Arbeitsspeicher App 231 bis 232 MB, WebView2 628 bis 668 MB. **Nachtrag 2026-12-20 (nach der Abnahme):** Karte mit 200 Plugin-Objekten (Höchstzahl, die die App anfordert; ein Plugin mit mehr wird abgewiesen, getestet mit 500): Plugin-Aufruf 8 ms, Ziehen und Zoomen 60 Bilder/s, 95. Perzentil 16,8 ms, grösster Abstand 17,4 ms; 120-Monate-Auftrag über die Oberfläche (Mond, Beispiel Eiger, 2027 bis 2036): in 1,3 s fertig (Abfrage alle 250 ms, 120/120 Monate). Das Testplugin und der Testauftrag wurden danach wieder entfernt. **Nicht gemessen**: schwächere Grafik, Mehrmonitor-Last, Karte mit Linien und Flächen statt Punkten |
| Plattformspezifische visuelle Kontrolle | Handtests des Auftraggebers je Etappe, nur Windows |

## 5. Abweichungen und offene Punkte

1. **VIS-006 Mobile AR** nicht begonnen (ADR-07, Android-Werkzeuge, Freigabe nötig).
2. **Plattformen** macOS, Android, iOS ungeprüft; iOS ist laut Entscheid ohnehin zurückgestellt.
3. **Installationspaket** (NSIS) braucht eine Freigabe für den Tauri-Download; `cargo audit` ist erledigt (S-5).
4. **Performanceprofil**: Messreihe liegt vor (Abschnitt 4, Nachtrag nach der Abnahme); offen bleiben schwächere Grafikkarten, Mehrmonitor-Last und Plugin-Karten mit Linien und Flächen.
5. Teilweise umgesetzt: VIS-003 (Texturen, Atmosphäre, Kamerafahrten), VIS-005 (Speichern im Projekt), AI-001 (Erklärungen, Online-Modelle), SEC-002 (Signatur, Vertrieb).

## 6. Entscheid des Auftraggebers

Entschieden am 2026-12-20: **(a) P5 ist abgenommen**, mit den Punkten 1 bis 5 aus Abschnitt 5 als dokumentiertem Restumfang (Backlog). **(b)** Die offenen Teile des Performanceprofils (Karte mit Plugin-Objekten, Auftrag über die Oberfläche) sind danach gemessen und in Abschnitt 4 nachgetragen. Mobile AR (Punkt 1) wird als Phase P6 geführt, begonnen am 2026-12-20 ([Übersicht](p6-uebersicht.md)).
