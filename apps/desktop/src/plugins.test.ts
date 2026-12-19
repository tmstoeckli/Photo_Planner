import { describe, expect, it } from "vitest";
import type { PluginInfo } from "./api.ts";
import { decText, kindLabel, permissionText, raText, toggleHost, unixUtc, valueText } from "./plugins.ts";

const info = (asked: string[], granted: string[]): PluginInfo => ({
  id: "my.plugin",
  manifest: {
    schemaVersion: 1,
    id: "my.plugin",
    name: "Mein Plugin",
    version: "1.0.0",
    apiVersion: 1,
    kind: "catalog",
    description: "",
    author: "",
    licence: "",
    permissions: { network: asked },
    wasm: "plugin.wasm",
    wasmSha256: "0".repeat(64),
  },
  state: { enabled: true, grantedNetwork: granted },
  problem: null,
});

describe("Rechte", () => {
  it("ohne Anfrage: keine Rechte", () => {
    expect(permissionText(info([], []))).toContain("kein Netz");
  });
  it("angefragt, nichts freigegeben", () => {
    expect(permissionText(info(["a.example.org"], []))).toBe("Möchte Verbindungen zu a.example.org aufbauen. Freigegeben ist nichts.");
  });
  it("teilweise und ganz freigegeben", () => {
    expect(permissionText(info(["a.example.org", "b.example.org"], ["a.example.org"]))).toContain("nicht freigegeben: b.example.org");
    expect(permissionText(info(["a.example.org"], ["a.example.org"]))).toBe("Darf Verbindungen zu a.example.org aufbauen.");
  });
  it("Freigaben ausserhalb der Anfrage zählen nicht", () => {
    expect(permissionText(info(["a.example.org"], ["evil.example.net"]))).toContain("Freigegeben ist nichts");
  });
  it("toggleHost bleibt bei den angefragten Hosts", () => {
    const asked = ["a.example.org", "b.example.org"];
    expect(toggleHost(asked, [], "b.example.org", true)).toEqual(["b.example.org"]);
    expect(toggleHost(asked, ["b.example.org"], "a.example.org", true)).toEqual(["a.example.org", "b.example.org"]);
    expect(toggleHost(asked, ["a.example.org"], "a.example.org", false)).toEqual([]);
    expect(toggleHost(asked, [], "evil.example.net", true)).toEqual([]);
  });
  it("Artbezeichnung", () => {
    expect(kindLabel("catalog")).toBe("Katalog");
    expect(kindLabel("weather")).toBe("Wetter");
  });
});

describe("Formate", () => {
  it("Zeit in UTC", () => {
    expect(unixUtc(1_800_000_000)).toBe("2027-01-15 08:00 UTC");
    expect(unixUtc(Number.NaN)).toBe("–");
  });
  it("Rektaszension: M 31 liegt bei 10.6847° = 00 h 42 m 44 s", () => {
    expect(raText(10.6847)).toBe("00 h 42 m 44 s");
    expect(raText(0)).toBe("00 h 00 m 00 s");
    expect(raText(359.9999)).toBe("00 h 00 m 00 s");
  });
  it("Deklination", () => {
    expect(decText(41.2689)).toBe("+41° 16′");
    expect(decText(-5.39)).toBe("−5° 23′");
    expect(decText(9.999)).toBe("+10° 00′");
  });
  it("fehlende Werte bleiben leer", () => {
    expect(valueText(null, "°C")).toBe("–");
    expect(valueText(undefined, "%")).toBe("–");
    expect(valueText(4.55, "°C")).toBe("4.6 °C");
  });
});
