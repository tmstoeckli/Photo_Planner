#!/usr/bin/env node
/**
 * Prüft das Daten- und Lizenzregister (EXT-002):
 *  1. Pflichtfelder und erlaubte Werte je Eintrag.
 *  2. Kein Eintrag mit status != "cleared" darf bundledInRelease = true haben
 *     (Build/Release blockiert ungeklärte Datenweitergabe).
 *  3. Jede im Rust-Kern verwendete DataSourceRef-ID ist im Register vorhanden.
 *  4. Jede licenceRegisterId in Vertrags-Fixtures ist im Register vorhanden.
 */
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const register = JSON.parse(readFileSync(join(root, "docs/register/data-sources.json"), "utf8"));
const errors = [];
const REQUIRED = ["id", "name", "kind", "origin", "version", "licence", "attribution", "offlineCaching",
  "redistribution", "commercialUse", "status", "bundledInRelease", "usedIn", "notes"];
const TRISTATE = ["yes", "no", "unknown"];

const ids = new Set();
for (const s of register.sources) {
  for (const f of REQUIRED) if (!(f in s)) errors.push(`${s.id ?? "?"}: Feld '${f}' fehlt`);
  if (ids.has(s.id)) errors.push(`${s.id}: doppelte ID`);
  ids.add(s.id);
  if (!["cleared", "open", "blocked"].includes(s.status)) errors.push(`${s.id}: ungültiger Status '${s.status}'`);
  for (const f of ["offlineCaching", "redistribution", "commercialUse"])
    if (!TRISTATE.includes(s[f])) errors.push(`${s.id}: ${f} muss yes/no/unknown sein`);
  if (s.bundledInRelease === true && s.status !== "cleared")
    errors.push(`${s.id}: wird ausgeliefert, Lizenzstatus ist aber '${s.status}' – Release blockiert`);
  if (s.bundledInRelease === true && (s.redistribution !== "yes" || s.offlineCaching !== "yes"))
    errors.push(`${s.id}: wird ausgeliefert, Weitergabe/Offline-Recht ist nicht 'yes'`);
}

function walk(dir, ext, out = []) {
  for (const e of readdirSync(dir)) {
    const p = join(dir, e);
    if (statSync(p).isDirectory()) walk(p, ext, out);
    else if (p.endsWith(ext)) out.push(p);
  }
  return out;
}

for (const file of walk(join(root, "crates"), ".rs")) {
  const text = readFileSync(file, "utf8");
  for (const m of text.matchAll(/DataSourceRef\s*\{\s*id:\s*"([^"]+)"/g))
    if (!ids.has(m[1])) errors.push(`${file}: DataSourceRef '${m[1]}' fehlt im Register`);
  for (const m of text.matchAll(/fn source_id\(&self\)\s*->\s*&'static str\s*\{\s*"([^"]+)"/g))
    if (!ids.has(m[1])) errors.push(`${file}: Ephemeriden-Quelle '${m[1]}' fehlt im Register`);
}
for (const file of walk(join(root, "tests/contracts"), ".json")) {
  const text = readFileSync(file, "utf8");
  for (const m of text.matchAll(/"licenceRegisterId"\s*:\s*"([^"]+)"/g))
    if (!ids.has(m[1])) errors.push(`${file}: licenceRegisterId '${m[1]}' fehlt im Register`);
}

if (errors.length) {
  console.error("Daten- und Lizenzregister: FEHLER\n - " + errors.join("\n - "));
  process.exit(1);
}
const open = register.sources.filter((s) => s.status !== "cleared").map((s) => s.id);
console.log(`Daten- und Lizenzregister ok: ${register.sources.length} Quellen, offen (nicht ausgeliefert): ${open.join(", ") || "keine"}`);
