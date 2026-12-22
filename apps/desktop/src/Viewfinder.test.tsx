import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { Scene } from "./api.ts";
import { Viewfinder } from "./Viewfinder.tsx";

const img = (u: number, v: number) => ({ u, v });

/** Kleinste Szene: Bild 36 × 24 mm, Gelände unterhalb der Mitte (v < 0), ein Satellit und zwei Kometen. */
function scene(over: Record<string, unknown> = {}): Scene {
  return {
    fieldOfView: { frame: { widthMm: 36, heightMm: 24 } },
    pointing: { azimuthDeg: 180, elevationDeg: 10, rollDeg: 0 },
    horizon: [-1.2, 1.2].map((u) => ({ azimuthDeg: 0, elevationDeg: 0, distanceM: 1000, image: img(u, 0) })),
    horizonComplete: true,
    bodies: [],
    target: null,
    tracks: [],
    refraction: "NONE",
    skyObjects: {
      satellite: {
        name: "ISS (ZARYA)",
        noradId: 25544,
        elementAgeDays: 1,
        points: [{ utc: "2026-12-21T04:15:33Z", offsetS: 0, azimuthDeg: 180, elevationDeg: -5, sunlit: true, image: img(0.2, -0.4) }],
      },
      comets: [
        { label: "2P/Encke", azimuthDeg: 180, elevationDeg: 20, detail: "frei", image: img(-0.3, 0.5) },
        { label: "Verdeckt-Komet", azimuthDeg: 180, elevationDeg: -2, detail: "hinter dem Hang", image: img(-0.5, -0.3) },
      ],
      radiants: [],
    },
    ...over,
  } as unknown as Scene;
}

const render = (s: Scene) => renderToStaticMarkup(createElement(Viewfinder, { scene: s, id: "test-vf" }));

describe("Sucher: verfolgte Körper hinter dem Gelände", () => {
  it("zeichnet Satellit und Kometen ein zweites Mal blass in einer Gruppe, die auf das Gelände zugeschnitten ist", () => {
    const html = render(scene());
    // Ausschnitt mit derselben Fläche wie das Gelände.
    const terrain = /<path d="([^"]+)" class="vf-terrain"/.exec(html)?.[1];
    expect(terrain).toBeTruthy();
    expect(html).toContain(`<clipPath id="test-vf-covered"><path d="${terrain}"></path></clipPath>`);
    // Blasse Gruppe mit Satellit und beiden Kometen, über dem Gelände (nach dem Geländepfad).
    const covered = html.slice(html.indexOf('class="vf-covered no-export"'));
    expect(html.indexOf('class="vf-covered no-export"')).toBeGreaterThan(html.indexOf('class="vf-terrain"'));
    expect(html).toContain('<g clip-path="url(#test-vf-covered)" class="vf-covered no-export">');
    expect(covered).toContain("ISS (ZARYA)");
    expect(covered).toContain("Verdeckt-Komet");
    expect(covered).toContain("2P/Encke");
  });

  it("zeichnet die normalen Marken weiter (unter dem Gelände) und nichts doppelt ohne Gelände", () => {
    const html = render(scene());
    // Beschriftung normal (unter dem Gelände) und blass (darüber): je zweimal.
    expect(html.match(/>ISS \(ZARYA\)</g)?.length).toBe(2);
    expect(html.match(/>Verdeckt-Komet /g)?.length).toBe(2);
    const normal = html.slice(0, html.indexOf('class="vf-terrain"'));
    expect(normal).toContain("ISS (ZARYA)");
    expect(normal).toContain("Verdeckt-Komet");
    // Ohne Gelände (kein Horizont) und ohne Hindernisse gibt es nichts, was verdeckt: keine blasse Kopie.
    const flat = render(scene({ horizon: [] }));
    expect(flat).not.toContain('class="vf-covered no-export"');
    expect(flat).not.toContain("-covered");
    expect(flat.match(/>ISS \(ZARYA\)</g)?.length).toBe(1);
  });

  it("ohne verfolgte Körper keine blasse Gruppe", () => {
    const html = render(scene({ skyObjects: { comets: [], radiants: [] } }));
    expect(html).not.toContain("-covered");
    expect(html).toContain('class="vf-terrain"');
  });

  it("Hindernisse (Gebäude) verdecken ebenfalls: ihr Umriss gehört zum Ausschnitt", () => {
    const s = scene({
      obstacles: {
        stepDeg: 1,
        buildings: [0, 1, 2].map((i) => ({ azimuthDeg: 170 + i, elevationDeg: 30, distanceM: 50, image: img(-0.2 + i * 0.1, 0.3) })),
        vegetation: [],
      },
    });
    const html = render(s);
    const clip = html.slice(html.indexOf('<clipPath id="test-vf-covered">'), html.indexOf("</clipPath>", html.indexOf('<clipPath id="test-vf-covered">')));
    expect(clip.match(/<path /g)?.length).toBe(2); // Gelände und ein Gebäudeabschnitt
  });
});

describe("Sucher: echte Nebelumrisse", () => {
  const sq = (h: number) => [img(-h, -h), img(h, -h), img(h, h), img(-h, h)];
  const dso = (over: Record<string, unknown>) => ({
    id: "DSO NGC1976",
    designation: "M 42",
    name: "Orionnebel",
    kind: "Cl+N",
    messier: true,
    mag: 4,
    majorArcmin: 90,
    image: img(0, 0),
    outline: sq(0.3),
    ...over,
  });
  const withDso = (d: Record<string, unknown>) => ({ ...scene(), sky: {
      options: { labels: false },
      deepSky: [d],
      stars: [],
      borders: [],
      lines: [],
      labels: [],
      milkyWay: { band: [], center: { image: null, visible: false }, equator: [] },
      target: null,
    },
  }) as unknown as Scene;

  it("zeichnet die echten Umrisse (grösster zuerst, drei Stufen) anstelle der Ellipse", () => {
    const html = render(withDso(dso({ contours: [sq(0.1), sq(0.5), sq(0.25)] })));
    expect(html).toContain("vf-dso-real");
    expect(html.match(/vf-dso-level-0/g)).toHaveLength(1);
    expect(html.match(/vf-dso-level-1/g)).toHaveLength(1);
    expect(html.match(/vf-dso-level-2/g)).toHaveLength(1);
    // Die Ellipse (ein einzelner Pfad mit der Typklasse) entfällt.
    expect(html).not.toMatch(/<path[^>]*class="vf-dso vf-dso-nebula"/);
    // Der erste Pfad ist der grösste (±0,5 → 36 mm Bildbreite füllt die Breite 1, also grösster Abstand).
    const first = /<path d="M ([\d.-]+),/.exec(html.slice(html.indexOf("vf-dso-real")));
    expect(first).not.toBeNull();
  });

  it("bleibt bei der Ellipse, wenn es keine echten Umrisse gibt oder sie unter 6 px klein sind", () => {
    const plain = render(withDso(dso({ contours: [] })));
    expect(plain).not.toContain("vf-dso-real");
    expect(plain).toMatch(/<path[^>]*class="vf-dso vf-dso-nebula"/);
    const tiny = render(withDso(dso({ contours: [sq(0.0005)] })));
    expect(tiny).not.toContain("vf-dso-real");
    // Altes Format ohne Feld.
    expect(render(withDso(dso({})))).toMatch(/<path[^>]*class="vf-dso vf-dso-nebula"/);
  });
});
