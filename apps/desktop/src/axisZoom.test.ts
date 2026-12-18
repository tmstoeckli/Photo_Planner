import { describe, expect, it } from "vitest";
import { FULL, clampWindow, fromView, panAxis, tickStep, toView, zoomAxis } from "./axisZoom.ts";

const MIN = 1 / 48; // Zeitleiste: 30 min von 24 h

describe("Zoom auf der waagrechten Achse (G2, Horizont und Zeitleiste)", () => {
  it("Zeitleiste auf 08:00–12:00 eines Tages ab 00:00", () => {
    // Vom ganzen Tag um 10:00 (Mitte des Fensters) auf das Sechsfache vergrössern.
    const w = zoomAxis(FULL, 6, 10 / 24, MIN);
    expect(w.span).toBeCloseTo(4 / 24, 12);
    // 10:00 bleibt bei 10/24 der Anzeige stehen: from = 10/24 − 10/24 · 4/24.
    expect(fromView(w, 10 / 24)).toBeCloseTo(10 / 24, 12);
    // Ein Fenster 08–12 h direkt:
    const v = clampWindow({ from: 8 / 24, span: 4 / 24 }, MIN);
    expect(toView(v, 8 / 24)).toBeCloseTo(0, 12);
    expect(toView(v, 12 / 24)).toBeCloseTo(1, 12);
    expect(toView(v, 10 / 24)).toBeCloseTo(0.5, 12);
  });

  it("Fenster bleibt in der Achse; kleinster Ausschnitt begrenzt", () => {
    expect(zoomAxis(FULL, 1000, 0.5, MIN).span).toBe(MIN);
    expect(zoomAxis({ from: 0.5, span: 0.25 }, 0.01, 0.5, MIN)).toEqual(FULL);
    expect(panAxis({ from: 0.1, span: 0.2 }, 1, MIN)).toEqual({ from: 0, span: 0.2 });
    expect(panAxis({ from: 0.7, span: 0.2 }, -1, MIN).from).toBeCloseTo(0.8, 12);
  });

  it("Teilstriche: ganzer Tag alle 2 h, 4 h alle 30 min", () => {
    const steps = [120, 60, 30, 15, 10, 5];
    expect(tickStep(FULL, 1440, steps)).toBe(120);
    expect(tickStep({ from: 0.3, span: 4 / 24 }, 1440, steps)).toBe(30);
    // Horizont: 360° alle 45°, 60° alle 5°.
    expect(tickStep(FULL, 360, [45, 15, 10, 5, 2, 1], 8)).toBe(45);
    expect(tickStep({ from: 0, span: 60 / 360 }, 360, [45, 15, 10, 5, 2, 1], 12)).toBe(5);
  });
});
