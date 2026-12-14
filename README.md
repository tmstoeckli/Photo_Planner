# PhotoPlanner Pro

Planungssoftware für Landschafts-, Astro- und Nachtfotografie (Auftraggeber: Thomas Stöckli).

**Stand: Phase P0 – technische Grundlagen.** Es gibt noch keine Benutzeroberfläche. P1 beginnt erst
nach ausdrücklichem Folgeauftrag.

- Anforderungen: [docs/requirements](docs/requirements) (Pflichtenheft, Entwicklungskonzept, Masterprompt)
- Architekturentscheidungen: [docs/adr](docs/adr/README.md)
- Daten- und Lizenzregister: [docs/register/data-sources.json](docs/register/data-sources.json)
- Toleranzmatrix (Entwurf): [docs/toleranzmatrix.md](docs/toleranzmatrix.md)
- Dokumentkonflikte: [docs/konflikte.md](docs/konflikte.md)
- P0-Bericht: [docs/p0-bericht.md](docs/p0-bericht.md)

## Struktur

```
crates/core            Rust Domain Core: Einheiten, Zeitbasis, Koordinaten/LV95, Provenienz, Verträge
packages/contracts     Versionierte Datenverträge (Zod) + generierte JSON-Schemas
tests/reference        Golden Cases (T-01, T-02, Zeitskalen)
tests/contracts        Gemeinsame Vertrags-Fixtures (von Rust und TypeScript geprüft)
scripts/               Prüfskripte (Lizenzregister)
docs/                  ADRs, Register, Toleranzmatrix, Berichte
.github/workflows      CI
```

## Voraussetzungen

- Rust über rustup (die Version wird aus `rust-toolchain.toml` automatisch installiert),
  unter Windows zusätzlich die MSVC Build Tools («Desktopentwicklung mit C++»).
- Node.js ≥ 22 (empfohlen: Version aus `.nvmrc`).

## Bauen und testen

```powershell
npm ci
```

```powershell
cargo fmt --all --check; cargo clippy --workspace --all-targets --locked -- -D warnings; cargo test --workspace --locked
```

```powershell
npm run check
```

`npm run check` umfasst Typprüfung, Vitest, die Prüfung auf veraltete JSON-Schemas und das Lizenzregister.
Nach Änderungen an Verträgen: `npm run schemas:generate`.
