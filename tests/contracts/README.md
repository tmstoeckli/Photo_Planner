# Gemeinsame Vertrags-Fixtures

Diese JSON-Dateien werden **von beiden Seiten** geprüft:

- `packages/contracts` (Zod/TypeScript, Vitest): `valid/*` muss validieren, `invalid/*` muss scheitern.
- `crates/core` (Rust/serde, `cargo test`): dieselben Dateien für die Verträge, die der Rust-Kern liest
  (Observer, CalculationResult).

So fällt eine Abweichung (Drift) zwischen TypeScript- und Rust-Vertrag im CI auf.

Dateinamen: `<vertrag>.<fall>.json`. Alle Beispieldaten sind synthetisch.

`desktop/exchange-requests.json` (P4 Etappe 2, PRJ-002): Anfragen der Oberfläche an die Exportbefehle (Bericht,
GPX/KML, CSV, ICS). Geschrieben und geprüft von `apps/desktop/src/exchange.test.ts` (neu mit `PP_UPDATE_GOLDEN=1`),
gelesen von `crates/exchange/tests/desktop_requests.rs` mit den Rust-Typen.
