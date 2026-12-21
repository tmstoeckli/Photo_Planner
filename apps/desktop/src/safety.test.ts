import { describe, expect, it } from "vitest";
import type { ConflictInfo, SyncReport } from "./api.ts";
import { conflictChoices, conflictSides, restoreSummary, stamp, syncSummary } from "./safety.ts";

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
