import { describe, expect, it } from "vitest";
import type { PlanetEvent } from "./api.ts";
import { eventAboveHorizon, eventGroup, eventLabel, eventValueDeg, fmtAngle, fmtRa, fmtUncertainty, parsePlanetOptions, planetDotRadius } from "./planets.ts";

const ev = (p: Partial<PlanetEvent>): PlanetEvent => ({
  kind: "OPPOSITION",
  bodies: ["mars"],
  utc: "2027-02-19T15:49:00Z",
  valueDeg: 180,
  sights: [{ body: "mars", azimuthDeg: 100, elevationDeg: -5 }],
  sunElevationDeg: 10,
  angleUncertaintyArcsec: 100,
  ...p,
});

describe("Planetenereignisse", () => {
  it("beschriftet Ereignisse", () => {
    expect(eventLabel(ev({}))).toBe("Mars: Opposition");
    expect(eventLabel(ev({ kind: "PLANET_CONJUNCTION", bodies: ["venus", "jupiter"], valueDeg: 0.5 }))).toBe(
      "Venus – Jupiter: Konjunktion",
    );
    expect(eventLabel(ev({ kind: "OCCULTATION", bodies: ["moon", "mercury"] }))).toBe("Merkur: Bedeckung durch den Mond");
    expect(eventLabel(ev({ kind: "SEPARATION", bodies: ["moon", "venus"], valueDeg: 2.3 }), 5)).toBe("Mond – Venus: Abstand unter 5.00°");
    expect(eventValueDeg(ev({ kind: "MOON_CONJUNCTION", valueDeg: -1.4, closest: { utc: "x", separationDeg: 1.7 } }))).toBe(1.7);
    expect(eventValueDeg(ev({ kind: "OPPOSITION", valueDeg: -4.5 }))).toBe(4.5);
  });

  it("ordnet Gruppen zu", () => {
    expect(eventGroup(ev({ kind: "TRANSIT" }))).toBe("transits");
    expect(eventGroup(ev({ kind: "MOON_CONJUNCTION" }))).toBe("moon");
    expect(eventGroup(ev({ kind: "GREATEST_ELONGATION_EAST" }))).toBe("sun");
  });

  it("prüft die Sichtbarkeit über dem Horizont", () => {
    expect(eventAboveHorizon(ev({}))).toBe(false);
    expect(eventAboveHorizon(ev({ sights: [{ body: "mars", azimuthDeg: 0, elevationDeg: 20 }] }))).toBe(true);
    expect(
      eventAboveHorizon(
        ev({
          kind: "OCCULTATION",
          contacts: [
            { label: "I", utc: "x", azimuthDeg: 0, elevationDeg: -1, sunElevationDeg: -10 },
            { label: "IV", utc: "y", azimuthDeg: 0, elevationDeg: 2, sunElevationDeg: -10 },
          ],
        }),
      ),
    ).toBe(true);
  });
});

describe("Formate", () => {
  it("Winkel", () => {
    expect(fmtAngle(2.5)).toBe("2.50°");
    expect(fmtAngle(0.1)).toBe("6.0′");
    expect(fmtAngle(10 / 3600)).toBe("10″");
  });
  it("Unsicherheit", () => {
    expect(fmtUncertainty(0.2)).toBe("± 1 s");
    expect(fmtUncertainty(52)).toBe("± 52 s");
    expect(fmtUncertainty(1717)).toBe("± 29 min");
    expect(fmtUncertainty(10800)).toBe("± 3 h");
    expect(fmtUncertainty(undefined)).toBe("");
  });
  it("Rektaszension", () => {
    expect(fmtRa(0)).toBe("0 h 0.0 min");
    expect(fmtRa(359.999)).toBe("0 h 0.0 min");
    expect(fmtRa(97.5)).toBe("6 h 30.0 min");
  });
  it("Punktgrösse nach Helligkeit", () => {
    expect(planetDotRadius(-4.5)).toBe(6);
    expect(planetDotRadius(8)).toBe(1.5);
    expect(planetDotRadius(null)).toBe(2);
  });
});

describe("Einstellungen", () => {
  it("liest gespeicherte Planeten-Einstellungen", () => {
    expect(parsePlanetOptions(null)).toEqual({ show: true, track: null });
    expect(parsePlanetOptions('{"show":false,"track":"mars"}')).toEqual({ show: false, track: "mars" });
    expect(parsePlanetOptions('{"track":"pluto"}')).toEqual({ show: true, track: null });
    expect(parsePlanetOptions("kaputt")).toEqual({ show: true, track: null });
  });
});
