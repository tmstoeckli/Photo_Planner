import { describe, expect, it } from "vitest";
import { PANE_KINDS, PANE_TITLE, DEFAULT_SIZE, outsideWindow, paneFromHash, paneLabel, parsePanePrefs, placeWindow, withGeometry, withOpen } from "./paneWindows.ts";

const MAIN = { x: 100, y: 50, w: 1360, h: 900 };
const ONE = [{ x: 0, y: 0, w: 1920, h: 1080 }];
const TWO = [...ONE, { x: 1920, y: 0, w: 2560, h: 1440 }];

describe("Freie Fensteranordnung (G3)", () => {
  it("gespeicherte Lage lesen, Unsinn verwerfen", () => {
    const p = parsePanePrefs(
      JSON.stringify({ open: ["viewfinder", "karte", "viewfinder", "timeline"], geo: { viewfinder: { x: 2000, y: 10, w: 900, h: 680 }, los: { x: 1, y: 1, w: 50, h: 50 }, foo: {} } }),
    );
    expect(p.open).toEqual(["viewfinder", "timeline"]);
    expect(p.geo).toEqual({ viewfinder: { x: 2000, y: 10, w: 900, h: 680 } });
    expect(parsePanePrefs("{kaputt")).toEqual({ open: [], geo: {} });
    expect(parsePanePrefs(null)).toEqual({ open: [], geo: {} });
  });

  it("öffnen, schliessen, Lage merken", () => {
    let p = parsePanePrefs(null);
    p = withOpen(p, "horizon", true);
    p = withOpen(p, "horizon", true);
    p = withOpen(p, "los", true);
    expect(p.open).toEqual(["horizon", "los"]);
    p = withOpen(p, "horizon", false);
    expect(p.open).toEqual(["los"]);
    p = withGeometry(p, "los", { x: 5, y: 6, w: 700, h: 400 });
    expect(parsePanePrefs(JSON.stringify(p)).geo.los).toEqual({ x: 5, y: 6, w: 700, h: 400 });
  });

  it("auf dem zweiten Bildschirm: Lage bleibt; Bildschirm fehlt: neben das Hauptfenster", () => {
    const saved = { x: 2200, y: 100, w: 900, h: 680 };
    expect(placeWindow(saved, { w: 900, h: 680 }, TWO, MAIN)).toEqual(saved);
    const p = placeWindow(saved, { w: 900, h: 680 }, ONE, MAIN);
    // Rechts neben dem Hauptfenster (x = 1468) ist auf 1920 px kein Platz für 300 px → rechts im Hauptfenster.
    expect(p).toEqual({ x: 100 + 1360 - 900 - 24, y: 90, w: 900, h: 680 });
  });

  it("ohne gespeicherte Lage: rechts neben dem Hauptfenster, wenn Platz", () => {
    const small = { x: 0, y: 0, w: 1000, h: 800 };
    expect(placeWindow(undefined, { w: 760, h: 420 }, TWO, small)).toEqual({ x: 1008, y: 40, w: 760, h: 420 });
  });

  it("Titelleiste muss sichtbar sein", () => {
    // Nur 50 px auf dem Bildschirm → neu platzieren.
    expect(placeWindow({ x: 1870, y: 100, w: 900, h: 600 }, { w: 900, h: 600 }, ONE, MAIN).x).toBe(536);
    // Über dem oberen Rand → neu platzieren.
    expect(placeWindow({ x: 200, y: -30, w: 900, h: 600 }, { w: 900, h: 600 }, ONE, MAIN).y).toBe(90);
  });

  it("Ansicht aus der Adresse und Ziehen über den Rand", () => {
    expect(paneFromHash("#pane=viewfinder")).toBe("viewfinder");
    expect(paneFromHash("#pane=karte")).toBeNull();
    expect(paneFromHash("")).toBeNull();
    expect(outsideWindow(-1, 300, 1360, 900)).toBe(true);
    expect(outsideWindow(1361, 300, 1360, 900)).toBe(true);
    expect(outsideWindow(600, 300, 1360, 900)).toBe(false);
  });
});

describe("Weitere gelöste Ansichten (P5, Mehrmonitor)", () => {
  it("3D-Szene, Foto-Overlay, Wetter und Karte sind gelöst bedienbar und haben Titel und Grösse", () => {
    for (const k of ["scene", "photo", "weather", "map"] as const) {
      expect(PANE_KINDS).toContain(k);
      expect(PANE_TITLE[k].length).toBeGreaterThan(2);
      expect(DEFAULT_SIZE[k].w).toBeGreaterThanOrEqual(900);
      expect(paneFromHash(`#pane=${k}`)).toBe(k);
      expect(paneLabel(k)).toBe(`pane-${k}`);
    }
    // Jede Ansicht hat einen eigenen Titel und ein eigenes Label.
    expect(new Set(PANE_KINDS.map((k) => PANE_TITLE[k])).size).toBe(PANE_KINDS.length);
    expect(new Set(PANE_KINDS.map(paneLabel)).size).toBe(PANE_KINDS.length);
  });
  it("gespeicherte Anordnung mit den neuen Ansichten wird gelesen, alte bleibt gültig", () => {
    const p = parsePanePrefs(JSON.stringify({ open: ["map", "scene", "timeline", "karte"], geo: { map: { x: 2000, y: 0, w: 1200, h: 800 } } }));
    expect(p.open).toEqual(["map", "scene", "timeline"]);
    expect(p.geo.map).toEqual({ x: 2000, y: 0, w: 1200, h: 800 });
  });
});
