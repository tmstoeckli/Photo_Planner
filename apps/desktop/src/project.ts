/**
 * Abbildung zwischen dem Arbeitszustand der Oberfläche und dem Projektvertrag (FR-001).
 * Vor dem Speichern prüft Zod das ganze Projekt (ADR-0005).
 */
import { Project, type CameraRig } from "@photoplanner/contracts";

export const DISPLAY_TIME_ZONE = "Europe/Zurich";

export interface PlanState {
  projectId: string;
  title: string;
  createdAt: string;
  observer: { id: string; latitudeDeg: number; longitudeDeg: number; cameraHeightM: number; groundM: number | null } | null;
  target: { id: string; label: string; latitudeDeg: number; longitudeDeg: number; groundM: number | null } | null;
  rig: CameraRig;
  scenarioId: string;
  utc: string;
  demVersion: string | null;
}

export function nowUtc(): string {
  return new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
}

export function defaultRig(): CameraRig {
  return {
    schemaVersion: 1,
    id: crypto.randomUUID(),
    label: "Vollformat 35,9 × 24 mm",
    sensorWidthMm: 35.9,
    sensorHeightMm: 24,
    focalLengthMm: 600,
    cropMode: "FULL_SENSOR",
    orientation: "LANDSCAPE",
    rollDeg: 0,
    distortionProfileId: null,
  };
}

export function newPlan(): PlanState {
  const now = nowUtc();
  return {
    projectId: crypto.randomUUID(),
    title: "Neues Projekt",
    createdAt: now,
    observer: null,
    target: null,
    rig: defaultRig(),
    scenarioId: crypto.randomUUID(),
    utc: now,
    demVersion: null,
  };
}

/** Projektdokument aus dem Arbeitszustand; wirft bei Vertragsverletzung (Zod). */
export function toProjectJson(plan: PlanState): string {
  const now = nowUtc();
  const observers = plan.observer
    ? [
        {
          schemaVersion: 1 as const,
          id: plan.observer.id,
          label: "Fotostandort",
          latitudeDeg: plan.observer.latitudeDeg,
          longitudeDeg: plan.observer.longitudeDeg,
          groundHeightM: plan.observer.groundM ?? 0,
          verticalReference: plan.observer.groundM === null ? ("UNKNOWN" as const) : ("EGM2008" as const),
          cameraHeightAboveGroundM: plan.observer.cameraHeightM,
        },
      ]
    : [];
  const targets = plan.target
    ? [
        {
          schemaVersion: 1 as const,
          id: plan.target.id,
          label: plan.target.label,
          geometry: { type: "Point" as const, latitudeDeg: plan.target.latitudeDeg, longitudeDeg: plan.target.longitudeDeg },
          elevation: plan.target.groundM === null ? null : { meters: plan.target.groundM, reference: "EGM2008" as const },
          provenance: { source: "karte" },
        },
      ]
    : [];
  const sourceVersions: Record<string, string> = { "sofa-ephemerides": "sofars 0.6.3" };
  if (plan.demVersion) sourceVersions["copernicus-dem"] = plan.demVersion;
  const scenarios = plan.observer
    ? [
        {
          schemaVersion: 1 as const,
          id: plan.scenarioId,
          label: "Variante 1",
          observerId: plan.observer.id,
          targetIds: plan.target ? [plan.target.id] : [],
          cameraRigId: plan.rig.id,
          timeWindow: { startUtc: plan.utc, endUtc: plan.utc, displayTimeZone: DISPLAY_TIME_ZONE },
          sourceVersions,
        },
      ]
    : [];
  const project = Project.parse({
    schemaVersion: 1,
    id: plan.projectId,
    title: plan.title,
    tags: [],
    createdAt: plan.createdAt,
    updatedAt: now < plan.createdAt ? plan.createdAt : now,
    activeScenarioId: scenarios.length ? plan.scenarioId : null,
    observers,
    targets,
    cameraRigs: [plan.rig],
    scenarios,
    searchJobs: [],
  });
  return JSON.stringify(project, null, 2);
}

/** Arbeitszustand aus einem gespeicherten Projekt (erste Variante). */
export function fromProjectJson(json: string): PlanState {
  const p = Project.parse(JSON.parse(json));
  const scenario = p.scenarios.find((s) => s.id === p.activeScenarioId) ?? p.scenarios[0];
  const obs = p.observers.find((o) => o.id === scenario?.observerId) ?? p.observers[0];
  const tgt = p.targets.find((t) => scenario?.targetIds.includes(t.id)) ?? p.targets[0];
  const rig = p.cameraRigs.find((r) => r.id === scenario?.cameraRigId) ?? p.cameraRigs[0] ?? defaultRig();
  return {
    projectId: p.id,
    title: p.title,
    createdAt: p.createdAt,
    observer: obs
      ? {
          id: obs.id,
          latitudeDeg: obs.latitudeDeg,
          longitudeDeg: obs.longitudeDeg,
          cameraHeightM: obs.cameraHeightAboveGroundM,
          groundM: obs.verticalReference === "UNKNOWN" ? null : obs.groundHeightM,
        }
      : null,
    target: tgt
      ? {
          id: tgt.id,
          label: tgt.label,
          latitudeDeg: tgt.geometry.latitudeDeg,
          longitudeDeg: tgt.geometry.longitudeDeg,
          groundM: tgt.elevation?.meters ?? null,
        }
      : null,
    rig,
    scenarioId: scenario?.id ?? crypto.randomUUID(),
    utc: scenario?.timeWindow.startUtc ?? nowUtc(),
    demVersion: scenario?.sourceVersions["copernicus-dem"] ?? null,
  };
}

/** UTC → lokale Anzeige `YYYY-MM-DDTHH:MM` in der Anzeigezone (nur Darstellung). */
export function utcToLocalInput(utc: string, timeZone = DISPLAY_TIME_ZONE): string {
  const parts = new Intl.DateTimeFormat("sv-SE", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).formatToParts(new Date(utc));
  const get = (t: string) => parts.find((p) => p.type === t)?.value ?? "00";
  return `${get("year")}-${get("month")}-${get("day")}T${get("hour")}:${get("minute")}`;
}
