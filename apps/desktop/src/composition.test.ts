import { describe, expect, it } from "vitest";
import type { Scene } from "./api.ts";
import {
  exportFileName,
  exportPixel,
  exportSize,
  GOLDEN,
  GOLDEN_UV,
  guideLines,
  imageX,
  imageY,
  infoBarHeight,
  infoText,
  metadataFields,
  parseTemplates,
  type PlanFacts,
  POINT_PRESETS,
} from "./composition.ts";
import { placementSubject } from "./CompositionPanel.tsx";
import { VIEWFINDER_WIDTH } from "./Viewfinder.tsx";

const facts: PlanFacts = {
  title: "Mond über dem Eiger",
  utc: "2026-12-24T16:10:00Z",
  timeZone: "Europe/Zurich",
  latitudeDeg: 46.585,
  longitudeDeg: 7.9614,
  rigLabel: "Sony α7R V + FE 200–600",
  focalLengthMm: 600,
  orientation: "LANDSCAPE",
  azimuthDeg: 105.2,
  elevationDeg: 3.14,
  rollDeg: 0,
};

describe("Hilfslinien und Bildpunkte (VIS-007)", () => {
  it("Drittel, Goldener Schnitt, Diagonalen, Mitte", () => {
    expect(GOLDEN).toBeCloseTo(0.381966, 6);
    expect(GOLDEN_UV).toBeCloseTo(0.236068, 6);
    const l = guideLines({ thirds: true, golden: true, diagonals: true, center: true, level: true });
    expect(l.filter((x) => x.kind === "thirds")).toHaveLength(4);
    expect(l.filter((x) => x.kind === "golden")).toHaveLength(4);
    expect(l.filter((x) => x.kind === "diagonals")).toHaveLength(2);
    expect(l.filter((x) => x.kind === "center")).toHaveLength(2);
    // Drittellinie links: bei einem Drittel der Breite
    const left = l.find((x) => x.kind === "thirds" && x.a[1] === -1 && x.a[0] < 0)!;
    expect(imageX(left.a[0], 3000)).toBeCloseTo(1000, 9);
    // Goldener Schnitt links: 38,2 % der Breite
    const gl = l.find((x) => x.kind === "golden" && x.a[1] === -1 && x.a[0] < 0)!;
    expect(imageX(gl.a[0], 1000)).toBeCloseTo(381.966, 3);
    expect(guideLines({ thirds: false, golden: false, diagonals: false, center: false, level: true })).toEqual([]);
  });

  it("Bildpunkte liegen auf den Linien", () => {
    const p = Object.fromEntries(POINT_PRESETS.map((x) => [x.id, x]));
    const tl = exportPixel(p["thirds-tl"]!.u, p["thirds-tl"]!.v, { width: 3000, height: 2000 });
    expect(tl.x).toBeCloseTo(1000, 9);
    expect(tl.y).toBeCloseTo(666.667, 3);
    expect(exportPixel(p["center"]!.u, p["center"]!.v, { width: 3000, height: 2000 })).toEqual({ x: 1500, y: 1000 });
    const gbr = exportPixel(p["golden-br"]!.u, p["golden-br"]!.v, { width: 1000, height: 1000 });
    expect(gbr.x).toBeCloseTo(618.034, 3);
    expect(gbr.y).toBeCloseTo(618.034, 3);
  });
});

describe("Export stimmt mit dem Sucher überein (Abnahme VIS-007)", () => {
  it("gleiches Seitenverhältnis, jeder Punkt liegt höchstens 0,5 px neben dem skalierten Sucherpunkt", () => {
    for (const frame of [
      { widthMm: 36, heightMm: 24 },
      { widthMm: 24, heightMm: 36 },
      { widthMm: 23.5, heightMm: 15.6 },
      { widthMm: 36, heightMm: 20.25 },
    ]) {
      for (const w of [320, 1999, 3000, 6000, 10_000]) {
        const size = exportSize(w, frame);
        const vfH = (VIEWFINDER_WIDTH * frame.heightMm) / frame.widthMm;
        const scale = size.width / VIEWFINDER_WIDTH;
        for (const [u, v] of [
          [-1, 1],
          [1, -1],
          [1 / 3, 1 / 3],
          [-0.236, 0.9],
          [0, 0],
        ] as const) {
          const e = exportPixel(u, v, size);
          expect(Math.abs(e.x - imageX(u, VIEWFINDER_WIDTH) * scale)).toBeLessThan(1e-9);
          expect(Math.abs(e.y - imageY(v, vfH) * scale)).toBeLessThanOrEqual(0.5);
        }
      }
    }
  });

  it("Grösse und Infozeile", () => {
    expect(exportSize(3000, { widthMm: 36, heightMm: 24 })).toEqual({ width: 3000, height: 2000 });
    expect(exportSize(3000, { widthMm: 24, heightMm: 36 })).toEqual({ width: 3000, height: 4500 });
    expect(exportSize(50, { widthMm: 36, heightMm: 24 }).width).toBe(320);
    expect(exportSize(99_999, { widthMm: 36, heightMm: 24 }).width).toBe(10_000);
    expect(exportSize(Number.NaN, { widthMm: 36, heightMm: 24 }).width).toBe(3000);
    expect(infoBarHeight(2000)).toBe(44);
    expect(infoBarHeight(300)).toBe(14);
  });
});

describe("Angaben im Bild und in der Datei", () => {
  it("Infozeile", () => {
    expect(infoText(facts)).toBe(
      "Mond über dem Eiger · 24.12.2026, 17:10 MEZ · 46.58500° N 7.96140° O · Sony α7R V + FE 200–600 · 600 mm · Az 105.2° · Höhe 3.1°",
    );
    expect(infoText({ ...facts, latitudeDeg: null, orientation: "PORTRAIT", rollDeg: -2.5, utc: "2026-07-01T20:00:00Z" })).toBe(
      "Mond über dem Eiger · 01.07.2026, 22:00 MESZ · Sony α7R V + FE 200–600 · 600 mm hoch · Az 105.2° · Höhe 3.1° · Roll -2.5°",
    );
  });

  it("Metadaten und Dateiname", () => {
    expect(metadataFields(facts)).toEqual([
      ["utc", "2026-12-24T16:10:00Z"],
      ["latitudeDeg", "46.585000"],
      ["longitudeDeg", "7.961400"],
      ["camera", "Sony α7R V + FE 200–600"],
      ["focalLengthMm", "600"],
      ["orientation", "LANDSCAPE"],
      ["azimuthDeg", "105.200"],
      ["elevationDeg", "3.140"],
      ["rollDeg", "0.0"],
    ]);
    expect(exportFileName(facts.utc, "Europe/Zurich", "PNG")).toBe("photoplanner-2026-12-24-1710.png");
    expect(exportFileName("2026-07-01T22:05:00Z", "Europe/Zurich", "JPEG")).toBe("photoplanner-2026-07-02-0005.jpg");
  });
});

describe("Vorlagen und Ziel", () => {
  it("eigene Vorlagen lesen, Ungültiges fällt weg", () => {
    const t = parseTemplates(
      JSON.stringify([
        { id: "a", name: " Mein Mond ", guides: { thirds: true, level: true }, point: "thirds-tr", orientation: "PORTRAIT" },
        { id: "b", name: "", guides: {} },
        { id: "c", name: "unbekannter Punkt", guides: {}, point: "irgendwo", orientation: "SCHRÄG" },
        "Unsinn",
      ]),
    );
    expect(t).toEqual([
      { id: "a", name: "Mein Mond", guides: { thirds: true, golden: false, diagonals: false, center: false, level: true }, point: "thirds-tr", orientation: "PORTRAIT" },
      { id: "c", name: "unbekannter Punkt", guides: { thirds: false, golden: false, diagonals: false, center: false, level: false }, point: null, orientation: null },
    ]);
    expect(parseTemplates("kein JSON")).toEqual([]);
    expect(parseTemplates(null)).toEqual([]);
  });

  it("Ziel vor Himmelsobjekt vor Mond", () => {
    const img = (u: number, v: number) => ({ u, v, xMm: 0, yMm: 0, inFrame: true });
    const base = {
      target: null,
      bodies: [{ body: "moon", image: img(0.5, 0.1) }],
      sky: { target: { label: "M 31", image: img(-0.2, 0.3) } },
    } as unknown as Scene;
    expect(placementSubject(base, null)).toMatchObject({ label: "M 31", u: -0.2 });
    expect(placementSubject({ ...base, sky: undefined } as unknown as Scene, null)).toMatchObject({ label: "Mond", u: 0.5 });
    expect(placementSubject({ ...base, target: { image: img(0.1, 0.1) } } as unknown as Scene, "Eiger")).toMatchObject({ label: "Eiger" });
    expect(placementSubject({ target: null, bodies: [{ body: "moon", image: null }] } as unknown as Scene, null)).toBeNull();
  });
});
