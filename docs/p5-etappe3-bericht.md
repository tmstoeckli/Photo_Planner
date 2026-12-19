# P5 Etappe 3 – Bericht (Plugins, SEC-002: Katalog und Wetter)

Auftrag: «Nächste Etappe starten» (2026-12-19). Plan und Entscheide: [p5-uebersicht.md](p5-uebersicht.md). Methode: [ADR-0039](adr/0039-plugins-webassembly.md) (**angenommen**).
Schnittstelle für Plugin-Entwickler: [plugin-schnittstelle.md](plugin-schnittstelle.md).

## Entscheide

| Frage | Entscheid |
|---|---|
| Ausführung | **WebAssembly (wasmtime)**, neue Bibliothek freigegeben |
| Providerarten | **Katalog und Wetter** |

Keine Daten-Downloads, kein Datenanbieter, kein Netzzugriff in Tests (Netz nur über eine Nachbildung). Neue Bibliothek: `wasmtime` 51.0.2 (Apache-2.0 WITH LLVM-exception) mit rund 27 Crates derselben Familie,
`wat` nur für Tests und das Beispiel; im Lizenzregister (Transitivlizenzen mit der ADR-Freigabe am 2026-12-19 bestätigt). `ureq` (schon im Bestand) macht den Netzabruf der App.

## Was die Etappe kann

Einstellungen → «Plugins»: Plugin-Ordner installieren (es bleibt **ausgeschaltet und ohne Freigaben**), ein- und ausschalten, jeden angefragten Host einzeln freigeben, entfernen, Katalogsuche und
Wetterprognose ausprobieren. Plugins laufen nur auf Knopfdruck. Fehlerhafte Plugins werden mit einer verständlichen Meldung abgewiesen; ein veränderter oder unlesbarer Plugin-Ordner erscheint mit seinem Problem in der Liste.

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| SEC-002 versionierte, dokumentierte Schnittstelle | Schnittstelle Version 1, Manifest, ABI, Katalog- und Wetterprovider | [plugin-schnittstelle.md](plugin-schnittstelle.md); `a_wrong_interface_version_is_refused`, `bad_manifests_are_refused` |
| SEC-002 Rechtebeschränkung | nur `pp.log`/`pp.http_get`; Netz nur HTTPS zu freigegebenen Hosts; neues Plugin aus und ohne Freigaben; freigebbar nur Angefragtes | `a_module_that_wants_file_access_is_refused`, `network_only_to_granted_hosts_over_https`, `a_new_plugin_is_off_and_has_no_rights…`, `a_corrupt_state_file_means_off_and_no_rights`, `ids_cannot_escape_the_store_folder` |
| SEC-002 Fehlerisolation | Treibstoff, 32 MB Speicher, frische Instanz je Aufruf, Antwortprüfung | `an_endless_loop_is_stopped…`, `a_crash_is_reported_not_propagated`, `memory_beyond_the_limit…`, `growing_memory_past_the_limit…`, `an_answer_outside_the_plugin_memory…`, `every_call_starts_fresh`, `nonsense_catalog_values…`, `a_forecast_is_checked…` |
| **Abnahme «Fehlerhaftes Plugin beschädigt kein Projekt»** | Plugins haben keinen Weg zu Projekten; sieben fehlerhafte Plugins laufen, das Projekt bleibt byte-genau gleich | `faulty_plugins_leave_the_project_untouched` (Projektdatenbank vor und nach jedem Versuch) |
| SEC-001 keine Übertragung ohne Freigabe | Netz nur zu freigegebenen Hosts; Plugins nur auf Knopfdruck; Hinweis in der Oberfläche | `network_only_to_granted_hosts…`; Handtest 7 |
| MET-004 keine Werte jenseits des Horizonts | Punkte ausserhalb `issued…validTo` werden abgewiesen, fehlende Werte bleiben leer | `a_forecast_is_checked_for_validity_and_ranges` |

Kern: 27 Tests (`crates/plugin/tests/plugin_sec002.rs`) und 1 Einheitentest; Oberfläche: `plugins.test.ts` (10 Tests). Sichtprüfung der Oberfläche im Browser mit nachgebildeten Befehlen
(Freigabe, Suche, Fehlermeldung, unbrauchbares Plugin).

## Handtest

Beispiel-Plugins: `tests/reference/plugins/` (im Repository; Dateidialog «Plugin installieren …», Ordner wählen, z. B. `C:\Projekte\Photo_Planner\tests\reference\plugins\beispiel.katalog`).

| Nr. | Schritt | Erwartung |
|---|---|---|
| 1 | Einstellungen → Plugins → «Plugin installieren …» → `beispiel.katalog` | Meldung «Beispiel-Katalog 1.0.0 ist installiert, aber ausgeschaltet und ohne Freigaben»; in der Liste: «Fragt keine Rechte an», **eingeschaltet nicht angehakt**, keine Suche sichtbar |
| 2 | «eingeschaltet» ankreuzen, Katalogsuche «x» | 3 Treffer: Andromedagalaxie (G, **00 h 42 m 44 s**, **+41° 16′**, 3.4 mag, 178.0 ′), Orionnebel (HII, **05 h 35 m 17 s**, **−5° 23′**, 4.0 mag, 85.0 ′), Plejaden (OCl, **03 h 47 m 00 s**, **+24° 07′**, 1.6 mag, 110.0 ′). Der Beispielkatalog ignoriert den Suchtext |
| 3 | `beispiel.wetter` installieren, einschalten (Standort gesetzt), «Prognose abrufen» | Modell «Beispielmodell», Prognose vom **2026-12-19 00:00 UTC**, gültig bis **2026-12-22 00:00 UTC**; 3 Zeilen: 12-19 **−2.5 °C**, 20 %, 0.0 mm, 3.0 m/s · 12-20 **−1.0 °C**, 65 %, 0.4 mm, 5.5 m/s · 12-21 **–**, 90 %, –, – (fehlende Werte als «–») |
| 4 | Projekt speichern. Dann `fehler.absturz`, `fehler.endlos`, `fehler.unsinn` installieren, einschalten, je Suche «x» | Absturz: «Das Plugin ist abgestürzt …»; Endlos: «… erlaubte Rechenzeit überschritten und wurde abgebrochen» (nach höchstens wenigen Sekunden); Unsinn: «Treffer «x»: Rektaszension 999 ausserhalb von 0 bis 360°». Die App bleibt bedienbar |
| 5 | Projekt nach Schritt 4 neu laden (aus der Projektliste öffnen) | Inhalt unverändert |
| 6 | `beispiel.katalog` nochmals installieren | Meldung «… ist schon installiert; zuerst entfernen …» |
| 7 | Netz: `beispiel.wetter` hat keine Netzrechte; kein Plugin im Beispielsatz verbindet nach aussen | Es gibt keinen Netzverkehr der Plugins (Prüfung der Freigabe mit einem Plugin mit Netzanfrage nur über die Kerntests) |
| 8 | Manipulation: im Ordner `plugins` neben `projekte.sqlite` bei `beispiel.katalog` eine Datei verändern (`plugin.wasm` um ein Byte verlängern), Plugin-Liste neu öffnen | Eintrag «nicht nutzbar: Die Prüfsumme des Moduls stimmt nicht …», Suche nicht möglich |
| 9 | «Entfernen» | Rückfrage; danach verschwindet das Plugin samt Ordner, Projekte unberührt |

## Grenzen und offene Punkte (ehrlich)

- **Nicht eingebunden**: Plugin-Ergebnisse erscheinen nur im Plugin-Bereich. Sie fliessen noch nicht in die Objektsuche, die Himmelsansicht oder den Wettervergleich ein; Katalogtreffer lassen sich nicht als Ziel übernehmen.
- Karten- und Rechner-Provider fehlen; ebenso Signatur, Vertrieb und Aktualisierung von Plugins.
- Netzzugriff ist nur mit Nachbildung getestet (kein Verbindungsaufbau in Tests); der echte Abruf (`ureq`, HTTPS, 15 s Zeitlimit, keine Weiterleitungen) ist im Handtest ohne Netz-Plugin nicht auslösbar.
- Die Wartezeit eines Netzabrufs zählt nicht zum Treibstoff; das Zeitlimit des Abrufs und die Obergrenze von 3 Abrufen begrenzen sie.
- Die Sandbox schützt Ihr System und Ihre Projekte, nicht vor gültig geformten, aber falschen Daten eines Plugins (z. B. falsche Koordinaten).
- Die Beispiel-Module sind WebAssembly-Text; einen Rust-Bauplan für eigene Plugins gibt es nur als Hinweis in der Schnittstellenbeschreibung (kein getesteter Vorlagenordner).

## Neue und geänderte Teile

- `crates/plugin` (`manifest.rs`, `sandbox.rs`, `provider.rs`, `store.rs`, Beispielerzeuger, Tests); `apps/desktop/src-tauri/src/plugins.rs` (7 Befehle `plugin_*`).
- `apps/desktop/src/PluginsPanel.tsx`, `plugins.ts`, `api.ts`, Abschnitt «Plugins» in `App.tsx`, Stil.
- `tests/reference/plugins/` (5 Beispiel-Plugins), Lizenzregister, Fehlercodes `E_PLUGIN_*`.
