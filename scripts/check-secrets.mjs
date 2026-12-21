#!/usr/bin/env node
/**
 * Sucht in den Dateien, die im Repository liegen oder neu dazukämen (nicht ignoriert), nach Zugangsdaten
 * (NFR-07): private Schlüssel und Tokens mit festem Aufbau sowie fest eingetragene Passwörter oder Schlüssel.
 * Bewusste Ausnahmen tragen auf derselben Zeile den Vermerk `secret-scan:ok`.
 * `--selftest` prüft, dass die Muster anschlagen.
 */
import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const MAX_BYTES = 5_000_000;
const ALLOW = "secret-scan:ok";
// Dateien ohne Kommentarmöglichkeit mit bewusst eingetragenem Testwert (Vertrag muss das Zusatzfeld ablehnen).
const ALLOWED_FILES = new Set(["tests/contracts/invalid/observer.extra-field.json"]);

/** @type {[string, RegExp][]} */
const PATTERNS = [
  ["privater Schlüssel", /-----BEGIN (?:[A-Z]+ )?PRIVATE KEY(?: BLOCK)?-----/],
  ["AWS-Zugangsschlüssel", /\b(?:AKIA|ASIA)[0-9A-Z]{16}\b/],
  ["GitHub-Token", /\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{60,})\b/],
  ["Schlüssel eines KI-Anbieters", /\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{32,}\b/],
  ["Google-API-Schlüssel", /\bAIza[0-9A-Za-z_-]{35}\b/],
  ["Slack-Token", /\bxox[abprs]-[0-9A-Za-z-]{20,}\b/],
  ["fest eingetragenes Passwort oder Token", /\b(?:password|passwd|secret|api[_-]?key|access[_-]?token)\b["']?\s*[:=]\s*["'][A-Za-z0-9+/_=-]{20,}["']/i],
];

export function findSecrets(text) {
  const found = [];
  text.split("\n").forEach((line, i) => {
    if (line.includes(ALLOW)) return;
    for (const [name, pattern] of PATTERNS) if (pattern.test(line)) found.push({ line: i + 1, name });
  });
  return found;
}

function selftest() {
  // Aus Teilen zusammengesetzt, damit diese Datei selbst nicht anschlägt.
  const samples = [
    ["-----BEGIN ", "RSA PRIVATE KEY-----"],
    ["AKIA", "ABCDEFGHIJKLMNOP"],
    ["ghp_", "a".repeat(36)],
    ["sk-ant-", "b".repeat(40)],
    ["AIza", "c".repeat(35)],
    ["xoxb-", "1".repeat(24)],
    ['api_key = "', `${"d".repeat(24)}"`],
  ].map((p) => p.join(""));
  const missed = samples.filter((s) => findSecrets(s).length === 0);
  const falseHit = findSecrets('const password = readPassword();\n"apiKey": "",').length > 0;
  if (missed.length || falseHit) {
    console.error(`Selbsttest fehlgeschlagen: ${missed.length} Muster ohne Treffer, Fehlalarm ${falseHit}`);
    process.exit(1);
  }
}

selftest();

// Verfolgte Dateien und neue, die nicht ignoriert sind.
const files = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ".", ":!.claude"], {
  cwd: root,
  encoding: "utf8",
  maxBuffer: 32 * 1024 * 1024,
})
  .split("\0")
  .filter((file) => file && !ALLOWED_FILES.has(file));

const hits = [];
let scanned = 0;
for (const file of files) {
  let buffer;
  try {
    const path = join(root, file);
    if (statSync(path).size > MAX_BYTES) continue;
    buffer = readFileSync(path);
  } catch {
    continue; // gelöscht, aber noch im Index
  }
  if (buffer.subarray(0, 8000).includes(0)) continue; // Binärdatei
  scanned += 1;
  for (const hit of findSecrets(buffer.toString("utf8"))) hits.push(`${file}:${hit.line}: ${hit.name}`);
}

if (hits.length) {
  console.error(`Mögliche Zugangsdaten:\n - ${hits.join("\n - ")}\nFalls bewusst (Testwert): Zeile mit «${ALLOW}» kennzeichnen.`);
  process.exit(1);
}
console.log(`Keine Zugangsdaten gefunden (${scanned} Textdateien).`);
