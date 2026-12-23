import { describe, expect, it } from "vitest";
import type { ConflictInfo, SyncReport } from "./api.ts";
import {
  autoSummary,
  changedText,
  changePassphraseProblem,
  conflictChoices,
  conflictSides,
  passphraseProblem,
  restoreSummary,
  stamp,
  syncSummary,
} from "./safety.ts";

const report = (p: Partial<SyncReport>): SyncReport => ({
  pushed: [],
  pulled: [],
  trashed: [],
  removed: [],
  tombstoned: [],
  unchanged: 0,
  conflicts: [],
  problems: [],
  foreignFiles: 0,
  ...p,
});

describe("Sicherung und Sync (PRJ-003)", () => {
  it("writes UTC stamps readably", () => {
    expect(stamp("2026-12-18T10:05:00Z")).toBe("18.12.2026 10:05 UTC");
    expect(stamp(null)).toBe("–");
  });

  it("summarises a sync run and always names conflicts", () => {
    expect(syncSummary(report({}))).toBe("Nichts abzugleichen.");
    const c = { projectId: "x" } as ConflictInfo;
    expect(syncSummary(report({ pushed: [{ id: "a", title: "A" }], unchanged: 2, conflicts: [c] }))).toBe(
      "Abgleich: 1 in den Ordner geschrieben, 2 unverändert, 1 Konflikt (nichts überschrieben).",
    );
  });

  it("promises no version for entries of the collection", () => {
    const hints = conflictChoices("BOTH_CHANGED", "place:x").map((c) => c.hint);
    expect(hints.join(" ")).not.toContain("Version");
    expect(conflictChoices("DELETED_REMOTE_CHANGED_LOCAL", "place:x")[1]?.hint).toBe("Der Eintrag wird gelöscht.");
  });

  it("offers only choices that make sense for the kind of conflict", () => {
    expect(conflictChoices("BOTH_CHANGED").map((c) => c.choice)).toEqual(["LOCAL", "REMOTE", "BOTH"]);
    expect(conflictChoices("DELETED_REMOTE_CHANGED_LOCAL").map((c) => c.choice)).toEqual(["LOCAL", "REMOTE"]);
    expect(conflictChoices("DELETED_LOCAL_CHANGED_REMOTE").map((c) => c.choice)).toEqual(["REMOTE", "LOCAL"]);
  });

  it("shows both sides of a conflict", () => {
    const c: ConflictInfo = {
      projectId: "x",
      kind: "BOTH_CHANGED",
      localTitle: "B",
      localUpdatedAt: "2026-12-18T11:30:00Z",
      remoteTitle: "A",
      remoteUpdatedAt: "2026-12-18T11:00:00Z",
      detectedAt: "2026-12-18T12:00:00Z",
    };
    expect(conflictSides(c)).toBe("Hier: «B», geändert 18.12.2026 11:30 UTC · Sync-Ordner: «A», geändert 18.12.2026 11:00 UTC");
    expect(conflictSides({ ...c, remoteTitle: null, remoteUpdatedAt: null })).toContain("Sync-Ordner: gelöscht");
  });

  it("states what a restore kept", () => {
    expect(restoreSummary({ projects: 2, replaced: 1, movedToTrash: 1, libraryAdded: 0 })).toBe(
      "Wiederhergestellt: 2 Projekte übernommen, 1 geänderte Fassungen als Version erhalten, 1 neuere Projekte in den Papierkorb gelegt.",
    );
  });
});

describe("Verschlüsselter Sync und Abgleich im Hintergrund (ADR-0057)", () => {
  it("prüft die Passphrase wie der Kern: mindestens 12 Zeichen, zweimal gleich", () => {
    expect(passphraseProblem("kurz", "kurz")).toContain("12 Zeichen");
    expect(passphraseProblem("elf Zeichen", "elf Zeichen")).toContain("12 Zeichen");
    expect(passphraseProblem("ein langer Satz!", "ein langer Satz?")).toContain("stimmen nicht überein");
    expect(passphraseProblem("ein langer Satz!", "ein langer Satz!")).toBeNull();
    // Gezählt werden Zeichen, nicht Bytes: zwölf Umlaute genügen.
    expect(passphraseProblem("äöüäöüäöüäöü", "äöüäöüäöüäöü")).toBeNull();
  });

  it("fasst den letzten Lauf im Hintergrund zusammen", () => {
    const ok = autoSummary({ at: "2026-12-22T12:15:00Z", report: report({ pulled: [{ id: "a", title: "A" }] }), errorCode: null, error: null, localChanged: true });
    expect(ok).toBe("Zuletzt im Hintergrund abgeglichen (22.12.2026 12:15 UTC): Abgleich: 1 aus dem Ordner übernommen.");
    const locked = autoSummary({ at: "2026-12-22T12:15:00Z", report: null, errorCode: "E_SYNC_LOCKED", error: "x", localChanged: false });
    expect(locked).toContain("Passphrase");
    const failed = autoSummary({ at: "2026-12-22T12:15:00Z", report: null, errorCode: "E_SAFETY", error: "Ordner nicht erreichbar", localChanged: false });
    expect(failed).toContain("fehlgeschlagen: Ordner nicht erreichbar");
  });
});

describe("Schlüsselwechsel und Versionen der Sammlung (ADR-0058)", () => {
  it("prüft die Angaben für die neue Passphrase", () => {
    expect(changePassphraseProblem("", "eine ganz neue Passphrase", "eine ganz neue Passphrase")).toContain("alte Passphrase");
    expect(changePassphraseProblem("alt", "kurz", "kurz")).toContain("neue Passphrase braucht mindestens 12");
    expect(changePassphraseProblem("alt", "eine ganz neue Passphrase", "eine andere Eingabe!!")).toContain("stimmen nicht überein");
    expect(changePassphraseProblem("eine ganz neue Passphrase", "eine ganz neue Passphrase", "eine ganz neue Passphrase")).toContain("unterscheiden");
    expect(changePassphraseProblem("alt", "eine ganz neue Passphrase", "eine ganz neue Passphrase")).toBeNull();
  });

  it("nennt die geänderten Felder auf Deutsch, ohne Doppelte", () => {
    expect(changedText([])).toBe("");
    expect(changedText(["note", "point"])).toBe("Geändert: Notiz, Ort");
    expect(changedText(["label", "name"])).toBe("Geändert: Name");
    expect(changedText(["unbekannt"])).toBe("Geändert: unbekannt");
  });
});
