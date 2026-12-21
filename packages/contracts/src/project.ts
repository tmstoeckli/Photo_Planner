/**
 * Projekt – Vertrag `Project` v1 (FR-001): enthält Standorte, Ziele, Kameras,
 * Varianten und Suchaufträge. Prüft zusätzlich die Referenzen zwischen den Teilen.
 * Seit P3 Etappe 6 (PRJ-001, optional): Ordner, Kategorie, Favorit und Fotoeinsätze.
 */
import { z } from "zod";
import { CameraRig } from "./camera-rig.ts";
import { ACCESSORY_KINDS, EquipmentProfile } from "./equipment.ts";
import { PhotoCalcSettings } from "./photo-calc.ts";
import { Label, LatitudeDeg, LongitudeDeg, UtcTimestamp, Uuid } from "./common.ts";
import { Observer } from "./observer.ts";
import { Scenario } from "./scenario.ts";
import { SearchJob } from "./search-job.ts";
import { FolderPath, Session } from "./session.ts";
import { Target } from "./target.ts";

export const PROJECT_SCHEMA_VERSION = 1 as const;

/**
 * Ansichtszustand eines Projekts (FR-001 «alle Felder und Ansichten», seit P1 Etappe 3, optional).
 * Ändert keine Rechenergebnisse; dient nur dazu, die Arbeitsansicht verlustfrei wiederherzustellen.
 */
export const ProjectView = z.strictObject({
  /** Kartenausschnitt; `null`, solange die Online-Karte nicht aktiviert ist. */
  map: z
    .strictObject({
      centerLatitudeDeg: LatitudeDeg,
      centerLongitudeDeg: LongitudeDeg,
      zoom: z.number().min(0).max(24),
      bearingDeg: z.number().min(-180).max(180),
    })
    .nullable(),
  /** Sichtbarkeit einzelner Kartenebenen (GEO-001), Schlüssel = Ebenen-ID der Oberfläche. */
  layers: z.record(z.string().min(1).max(64), z.boolean()),
});
export type ProjectView = z.infer<typeof ProjectView>;

/**
 * Foto-Overlay (VIS-005, ADR-0048, optional): Verweis auf das Foto und die Eingaben der Kalibrierung. Das Foto selbst
 * wird nicht gespeichert; das Ergebnis wird beim Öffnen neu gerechnet.
 */
export const PhotoOverlayLandmark = z.strictObject({
  id: z.string().min(1).max(64),
  label: z.string().max(200),
  /** Lage im Foto [px] ab dem linken bzw. oberen Rand. */
  uPx: z.number(),
  vPx: z.number(),
  /** Eingabetexte; leer = noch nicht gesetzt bzw. Höhe aus dem Gelände. */
  latitude: z.string().max(40),
  longitude: z.string().max(40),
  height: z.string().max(40),
});
export const PhotoOverlay = z.strictObject({
  fileName: z.string().min(1).max(260),
  path: z.string().min(1).max(4096),
  widthPx: z.number().int().min(1),
  heightPx: z.number().int().min(1),
  focalLengthMm: z.number().positive().max(5000).nullable(),
  fitFocalLength: z.boolean(),
  landmarks: z.array(PhotoOverlayLandmark).max(40),
});
export type PhotoOverlay = z.infer<typeof PhotoOverlay>;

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
    view: ProjectView.optional(),
    /** Kopien der verwendeten Kamera-/Objektivprofile (CAM-001, seit P2 Etappe 2, optional). */
    equipment: z.array(EquipmentProfile).max(1000).optional(),
    /** Einstellungen der Fotorechner (CAL-001…005, seit P3 Etappe 1, optional; gelten für alle Kombinationen). */
    photoCalc: PhotoCalcSettings.optional(),
    /** Ordnerpfad (PRJ-001, seit P3 Etappe 6, optional), z. B. «Landschaft/Berner Oberland». */
    folder: FolderPath.optional(),
    /** Kategorie (PRJ-001, seit P3 Etappe 6, optional), z. B. «Mond», «Astro». */
    category: Label.optional(),
    /** Favorit (PRJ-001, seit P3 Etappe 6, optional). */
    favorite: z.boolean().optional(),
    /** Fotoeinsätze (PRJ-001, seit P3 Etappe 6, optional). */
    sessions: z.array(Session).max(200).optional(),
    /** Foto-Overlay und Kalibrierung (VIS-005, optional). */
    photoOverlay: PhotoOverlay.optional(),
  })
  .superRefine((p, ctx) => {
    const ids = new Set<string>();
    const equipment = p.equipment ?? [];
    const sessions = p.sessions ?? [];
    const all = [
      ...p.observers,
      ...p.targets,
      ...p.cameraRigs,
      ...p.scenarios,
      ...p.searchJobs,
      ...equipment,
      ...sessions,
      ...sessions.flatMap((s) => [...s.checklist, ...s.timeline, ...s.photos]),
    ];
    for (const item of all) {
      if (ids.has(item.id)) ctx.addIssue({ code: "custom", message: `Doppelte ID ${item.id}` });
      ids.add(item.id);
    }
    const observerIds = new Set(p.observers.map((o) => o.id));
    const targetIds = new Set(p.targets.map((t) => t.id));
    const rigIds = new Set(p.cameraRigs.map((c) => c.id));
    const kindOf = new Map(equipment.map((e) => [e.id, e.kind]));
    p.cameraRigs.forEach((r, i) => {
      const refs: [string | undefined, string, string][] = [
        [r.cameraBodyId, "cameraBodyId", "CAMERA_BODY"],
        [r.lensId, "lensId", "LENS"],
        [r.teleconverterId, "teleconverterId", "TELECONVERTER"],
      ];
      refs.push([r.shootingProfileId, "shootingProfileId", "SHOOTING_PROFILE"]);
      for (const [id, field, kind] of refs)
        if (id !== undefined && kindOf.get(id) !== kind)
          ctx.addIssue({
            code: "custom",
            path: ["cameraRigs", i, field],
            message: `Profil fehlt in equipment oder hat nicht die Art ${kind}`,
          });
      (r.accessoryIds ?? []).forEach((id, j) => {
        const kind = kindOf.get(id);
        if (kind === undefined || !(ACCESSORY_KINDS as readonly string[]).includes(kind))
          ctx.addIssue({
            code: "custom",
            path: ["cameraRigs", i, "accessoryIds", j],
            message: "Zubehör fehlt in equipment oder ist kein Zubehör",
          });
      });
    });
    p.scenarios.forEach((s, i) => {
      if (!observerIds.has(s.observerId))
        ctx.addIssue({ code: "custom", path: ["scenarios", i, "observerId"], message: "Unbekannter Observer" });
      s.targetIds.forEach((t, j) => {
        if (!targetIds.has(t))
          ctx.addIssue({ code: "custom", path: ["scenarios", i, "targetIds", j], message: "Unbekanntes Target" });
      });
      const vfTarget = s.viewfinder?.targetId;
      if (vfTarget != null && !s.targetIds.includes(vfTarget))
        ctx.addIssue({
          code: "custom",
          path: ["scenarios", i, "viewfinder", "targetId"],
          message: "Sucherziel gehört nicht zur Variante",
        });
      if (s.cameraRigId !== null && !rigIds.has(s.cameraRigId))
        ctx.addIssue({ code: "custom", path: ["scenarios", i, "cameraRigId"], message: "Unbekanntes CameraRig" });
    });
    const scenarioIds = new Set(p.scenarios.map((s) => s.id));
    sessions.forEach((s, i) => {
      s.scenarioIds.forEach((id, j) => {
        if (!scenarioIds.has(id))
          ctx.addIssue({ code: "custom", path: ["sessions", i, "scenarioIds", j], message: "Unbekannte Variante" });
      });
      s.photos.forEach((ph, j) => {
        if (ph.scenarioId !== null && !s.scenarioIds.includes(ph.scenarioId))
          ctx.addIssue({
            code: "custom",
            path: ["sessions", i, "photos", j, "scenarioId"],
            message: "Variante des Fotos ist dem Einsatz nicht zugeordnet",
          });
      });
    });
    if (p.activeScenarioId !== null && !p.scenarios.some((s) => s.id === p.activeScenarioId))
      ctx.addIssue({ code: "custom", path: ["activeScenarioId"], message: "Unbekanntes aktives Szenario" });
    if (Date.parse(p.createdAt) > Date.parse(p.updatedAt))
      ctx.addIssue({ code: "custom", path: ["updatedAt"], message: "updatedAt liegt vor createdAt" });
  });
export type Project = z.infer<typeof Project>;
