import { describe, expect, it } from "vitest";
import { isCoreFailure } from "./api.ts";

describe("isCoreFailure", () => {
  it("erkennt Fehler des Kerns am Code", () => {
    expect(isCoreFailure({ code: "E_DEM_NO_DATA", message: "x" })).toBe(true);
    expect(isCoreFailure(new Error("x"))).toBe(false);
    expect(isCoreFailure(null)).toBe(false);
  });
});
