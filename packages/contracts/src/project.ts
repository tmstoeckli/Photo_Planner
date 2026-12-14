/**
 * Projekt – Vertrag `Project` v1 (FR-001): enthält Standorte, Ziele, Kameras,
 * Varianten und Suchaufträge. Prüft zusätzlich die Referenzen zwischen den Teilen.
 */
import { z } from "zod";
import { CameraRig } from "./camera-rig.ts";
import { Label, UtcTimestamp, Uuid } from "./common.ts";
import { Observer } from "./observer.ts";
import { Scenario } from "./scenario.ts";
import { SearchJob } from "./search-job.ts";
import { Target } from "./target.ts";

export const PROJECT_SCHEMA_VERSION = 1 as const;

export const Project = z
  .strictObject({
    schemaVersion: z.literal(PROJECT_SCHEMA_VERSION),
    id: Uuid,
    title: Label,
    description: z.string().max(20_000).optional(),
    tags: z.array(z.string().trim().min(1).max(64)).max(100),
    createdAt: UtcTimestamp,
    updatedAt: UtcTimestamp,
    activeScenarioId: Uuid.nullable(),
    observers: z.array(Observer),
    targets: z.array(Target),
    cameraRigs: z.array(CameraRig),
    scenarios: z.array(Scenario),
    searchJobs: z.array(SearchJob),
  })
  .superRefine((p, ctx) => {
    const ids = new Set<string>();
    const all = [...p.observers, ...p.targets, ...p.cameraRigs, ...p.scenarios, ...p.searchJobs];
    for (const item of all) {
      if (ids.has(item.id)) ctx.addIssue({ code: "custom", message: `Doppelte ID ${item.id}` });
      ids.add(item.id);
    }
    const observerIds = new Set(p.observers.map((o) => o.id));
    const targetIds = new Set(p.targets.map((t) => t.id));
    const rigIds = new Set(p.cameraRigs.map((c) => c.id));
    p.scenarios.forEach((s, i) => {
      if (!observerIds.has(s.observerId))
        ctx.addIssue({ code: "custom", path: ["scenarios", i, "observerId"], message: "Unbekannter Observer" });
      s.targetIds.forEach((t, j) => {
        if (!targetIds.has(t))
          ctx.addIssue({ code: "custom", path: ["scenarios", i, "targetIds", j], message: "Unbekanntes Target" });
      });
      if (s.cameraRigId !== null && !rigIds.has(s.cameraRigId))
        ctx.addIssue({ code: "custom", path: ["scenarios", i, "cameraRigId"], message: "Unbekanntes CameraRig" });
    });
    if (p.activeScenarioId !== null && !p.scenarios.some((s) => s.id === p.activeScenarioId))
      ctx.addIssue({ code: "custom", path: ["activeScenarioId"], message: "Unbekanntes aktives Szenario" });
    if (Date.parse(p.createdAt) > Date.parse(p.updatedAt))
      ctx.addIssue({ code: "custom", path: ["updatedAt"], message: "updatedAt liegt vor createdAt" });
  });
export type Project = z.infer<typeof Project>;
