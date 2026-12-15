import { describe, expect, it } from "vitest";
import type { HorizonMask, TerrainContact, TrackPoint } from "./api.ts";
import { maskAt, trackSegments } from "./HorizonPanorama.tsx";
import { contactSpread } from "./SkyEvents.tsx";

/** Synthetische Maske: 10° im Osten (90°), sonst 2°, Schritt 1°. */
function mask(): HorizonMask {
  return {
    points: Array.from({ length: 360 }, (_, i) => ({
      azimuthDeg: i,
      elevationDeg: i === 90 ? 10 : 2,
      distanceM: 5000,
      coverageM: 60000,
      elevationBandDeg: null,
    })),
    stepDeg: 1,
    maxDistanceM: 60000,
    complete: true,
    refraction: { kind: "GEOMETRIC" },
  };
}

const pt = (az: number, el: number, utc = "2027-06-23T22:00:00Z"): TrackPoint => ({
  utc,
  azimuthDeg: az,
  elevationAirlessDeg: el,
  elevationObservedDeg: el,
  angularDiameterDeg: 0.5,
});

describe("360°-Horizont (Darstellung)", () => {
  it("interpoliert die Geländekante und läuft über Nord", () => {
    const m = mask();
    expect(maskAt(m, 90)).toBe(10);
    expect(maskAt(m, 89.5)).toBeCloseTo(6, 9);
    expect(maskAt(m, 359.5)).toBeCloseTo(2, 9);
    expect(maskAt(m, -0.5)).toBeCloseTo(2, 9);
  });

  it("teilt Bahnen in vor/hinter dem Gelände und am Nordsprung", () => {
    const segs = trackSegments([pt(88, 5), pt(89.5, 5), pt(90, 5), pt(91, 5), pt(92, 5)], mask());
    expect(segs.map((s) => s.visible)).toEqual([true, false, true]);
    const wrap = trackSegments([pt(358, 20), pt(359, 20), pt(1, 20), pt(2, 20)], mask());
    expect(wrap).toHaveLength(2);
    expect(wrap[1]!.points[0]!.azimuthDeg).toBe(1);
  });
});

describe("Kontaktspanne im Refraktionsband", () => {
  const c = (earliest: string | null, latest: string | null, grazing = false): TerrainContact => ({
    utc: "2027-06-23T23:45:00Z",
    rising: true,
    limb: "upper",
    azimuthDeg: 126.7,
    horizonElevationDeg: 15.1,
    earliestUtc: earliest,
    latestUtc: latest,
    grazing,
  });
  it("zeigt früheste und späteste Abweichung", () => {
    expect(contactSpread(c("2027-06-23T23:43:50Z", "2027-06-23T23:45:55Z"))).toBe("−1 min 10 s / +55 s");
  });
  it("kennzeichnet streifende Kontakte und das geometrische Modell", () => {
    expect(contactSpread(c(null, null, true))).toContain("streifend");
    expect(contactSpread(c(null, null))).toBe("–");
  });
});
