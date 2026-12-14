/** Prüft die gemeinsamen Fixtures in tests/contracts (dieselben Dateien prüft der Rust-Kern). */
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { CONTRACTS, type ContractName } from "../src/index.ts";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "tests", "contracts");
const byKebab = new Map<string, ContractName>(
  (Object.keys(CONTRACTS) as ContractName[]).map((n) => [n.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase(), n]),
);

function fixtures(kind: "valid" | "invalid") {
  return readdirSync(join(root, kind))
    .filter((f) => f.endsWith(".json"))
    .map((file) => {
      const contract = byKebab.get(file.split(".")[0] ?? "");
      if (!contract) throw new Error(`Kein Vertrag zu Fixture ${file}`);
      return { file, contract, data: JSON.parse(readFileSync(join(root, kind, file), "utf8")) as unknown };
    });
}

describe("gültige Fixtures", () => {
  it.each(fixtures("valid"))("$file erfüllt $contract", ({ contract, data }) => {
    const r = CONTRACTS[contract].safeParse(data);
    expect(r.error?.issues ?? []).toEqual([]);
  });
});

describe("ungültige Fixtures", () => {
  it.each(fixtures("invalid"))("$file verletzt $contract", ({ contract, data }) => {
    expect(CONTRACTS[contract].safeParse(data).success).toBe(false);
  });
});

it("es gibt für jeden Vertrag mindestens ein gültiges Fixture", () => {
  const covered = new Set(fixtures("valid").map((f) => f.contract));
  expect([...covered].sort()).toEqual(Object.keys(CONTRACTS).sort());
});
