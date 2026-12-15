import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ResultDetails } from "./ResultDetails.tsx";

describe("Ergebnisdetails (FR-003)", () => {
  it("zeigt Methode, Quelle mit Stand, Zeitpunkt, Unsicherheit und Einflussgrössen", () => {
    const html = renderToStaticMarkup(
      createElement(ResultDetails, {
        result: {
          value: null,
          method: { id: "geo.line-of-sight", description: "Sichtlinie", implementationVersion: "0.1.0" },
          sources: [{ id: "copernicus-dem", version: "GLO-30 (N46_E007.tif, Dateistand 2024-05-01)" }],
          uncertainty: { status: "unknown", note: "Rasterweite 30 m" },
          warnings: [{ code: "HEIGHT_NOT_TRANSFORMED", message: "Höhen über EGM2008 ohne Geoidmodell" }],
          calculatedAt: "2026-12-15T08:00:00Z",
        },
      }),
    );
    expect(html).toContain("Sichtlinie");
    expect(html).toContain("Kern 0.1.0");
    expect(html).toContain("Dateistand 2024-05-01");
    expect(html).toContain("nicht quantifiziert");
    expect(html).toContain("Rasterweite 30 m");
    expect(html).toContain("ohne Geoidmodell");
    expect(html).not.toContain("Berechnet</dt><dd>–");
  });

  it("sagt, wenn keine externen Daten verwendet wurden", () => {
    const html = renderToStaticMarkup(
      createElement(ResultDetails, {
        result: { value: null, method: { id: "photo.fov", description: "Bildwinkel" }, sources: [], uncertainty: { status: "bounded", note: "" }, warnings: [] },
      }),
    );
    expect(html).toContain("keine externen Daten");
    expect(html).toContain("durch Tests belegte Schranke");
  });
});
