# P2 Etappe 4 – Bericht (Offline-Pakete und Karten)

Auftrag: «Starte Etappe 4» (2026-12-15). Etappenplan: [p2-uebersicht.md](p2-uebersicht.md).

Entscheide des Auftraggebers vom 2026-12-15:

- **Offline-Grundkarte:** Protomaps-Auszug. Relief und Höhenlinien rechnet die App lokal aus dem DEM.
- **DEM-Download:** ja, Copernicus über AWS Open Data, nur nach Bestätigung je Download.
- **Geoid:** weiter später.
- **Testauszug:** laden.

Downloads in dieser Etappe, nur die freigegebenen, gespeichert in `data/offline-test/` (git-ignoriert):

| Paket | Grösse |
|---|---|
| Copernicus N46 E007 | 41,8 MB |
| Copernicus N46 E008 | 42,0 MB |
| Protomaps-Auszug Berner Oberland (46,45–46,75° N, 7,75–8,15° O, bis Zoom 14) | 8,7 MB |
| Schriften | 0,7 MB |

- Die beiden Höhenkacheln sind byte-gleich mit den Kopien in `data/dem/`.
- Neue Anbieter: Protomaps-Builds und die Protomaps-Schriften. Beide stehen im Register auf «open» und werden nicht
  ausgeliefert; die Lizenzentscheide liegen beim Auftraggeber.

**Stand: abgeschlossen.** Handtest vom Auftraggeber am 2026-12-15 bestanden (nach Korrektur der Koordinatenfelder), ADR-0016 freigegeben; Commit und Push freigegeben.

## Anforderungen und Nachweise

| ID | Abnahmekriterium | Umsetzung | Nachweis |
|---|---|---|---|
| OFF-001 | «E2E-Test mit deaktiviertem Netzwerk besteht Kern-UC-01» | Karte, DEM, Schriften, Relief, Suche und Projekte aus lokalen Paketen; Online-Schritte in der Oberfläche als «online» markiert; Karte im Modus «Offline aus Paketen» ohne Online-Zustimmung | `offline_uc01`: Pakete prüfen, DEM nur aus Paketen, UC-01-Terminsuche findet 23./24.06.2027, Eiger mit Höhe in der Grundkarte, Schriften und Relief lokal; Handtest Schritt 9 im Flugmodus |
| OFF-002 | «Unterbrochener Download lässt bestehende Projekte unverändert» | Gebiet, Ebenen (DEM/Grundkarte), Zoomstufe (LOD), Speicherprognose, Fortschritt, SHA-256 je Datei und Paket, MD5-Prüfung gegen den Anbieter, Fortsetzen, Quote, Bereinigung; Übernahme atomar | `interrupted_download_leaves_existing_packages_unchanged_and_resumes` (Abbruch mitten in der Höhenkachel und beim Start der Grundkarte; bestehendes Paket unverändert; Fortsetzen ohne doppelte Bytes); `tampered_package_fails_verification` |
| GEO-001 (Backlog) | Reliefkarte | Schummerung als schaltbare Ebene, online wie offline | `relief`-Einheitentest, Sichtprüfung |
| TER-001 (Backlog) | Höhenlinien, Schummerung aus lokalem DEM; LOD | Höhenlinien je Zoomstufe (500/200/100/50/20 m), Schummerung ab Zoom 8 | wie oben |

Entwurf der Methode: [ADR-0016](adr/0016-offline-pakete.md) (vorgeschlagen).

## Oberfläche

- **Neues Panel «Offline-Pakete»** unter der Rückwärtssuche:
  - **Grundkarte:** Wahl zwischen «Online (OpenFreeMap)» und «Offline aus Paketen»; die Wahl gilt app-weit.
  - **Speicher:** Belegung und Quote, Quote setzen, unvollständige Downloads bereinigen.
  - **Paketliste:** Art, Gebiet, Datenstand und Grösse je Paket, mit «Prüfen» (Prüfsummen) und «Löschen» (mit Rückfrage).
  - **Gebiet herunterladen:**
    - Gebiet: Name und Grenzen; übernehmen aus dem Kartenausschnitt oder 30 × 30 km um den aktiven Standort.
    - Inhalt: Höhenmodell, Grundkarte und deren höchste Zoomstufe (12–15).
    - «Prognose abrufen» zeigt je Eintrag die Aktion (neu, ersetzt, schon vorhanden, keine Daten) und die Grösse,
      dazu die Summe, die Belegung danach, den Stand der Grundkarte und die Server.
    - «Herunterladen …» fragt mit Grösse und Servern nach. Danach zeigt das Panel den Fortschritt, bietet «Abbrechen»
      und meldet das Ergebnis.
- **Karte:**
  - Im Modus «Offline aus Paketen» zeichnet sie einen eigenen Stil mit Gipfeln samt Höhe, Orten, Strassen und Wegen,
    Gewässern, Wald, Fels und Gletschern sowie Grenzen. Ausserhalb der Pakete bleibt der Hintergrund leer.
  - Die Legende nennt die Quelle der Grundkarte.
  - Neue Ebenen «Schummerung (lokal)» und «Höhenlinien (lokal)», Standard aus, wirken online wie offline.
- **Online-Kennzeichnung:** «Online (OpenFreeMap)», «Prognose abrufen» und «Herunterladen» tragen das Zeichen «online».
  Der Zustimmungstext der Online-Karte nennt die Offline-Alternative.

## Technik

- **Neuer Crate `crates/offline` (`pp-offline`):**
  - `store.rs`: Paketspeicher, Manifest, atomare Übernahme, Prüfung, Löschen, Quote, Bereinigung.
  - `pmtiles.rs`: PMTiles v3 lesen, Hilbert-IDs, Auszug planen und schreiben, fortsetzbar.
  - `fetch.rs`: HTTPS mit ureq/rustls, Range-Anfragen, fortsetzbarer Download mit Grössen- und MD5-Prüfung.
  - `jobs.rs`: Prognose und Ausführung; Netz hinter dem Trait `Net`.
  - `copernicus.rs`: Kachelnamen.
  - `relief.rs`: Schummerung und Höhenlinien als PNG.
- **Entwicklungshilfen:** `examples/offline_testdata.rs` lädt den Testauszug. `examples/offline_tileserver.rs` liefert
  die Pakete per HTTP, um den Kartenstil im Browser zu prüfen.
- **Vertrag `DataPackage` v1 additiv erweitert** um `files`, `sourceUrl` und `maxZoom`. Prüfregeln: Summe der Grössen,
  eindeutige relative Pfade, nur HTTPS. Neue Fixtures: 1 gültiges (echtes Manifest des Testauszugs) und 3 ungültige.
  Rust prüft dieselben Dateien (`crates/offline/tests/contracts.rs`).
- **Tauri:**
  - Protokoll `pptiles` mit eigenem Thread je Anfrage.
  - Befehle `offline_status`, `offline_plan`, `offline_download`, `offline_progress`, `offline_cancel`, `offline_verify`,
    `offline_delete`, `offline_cleanup` und `offline_set_quota`.
  - Höhenpakete werden beim Start und nach jedem Download geladen. Selbst importierte Kacheln haben Vorrang und werden
    in der Prognose als «schon vorhanden» gezählt.
  - Die CSP ist um das lokale Protokoll ergänzt.
- **Neue Fehlercodes:** `E_DOWNLOAD`, `E_DOWNLOAD_NOT_FOUND`, `E_DOWNLOAD_BUSY`, `E_CHECKSUM`, `E_PMTILES`, `E_PACKAGE`,
  `E_QUOTA` und `E_RELIEF`.
- **Speicherort:** `%APPDATA%\ch.photoplanner.pro\packages\` (App-Datenordner) mit den Unterordnern `.work` und
  `.trash` sowie der Datei `settings.json`.

## Geänderte und neue Dateien

- **Neu:**
  - `crates/offline/**`
  - `apps/desktop/src-tauri/src/offline.rs`
  - `apps/desktop/src/{offline.ts,offline.test.ts,OfflinePanel.tsx}`
  - `tests/contracts/valid/data-package.basemap.json`, `tests/contracts/invalid/data-package.*.json`
  - `docs/adr/0016-offline-pakete.md`, dieser Bericht
- **Geändert:**
  - `Cargo.toml`, `Cargo.lock`
  - `apps/desktop/src-tauri/{Cargo.toml,tauri.conf.json,src/main.rs,src/dem_store.rs}`
  - `apps/desktop/src/{App.tsx,MapView.tsx,project.ts,style.css}`
  - `packages/contracts/src/data-package.ts`, `packages/contracts/schemas/data-package.v1.schema.json`
  - `docs/{fehlercodes.md,p2-uebersicht.md,adr/README.md,register/data-sources.json}`
  - `THIRD_PARTY_NOTICES.md`, `HANDOVER.md`

## Prüfungen

Lokal am 2026-12-15 über den Endstand:

- `npm run verify`: **alle 6 Schritte grün** (143 s).
- **Rust: 179 bestanden, 0 fehlgeschlagen** (Etappe 3: 169). **Verträge: Vitest 60/60** (vorher 56).
  **Desktop: Vitest 41/41** (vorher 36; `offline.test.ts` 5 Tests, inkl. Koordinatenfelder mit Punkt/Komma). Alle Referenzfälle aus P1 und den Etappen 1–3 grün.
- **App gebaut:** `target/p2/debug/photoplanner-desktop.exe`.
- **Neu in `pp-offline`** (10 Tests):
  - Einheitentests (5): Hilbert-IDs gegen die PMTiles-Spezifikation, Verzeichnis und Kopf hin und zurück,
    Kachelbereich Berner Oberland, Copernicus-Namen, Relief (Schummerung, Höhenlinien, leere Kacheln).
  - `interrupted_download` (2):
    - Abbruch, bestehendes Paket unverändert, Fortsetzen ohne doppelte Bytes, selbst importierte Kachel wird nicht geladen;
    - verändertes Paket fällt bei der Prüfung auf, Quote.
  - `offline_uc01` (1): UC-01 nur aus den Paketen in `data/offline-test/`; ohne Pakete übersprungen.
  - `contracts` (2): dieselben Manifest-Fixtures wie Zod.
- **Echter Download des Testauszugs** mit der App-Logik:
  - Prognose 93 MB in etwa 7 s; Download in 24 s.
  - Alle vier Pakete geprüft. Die MVT-Ebenen entsprechen dem Protomaps-Schema 4.15.2; der Eiger steht in OSM mit 3970 m.
- **Kartenstil im Browser** gegen die echten Pakete geprüft (Testserver, Zoom 12 und 13):
  - Grundkarte, Ortsnamen, «Eiger 3970 m», Schummerung und Höhenlinien zeichnen korrekt.
  - Eine Relief- oder Höhenlinienkachel braucht etwa 10 ms.
  - Die Höhenlinien waren zunächst zu dicht und sind jetzt gröber (siehe ADR-0016).
- **Die laufende App habe ich nicht bedient;** das ist dein Handtest.

## Handtest

Voraussetzungen:
- Die Copernicus-Kacheln N46 E007 und N46 E008 sind wie bisher importiert.
- Ein Projekt mit Männlichen (46,6122 / 7,9416) und Eiger (46,5775 / 8,0053) existiert aus Etappe 3.

1. Laufende App schliessen, dann `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten und das
   Projekt öffnen.
   - Erwartung: Unter der Rückwärtssuche erscheint das Panel **«Offline-Pakete»** mit «Belegt 0 B von 10 GB» und
     «Noch keine Pakete».
2. **Gebiet herunterladen** vorbereiten:
   - Name «Berner Oberland».
   - Süd 46.45, Nord 46.75, West 7.75, Ost 8.15.
   - Höhenmodell und Grundkarte angehakt, «bis Zoom» 14.
   - **«Prognose abrufen»** klicken.
   - Erwartung nach wenigen Sekunden:
     - Die zwei Höhenkacheln stehen als «schon vorhanden» mit dem Zusatz «(selbst importiert)».
     - «Grundkarte 46,45–46,75° N, 7,75–8,15° O (bis Zoom 14, Stand 20261215)» ist **neu**, etwa 9,1 MB (oder ein
       neuerer Stand).
     - «Schriften» sind **neu**, etwa 0,7 MB.
     - Zu laden sind etwa 9,8 MB.
     - Als Server erscheinen copernicus-dem-30m.s3.amazonaws.com, build-metadata.protomaps.dev, build.protomaps.com und
       protomaps.github.io.
3. **«Herunterladen …»** klicken.
   - Erwartung: Eine Rückfrage nennt Grösse und Server. Nach «OK» laufen ein Fortschrittsbalken und die Phase.
   - Nach etwa 5–30 s erscheint «Übernommen: 2 Paket(e). Fertig.». Die Liste zeigt Grundkarte und Schriften mit dem
     Stand 15.12.2026 und der Grösse.
4. Bei beiden Paketen **«Prüfen»** klicken.
   - Erwartung: «✓ Prüfsummen stimmen».
5. Unter **Grundkarte** «Offline aus Paketen» wählen.
   - Erwartung: Die Karte lädt neu, jetzt im Offline-Stil.
   - Im Gebiet erscheinen Orte (Grindelwald, Wengen), Wege, Seen, Gletscher, «Eiger 3970 m» und «Mönch …».
   - Ausserhalb des Gebiets bleibt der Hintergrund hellgrau.
   - Unten rechts steht «© OpenStreetMap · Protomaps (Offline-Paket)».
   - Standorte, Ziele und Sichtlinien sind wie gewohnt da.
6. «Ebenen und Legende» öffnen, **Schummerung (lokal)** und **Höhenlinien (lokal)** einschalten.
   - Erwartung:
     - Das Relief wird plastisch, mit Licht von Nordwest; die Eiger-Nordwand ist dunkel.
     - Braune Höhenlinien erscheinen, bei Zoom 13 im Abstand von 100 m mit kräftigeren 500-m-Linien.
     - Beides erscheint nur, wo Höhenkacheln geladen sind.
     - Beim Wechsel auf «Online (OpenFreeMap)» gibt es beide Ebenen ebenfalls.
7. **Abbruch und Fortsetzen** (OFF-002):
   - Neues Gebiet: Süd 46.50, Nord 46.80, West 9.60, Ost 9.90 (Graubünden), nur **Höhenmodell**.
   - «Prognose abrufen». Erwartung: eine neue Kachel N46 E009 mit etwa 40 MB.
   - «Herunterladen …», bei etwa 30–50 % **«Abbrechen»**.
   - Erwartung:
     - Es erscheint «Abgebrochen. Bereits übernommene Pakete bleiben; der Rest wird beim nächsten Download fortgesetzt.»
     - Die Paketliste ist unverändert.
     - «Belegt …» nennt zusätzlich «unvollständige Downloads».
     - Projekt und Karte sind unverändert.
   - Prognose und Download erneut starten. Erwartung: Der Fortschritt beginnt beim vorherigen Stand, danach
     «Übernommen: 1 Paket(e)».
8. Das Paket N46 E009 **löschen** (Rückfrage bestätigen).
   - Erwartung: Es ist aus der Liste verschwunden; die Belegung sinkt.
   - «Bereinigen» ist nur aktiv, solange unvollständige Downloads da sind.
9. **Ohne Netz** (OFF-001):
   - Grundkarte auf «Offline aus Paketen» lassen, die App schliessen.
   - Windows-**Flugmodus** einschalten (oder WLAN und Kabel trennen), dann die App wieder starten und das Projekt öffnen.
   - Erwartung:
     - Die Karte erscheint wie in Schritt 5.
     - Horizont, Sucher und Sichtlinie funktionieren.
     - Die Rückwärtssuche Männlichen → Eiger 2027 (wie Etappe 3, Schritt 2) liefert wieder Rang 1 am 24.06.2027 um 01:53.
     - «Prognose abrufen» meldet einen Fehler `E_DOWNLOAD` (kein Netz); sonst ändert sich nichts.
   - Danach den Flugmodus ausschalten.
10. Grundkarte auf **«Online (OpenFreeMap)»** zurückstellen.
    - Erwartung: Die gewohnte Online-Karte erscheint; die Wahl bleibt nach einem Neustart erhalten.

## Bekannte Einschränkungen

- **Copernicus:** Es gibt nur ganze 1°-Kacheln (etwa 40 MB je Stück), auch für kleine Gebiete. Das Modell ist ein
  Oberflächenmodell, deshalb zeigen Höhenlinien und Schummerung auch Wald und Gebäude.
- **Grundkarte:**
  - Sie endet an der Gebietsgrenze; jenseits davon erscheint nur der Hintergrund. Für ein grösseres Gebiet wird ein
    weiteres Paket geladen; die App kann mehrere zugleich nutzen.
  - Pro Download gilt höchstens 3° × 3°. Bis Zoom 15 ist der Download etwa viermal so gross wie bis Zoom 14.
- **Offline-Stil:** Er ist bewusst einfach (keine Symbole, keine Hausnummern). Schriften gibt es nur für lateinische
  Zeichen; andere Schriften erscheinen ohne Beschriftung.
- **Ein neuerer Protomaps-Build** ersetzt das alte Paket gleichen Gebiets und Zooms erst nach erfolgreichem Download.
  Eine automatische Aktualisierung gibt es nicht; `expiresAt` bleibt leer.
- **Während eines Downloads** sind Löschen und Bereinigen gesperrt. Die Prognose ist 1:1 an den folgenden Download
  gebunden; eine neue Prognose ersetzt sie.
- **Weitere Kartenebenen** aus GEO-001 (Luftbild, Lichtverschmutzung, Schutzgebiete) und **swisstopo** (GEO-005) sind
  nicht Teil dieser Etappe; sie brauchen jeweils einen Lizenzentscheid.

## Offene Punkte für den Auftraggeber

1. ~~Handtest~~ – bestanden 2026-12-15. Gefunden und behoben: Die Koordinatenfelder nahmen keinen Punkt und kein Komma an (Feld wurde beim Tippen in eine Zahl umgewandelt); jetzt bleiben sie Text bis zur Prüfung.
2. ~~ADR-0016 freigeben~~ – freigegeben 2026-12-15.
3. **Lizenzentscheid** für `protomaps-basemap` (Nutzungsbedingungen der Build-Ablage: Abrufmenge, kommerzielle
   Nutzung) und `protomaps-fonts` (Noto Sans, OFL 1.1). Beide stehen auf «open». Bis dahin funktioniert der Download
   für dich, aber nichts davon wird ausgeliefert.
4. **Neue transitive Lizenzen** durch HTTPS: ISC, BSD-3-Clause, Zlib, CDLA-Permissive-2.0 und Unicode-3.0 (Register,
   `THIRD_PARTY_NOTICES.md`).
5. Commit und Push freigegeben (2026-12-15).

Noch offen bleiben Punkt 3 (Lizenzentscheid Protomaps/Schriften) und Punkt 4 (Bestätigung der neuen transitiven Lizenzen).

## Nächster Schritt

Etappe 5 (Oberfläche: Nachtmodus, Layouts, Sichtkegel, Ortssuche) gemäss [Etappenplan](p2-uebersicht.md#3-vorgeschlagene-etappen).
Vorher braucht es den Geocoding-Entscheid. Start nur auf Auftrag.
