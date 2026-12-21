#!/usr/bin/env node
/**
 * Lokale Gesamtprüfung (ersetzt die GitHub-CI, ADR-0012).
 *
 * Führt nacheinander dieselben Schritte aus wie früher `.github/workflows/ci.yml`
 * und bricht beim ersten Fehler ab. Aufruf: `npm run verify`
 * Optionen: `--quick` überspringt Clippy und den Oberflächen-Build (schneller Vorab-Check).
 */
import { spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";

const quick = process.argv.includes("--quick");

// rustup legt cargo in ~/.cargo/bin ab; in Shells, die vor der Installation geöffnet wurden,
// fehlt dieser Pfad. Hier vorsorglich voranstellen.
const env = { ...process.env };
const pathKey = Object.keys(env).find((k) => k.toLowerCase() === "path") ?? "PATH";
env[pathKey] = [join(homedir(), ".cargo", "bin"), env[pathKey]].join(delimiter);

/** @type {[string, string][]} */
const steps = [
  ["Oberfläche bauen (Tauri bettet dist/ ein)", "npm run build -w @photoplanner/desktop"],
  ["Rust-Format", "cargo fmt --all --check"],
  ["Clippy", "cargo clippy --workspace --all-targets --locked -- -D warnings"],
  ["Rust-Tests inkl. Referenzfälle", "cargo test --workspace --locked"],
  ["Typprüfung, Vitest, Schema-Drift, Lizenzregister", "npm run check"],
  ["Zugangsdaten im Repository", "node scripts/check-secrets.mjs"],
  ["Bekannte Schwachstellen (npm audit)", "npm audit --audit-level=high"],
  // Braucht `cargo install cargo-audit`; «nicht gepflegt» warnt nur, Schwachstellen brechen ab.
  ["Bekannte Schwachstellen (cargo audit)", "cargo audit"],
].filter(([name]) => !(quick && (name.startsWith("Clippy") || name.startsWith("Oberfläche"))));

const started = Date.now();
for (const [i, [name, cmd]] of steps.entries()) {
  console.log(`\n=== [${i + 1}/${steps.length}] ${name}\n$ ${cmd}`);
  const t = Date.now();
  const r = spawnSync(cmd, { stdio: "inherit", shell: true, env });
  if (r.status !== 0) {
    console.error(`\n✗ Fehlgeschlagen: ${name} (Exit-Code ${r.status ?? r.signal})`);
    process.exit(r.status ?? 1);
  }
  console.log(`✓ ${name} (${((Date.now() - t) / 1000).toFixed(0)} s)`);
}
console.log(`\n✓ Alle ${steps.length} Prüfungen grün (${((Date.now() - started) / 1000).toFixed(0)} s).`);
