import { describe, expect, it } from "vitest";
import { withDrag } from "./mapDrag.ts";

const obsA = { id: "a", latitudeDeg: 46.6, longitudeDeg: 7.94 };
const obsB = { id: "b", latitudeDeg: 46.58, longitudeDeg: 7.96 };
const eiger = { id: "t", latitudeDeg: 46.5776, longitudeDeg: 8.0053 };
const props = {
  observers: [obsA, obsB],
  targets: [eiger],
  sightLines: [{ from: obsA, to: eiger, visible: true }],
};

describe("Punkte auf der Karte ziehen (G1, nur Darstellung)", () => {
  it("ohne Ziehen bleibt alles gleich", () => {
    expect(withDrag(props, null)).toBe(props);
  });

  it("gezogener Standort und seine Sichtlinien folgen, andere Punkte nicht", () => {
    const to = { latitudeDeg: 46.61, longitudeDeg: 7.95 };
    const p = withDrag(props, { kind: "observer", id: "a", from: obsA, to });
    expect(p.observers[0]).toEqual({ id: "a", ...to });
    expect(p.observers[1]).toBe(obsB);
    expect(p.targets[0]).toBe(eiger);
    expect(p.sightLines[0]).toEqual({ from: to, to: eiger, visible: true });
    // Die Eingabe bleibt unverändert.
    expect(props.observers[0]).toEqual(obsA);
  });

  it("gezogenes Ziel: Sichtlinie endet an der neuen Lage", () => {
    const to = { latitudeDeg: 46.57, longitudeDeg: 8.01 };
    const p = withDrag(props, { kind: "target", id: "t", from: eiger, to });
    expect(p.targets[0]).toEqual({ id: "t", ...to });
    expect(p.sightLines[0]?.to).toEqual(to);
    expect(p.sightLines[0]?.from).toBe(obsA);
  });
});
