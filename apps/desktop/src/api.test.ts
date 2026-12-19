import { describe, expect, it } from "vitest";
import { describeError, friendlyError, isCoreFailure, UNEXPECTED_ERROR } from "./api.ts";

describe("isCoreFailure", () => {
  it("erkennt Fehler des Kerns am Code", () => {
    expect(isCoreFailure({ code: "E_DEM_NO_DATA", message: "x" })).toBe(true);
    expect(isCoreFailure(new Error("x"))).toBe(false);
    expect(isCoreFailure(null)).toBe(false);
  });
});

describe("Fehlermeldungen", () => {
  it("zeigt Fehler des Kerns mit ihrem eigenen Text", () => {
    const e = { code: "E_DEM_NO_DATA", message: "Keine Höhendaten." };
    expect(friendlyError(e)).toBe("Keine Höhendaten.");
    expect(describeError(e)).toBe("E_DEM_NO_DATA: Keine Höhendaten.");
  });
  it("ersetzt Programmfehler durch eine verständliche Meldung und nennt die Technik nur als Zusatz", () => {
    const text = friendlyError(new TypeError("Cannot read properties of undefined (reading 'invoke')"));
    expect(text.startsWith(UNEXPECTED_ERROR)).toBe(true);
    expect(text).toContain("(Technisch: Cannot read properties");
    expect(describeError(new Error("x"))).toContain(UNEXPECTED_ERROR);
  });
  it("kommt auch ohne Angabe aus", () => {
    expect(friendlyError(undefined)).toBe(UNEXPECTED_ERROR);
    expect(friendlyError("Verbindung getrennt")).toContain("(Technisch: Verbindung getrennt)");
  });
});
