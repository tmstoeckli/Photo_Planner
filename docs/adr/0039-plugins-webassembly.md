# ADR-0039: Plugins als WebAssembly-Module mit Berechtigungen (SEC-002)

Status: **Angenommen** (P5 Etappe 3, Handtest bestanden und Freigabe des Auftraggebers am 2026-12-19)

Bezug: SEC-002 «Versionierte, dokumentierte Schnittstellen für Karten-, Wetter-, Katalog- und Rechnerprovider; Rechtebeschränkung und Fehlerisolation»,
Abnahme «Fehlerhaftes Plugin beschädigt kein Projekt»; Konzept §12 «Plugins erst P5 mit isolierten Berechtigungen, versionierter API und Fehlergrenzen»;
SEC-001 (Datenschutz: keine Übertragung von Koordinaten ohne ausdrückliche Freigabe); [ADR-0010](0010-geodaten-osm-copernicus.md), [ADR-0034](0034-wetter-modellvergleich-horizont.md).

## Kontext

Entscheide des Auftraggebers vom 2026-12-19:

| Frage | Entscheid |
|---|---|
| Ausführung | **WebAssembly (wasmtime)**: echte Sandbox; neue Bibliothek freigegeben |
| Providerarten in dieser Etappe | **Katalog und Wetter**; Karte und Rechner folgen in einer späteren Etappe |

## Entscheidung

1. **Ein Plugin = Ordner mit `plugin.json` und einer `.wasm`-Datei.** Das Manifest nennt Kennung, Version, Art, Schnittstellenversion, angefragte Rechte und die SHA-256-Prüfsumme des Moduls.
   Beim Installieren und bei jedem Laden stimmt die Prüfsumme, sonst wird abgewiesen. Schnittstelle: [plugin-schnittstelle.md](../plugin-schnittstelle.md), Version 1.
2. **Sandbox (`pp-plugin`, wasmtime 51).** Das Modul darf nur `pp.log` und `pp.http_get` importieren; jeder andere Import (z. B. WASI-Dateizugriff) wird beim Laden abgewiesen.
   Es gibt keinen Zugriff auf Dateien, Projekte, Umgebung, Uhr oder Zufall. Grenzen je Aufruf: 300 Mio. Anweisungen Treibstoff (Endlosschleife → `E_PLUGIN_LIMIT`), 32 MB Speicher,
   64 kB Anfrage, 2 MB Antwort, 3 Netzanfragen zu höchstens 2 MB. **Jeder Aufruf läuft in einer frischen Instanz**: kein Zustand zwischen Aufrufen, ein Absturz bleibt in diesem Aufruf.
3. **Rechte nur nach Freigabe.** Das Manifest *fragt* Rechte an (heute: Netz zu genau benannten Hosts, keine Muster, keine Zahlenadressen). Ein neues Plugin ist **ausgeschaltet und ohne Freigaben**.
   Der Benutzer schaltet es ein und gibt jeden Host einzeln frei; freigebbar ist nur, was das Manifest angefragt hat. Netz nur HTTPS, nur zu freigegebenen Hosts, ohne Weiterleitungen und ohne
   Zugangsdaten in der Adresse. Mit der Freigabe können Suchtext und Koordinaten an diese Hosts gehen (SEC-001); Plugins laufen nie von selbst, nur auf Knopfdruck.
   Ein beschädigter Zustand gilt als «aus, keine Rechte».
4. **Ergebnisse prüft der Host.** Katalog: Kennung, Name, Art, Rektaszension 0 bis unter 360°, Deklination −90 bis 90°, Helligkeit, Ausdehnung, höchstens so viele Treffer wie verlangt.
   Wetter: Gültigkeitsbeginn und -ende, höchstens 500 Punkte, streng aufsteigende Zeiten, jeder Punkt im Gültigkeitszeitraum (keine Werte jenseits des Prognosehorizonts, MET-004),
   Wertebereiche, fehlende Werte bleiben leer. Unbekannte Felder und Unsinn führen zu `E_PLUGIN_RESPONSE`; nichts wird korrigiert oder ergänzt. Jedes Ergebnis trägt Plugin, Name und Version.
5. **Fehlerisolation und Projekte.** Ein Plugin bekommt nur die Anfrage und, falls freigegeben, HTTPS; es hat keinen Weg zu Projektdatenbank oder Dateisystem. Abstürze, Endlosschleifen, Speichergier,
   ungültige Antworten und Netzversuche enden als Fehler an der Oberfläche. Ein Test legt ein Projekt an, lässt sieben fehlerhafte Plugins laufen und prüft nach jedem Versuch, dass das Projekt
   byte-genau unverändert ist.
6. **Ablage.** `plugins/<Kennung>/` neben der Projektdatenbank. Ein fehlerhafter Ordner stört die Liste nicht (Eintrag mit Problem). Entfernen löscht nur den Ordner des Plugins.

## Folgen

- Neue Bibliothek `wasmtime` 51 (Apache-2.0 WITH LLVM-exception) samt rund 27 Crates derselben Familie, im Lizenzregister; dazu `wat` nur für Tests und das Beispiel. `ureq` (schon im Bestand) für den Netzabruf der App.
- Neue Fehlercodes `E_PLUGIN_*` (siehe [fehlercodes.md](../fehlercodes.md)). Der Build wird grösser (Übersetzer im Programm).
- Beispiel-Plugins zum Ausprobieren und für Tests: `tests/reference/plugins/` (erzeugt mit `cargo run -p pp-plugin --example make_example_plugins -- <Ordner>`).
- **Nicht** Teil von Etappe 3: Karten- und Rechner-Provider, Signatur und Vertrieb von Plugins, Berechtigung «Dateien» oder «Projekte lesen».
- **Nachtrag P5 Etappe 4 (Einbindung):** Katalogtreffer erscheinen in der Himmelssuche, Plugin-Prognosen im Wetterbereich ([Bericht](../p5-etappe4-bericht.md)). Beides nur auf Knopfdruck, bei Netzfreigabe nach Bestätigung.
  Ein gewähltes Plugin-Objekt wird zu einem selbsttragenden Ziel `PLG <ra°>;<dec°>;<mag>;<Name>` (vom Kern geprüft, J2000, ohne Eigenbewegung), damit Projekte und Ereignisfenster ohne das Plugin weiterlaufen.
  Plugin-Prognosen werden getrennt vom Modellvergleich gezeigt, nicht mit den Modellen verrechnet.
- Grenzen: Die Wartezeit eines Netzabrufs zählt nicht zum Treibstoff; sie ist über 15 s Zeitlimit des Abrufs und 3 Abrufe begrenzt. Ein freigegebener Host sieht die Anfragen des Plugins.
  Ein Plugin ist so vertrauenswürdig wie seine Quelle: Die Sandbox verhindert Zugriff auf Ihr System, aber nicht, dass ein Katalog-Plugin falsche (aber gültig geformte) Positionen liefert.
- Verworfen: Plugins als eigene Prozesse (keine echte Rechtebeschränkung), deklarative Plugins ohne Code (keine Rechner-Provider möglich; bleibt als Ergänzung denkbar).
