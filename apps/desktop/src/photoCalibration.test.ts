import { describe, expect, it } from "vitest";
import type { CalibrationReport } from "./api.ts";
import {
  clientToPixel,
  fixed,
  MIN_LANDMARKS,
  missingForCalibration,
  overlayRig,
  parseNumber,
  qualityText,
  reportText,
  toInput,
  toOverlay,
  MAX_LANDMARKS,
  type LandmarkDraft,
} from "./photoCalibration.ts";
import { alignedRig, alignmentOf } from "./photoCalibration.ts";
import { defaultRig, fromProjectJson, newPlan, toProjectJson } from "./project.ts";

const draft = (over: Partial<LandmarkDraft> = {}): LandmarkDraft => ({
  id: "a",
  label: "Eiger",
  uPx: 100,
  vPx: 200,
  latitude: "46.5775",
  longitude: "8.0053",
  height: "",
  ...over,
});

const report = (over: Partial<CalibrationReport["fit"]> = {}): CalibrationReport => ({
  fit: {
    azimuthDeg: 144.2558,
    elevationDeg: 14.3759,
    rollDeg: 0.5,
    focalLengthMm: 24,
    focalFitted: false,
    residuals: [
      { label: "Eiger", dxPx: 1, dyPx: -1, errorPx: Math.SQRT2, errorDeg: 0.008, predictedUPx: 101, predictedVPx: 199 },
    ],
    rmsPx: 1.4,
    rmsDeg: 0.008,
    maxPx: 1.4,
    degreesOfFreedom: 3,
    degPerPx: 0.0057,
    notes: ["Hinweis eins"],
    ...over,
  },
  frame: { widthMm: 36, heightMm: 24, focalLengthMm: 24 },
  landmarks: [{ label: "Eiger", azimuthDeg: 128.3, elevationDeg: 15.55, rangeM: 6600 }],
  refractionK: 0.13,
  cameraHeightM: 2233.2,
  methodNotes: ["Verfahren"],
});

describe("Eingaben", () => {
  it("liest Zahlen mit Punkt oder Komma und verwirft Ungültiges", () => {
    expect(parseNumber("46,5775")).toBeCloseTo(46.5775);
    expect(parseNumber(" 12 ")).toBe(12);
    expect(parseNumber("")).toBeNull();
    expect(parseNumber("abc")).toBeNull();
  });

  it("macht aus einer vollständigen Landmarke eine Eingabe, aus einer unvollständigen nichts", () => {
    expect(toInput(draft())).toEqual({ label: "Eiger", uPx: 100, vPx: 200, latitudeDeg: 46.5775, longitudeDeg: 8.0053, heightM: null });
    expect(toInput(draft({ height: "3967" }))?.heightM).toBe(3967);
    expect(toInput(draft({ latitude: "" }))).toBeNull();
    expect(toInput(draft({ latitude: "91" }))).toBeNull();
    expect(toInput(draft({ label: "  " }))?.label).toBe("Landmarke");
  });

  it("sagt, was zur Kalibrierung fehlt", () => {
    expect(missingForCalibration([draft(), draft({ id: "b" })])).toContain(`${MIN_LANDMARKS}`);
    expect(missingForCalibration([draft(), draft({ id: "b" }), draft({ id: "c", latitude: "" })])).toContain("fehlt die Position");
    expect(missingForCalibration([draft(), draft({ id: "b" }), draft({ id: "c" })])).toBeNull();
  });
});

describe("Zahlen", () => {
  it("zeigt kein Minus bei einem Wert, der auf null rundet", () => {
    expect(fixed(-0.04, 1)).toBe("0.0");
    expect(fixed(-0.06, 1)).toBe("-0.1");
    expect(fixed(12.345, 2)).toBe("12.35");
  });
});

describe("Mausposition", () => {
  const rect = { left: 10, top: 20, width: 600, height: 400 };
  it("rechnet die Position im Anzeigebereich in Bildpixel um", () => {
    expect(clientToPixel(rect, 310, 220, 6000, 4000)).toEqual({ uPx: 3000, vPx: 2000 });
    expect(clientToPixel(rect, 10, 20, 6000, 4000)).toEqual({ uPx: 0, vPx: 0 });
    expect(clientToPixel(rect, 313.3, 223.3, 6000, 4000)).toEqual({ uPx: 3033, vPx: 2033 });
  });
  it("verwirft Positionen ausserhalb des Fotos", () => {
    expect(clientToPixel(rect, 5, 100, 6000, 4000)).toBeNull();
    expect(clientToPixel(rect, 100, 500, 6000, 4000)).toBeNull();
    expect(clientToPixel({ ...rect, width: 0 }, 100, 100, 6000, 4000)).toBeNull();
  });
});

describe("Überlagerung", () => {
  it("nimmt Fenster, Brennweite und Roll aus der Kalibrierung", () => {
    const { rig } = overlayRig(defaultRig(), report());
    expect(rig.sensorWidthMm).toBe(36);
    expect(rig.sensorHeightMm).toBe(24);
    expect(rig.focalLengthMm).toBe(24);
    expect(rig.rollDeg).toBe(0.5);
    expect(rig.orientation).toBe("LANDSCAPE");
    expect(rig.cropMode).toBe("FULL_SENSOR");
    expect(rig.aspectRatio).toBeUndefined();
  });
  it("wählt Hochformat bei einem hochformatigen Foto", () => {
    const r = report();
    r.frame = { widthMm: 16, heightMm: 24, focalLengthMm: 24 };
    expect(overlayRig(defaultRig(), r).rig.orientation).toBe("PORTRAIT");
  });
  it("behält die Verzeichnung nur, wenn der Normierungsradius zum Fenster passt", () => {
    const rig = { ...defaultRig(), distortion: { k1: -0.05, k2: 0, k3: 0, interpolated: false, enabled: true } } as ReturnType<typeof defaultRig>;
    const fit = report();
    fit.frame = { widthMm: 36, heightMm: 24, focalLengthMm: 24, distortion: { normRadiusMm: Math.hypot(36, 24) / 2 } };
    expect(overlayRig(rig, fit).distortionKept).toBe(true);
    fit.frame = { widthMm: 36, heightMm: 20.25, focalLengthMm: 24, distortion: { normRadiusMm: Math.hypot(36, 24) / 2 } };
    const dropped = overlayRig(rig, fit);
    expect(dropped.distortionKept).toBe(false);
    expect(dropped.rig.distortion).toBeUndefined();
  });
});

describe("Bericht", () => {
  it("bewertet den Fehler nach dem Anteil an der Bildseite und nennt geringe Überbestimmung", () => {
    expect(qualityText(report({ rmsPx: 3 }), 6000)).toBe("gut");
    expect(qualityText(report({ rmsPx: 30 }), 6000)).toBe("brauchbar");
    expect(qualityText(report({ rmsPx: 200 }), 6000)).toBe("schwach");
    expect(qualityText(report({ rmsPx: 3, degreesOfFreedom: 2 }), 6000)).toBe("gut (wenig überbestimmt)");
  });
  it("dokumentiert Ausrichtung, Abweichungen in Pixeln und Grad und die Hinweise", () => {
    const text = reportText(report(), { photoName: "IMG_1.jpg", widthPx: 6000, heightPx: 4000, cameraLabel: "Männlichen", capture: null });
    expect(text).toContain("IMG_1.jpg (6000 × 4000 px)");
    expect(text).toContain("Azimut 144.256°");
    expect(text).toContain("Roll 0");
    expect(text).toContain("Eiger | 100");
    expect(text).toContain("Hinweis eins");
    expect(text).toContain("Verfahren");
    expect(text).not.toContain("Aufnahmezeit");
  });
});

describe("Foto-Overlay im Projekt", () => {
  const photo = { fileName: "eiger.jpg", path: "C:/Fotos/eiger.jpg", widthPx: 6000, heightPx: 4000 };
  const landmark = { id: "lm1", label: "x".repeat(300), uPx: 10.5, vPx: 20, latitude: "46.5776", longitude: "8.0053", height: "" };

  it("übernimmt Eingaben, kürzt auf die Grenzen des Vertrags und verwirft eine ungültige Brennweite", () => {
    const o = toOverlay(photo, "85,5", true, Array.from({ length: 45 }, () => landmark));
    expect(o.focalLengthMm).toBe(85.5);
    expect(o.fitFocalLength).toBe(true);
    expect(o.landmarks).toHaveLength(MAX_LANDMARKS);
    expect(o.landmarks[0]?.label).toHaveLength(200);
    expect(toOverlay(photo, "", false, []).focalLengthMm).toBeNull();
    expect(toOverlay(photo, "-3", false, []).focalLengthMm).toBeNull();
  });

  it("übersteht Speichern und Öffnen des Projekts", () => {
    const overlay = toOverlay(photo, "85", false, [{ ...landmark, label: "Eiger" }]);
    const plan = { ...newPlan(), photoOverlay: overlay };
    expect(fromProjectJson(toProjectJson(plan)).photoOverlay).toEqual(overlay);
    expect(fromProjectJson(toProjectJson(newPlan())).photoOverlay).toBeNull();
  });
});

describe("Ausrichtung in die Planung übernehmen", () => {
  const report = {
    fit: { azimuthDeg: 208.1234, elevationDeg: 26.5, rollDeg: -1.23456, focalLengthMm: 85.4321 },
    frame: { widthMm: 24, heightMm: 36 },
  } as unknown as Parameters<typeof alignmentOf>[0];

  it("übernimmt Richtung, Roll, Brennweite und Hochformat", () => {
    const a = alignmentOf(report, "2026-08-01T05:00:00Z");
    expect(a).toEqual({ azimuthDeg: 208.1234, elevationDeg: 26.5, rollDeg: -1.235, focalLengthMm: 85.43, orientation: "PORTRAIT", utc: "2026-08-01T05:00:00Z" });
    const rig = alignedRig({ label: "Kamera", focalLengthMm: 600, rollDeg: 0, orientation: "LANDSCAPE", sensorWidthMm: 36 } as never, a);
    expect(rig).toMatchObject({ label: "Kamera", sensorWidthMm: 36, focalLengthMm: 85.43, rollDeg: -1.235, orientation: "PORTRAIT" });
  });
});
