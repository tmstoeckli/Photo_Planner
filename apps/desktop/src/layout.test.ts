import { describe, expect, it } from "vitest";
import { DEFAULT_PREFS, foldAttrs, parsePrefs, resolveTheme } from "./layout.tsx";

describe("Layout-Einstellungen (UX-001/002)", () => {
  it("stellt gespeicherte Einstellungen wieder her", () => {
    const p = parsePrefs(
      JSON.stringify({
        theme: "red",
        sidebarHidden: true,
        folded: ["horizon", "search"],
      }),
    );
    expect(p).toEqual({
      theme: "red",
      sidebarHidden: true,
      folded: ["horizon", "search"],
    });
  });

  it("fällt bei defekten oder fremden Werten auf die Vorgabe zurück", () => {
    expect(parsePrefs(null)).toEqual(DEFAULT_PREFS);
    expect(parsePrefs("{kaputt")).toEqual(DEFAULT_PREFS);
    expect(
      parsePrefs(
        JSON.stringify({
          theme: "pink",
          sidebarHidden: "ja",
          folded: [1, "x"],
        }),
      ),
    ).toEqual({
      theme: "system",
      sidebarHidden: false,
      folded: ["x"],
    });
  });

  it("«System» folgt dem Betriebssystem, die anderen gelten fest", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("red", false)).toBe("red");
    expect(resolveTheme("light", true)).toBe("light");
  });

  it("markiert eingeklappte Abschnitte", () => {
    expect(foldAttrs(true, "time")).toEqual({
      "data-fold": "time",
      "data-folded": "",
    });
    expect(foldAttrs(false, "time")).toEqual({ "data-fold": "time" });
  });
});
