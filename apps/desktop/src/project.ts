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
  type Session,
  type Target,
  type PhotoOverlay,
} from "@photoplanner/contracts";
import type { SkyHit } from "./api.ts";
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
  shapes: { label: "Linien und Flächen", default: true },
  relief: { label: "Schummerung (lokal)", default: false },
  contours: { label: "Höhenlinien (lokal)", default: false },
  coverage: { label: "Geladene Gebiete", default: false },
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
  /** Foto-Overlay (VIS-005): Foto-Verweis und Eingaben der Kalibrierung. */
  photoOverlay: PhotoOverlay | null;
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
  /** Gewähltes Himmelsobjekt (AST-006) der aktiven Variante; `null` = keines. */
  skyTarget: SkyHit | null;
  /** Suchauftrag der Rückwärtssuche (SRCH-001, seit P2 Etappe 3); `null` = keiner. */
  searchJob: SearchJob | null;
  /** Projektorganisation (PRJ-001, seit P3 Etappe 6): Ordner, Kategorie, Favorit, Tags, Notizen. */
  folder: string | null;
  category: string | null;
  favorite: boolean;
  tags: string[];
  description: string;
  /** Fotoeinsätze (PRJ-001). */
  sessions: Session[];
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
    photoOverlay: null,
    equipment: [],
    scenarioId: crypto.randomUUID(),
    utc: now,
    demVersion: null,
    map: null,
    layers: defaultLayers(),
    refraction: { kind: "STANDARD" },
    sunLevels: [],
    skyTarget: null,
    searchJob: null,
    folder: null,
    category: null,
    favorite: false,
    tags: [],
    description: "",
    sessions: [],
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

function toObserver(o: ObserverState, previous: Observer | undefined): Observer {
  // Höhenbezug der Datei behalten, solange Ort und Höhe unverändert sind (z. B. LN02 aus einem Import, PRJ-002);
  // neu gerechnete Höhen stammen aus dem Höhenmodell (EGM2008).
  const unchanged =
    previous !== undefined &&
    previous.verticalReference !== "UNKNOWN" &&
    previous.groundHeightM === o.groundM &&
    previous.latitudeDeg === o.latitudeDeg &&
    previous.longitudeDeg === o.longitudeDeg;
  return {
    schemaVersion: 1,
    id: o.id,
    label: o.label,
    latitudeDeg: o.latitudeDeg,
    longitudeDeg: o.longitudeDeg,
    groundHeightM: o.groundM ?? 0,
    verticalReference: o.groundM === null ? "UNKNOWN" : unchanged ? previous.verticalReference : "EGM2008",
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
  return JSON.stringify(buildProject(plan), null, 2);
}

/** Projekt aus dem Arbeitszustand (geprüft); wirft bei Vertragsverletzung (Zod). */
export function buildProject(plan: PlanState): Project {
  const now = nowUtc();
  const base = plan.base;
  const observers = plan.observers.map((o) => toObserver(o, base?.observers.find((b) => b.id === o.id)));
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
        // Zeitfenster der Datei behalten, solange der Zeitpunkt nicht verschoben wurde (PRJ-002, verlustfrei).
        timeWindow:
          previous && previous.timeWindow.startUtc === plan.utc
            ? previous.timeWindow
            : { startUtc: plan.utc, endUtc: plan.utc, displayTimeZone: previous?.timeWindow.displayTimeZone ?? DISPLAY_TIME_ZONE },
        ...(previous?.composition ? { composition: previous.composition } : {}),
        viewfinder: {
          targetId: vfTarget?.id ?? null,
          azimuthOffsetDeg: round(plan.offset.az, 6),
          elevationOffsetDeg: round(plan.offset.el, 6),
        },
        ...(plan.skyTarget ? { skyObject: { kind: plan.skyTarget.kind, id: plan.skyTarget.id, label: plan.skyTarget.label } } : {}),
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

  const scenarios = activeScenario ? [activeScenario, ...others] : others;
  const sessions = pruneSessionRefs(plan.sessions, new Set(scenarios.map((s) => s.id)));
  return Project.parse({
    schemaVersion: 1,
    id: plan.projectId,
    title: plan.title,
    ...(plan.description.trim() ? { description: plan.description } : {}),
    tags: plan.tags,
    createdAt: plan.createdAt,
    updatedAt: now < plan.createdAt ? plan.createdAt : now,
    activeScenarioId: activeScenario ? activeScenario.id : null,
    observers,
    targets,
    cameraRigs: rigs,
    scenarios,
    searchJobs: [...(plan.searchJob ? [plan.searchJob] : []), ...(base?.searchJobs ?? []).filter((j) => j.id !== plan.searchJob?.id)],
    view,
    ...(equipment.length > 0 ? { equipment } : {}),
    photoCalc: plan.photoCalc,
    ...(plan.photoOverlay ? { photoOverlay: plan.photoOverlay } : {}),
    ...(plan.folder ? { folder: plan.folder } : {}),
    ...(plan.category ? { category: plan.category } : {}),
    ...(plan.favorite ? { favorite: true } : {}),
    ...(sessions.length > 0 ? { sessions } : {}),
  });
}

/**
 * Bezüge der Einsätze auf vorhandene Varianten beschränken (gelöschte Variante): Zuordnung entfernen, Fotos
 * verlieren ihre Variante, statt das Projekt ungültig zu machen.
 */
export function pruneSessionRefs(sessions: Session[], scenarioIds: Set<string>): Session[] {
  return sessions.map((s) => {
    const ids = s.scenarioIds.filter((id) => scenarioIds.has(id));
    return {
      ...s,
      scenarioIds: ids,
      photos: s.photos.map((p) => (p.scenarioId !== null && !ids.includes(p.scenarioId) ? { ...p, scenarioId: null } : p)),
    };
  });
}

// ---------- Varianten (PRJ-001 Variantenvergleich, seit P3 Etappe 6) ----------

/** Arbeitszustand nach Änderung des Projekts; Kartenansicht und Ebenen der Oberfläche bleiben. */
function reload(plan: PlanState, project: Project): PlanState {
  const next = fromProjectJson(JSON.stringify(project));
  return { ...next, map: plan.map, layers: plan.layers, demVersion: plan.demVersion ?? next.demVersion };
}

/** Übernimmt ein geändertes Projekt (z. B. «Variante aus Foto») als Arbeitszustand. */
export function applyProject(plan: PlanState, project: Project): PlanState {
  return reload(plan, project);
}

/** Macht eine andere Variante zur aktiven (die aktuelle wird vorher übernommen). */
export function switchScenario(plan: PlanState, id: string): PlanState {
  const p = buildProject(plan);
  if (!p.scenarios.some((s) => s.id === id)) return plan;
  return reload(plan, { ...p, activeScenarioId: id });
}

/** Kopiert die aktive Variante unter neuem Namen und macht die Kopie aktiv. */
export function duplicateScenario(plan: PlanState, label: string): PlanState {
  const p = buildProject(plan);
  const active = p.scenarios.find((s) => s.id === p.activeScenarioId);
  if (!active) return plan;
  const copy: Scenario = { ...structuredClone(active), id: crypto.randomUUID(), label };
  return reload(plan, { ...p, scenarios: [...p.scenarios, copy], activeScenarioId: copy.id });
}

/** Benennt eine Variante um. */
export function renameScenario(plan: PlanState, id: string, label: string): PlanState {
  const p = buildProject(plan);
  return reload(plan, { ...p, scenarios: p.scenarios.map((s) => (s.id === id ? { ...s, label } : s)) });
}

/** Löscht eine nicht aktive Variante; Einsätze verlieren die Zuordnung. */
export function deleteScenario(plan: PlanState, id: string): PlanState {
  const p = buildProject(plan);
  if (id === p.activeScenarioId) return plan;
  const scenarios = p.scenarios.filter((s) => s.id !== id);
  const sessions = pruneSessionRefs(p.sessions ?? [], new Set(scenarios.map((s) => s.id)));
  return reload(plan, { ...p, scenarios, ...(p.sessions ? { sessions } : {}) });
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
    photoOverlay: p.photoOverlay ?? null,
    equipment: p.equipment ?? [],
    scenarioId: scenario?.id ?? crypto.randomUUID(),
    utc: scenario?.timeWindow.startUtc ?? nowUtc(),
    demVersion: scenario?.sourceVersions["copernicus-dem"] ?? null,
    map: p.view?.map ?? null,
    layers,
    refraction: scenario?.refraction ?? { kind: "STANDARD" },
    sunLevels: scenario?.sunElevationsDeg ?? [],
    // Helligkeit und Sternbild stehen nur in der Trefferliste; der Kern rechnet allein mit der Kennung.
    skyTarget: scenario?.skyObject ? { ...scenario.skyObject, mag: null, constellation: null, inCatalog: true } : null,
    searchJob: p.searchJobs.find((j) => j.query !== undefined) ?? null,
    folder: p.folder ?? null,
    category: p.category ?? null,
    favorite: p.favorite ?? false,
    tags: p.tags,
    description: p.description ?? "",
    sessions: p.sessions ?? [],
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
