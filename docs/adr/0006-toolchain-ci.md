# ADR-0006: Toolchain-Pinning und CI

- Status: Akzeptiert (P0)
- Bezug: Masterprompt §13/§16, NFR-02, NFR-07

## Entscheidung
- Rust-Version fest in `rust-toolchain.toml` (1.100.1), `Cargo.lock` und `package-lock.json` werden versioniert.
- CI (GitHub Actions, `.github/workflows/ci.yml`): Rust auf Windows, macOS und Linux
  (`fmt --check`, `clippy -D warnings`, `test --locked`); TypeScript (Typprüfung, Vitest, Schema-Drift);
  Daten-/Lizenzregister-Prüfung; `npm audit` (high).
- Lokal entspricht `npm run check` plus `cargo fmt --check`, `cargo clippy`, `cargo test` der CI.

## Offen
- Secret-Scanning und Rust-Abhängigkeitsprüfung (z. B. cargo-deny/cargo-audit) sind noch nicht
  eingebunden (NFR-07). Auswahl nach Klärung des Git-Hostings.
