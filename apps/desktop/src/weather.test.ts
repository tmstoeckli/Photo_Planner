import { describe, expect, it } from "vitest";
import {
  ageHoursText,
  AGREEMENT_TEXT,
  airText,
  chanceText,
  fogRangeText,
  forecastStateLine,
  moonPercent,
  rangeText,
  ratingText,
  resolutionText,
  weatherValue,
} from "./weather.ts";

const n = (v: number, d: number) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

describe("weather texts", () => {
  it("formats values and missing values", () => {
    expect(weatherValue(3.46, 1)).toBe(n(3.46, 1));
    expect(weatherValue(100, 0)).toBe("100");
    expect(weatherValue(null, 1)).toBe("–");
    expect(weatherValue(Number.NaN, 1)).toBe("–");
  });

  it("describes the age of a model run", () => {
    expect(ageHoursText(0.4)).toBe("vor weniger als 1 h");
    expect(ageHoursText(5.9)).toBe("vor 5 h");
    expect(ageHoursText(24)).toBe("vor 1 Tag");
    expect(ageHoursText(53.2)).toBe("vor 2 Tagen 5 h");
    expect(ageHoursText(null)).toBe("Alter unbekannt");
  });

  it("names state and model agreement", () => {
    expect(forecastStateLine({ state: "STALE", ageH: 14 })).toBe("veraltet, Modelllauf vor 14 h");
    expect(AGREEMENT_TEXT.DIFFER).toBe("Modelle uneinig");
    expect(resolutionText({ resolutionH: 3 })).toBe("3 h");
    expect(resolutionText({ resolutionH: null })).toBe("–");
  });

  it("writes the fog top as a range with its bounds", () => {
    expect(fogRangeText(689, 1381, 511)).toBe("689–1381 m".replace("1381", n(1381, 0)));
    expect(fogRangeText(511, 667, 511)).toBe(`bodennah, unter ${n(667, 0)} m`);
    expect(fogRangeText(1480, null, 511)).toBe(`mindestens ${n(1480, 0)} m`);
    expect(fogRangeText(null, null, 511)).toBe("–");
  });

  it("never turns missing data into a value (MET-002, MET-003)", () => {
    expect(chanceText(null)).toBe("keine Angabe");
    expect(chanceText("HIGH")).toBe("hoch");
    expect(ratingText(null)).toBe("keine Angabe");
    expect(airText(null)).toBe("keine Angabe");
    expect(airText("POOR")).toBe("unruhig");
    expect(ratingText("GOOD")).toBe("günstig");
  });

  it("writes ranges over the models and the moon", () => {
    expect(rangeText(null, null)).toBe("–");
    expect(rangeText(100, 100)).toBe("100");
    expect(rangeText(98, 100)).toBe("98–100");
    expect(rangeText(111.5, 196.8)).toBe(`${n(111.5, 0)}–${n(196.8, 0)}`);
    expect(moonPercent(0.761)).toBe("76 %");
  });
});
