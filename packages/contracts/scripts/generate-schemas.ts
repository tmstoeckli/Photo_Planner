/**
 * Erzeugt JSON-Schemas (Draft 2020-12) aus den Zod-Verträgen nach `schemas/`.
 * `--check`: vergleicht nur und endet mit Fehler, wenn die Dateien veraltet sind (CI-Drift-Schutz).
 *
 * Hinweis: Zod-Refinements (z. B. Referenzprüfungen im Project) sind im JSON-Schema
 * nicht abbildbar; massgebend ist die Zod-Validierung.
 */
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { z } from "zod";
import { CONTRACTS } from "../src/index.ts";

const outDir = join(dirname(fileURLToPath(import.meta.url)), "..", "schemas");
const check = process.argv.includes("--check");
const kebab = (s: string) => s.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();

let stale = 0;
mkdirSync(outDir, { recursive: true });
for (const [name, schema] of Object.entries(CONTRACTS)) {
  const json = z.toJSONSchema(schema, { unrepresentable: "any", io: "input" });
  const doc = { $id: `https://photoplanner.invalid/schemas/${kebab(name)}.v1.schema.json`, title: name, ...json };
  const text = JSON.stringify(doc, null, 2) + "\n";
  const file = join(outDir, `${kebab(name)}.v1.schema.json`);
  if (check) {
    if (!existsSync(file) || readFileSync(file, "utf8") !== text) {
      console.error(`Veraltet: ${file}`);
      stale++;
    }
  } else {
    writeFileSync(file, text);
    console.log(`geschrieben: ${file}`);
  }
}
if (stale > 0) {
  console.error(`${stale} Schema-Datei(en) veraltet. Ausführen: npm run schemas:generate`);
  process.exit(1);
}
if (check) console.log("JSON-Schemas sind aktuell.");
