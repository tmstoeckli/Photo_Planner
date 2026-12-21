# PhotoPlanner Pro

Planungssoftware für Landschafts-, Astro- und Nachtfotografie (Auftraggeber: Thomas Stöckli).

**Stand: Phase P3 abgeschlossen und abgenommen (2026-12-17)** ([P3-Abschlussbericht](docs/p3-abschlussbericht.md)) –
Astrofotografie und Fotorechner: Rechner für Schärfentiefe, Belichtung, Astro, Panorama und Zeitraffer; Sterne,
Sternbilder, Milchstrasse und Deep-Sky im Sucher; Himmelsqualität; Gebäude und Bewuchs; Projekte mit Varianten und
Einsätzen; Sternspuren, Finsternisse, Komposition und Export; Objektivprofile und EXIF-Kalibrierung; Milchstrassenbogen
mit Panorama-Raster. Übersicht: [docs/p3-uebersicht.md](docs/p3-uebersicht.md), P2: [docs/p2-uebersicht.md](docs/p2-uebersicht.md).

**Phase P1 abgeschlossen und abgenommen (2026-12-15)** ([Abschlussbericht](docs/p1-abschlussbericht.md)) – Prototyp: Europakarte mit schaltbaren Ebenen, mehrere Standorte und Ziele
mit Vergleich, Sonne/Mond mit Auf-/Untergang, Kontakten am Gelände, Mondphase und Bahn im Sucher, Dämmerung,
blaue/goldene Stunde und Zeitleiste, Copernicus-Höhenmodell, Sichtlinie, Bildwinkel, 2D-Sucher, lokale Projekte inkl.
Ansicht. Berichte: [Etappe 1](docs/p1-etappe1-bericht.md), [Etappe 2](docs/p1-etappe2-bericht.md),
[Etappe 3](docs/p1-etappe3-bericht.md), [Etappe 4](docs/p1-etappe4-bericht.md), [Etappe 5](docs/p1-etappe5-bericht.md).

- Anforderungen: [docs/requirements](docs/requirements) (Pflichtenheft, Entwicklungskonzept, Masterprompt)
- Architekturentscheidungen: [docs/adr](docs/adr/README.md)
- Daten- und Lizenzregister: [docs/register/data-sources.json](docs/register/data-sources.json)
- Toleranzmatrix (Entwurf): [docs/toleranzmatrix.md](docs/toleranzmatrix.md)
- Dokumentkonflikte: [docs/konflikte.md](docs/konflikte.md)
- P0-Bericht: [docs/p0-bericht.md](docs/p0-bericht.md)
- Bericht ADR-02/T-03: [docs/bericht-adr02-t03.md](docs/bericht-adr02-t03.md)
- Übergabe/aktueller Stand: [HANDOVER.md](HANDOVER.md)
- Drittanbieter-Hinweise: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## Struktur

```
crates/core            Rust Domain Core: Einheiten, Zeitbasis, Koordinaten/LV95, Provenienz, Verträge
crates/astro           Astronomische Engine: Ephemeriden-Port (SOFA-Adapter), Sonne/Mond topozentrisch
crates/geo             Höhenmodell (GeoTIFF/Copernicus), Sichtlinie, Geländehorizont
crates/photo           Kameramodell: Bildwinkel, Projektion ins Bildfeld
crates/storage         Lokale Projektspeicherung (SQLite, Migrationen)
crates/viewfinder      Sucher-Szene: Horizont, Sonne/Mond, Ziel im Bildfeld
apps/desktop           Desktop-Oberfläche: React + Vite, Tauri-2-Shell in src-tauri/
packages/contracts     Versionierte Datenverträge (Zod) + generierte JSON-Schemas
tests/reference        Golden Cases (T-01, T-02, T-03, Zeitskalen) und Abrufskript für Horizons-Referenzen
tests/contracts        Gemeinsame Vertrags-Fixtures (von Rust und TypeScript geprüft)
scripts/               Prüfskripte (Lizenzregister, Gesamtprüfung)
docs/                  ADRs, Register, Toleranzmatrix, Berichte
scripts/verify.mjs     Lokale Gesamtprüfung (`npm run verify`, ersetzt die CI – ADR-0012)
```

## Voraussetzungen

- Rust über rustup (die Version wird aus `rust-toolchain.toml` automatisch installiert),
  unter Windows zusätzlich die MSVC Build Tools («Desktopentwicklung mit C++»).
- Node.js ≥ 22 (empfohlen: Version aus `.nvmrc`).

## Bauen und testen

```powershell
npm ci
```

Alle Prüfungen am Stück (Oberfläche bauen, Format, Clippy, Rust-Tests, `npm run check`, Suche nach Zugangsdaten, `npm audit`, `cargo audit`; Letzteres braucht `cargo install cargo-audit`).
Entwickelt wird nur lokal; diese Prüfung ersetzt die GitHub-CI und muss vor jedem Commit grün sein (ADR-0012):

```powershell
npm run verify
```

Schneller Zwischencheck ohne Clippy und Oberflächen-Build:

```powershell
npm run verify:quick
```

GitHub dient nur noch als Sicherungskopie, ohne Pull Requests:

```powershell
git push origin main
```

Desktop-App im Entwicklungsmodus starten (Windows: WebView2 nötig, in Windows 11 enthalten):

```powershell
npm run tauri -w @photoplanner/desktop -- dev
```

Ausführbare Datei mit eingebetteter Oberfläche bauen (`target\debug\photoplanner-desktop.exe`).
Ein reines `cargo build` lädt die Oberfläche vom Entwicklungsserver und zeigt ohne ihn nichts:

```powershell
npm run tauri -w @photoplanner/desktop -- build --debug --no-bundle
```

Höhendaten: Copernicus-DEM-Kacheln (GLO-30, GeoTIFF) selbst herunterladen und in der App über
«GeoTIFF importieren» laden. Lizenzstatus siehe Register.

Wer `cargo clippy`/`cargo test` einzeln ausführt, muss die Oberfläche vorher einmal bauen
(`npm run build -w @photoplanner/desktop`), weil Tauri `apps/desktop/dist` beim Kompilieren einbettet.
`npm run verify` erledigt das selbst.

## Datensicherung

Es gibt nur diesen einen Entwicklungsrechner. Regelmässig zu sichern sind das Repository
(inkl. `.git` und der git-ignorierten Höhenkacheln in `data/dem/`) und der App-Datenordner
`%APPDATA%\ch.photoplanner.pro` (Projektdatenbank, importierte Höhenkacheln).

Eingerichtet ist ein FreeFileSync-Batch-Job (liegt ausserhalb des Repositorys):
`C:\Users\mtsto\Documents\PhotoPlanner-Backup.ffs_batch`. Er spiegelt beide Ordner nach
`F:\Backup\PhotoPlanner` (eigene Festplatte); gelöschte oder überschriebene Dateien landen mit
Zeitstempel in `F:\Backup\PhotoPlanner-Versionen`. Ausgenommen sind `target`, `node_modules`,
`apps\desktop\dist` und `src-tauri\gen` (jederzeit neu erzeugbar). PhotoPlanner vor dem Start schliessen.
Zusätzlich dient `git push origin main` als Kopie ausser Haus.

`npm run check` umfasst Typprüfung, Vitest, die Prüfung auf veraltete JSON-Schemas und das Lizenzregister.
Nach Änderungen an Verträgen: `npm run schemas:generate`.
