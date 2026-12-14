# ADR-0012: Entwicklung nur lokal, Prüfungen lokal statt GitHub-CI

- Status: Akzeptiert (Entscheid des Auftraggebers, 2026-12-14)
- Bezug: ADR-0006 (Toolchain und CI), Masterprompt §5 (Qualitätssicherung)
- Ersetzt teilweise: ADR-0006, Abschnitt CI

## Kontext
Geplant war die Entwicklung auf mehreren Rechnern mit GitHub als gemeinsamem Stand, Pull Requests und
CI auf GitHub Actions. Tatsächlich wird nur auf einem Rechner (Windows 11) entwickelt.

## Entscheidung
1. Der massgebliche Stand ist das lokale Repository `C:\Projekte\Photo_Planner`, Branch `main`.
   Gearbeitet wird direkt auf `main` oder auf lokalen Branches; keine Pull Requests.
2. Die Prüfungen laufen lokal mit **`npm run verify`** (`scripts/verify.mjs`): Oberfläche bauen,
   `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `npm run check`, `npm audit`.
   Vor jedem Commit, der als Stand gelten soll, muss `npm run verify` grün sein.
   `npm run verify:quick` (ohne Clippy und Oberflächen-Build) dient als schneller Zwischencheck.
3. GitHub (`origin`) bleibt **nur als Sicherungskopie** bestehen: gelegentlich `git push origin main`,
   ohne Pull Requests.
4. Die GitHub-Workflow-Datei `.github/workflows/ci.yml` ist **entfernt** (2026-12-14), damit ein Push
   keine Prüfläufe mehr auf GitHub startet. `scripts/verify.mjs` enthält dieselben Schritte.

## Konsequenzen
- Linux und macOS werden nicht mehr automatisch geprüft (früher CI-Matrix). Plattformfehler
  ausserhalb von Windows fallen erst bei einem späteren Wechsel auf.
- Ohne regelmässigen Push gibt es keine Kopie ausserhalb dieses Rechners. Zu sichern sind das
  Repository (inkl. `.git` und `data/dem/`) und `%APPDATA%\ch.photoplanner.pro` (Projekte, Höhenkacheln).
- Wird später wieder auf mehreren Rechnern gearbeitet, lässt sich die CI aus der Git-Geschichte
  wiederherstellen: `git checkout dde9eb6 -- .github/workflows/ci.yml`.
