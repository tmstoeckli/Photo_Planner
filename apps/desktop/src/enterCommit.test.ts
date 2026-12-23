import { describe, expect, it } from "vitest";
import { commitOnEnter, type EnterEvent } from "./enterCommit.ts";

function event(over: Partial<EnterEvent> = {}, type = "text") {
  let blurred = 0;
  const e: EnterEvent = {
    key: "Enter",
    defaultPrevented: false,
    target: { tagName: "INPUT", type, dataset: {}, blur: () => void blurred++ },
    ...over,
  };
  return { e, blurred: () => blurred };
}

describe("Enter übernimmt die Eingabe", () => {
  it("nimmt einem Textfeld mit Enter den Fokus (damit onBlur den Wert übernimmt)", () => {
    for (const type of ["text", "number", "email", "password"]) {
      const { e, blurred } = event({}, type);
      expect(commitOnEnter(e)).toBe(true);
      expect(blurred()).toBe(1);
    }
  });

  it("lässt andere Tasten, Tastenkombinationen und behandeltes Enter in Ruhe", () => {
    for (const over of [{ key: "a" }, { shiftKey: true }, { ctrlKey: true }, { defaultPrevented: true }, { isComposing: true }]) {
      const { e, blurred } = event(over);
      expect(commitOnEnter(e)).toBe(false);
      expect(blurred()).toBe(0);
    }
  });

  it("lässt Suchfelder, Schalter, Regler, Textbereiche und markierte Felder in Ruhe", () => {
    for (const type of ["search", "checkbox", "radio", "range", "button", "file"]) {
      const { e, blurred } = event({}, type);
      expect(commitOnEnter(e)).toBe(false);
      expect(blurred()).toBe(0);
    }
    const area = event({ target: { tagName: "TEXTAREA", blur: () => {} } });
    expect(commitOnEnter(area.e)).toBe(false);
    const kept = event({ target: { tagName: "INPUT", type: "text", dataset: { keepFocus: "" }, blur: () => {} } });
    expect(commitOnEnter(kept.e)).toBe(false);
    expect(commitOnEnter({ key: "Enter", defaultPrevented: false, target: null })).toBe(false);
  });
});
