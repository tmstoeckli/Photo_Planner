# Gemeinsame Vertrags-Fixtures

Diese JSON-Dateien werden **von beiden Seiten** geprüft:

- `packages/contracts` (Zod/TypeScript, Vitest): `valid/*` muss validieren, `invalid/*` muss scheitern.
- `crates/core` (Rust/serde, `cargo test`): dieselben Dateien für die Verträge, die der Rust-Kern liest
  (Observer, CalculationResult).

So fällt eine Abweichung (Drift) zwischen TypeScript- und Rust-Vertrag im CI auf.

Dateinamen: `<vertrag>.<fall>.json`. Alle Beispieldaten sind synthetisch.
