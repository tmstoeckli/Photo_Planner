import { describe, expect, it } from "vitest";
import { fractionOf, parseLevels, shiftCalendar, shiftUtc, utcAtFraction, utcToLocalSeconds } from "./timeline.ts";

describe("Zeitleiste (AST-002)", () => {
  it("verschiebt UTC um feste Dauern, auch über die Zeitumstellung", () => {
    expect(shiftUtc("2027-03-28T00:30:00Z", 3600)).toBe("2027-03-28T01:30:00Z");
    expect(shiftUtc("2027-03-28T00:30:00Z", -1)).toBe("2027-03-28T00:29:59Z");
    // 02:30 lokal gibt es am 28.03.2027 nicht: +1 h von 01:30 MEZ ergibt 03:30 MESZ.
    expect(utcToLocalSeconds(shiftUtc("2027-03-28T00:30:00Z", 3600))).toBe("2027-03-28T03:30:00");
  });

  it("macht Kalenderschritte in lokaler Zeit und begrenzt Monatsenden", () => {
    expect(shiftCalendar("2027-01-31T18:00:00", "month", 1)).toBe("2027-02-28T18:00:00");
    expect(shiftCalendar("2028-01-31T18:00", "month", 1)).toBe("2028-02-29T18:00:00");
    expect(shiftCalendar("2028-02-29T06:15:09", "year", 1)).toBe("2029-02-28T06:15:09");
    expect(shiftCalendar("2027-12-31T23:59:59", "day", 1)).toBe("2028-01-01T23:59:59");
    expect(shiftCalendar("2027-01-01T00:00:00", "month", -1)).toBe("2026-12-01T00:00:00");
    expect(shiftCalendar("2027-03-01T12:00:00", "day", -1)).toBe("2027-02-28T12:00:00");
  });

  it("bildet Zeit und Position auf der Leiste umkehrbar ab", () => {
    const [from, to] = ["2027-03-19T23:00:00Z", "2027-03-20T23:00:00Z"];
    expect(fractionOf("2027-03-20T11:00:00Z", from, to)).toBeCloseTo(0.5, 12);
    expect(fractionOf("2027-03-21T11:00:00Z", from, to)).toBeNull();
    expect(utcAtFraction(0.5, from, to)).toBe("2027-03-20T11:00:00Z");
    const t = "2027-03-20T05:43:17Z";
    expect(utcAtFraction(fractionOf(t, from, to) ?? -1, from, to)).toBe(t);
  });

  it("liest frei gewählte Sonnenhöhen", () => {
    expect(parseLevels("10; 3 -2,5")).toEqual({ levels: [-2.5, 3, 10], error: null });
    expect(parseLevels("3, 10")).toEqual({ levels: [3, 10], error: null });
    expect(parseLevels("")).toEqual({ levels: [], error: null });
    expect(parseLevels("95").error).toMatch(/keine Höhe/);
    expect(parseLevels("abc").error).toMatch(/keine Höhe/);
  });
});
