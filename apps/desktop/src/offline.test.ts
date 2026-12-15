import { describe, expect, it } from "vitest";
import { bboxAround, bboxFromText, bboxProblem, bboxToText, formatBytes, offlineStyle, parseDecimal, tileBase } from "./offline.ts";

describe("Offline-Pakete", () => {
  it("wählt die Protokoll-URL je Plattform", () => {
    expect(tileBase("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe("http://pptiles.localhost");
    expect(tileBase("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)")).toBe("pptiles://localhost");
  });

  it("formatiert Grössen wie die übrige Oberfläche (de-CH)", () => {
    expect(formatBytes(93_000_000)).toBe("93 MB");
    expect(formatBytes(8_661_683)).toBe("8.7 MB");
    expect(formatBytes(10_000_000_000)).toBe("10 GB");
    expect(formatBytes(512)).toBe("512 B");
  });

  it("prüft Gebiete wie der Kern", () => {
    const b = bboxAround(46.62, 7.95);
    expect(bboxProblem(b)).toBeNull();
    expect(b.maxLatitudeDeg - b.minLatitudeDeg).toBeCloseTo(0.27, 1);
    expect(bboxProblem({ ...b, maxLatitudeDeg: b.minLatitudeDeg })).toMatch(/kleiner/);
    expect(bboxProblem({ minLatitudeDeg: 45, minLongitudeDeg: 5, maxLatitudeDeg: 48.5, maxLongitudeDeg: 6 })).toMatch(/3°/);
    expect(bboxProblem({ ...b, minLongitudeDeg: NaN })).toMatch(/unvollständig/);
  });

  it("Koordinatenfelder nehmen Punkt und Komma an, auch während des Tippens", () => {
    expect(parseDecimal("46.45")).toBe(46.45);
    expect(parseDecimal("46,45")).toBe(46.45);
    expect(parseDecimal("46.")).toBe(46);
    expect(parseDecimal("-7,5")).toBe(-7.5);
    expect(parseDecimal("")).toBeNaN();
    expect(parseDecimal("46.4.5")).toBeNaN();
    // Der Text bleibt erhalten (kein Zurückschreiben von «46.» zu «46»).
    const t = { ...bboxToText(bboxAround(46.62, 7.95)), minLatitudeDeg: "46." };
    expect(t.minLatitudeDeg).toBe("46.");
    expect(bboxFromText({ ...t, minLatitudeDeg: "46,45" }).minLatitudeDeg).toBe(46.45);
  });

  it("Offline-Stil braucht kein Netz", () => {
    const empty = offlineStyle({ basemapBounds: [], basemapMaxZoom: null, glyphs: false }, "http://pptiles.localhost");
    expect(Object.keys(empty.sources)).toEqual([]);
    const full = offlineStyle(
      {
        basemapBounds: [{ minLatitudeDeg: 46.45, minLongitudeDeg: 7.75, maxLatitudeDeg: 46.75, maxLongitudeDeg: 8.15 }],
        basemapMaxZoom: 14,
        glyphs: true,
      },
      "http://pptiles.localhost",
    );
    const urls = JSON.stringify(full).match(/(https?|pptiles):\/\/[^"\s/]+/g) ?? [];
    // Nur das lokale Protokoll; Links in der Quellenangabe sind keine Abrufe.
    const fetched = [full.glyphs, ...Object.values(full.sources).flatMap((s) => ("tiles" in s ? (s.tiles ?? []) : []))];
    expect(fetched.every((u) => u?.startsWith("http://pptiles.localhost/"))).toBe(true);
    expect(urls.filter((u) => !u.includes("pptiles")).every((u) => /openstreetmap\.org|protomaps\.com/.test(u))).toBe(true);
    const peaks = full.layers.find((l) => l.id === "peaks");
    expect(peaks).toBeDefined();
    // Ohne Schriften keine Beschriftungsebenen (sie könnten nicht gezeichnet werden).
    const noGlyphs = offlineStyle({ basemapBounds: full.sources.protomaps ? [{ minLatitudeDeg: 46, minLongitudeDeg: 7, maxLatitudeDeg: 47, maxLongitudeDeg: 8 }] : [], basemapMaxZoom: 14, glyphs: false });
    expect(noGlyphs.layers.some((l) => l.type === "symbol")).toBe(false);
  });
});
