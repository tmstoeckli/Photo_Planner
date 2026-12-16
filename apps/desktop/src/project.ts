/**
 * Abbildung zwischen dem Arbeitszustand der Oberfläche und dem Projektvertrag (FR-001).
 * Vor dem Speichern prüft Zod das ganze Projekt (ADR-0005).
 *
 * Verlustfrei (FR-001): Felder, die die Oberfläche nicht bearbeitet (Beschreibung, Tags, weitere
 * Varianten, Kameras, Suchaufträge), werden aus dem geladenen Dokument (`base`) übernommen.
 */
import {
  Project,
  type CameraRig,
  type EquipmentProfile,
  type Observer,
  type PhotoCalcSettings,
  type ProjectView,
  type RefractionModel,
  type Scenario,
  type SearchJob,
  type Target,
} from "@photoplanner/contracts";
import { defaultPhotoCalc } from "./photoCalc.ts";

export const DISPLAY_TIME_ZONE = "Europe/Zurich";

export interface ObserverState {
  id: string;
  label: string;
  latitudeDeg: number;
  longitudeDeg: number;
  cameraHeightM: number;
  groundM: number | null;
}

export interface TargetState {
  id: string;
  label: string;
  latitudeDeg: number;
  longitudeDeg: number;
  groundM: number | null;
}

export type MapViewState = NonNullable<ProjectView["map"]>;

/** Ebenen der Karte (GEO-001) mit Standardsichtbarkeit. */
export const LAYERS = {
  labels: { label: "Beschriftungen", default: true },
  roads: { label: "Strassen und Wege", default: true },
  water: { label: "Gewässer", default: true },
  demTiles: { label: "Höhenmodell-Kacheln", default: true },
  sightLines: { label: "Sichtlinien", default: true },
  bodies: { label: "Richtung Sonne/Mond", default: true },
  search: { label: "Suchgebiet und Treffer", default: true },
  relief: { label: "Schummerung (lokal)", default: false },
  contours: { label: "Höhenlinien (lokal)", default: false },
} as const;
export type LayerId = keyof typeof LAYERS;

export function defaultLayers(): Record<LayerId, boolean> {
  return Object.fromEntries(Object.entries(LAYERS).map(([k, v]) => [k, v.default])) as Record<LayerId, boolean>;
}

export interface PlanState {
  projectId: string;
  title: string;
  createdAt: string;
  observers: ObserverState[];
  targets: TargetState[];
  activeObserverId: string | null;
  /** Ziel, auf das der Sucher ausgerichtet ist; `null` = Mond. */
  viewTargetId: string | null;
  offset: { az: number; el: number };
  rig: CameraRig;
  /** Weitere Kamera-Objektiv-Kombinationen des Projekts (CAM-002, Vergleich); ohne die aktive. */
  otherRigs: CameraRig[];
  /** Einstellungen der Fotorechner (CAL-001…005). */
  photoCalc: PhotoCalcSettings;
  /** Kopien der Profile, die im Projekt verwendet werden (CAM-001); ergänzt die Bibliothek. */
  equipment: EquipmentProfile[];
  scenarioId: string;
  utc: string;
  demVersion: string | null;
  map: MapViewState | null;
  layers: Record<LayerId, boolean>;
  /** Refraktionsmodell (TER-005) der aktiven Variante. */
  refraction: RefractionModel;
  /** Eigene Sonnenhöhen [°] (AST-002), aufsteigend. */
  sunLevels: number[];
  /** Suchauftrag der Rückwärtssuche (SRCH-001, seit P2 Etappe 3); `null` = keiner. */
  searchJob: SearchJob | null;
  /** Zuletzt geladenes Dokument, für Felder ausserhalb der Oberfläche. */
  base: Project | null;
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
    observers: [],
    targets: [],
    activeObserverId: null,
    viewTargetId: null,
    offset: { az: 0, el: 0 },
    rig: defaultRig(),
    otherRigs: [],
    photoCalc: defaultPhotoCalc(),
    equipment: [],
    scenarioId: crypto.randomUUID(),
    utc: now,
    demVersion: null,
    map: null,
    layers: defaultLayers(),
    refraction: { kind: "STANDARD" },
    sunLevels: [],
    searchJob: null,
    base: null,
  };
}

export function activeObserver(plan: PlanState): ObserverState | null {
  return plan.observers.find((o) => o.id === plan.activeObserverId) ?? plan.observers[0] ?? null;
}

export function viewTarget(plan: PlanState): TargetState | null {
  return plan.targets.find((t) => t.id === plan.viewTargetId) ?? null;
}

const round = (v: number, digits: number) => Math.round(v * 10 ** digits) / 10 ** digits;

function toObserver(o: ObserverState): Observer {
  return {
    schemaVersion: 1,
    id: o.id,
    label: o.label,
    latitudeDeg: o.latitudeDeg,
    longitudeDeg: o.longitudeDeg,
    groundHeightM: o.groundM ?? 0,
    verticalReference: o.groundM === null ? "UNKNOWN" : "EGM2008",
    cameraHeightAboveGroundM: o.cameraHeightM,
  };
}

function toTarget(t: TargetState, previous: Target | undefined): Target {
  return {
    schemaVersion: 1,
    id: t.id,
    label: t.label,
    geometry: { type: "Point", latitudeDeg: t.latitudeDeg, longitudeDeg: t.longitudeDeg },
    elevation: t.groundM === null ? null : { meters: t.groundM, reference: "EGM2008" },
    provenance: previous?.provenance ?? { source: "karte" },
  };
}

/** Projektdokument aus dem Arbeitszustand; wirft bei Vertragsverletzung (Zod). */
export function toProjectJson(plan: PlanState): string {
  const now = nowUtc();
  const base = plan.base;
  const observers = plan.observers.map(toObserver);
  const targets = plan.targets.map((t) => toTarget(t, base?.targets.find((b) => b.id === t.id)));
  const observerIds = new Set(observers.map((o) => o.id));
  const targetIds = new Set(targets.map((t) => t.id));

  const sourceVersions: Record<string, string> = {
    ...(base?.scenarios.find((s) => s.id === plan.scenarioId)?.sourceVersions ?? {}),
    "sofa-ephemerides": "sofars 0.6.3",
  };
  if (plan.demVersion) sourceVersions["copernicus-dem"] = plan.demVersion;

  const active = activeObserver(plan);
  const previous = base?.scenarios.find((s) => s.id === plan.scenarioId);
  const vfTarget = viewTarget(plan);
  const activeScenario: Scenario | null = active
    ? {
        schemaVersion: 1,
        id: plan.scenarioId,
        label: previous?.label ?? "Variante 1",
        observerId: active.id,
        targetIds: targets.map((t) => t.id),
        cameraRigId: plan.rig.id,
        timeWindow: { startUtc: plan.utc, endUtc: plan.utc, displayTimeZone: DISPLAY_TIME_ZONE },
        ...(previous?.composition ? { composition: previous.composition } : {}),
        viewfinder: {
          targetId: vfTarget?.id ?? null,
          azimuthOffsetDeg: round(plan.offset.az, 6),
          elevationOffsetDeg: round(plan.offset.el, 6),
        },
        refraction: plan.refraction,
        ...(plan.sunLevels.length > 0 ? { sunElevationsDeg: plan.sunLevels } : {}),
        sourceVersions,
      }
    : null;
  const rigs = [plan.rig, ...plan.otherRigs.filter((r) => r.id !== plan.rig.id)];
  const rigIds = new Set(rigs.map((r) => r.id));
  // Weitere Varianten aus dem geladenen Dokument bleiben erhalten, soweit ihre Bezüge noch bestehen.
  const others = (base?.scenarios ?? [])
    .filter((s) => s.id !== plan.scenarioId && observerIds.has(s.observerId))
    .map((s) => {
      const ids = s.targetIds.filter((id) => targetIds.has(id));
      const vf = s.viewfinder && s.viewfinder.targetId !== null && !ids.includes(s.viewfinder.targetId) ? { ...s.viewfinder, targetId: null } : s.viewfinder;
      // Gelöschte Kombination: Variante verliert den Bezug, statt das Projekt ungültig zu machen.
      const cameraRigId = s.cameraRigId !== null && rigIds.has(s.cameraRigId) ? s.cameraRigId : null;
      return { ...s, targetIds: ids, cameraRigId, ...(vf ? { viewfinder: vf } : {}) };
    });
  // Kopien genau der Profile, auf die ein Rig verweist (CAM-001).
  const referenced = new Set(
    rigs
      .flatMap((r) => [r.cameraBodyId, r.lensId, r.teleconverterId, ...(r.accessoryIds ?? []), r.shootingProfileId])
      .filter((id): id is string => id !== undefined),
  );
  const equipmentById = new Map([...(base?.equipment ?? []), ...plan.equipment].map((e) => [e.id, e]));
  const equipment = [...referenced].map((id) => equipmentById.get(id)).filter((e): e is EquipmentProfile => e !== undefined);
  // Unbekannte Ebenen aus dem Dokument bleiben erhalten; fehlende ergänzt die Oberfläche mit Standardwerten.
  const view: ProjectView = { map: plan.map, layers: { ...(base?.view?.layers ?? {}), ...plan.layers } };

  const project = Project.parse({
    schemaVersion: 1,
    id: plan.projectId,
    title: plan.title,
    ...(base?.description !== undefined ? { description: base.description } : {}),
    tags: base?.tags ?? [],
    createdAt: plan.createdAt,
    updatedAt: now < plan.createdAt ? plan.createdAt : now,
    activeScenarioId: activeScenario ? activeScenario.id : null,
    observers,
    targets,
    cameraRigs: rigs,
    scenarios: activeScenario ? [activeScenario, ...others] : others,
    searchJobs: [...(plan.searchJob ? [plan.searchJob] : []), ...(base?.searchJobs ?? []).filter((j) => j.id !== plan.searchJob?.id)],
    view,
    ...(equipment.length > 0 ? { equipment } : {}),
    photoCalc: plan.photoCalc,
  });
  return JSON.stringify(project, null, 2);
}

/** Arbeitszustand aus einem gespeicherten Projekt (aktive Variante). */
export function fromProjectJson(json: string): PlanState {
  const p = Project.parse(JSON.parse(json));
  const scenario = p.scenarios.find((s) => s.id === p.activeScenarioId) ?? p.scenarios[0];
  const rig = p.cameraRigs.find((r) => r.id === scenario?.cameraRigId) ?? p.cameraRigs[0] ?? defaultRig();
  const layers = defaultLayers();
  for (const [k, v] of Object.entries(p.view?.layers ?? {})) if (k in layers) layers[k as LayerId] = v;
  return {
    projectId: p.id,
    title: p.title,
    createdAt: p.createdAt,
    observers: p.observers.map((o) => ({
      id: o.id,
      label: o.label,
      latitudeDeg: o.latitudeDeg,
      longitudeDeg: o.longitudeDeg,
      cameraHeightM: o.cameraHeightAboveGroundM,
      groundM: o.verticalReference === "UNKNOWN" ? null : o.groundHeightM,
    })),
    targets: p.targets.map((t) => ({
      id: t.id,
      label: t.label,
      latitudeDeg: t.geometry.latitudeDeg,
      longitudeDeg: t.geometry.longitudeDeg,
      groundM: t.elevation?.meters ?? null,
    })),
    activeObserverId: scenario?.observerId ?? p.observers[0]?.id ?? null,
    viewTargetId: scenario?.viewfinder ? scenario.viewfinder.targetId : (scenario?.targetIds[0] ?? null),
    offset: {
      az: scenario?.viewfinder?.azimuthOffsetDeg ?? 0,
      el: scenario?.viewfinder?.elevationOffsetDeg ?? 0,
    },
    rig,
    otherRigs: p.cameraRigs.filter((r) => r.id !== rig.id),
    photoCalc: p.photoCalc ?? defaultPhotoCalc(),
    equipment: p.equipment ?? [],
    scenarioId: scenario?.id ?? crypto.randomUUID(),
    utc: scenario?.timeWindow.startUtc ?? nowUtc(),
    demVersion: scenario?.sourceVersions["copernicus-dem"] ?? null,
    map: p.view?.map ?? null,
    layers,
    refraction: scenario?.refraction ?? { kind: "STANDARD" },
    sunLevels: scenario?.sunElevationsDeg ?? [],
    searchJob: p.searchJobs.find((j) => j.query !== undefined) ?? null,
    base: p,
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
