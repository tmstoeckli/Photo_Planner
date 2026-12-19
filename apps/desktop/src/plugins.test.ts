import { describe, expect, it } from "vitest";
import type { PluginInfo } from "./api.ts";
import { decText, kindLabel, permissionText, pluginPointAt, pluginSkyHit, pluginTargetId, raText, toggleHost, unixUtc, valueText } from "./plugins.ts";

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

describe("Plugin-Ziele und Plugin-Prognose in der App", () => {
  const m31 = { id: "ex-m31", name: "Andromedagalaxie", kind: "G", raDeg: 10.6847, decDeg: 41.2687, vmag: 3.4 };
  it("baut eine selbsttragende Kennung", () => {
    expect(pluginTargetId(m31, "Beispiel-Katalog")).toBe("PLG 10.6847;41.2687;3.4;Andromedagalaxie (Plugin Beispiel-Katalog)");
    expect(pluginTargetId({ ...m31, vmag: null }, "K")).toBe("PLG 10.6847;41.2687;-;Andromedagalaxie (Plugin K)");
    const hit = pluginSkyHit(m31, "K");
    expect(hit?.label).toBe("Andromedagalaxie (Plugin K)");
    expect(hit?.kind).toBe("STAR");
    expect(hit?.mag).toBe(3.4);
  });
  it("weist Werte ab, die der Kern nicht annimmt", () => {
    expect(pluginTargetId({ ...m31, raDeg: 360 }, "K")).toBeNull();
    expect(pluginTargetId({ ...m31, decDeg: -91 }, "K")).toBeNull();
    expect(pluginTargetId({ ...m31, vmag: 99 }, "K")).toBeNull();
    expect(pluginTargetId({ ...m31, name: "  " }, "K")).toBeNull();
    expect(pluginSkyHit({ ...m31, raDeg: Number.NaN }, "K")).toBeNull();
  });
  const series = {
    model: "M",
    issuedUnix: 1000,
    validToUnix: 5000,
    points: [
      { timeUnix: 1000, temperatureC: 1 },
      { timeUnix: 2000, temperatureC: 2 },
      { timeUnix: 4000, temperatureC: 4 },
    ],
  };
  it("nimmt den letzten Punkt bis zur Zeit und nichts ausserhalb der Gültigkeit", () => {
    expect(pluginPointAt(series, 1500 * 1000)?.temperatureC).toBe(1);
    expect(pluginPointAt(series, 2000 * 1000)?.temperatureC).toBe(2);
    expect(pluginPointAt(series, 4900 * 1000)?.temperatureC).toBe(4);
    expect(pluginPointAt(series, 999 * 1000)).toBeNull();
    expect(pluginPointAt(series, 5001 * 1000)).toBeNull();
  });
});

describe("Karten- und Rechner-Plugins (P5 Etappe 6)", () => {
  it("benennt die vier Arten", () => {
    expect([kindLabel("catalog"), kindLabel("weather"), kindLabel("map"), kindLabel("calculator")]).toEqual(["Katalog", "Wetter", "Karte", "Rechner"]);
  });
  it("sagt klar, ob Planungswerte freigegeben sind", () => {
    const calc = (granted: boolean, network: string[] = []): PluginInfo => {
      const i = info(network, []);
      return {
        ...i,
        manifest: { ...(i.manifest as NonNullable<PluginInfo["manifest"]>), kind: "calculator", permissions: { network, planning: true } },
        state: { enabled: true, grantedNetwork: [], grantedPlanning: granted },
      };
    };
    expect(permissionText(calc(false))).toContain("Möchte Planungswerte lesen");
    expect(permissionText(calc(false))).toContain("freigegeben ist nichts");
    expect(permissionText(calc(true))).toContain("Darf Planungswerte lesen");
    expect(permissionText(calc(true))).toContain("kein Netz");
    expect(permissionText(calc(true, ["api.example.org"]))).toContain("api.example.org");
  });
});
