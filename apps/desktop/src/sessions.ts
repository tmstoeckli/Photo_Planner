/**
 * Projektorganisation und Fotoeinsätze (PRJ-001, P3 Etappe 6): reine Hilfsfunktionen für Projektliste,
 * Ordner, Einsätze, Checklisten, Zeitablauf und eingelesene Fotos. Speichern und EXIF-Lesen macht der Kern.
 */
import {
  ChecklistTemplate,
  CorrectionProfile,
  FolderPath,
  Project as ProjectContract,
  type CameraRig,
  type ChecklistItem,
  type EquipmentProfile,
  type Observer,
  type Project,
  type Scenario,
  type Session,
  type SessionCorrection,
  type SessionPhoto,
  type Target,
} from "@photoplanner/contracts";
import type { PhotoFile, ProjectSummary } from "./api.ts";
import { adapterFactor, choiceFromRig, composeRig, type Lookup, usedProfiles } from "./equipment.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { utcToLocalSeconds } from "./timeline.ts";

// ---------- Projektliste ----------

/**
 * Ordnerpfad aus einer Eingabe: Stufen getrennt durch `/`, Leerzeichen am Rand entfernt, leere Stufen
 * weggelassen. Leere Eingabe → `null` (ohne Ordner). Ungültig (zu lang, zu tief) → Fehlertext.
 */
export function parseFolder(text: string): { folder: string | null; error: string | null } {
  const parts = text
    .split("/")
    .map((p) => p.trim())
    .filter((p) => p.length > 0);
  if (parts.length === 0) return { folder: null, error: null };
  const folder = parts.join("/");
  return FolderPath.safeParse(folder).success
    ? { folder, error: null }
    : { folder: null, error: "Ordner: höchstens 10 Stufen zu je 64 Zeichen, getrennt durch /" };
}

/** Tags aus einer Eingabe mit Kommas; ohne Leere und Doppelte (Gross-/Kleinschreibung egal), höchstens 100. */
export function parseTags(text: string): string[] {
  const out: string[] = [];
  for (const raw of text.split(",")) {
    const t = raw.trim().slice(0, 64);
    if (t && !out.some((o) => o.toLowerCase() === t.toLowerCase())) out.push(t);
  }
  return out.slice(0, 100);
}

/** Filtert die Projektliste nach Suchtext (Titel, Ordner, Kategorie, Tags) und Favoriten. */
export function filterProjects(list: ProjectSummary[], query: string, favoritesOnly: boolean): ProjectSummary[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return list.filter((p) => {
    if (favoritesOnly && !p.favorite) return false;
    const hay = [p.title, p.folder ?? "", p.category ?? "", ...(p.tags ?? [])].join(" ").toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

export interface FolderNode {
  /** Name dieser Stufe; "" für die Wurzel. */
  name: string;
  /** Voller Pfad; "" für die Wurzel. */
  path: string;
  folders: FolderNode[];
  projects: ProjectSummary[];
  /** Projekte in diesem Ordner und darunter. */
  count: number;
}

/** Ordnerbaum: Ordner alphabetisch, Projekte darin Favoriten zuerst, dann zuletzt geändert. */
export function folderTree(list: ProjectSummary[]): FolderNode {
  const root: FolderNode = { name: "", path: "", folders: [], projects: [], count: 0 };
  for (const p of list) {
    let node = root;
    node.count++;
    for (const part of (p.folder ?? "").split("/").filter(Boolean)) {
      let next = node.folders.find((f) => f.name === part);
      if (!next) {
        next = { name: part, path: node.path ? `${node.path}/${part}` : part, folders: [], projects: [], count: 0 };
        node.folders.push(next);
      }
      next.count++;
      node = next;
    }
    node.projects.push(p);
  }
  const sort = (n: FolderNode) => {
    n.folders.sort((a, b) => a.name.localeCompare(b.name, "de-CH"));
    n.projects.sort((a, b) => Number(!!b.favorite) - Number(!!a.favorite) || b.updatedAt.localeCompare(a.updatedAt));
    n.folders.forEach(sort);
  };
  sort(root);
  return root;
}

// ---------- Checklisten ----------

/** Mitgelieferte Vorlagen (eigene liegen in der Datenbank). */
export const BUILTIN_TEMPLATES: ChecklistTemplate[] = [
  {
    schemaVersion: 1,
    id: "5f0c3a10-6e00-4b00-8000-000000000001",
    label: "Landschaft und Mond (Tele)",
    items: [
      { text: "Akkus geladen, Ersatzakku", group: "Kamera" },
      { text: "Speicherkarten leer", group: "Kamera" },
      { text: "Teleobjektiv und Telekonverter", group: "Kamera" },
      { text: "Stativ, Kugelkopf, Fernauslöser", group: "Kamera" },
      { text: "Objektivtuch, Gegenlichtblende", group: "Kamera" },
      { text: "Offline-Pakete (Karte, Höhenmodell) geladen", group: "Planung" },
      { text: "Zeitablauf und Variante geprüft", group: "Planung" },
      { text: "Wetter und Strassen geprüft", group: "Planung" },
      { text: "Warme Kleidung, Stirnlampe", group: "Ausrüstung" },
    ],
  },
  {
    schemaVersion: 1,
    id: "5f0c3a10-6e00-4b00-8000-000000000002",
    label: "Astro (Nacht)",
    items: [
      { text: "Akkus geladen, Powerbank", group: "Kamera" },
      { text: "Weitwinkel lichtstark, Fokus auf Unendlich geprüft", group: "Kamera" },
      { text: "Taukappe / Objektivheizung", group: "Kamera" },
      { text: "Stativ, Fernauslöser oder Intervall", group: "Kamera" },
      { text: "Mondphase und Milchstrasse geprüft", group: "Planung" },
      { text: "Himmelsqualität und Dunkelheit geprüft", group: "Planung" },
      { text: "Stirnlampe mit Rotlicht", group: "Ausrüstung" },
      { text: "Warme Kleidung, Getränk", group: "Ausrüstung" },
    ],
  },
];

/** Checklistenpunkte aus einer Vorlage (neue IDs, nichts erledigt). */
export function checklistFromTemplate(t: ChecklistTemplate): ChecklistItem[] {
  return t.items.map((i) => ({ id: crypto.randomUUID(), text: i.text, done: false, ...(i.group ? { group: i.group } : {}) }));
}

/** Vorlage aus einer Checkliste (Texte und Gruppen, ohne Erledigt-Stand). */
export function templateFromChecklist(label: string, items: ChecklistItem[]): ChecklistTemplate {
  return ChecklistTemplate.parse({
    schemaVersion: 1,
    id: crypto.randomUUID(),
    label,
    items: items.map((i) => ({ text: i.text, ...(i.group ? { group: i.group } : {}) })),
  });
}

/** Erledigt/gesamt einer Checkliste. */
export function checklistProgress(items: ChecklistItem[]): { done: number; total: number } {
  return { done: items.filter((i) => i.done).length, total: items.length };
}

// ---------- Einsätze ----------

export const STATUS_TEXT: Record<Session["status"], string> = {
  PLANNED: "geplant",
  DONE: "durchgeführt",
  CANCELLED: "abgebrochen",
};

/** Neuer Einsatz zur aktiven Variante, Zeitfenster aus der Variante, Checkliste aus einer Vorlage. */
export function newSession(label: string, scenario: Scenario | null, template: ChecklistTemplate | null): Session {
  return {
    id: crypto.randomUUID(),
    label,
    status: "PLANNED",
    ...(scenario ? { startUtc: scenario.timeWindow.startUtc, endUtc: scenario.timeWindow.endUtc } : {}),
    displayTimeZone: scenario?.timeWindow.displayTimeZone ?? DISPLAY_TIME_ZONE,
    scenarioIds: scenario ? [scenario.id] : [],
    checklist: template ? checklistFromTemplate(template) : [],
    timeline: [],
    photos: [],
  };
}

/** Zeitablauf nach Zeit sortiert. */
export function sortedTimeline(s: Session): Session["timeline"] {
  return [...s.timeline].sort((a, b) => a.utc.localeCompare(b.utc));
}

// ---------- Fotos ----------

/** Foto aus dem Ergebnis des Kerns; neue ID, Variante = erste des Einsatzes, falls genau eine. */
export function photoFromFile(f: PhotoFile, session: Session): SessionPhoto {
  const source = f.captureTimeSource as SessionPhoto["captureTimeSource"];
  return {
    id: crypto.randomUUID(),
    fileName: f.fileName.slice(0, 260) || "Foto",
    path: f.path,
    sizeBytes: f.sizeBytes,
    exif: f.exif,
    captureUtc: source === "NONE" ? null : f.captureUtc,
    captureTimeSource: source === "NONE" || f.captureUtc ? source : "NONE",
    scenarioId: session.scenarioIds.length === 1 ? (session.scenarioIds[0] ?? null) : null,
  };
}

/** Fügt Fotos hinzu; schon vorhandene Pfade werden übersprungen. */
export function addPhotos(session: Session, photos: SessionPhoto[]): { session: Session; skipped: string[] } {
  const have = new Set(session.photos.map((p) => p.path));
  const skipped: string[] = [];
  const add: SessionPhoto[] = [];
  for (const p of photos) {
    if (have.has(p.path)) skipped.push(p.fileName);
    else {
      have.add(p.path);
      add.push(p);
    }
  }
  return { session: { ...session, photos: [...session.photos, ...add] }, skipped };
}

/** Aufnahmeort: von Hand gesetzt vor EXIF-GPS. */
export function photoPosition(p: SessionPhoto): { latitudeDeg: number; longitudeDeg: number; manual: boolean } | null {
  if (p.manualPosition) return { ...p.manualPosition, manual: true };
  if (p.exif.gps) return { latitudeDeg: p.exif.gps.latitudeDeg, longitudeDeg: p.exif.gps.longitudeDeg, manual: false };
  return null;
}

const R_EARTH_M = 6_371_008.8;
const rad = (d: number) => (d * Math.PI) / 180;

/** Grosskreisdistanz [m] (Kugel, mittlerer Erdradius; für Abweichungen im Gelände ausreichend). */
export function distanceM(a: { latitudeDeg: number; longitudeDeg: number }, b: { latitudeDeg: number; longitudeDeg: number }): number {
  const dLat = rad(b.latitudeDeg - a.latitudeDeg);
  const dLon = rad(b.longitudeDeg - a.longitudeDeg);
  const h = Math.sin(dLat / 2) ** 2 + Math.cos(rad(a.latitudeDeg)) * Math.cos(rad(b.latitudeDeg)) * Math.sin(dLon / 2) ** 2;
  return 2 * R_EARTH_M * Math.asin(Math.min(1, Math.sqrt(h)));
}

/** Anfangsrichtung von a nach b [°] (Kugel). */
export function bearingDeg(a: { latitudeDeg: number; longitudeDeg: number }, b: { latitudeDeg: number; longitudeDeg: number }): number {
  const dLon = rad(b.longitudeDeg - a.longitudeDeg);
  const y = Math.sin(dLon) * Math.cos(rad(b.latitudeDeg));
  const x = Math.cos(rad(a.latitudeDeg)) * Math.sin(rad(b.latitudeDeg)) - Math.sin(rad(a.latitudeDeg)) * Math.cos(rad(b.latitudeDeg)) * Math.cos(dLon);
  return ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360;
}

/** Abweichung eines Fotos von seiner Variante (geplant → tatsächlich). `null`-Felder: nicht bestimmbar. */
export interface PhotoDeviation {
  /** Abstand Aufnahmeort – Standort der Variante [m]. */
  distanceM: number | null;
  /** Aufnahmezeit minus geplante Zeit [min]. */
  timeMin: number | null;
  /** Brennweite (EXIF) minus geplante Brennweite [mm]. */
  focalMm: number | null;
  /** Aufnahmerichtung (EXIF, geografisch) minus Richtung zum Sucherziel [°], −180…180. */
  directionDeg: number | null;
}

export function photoDeviation(photo: SessionPhoto, project: Project, correction?: SessionCorrection): PhotoDeviation | null {
  const scenario = project.scenarios.find((s) => s.id === photo.scenarioId);
  if (!scenario) return null;
  const observer: Observer | undefined = project.observers.find((o) => o.id === scenario.observerId);
  const rig: CameraRig | undefined = project.cameraRigs.find((r) => r.id === scenario.cameraRigId);
  const targetId = scenario.viewfinder?.targetId ?? scenario.targetIds[0];
  const target: Target | undefined = project.targets.find((t) => t.id === targetId);
  const pos = photoPosition(photo);
  const distance = pos && observer ? distanceM(pos, observer) : null;
  const c = correctedPhoto(photo, correction);
  const time = c.captureUtc !== null ? (Date.parse(c.captureUtc) - Date.parse(scenario.timeWindow.startUtc)) / 60_000 : null;
  const focal = photo.exif.focalLengthMm !== null && rig ? photo.exif.focalLengthMm - rig.focalLengthMm : null;
  let direction: number | null = null;
  if (c.directionDeg !== null && c.directionRef === "TRUE" && target) {
    const from = pos ?? observer;
    if (from) direction = signedDeg(c.directionDeg - bearingDeg(from, target.geometry));
  }
  return { distanceM: distance, timeMin: time, focalMm: focal, directionDeg: direction };
}

/** Kurztext zur Kamera eines Fotos, z. B. «ILCE-7RM5 · FE 200-600mm … · 560 mm · f/8 · 1/250 s · ISO 400». */
export function exposureText(p: SessionPhoto): string {
  const e = p.exif;
  const parts: string[] = [];
  if (e.model) parts.push(e.model);
  if (e.lensModel) parts.push(e.lensModel);
  if (e.focalLengthMm !== null) parts.push(`${fmtNum(e.focalLengthMm, 0)} mm`);
  if (e.fNumber !== null) parts.push(`f/${fmtNum(e.fNumber, 1)}`);
  if (e.exposureTimeS !== null) parts.push(exposureTime(e.exposureTimeS));
  if (e.iso !== null) parts.push(`ISO ${e.iso}`);
  return parts.join(" · ") || "keine Kameradaten";
}

function fmtNum(v: number, d: number): string {
  return v.toLocaleString("de-CH", { minimumFractionDigits: 0, maximumFractionDigits: d });
}

/** Belichtungszeit lesbar: unter 1 s als Bruch 1/n, sonst Sekunden. */
export function exposureTime(s: number): string {
  if (s >= 1) return `${fmtNum(s, 1)} s`;
  return `1/${Math.round(1 / s)} s`;
}

export const TIME_SOURCE_TEXT: Record<SessionPhoto["captureTimeSource"], string> = {
  EXIF_OFFSET: "EXIF mit Zeitversatz",
  GPS: "GPS-Zeit",
  TIME_ZONE: "Kamerazeit als Zeitzone gelesen",
  MANUAL: "von Hand",
  NONE: "unbekannt",
};

/** Varianten des Projekts mit Kennzahlen für den Vergleich (PRJ-001 Variantenvergleich). */
export interface ScenarioRow {
  id: string;
  label: string;
  active: boolean;
  observer: string;
  targets: string;
  startUtc: string;
  rig: string;
  focalMm: number | null;
  refraction: string;
  sessions: string[];
}

export function scenarioRows(project: Project): ScenarioRow[] {
  const sessions = project.sessions ?? [];
  return project.scenarios.map((s) => {
    const rig = project.cameraRigs.find((r) => r.id === s.cameraRigId);
    return {
      id: s.id,
      label: s.label,
      active: s.id === project.activeScenarioId,
      observer: project.observers.find((o) => o.id === s.observerId)?.label ?? "?",
      targets: s.targetIds.map((id) => project.targets.find((t) => t.id === id)?.label ?? "?").join(", ") || "–",
      startUtc: s.timeWindow.startUtc,
      rig: rig?.label ?? "–",
      focalMm: rig?.focalLengthMm ?? null,
      refraction: s.refraction?.kind === "GEOMETRIC" ? "ohne" : s.refraction?.kind === "MANUAL" ? "eigene" : "Standard",
      sessions: sessions.filter((x) => x.scenarioIds.includes(s.id)).map((x) => x.label),
    };
  });
}

/** Winkel auf −180 … 180°. */
const signedDeg = (d: number) => ((((d % 360) + 540) % 360) - 180);
const isoSeconds = (ms: number) => new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");

// ---------- Korrekturprofile (CAM-003, seit P3 Etappe 9) ----------

/** Eigene Korrekturprofile aus der Datenbank lesen; Ungültiges fällt weg. */
export function parseCorrectionProfiles(documents: string[]): CorrectionProfile[] {
  return documents.flatMap((d) => {
    try {
      const r = CorrectionProfile.safeParse(JSON.parse(d));
      return r.success ? [r.data] : [];
    } catch {
      return [];
    }
  });
}

/** Kopie der Werte eines Profils für den Einsatz. */
export function correctionFromProfile(p: CorrectionProfile): SessionCorrection {
  return {
    profileId: p.id,
    label: p.label,
    ...(p.cameraModel ? { cameraModel: p.cameraModel } : {}),
    clockOffsetS: p.clockOffsetS,
    compassOffsetDeg: p.compassOffsetDeg,
    magneticToTrue: p.magneticToTrue,
  };
}

/** Gilt die Korrektur für dieses Foto? (Kameramodell leer = alle; sonst gleiches EXIF-Modell, ohne Gross/Klein.) */
export function correctionApplies(c: SessionCorrection | undefined, p: SessionPhoto): c is SessionCorrection {
  if (!c) return false;
  if (!c.cameraModel) return true;
  return (p.exif.model ?? "").trim().toLowerCase() === c.cameraModel.trim().toLowerCase();
}

/** Korrigierte Werte eines Fotos (die EXIF-Rohwerte bleiben unverändert). */
export interface CorrectedPhoto {
  /** Aufnahmezeit nach Korrektur (UTC) oder wie gespeichert. */
  captureUtc: string | null;
  /** Zeitversatz der Kamera angewendet. */
  timeCorrected: boolean;
  /** Aufnahmerichtung nach Korrektur [°], 0 … 360. */
  directionDeg: number | null;
  /** Bezug nach Korrektur. */
  directionRef: "TRUE" | "MAGNETIC" | null;
  /** Richtungskorrektur angewendet. */
  directionCorrected: boolean;
}

/**
 * Wendet die Korrektur an: Zeit nur für Zeiten aus der Kamerauhr (EXIF mit Versatz oder Zeitzone), nicht für
 * GPS- oder Handzeiten; Richtung = EXIF + Korrektur; eine magnetische Richtung gilt danach als geografisch, wenn
 * das Profil die Missweisung enthält.
 */
export function correctedPhoto(p: SessionPhoto, c: SessionCorrection | undefined): CorrectedPhoto {
  const on = correctionApplies(c, p);
  const clock = p.captureTimeSource === "EXIF_OFFSET" || p.captureTimeSource === "TIME_ZONE";
  const timeCorrected = on && clock && p.captureUtc !== null && c.clockOffsetS !== 0;
  const captureUtc = timeCorrected ? isoSeconds(Date.parse(p.captureUtc!) - c.clockOffsetS * 1000) : p.captureUtc;
  const g = p.exif.gps;
  const raw = g?.imgDirectionDeg ?? null;
  if (raw === null) return { captureUtc, timeCorrected, directionDeg: null, directionRef: null, directionCorrected: false };
  const ref = g?.directionRef ?? null;
  if (!on) return { captureUtc, timeCorrected, directionDeg: raw, directionRef: ref, directionCorrected: false };
  const deg = Math.round((((raw + c.compassOffsetDeg) % 360) + 360) % 360 * 1e9) / 1e9;
  return {
    captureUtc,
    timeCorrected,
    directionDeg: deg,
    directionRef: ref === "MAGNETIC" && c.magneticToTrue ? "TRUE" : ref,
    directionCorrected: c.compassOffsetDeg !== 0 || (ref === "MAGNETIC" && c.magneticToTrue),
  };
}

// ---------- Objektivkonflikt EXIF ↔ Profil (CAM-003) ----------

/** Name vergleichbar machen: klein, Gedankenstriche als «-», ohne Leerzeichen und Klammern. */
export function normName(s: string): string {
  return s
    .toLowerCase()
    .replace(/[–—−]/g, "-")
    .replace(/[\s()]/g, "");
}

/** EXIF-Name passt zum Profil, wenn einer im anderen steht (mit oder ohne Hersteller). */
export function nameMatches(exifName: string, p: EquipmentProfile): boolean {
  const e = normName(exifName);
  if (e.length < 3) return false;
  const label = normName(p.label);
  const full = normName(`${p.manufacturer ?? ""}${p.label}`);
  return label.includes(e) || full.includes(e) || (label.length >= 3 && e.includes(label));
}

const isGeneric = (p: EquipmentProfile) => p.source.kind === "BUILTIN" && /generisch/i.test(p.label);

export interface LensConflict {
  kind: "CAMERA" | "LENS" | "FOCAL_RANGE";
  text: string;
}

/**
 * Konflikte zwischen EXIF und der Kamera-Kombination der Variante des Fotos: anderes Kameramodell, anderes Objektiv,
 * Brennweite ausserhalb des Zoombereichs (mit und ohne Konverter/Adapter). Generische Profile werden nicht verglichen.
 */
export function lensConflicts(photo: SessionPhoto, project: Project, find: Lookup): LensConflict[] {
  const scenario = project.scenarios.find((s) => s.id === photo.scenarioId);
  const rig = project.cameraRigs.find((r) => r.id === scenario?.cameraRigId);
  if (!rig) return [];
  const choice = choiceFromRig(rig, find);
  const out: LensConflict[] = [];
  const e = photo.exif;
  if (e.model && choice.body && !isGeneric(choice.body) && !nameMatches(e.model, choice.body))
    out.push({ kind: "CAMERA", text: `Kamera laut EXIF «${e.model}», Profil «${choice.body.label}»` });
  const lens = choice.lens;
  if (e.lensModel && lens && !isGeneric(lens) && !nameMatches(e.lensModel, lens))
    out.push({ kind: "LENS", text: `Objektiv laut EXIF «${e.lensModel}», Profil «${lens.label}»` });
  if (e.focalLengthMm !== null && lens) {
    const factor = (choice.tc?.factor ?? 1) * adapterFactor(choice.accessories);
    const within = (f: number) => e.focalLengthMm! >= lens.focalLengthMinMm * f - 0.5 && e.focalLengthMm! <= lens.focalLengthMaxMm * f + 0.5;
    if (!within(1) && !within(factor)) {
      const range =
        lens.focalLengthMinMm === lens.focalLengthMaxMm
          ? `${fmtNum(lens.focalLengthMinMm, 0)} mm`
          : `${fmtNum(lens.focalLengthMinMm, 0)}–${fmtNum(lens.focalLengthMaxMm, 0)} mm`;
      out.push({
        kind: "FOCAL_RANGE",
        text: `Brennweite laut EXIF ${fmtNum(e.focalLengthMm, 0)} mm ausserhalb von «${lens.label}» (${range}${factor !== 1 ? `, mit Faktor ${fmtNum(factor, 2)}` : ""})`,
      });
    }
  }
  return out;
}

// ---------- Planung aus einem Foto (CAM-003) ----------

/** Herkunft eines Felds der neuen Variante. */
export type PlanFieldSource = "EXIF" | "KORRIGIERT" | "VON_HAND" | "PROFIL" | "VARIANTE";

export interface PlanField {
  field: string;
  value: string;
  source: PlanFieldSource;
  /** Hinweis, z. B. «bitte von Hand prüfen». */
  note?: string;
}

export const PLAN_SOURCE_TEXT: Record<PlanFieldSource, string> = {
  EXIF: "aus EXIF",
  KORRIGIERT: "aus EXIF, korrigiert",
  VON_HAND: "von Hand am Foto",
  PROFIL: "Profil zum EXIF-Namen",
  VARIANTE: "aus der Variante übernommen",
};

export interface PhotoPlan {
  /** Projekt mit der neuen Variante (aktiv), dem Einsatz zugeordnet; das Foto gehört zur neuen Variante. */
  project: Project;
  scenarioId: string;
  fields: PlanField[];
  /** Hinweise aus der Kamera-Kombination (z. B. Brennweite angeglichen). */
  notes: string[];
}

/**
 * Erzeugt aus einem Foto eine neue, bearbeitbare Variante. Grundlage ist die Variante des Fotos (sonst die aktive):
 * sie wird kopiert, nie verändert. Aus dem Foto kommen Standort (EXIF-GPS oder von Hand), Aufnahmezeit (mit
 * Korrektur), Kamera und Objektiv (Profil mit passendem Namen), Brennweite, Hoch-/Querformat und Richtung (nur
 * geografisch, als Schwenk gegen das Sucherziel). Was fehlt, bleibt wie in der Grundlage und wird als «aus der
 * Variante übernommen» gemeldet. Neuer Standort und neue Kombination kommen als neue Einträge dazu.
 */
export function planFromPhoto(
  project: Project,
  sessionId: string,
  photoId: string,
  profiles: EquipmentProfile[],
  find: Lookup,
): PhotoPlan | { error: string } {
  const session = (project.sessions ?? []).find((s) => s.id === sessionId);
  const photo = session?.photos.find((p) => p.id === photoId);
  if (!session || !photo) return { error: "Foto nicht gefunden." };
  const base =
    project.scenarios.find((s) => s.id === photo.scenarioId) ??
    project.scenarios.find((s) => s.id === project.activeScenarioId) ??
    project.scenarios[0];
  if (!base) return { error: "Für eine Planung aus dem Foto braucht das Projekt eine Variante (Standort setzen)." };
  const baseObserver = project.observers.find((o) => o.id === base.observerId)!;
  const baseRig = project.cameraRigs.find((r) => r.id === base.cameraRigId) ?? null;
  const fields: PlanField[] = [];
  const c = correctedPhoto(photo, session.correction);
  const name = photo.fileName.length > 180 ? `${photo.fileName.slice(0, 179)}…` : photo.fileName;
  const fromBase = `aus «${base.label}» übernommen – bitte von Hand prüfen`;

  // Standort
  const pos = photoPosition(photo);
  let observers = project.observers;
  let observerId = base.observerId;
  if (pos) {
    observerId = crypto.randomUUID();
    const o: Observer = {
      schemaVersion: 1,
      id: observerId,
      label: `Foto ${name}`,
      latitudeDeg: round(pos.latitudeDeg, 7),
      longitudeDeg: round(pos.longitudeDeg, 7),
      groundHeightM: 0,
      verticalReference: "UNKNOWN",
      cameraHeightAboveGroundM: baseObserver.cameraHeightAboveGroundM,
    };
    observers = [...observers, o];
    const alt = photo.exif.gps?.altitudeM;
    fields.push({
      field: "Standort",
      value: `${fmtNum(pos.latitudeDeg, 5)}° N, ${fmtNum(pos.longitudeDeg, 5)}° O`,
      source: pos.manual ? "VON_HAND" : "EXIF",
      note: `Geländehöhe aus dem Höhenmodell${alt != null ? ` (GPS-Höhe ${fmtNum(alt, 0)} m nur zur Information)` : ""}`,
    });
  } else fields.push({ field: "Standort", value: baseObserver.label, source: "VARIANTE", note: `kein Ort im Foto; ${fromBase}` });

  // Zeit
  const timeZone = session.displayTimeZone;
  let utc = base.timeWindow.startUtc;
  if (c.captureUtc) {
    utc = c.captureUtc;
    fields.push({
      field: "Zeit",
      value: `${utcToLocalSeconds(utc, timeZone).replace("T", " ")} (${timeZone})`,
      source: photo.captureTimeSource === "MANUAL" ? "VON_HAND" : c.timeCorrected ? "KORRIGIERT" : "EXIF",
      note: c.timeCorrected
        ? `Kamerauhr ${signed(session.correction!.clockOffsetS)} s («${session.correction!.label}»); EXIF ${utcToLocalSeconds(photo.captureUtc!, timeZone).replace("T", " ")}`
        : TIME_SOURCE_TEXT[photo.captureTimeSource],
    });
  } else
    fields.push({ field: "Zeit", value: utcToLocalSeconds(utc, timeZone).replace("T", " "), source: "VARIANTE", note: `keine Aufnahmezeit; ${fromBase}` });

  // Kamera, Objektiv, Brennweite, Format
  let cameraRigs = project.cameraRigs;
  let rigId = base.cameraRigId;
  let equipment = project.equipment ?? [];
  const notes: string[] = [];
  const e = photo.exif;
  if (baseRig) {
    const choice = choiceFromRig(baseRig, find);
    const pick = (kind: "CAMERA_BODY" | "LENS", exifName: string | null) =>
      exifName ? profiles.find((p) => p.kind === kind && !isGeneric(p) && nameMatches(exifName, p)) : undefined;
    const body = pick("CAMERA_BODY", e.model) as typeof choice.body | undefined;
    const lens = pick("LENS", e.lensModel) as typeof choice.lens | undefined;
    if (body) fields.push({ field: "Kamera", value: body.label, source: "PROFIL", note: `EXIF «${e.model}»` });
    else
      fields.push({
        field: "Kamera",
        value: choice.body?.label ?? baseRig.label,
        source: "VARIANTE",
        note: e.model ? `kein Profil zu «${e.model}»; ${fromBase}` : `nicht in EXIF; ${fromBase}`,
      });
    if (lens) fields.push({ field: "Objektiv", value: lens.label, source: "PROFIL", note: `EXIF «${e.lensModel}»` });
    else
      fields.push({
        field: "Objektiv",
        value: choice.lens?.label ?? "–",
        source: "VARIANTE",
        note: e.lensModel ? `kein Profil zu «${e.lensModel}»; ${fromBase}` : `nicht in EXIF; ${fromBase}`,
      });
    const next = { ...choice };
    if (body) next.body = body;
    if (lens && lens.id !== choice.lens?.id) {
      next.lens = lens;
      next.tc = null;
    }
    const factor = (next.tc?.factor ?? 1) * adapterFactor(next.accessories);
    if (e.focalLengthMm !== null) {
      next.lensFocalMm = e.focalLengthMm / factor;
      fields.push({ field: "Brennweite", value: `${fmtNum(e.focalLengthMm, 1)} mm`, source: "EXIF" });
    } else fields.push({ field: "Brennweite", value: `${fmtNum(baseRig.focalLengthMm, 1)} mm`, source: "VARIANTE", note: fromBase });
    if (e.orientation !== null) {
      next.orientation = e.orientation >= 5 ? "PORTRAIT" : "LANDSCAPE";
      fields.push({ field: "Format", value: next.orientation === "PORTRAIT" ? "Hochformat" : "Querformat", source: "EXIF" });
    } else fields.push({ field: "Format", value: baseRig.orientation === "PORTRAIT" ? "Hochformat" : "Querformat", source: "VARIANTE", note: fromBase });
    const { rig, notes: n } = composeRig({ ...baseRig, id: crypto.randomUUID() }, next);
    notes.push(...n);
    const same = (a: CameraRig, b: CameraRig) => JSON.stringify({ ...a, id: "", label: "" }) === JSON.stringify({ ...b, id: "", label: "" });
    if (!same(rig, baseRig)) {
      cameraRigs = [...cameraRigs, rig];
      rigId = rig.id;
      const have = new Set(equipment.map((x) => x.id));
      equipment = [...equipment, ...usedProfiles(rig, find).filter((x) => !have.has(x.id))];
    }
  } else fields.push({ field: "Kamera", value: "–", source: "VARIANTE", note: "Variante ohne Kamera-Kombination; von Hand wählen" });

  // Richtung → Schwenk gegen das Sucherziel; Neigung fehlt in EXIF
  const targetId = base.viewfinder ? base.viewfinder.targetId : (base.targetIds[0] ?? null);
  const target = project.targets.find((t) => t.id === targetId);
  const from = pos ?? baseObserver;
  let viewfinder = base.viewfinder ?? { targetId: targetId ?? null, azimuthOffsetDeg: 0, elevationOffsetDeg: 0 };
  if (c.directionDeg !== null && c.directionRef === "TRUE" && target) {
    const az = round(signedDeg(c.directionDeg - bearingDeg(from, target.geometry)), 6);
    viewfinder = { ...viewfinder, targetId: target.id, azimuthOffsetDeg: az };
    fields.push({
      field: "Richtung",
      value: `${fmtNum(c.directionDeg, 1)}° (Schwenk ${signed(az, 1)}° zu «${target.label}»)`,
      source: c.directionCorrected ? "KORRIGIERT" : "EXIF",
      ...(c.directionCorrected ? { note: `EXIF ${fmtNum(e.gps!.imgDirectionDeg!, 1)}°${e.gps!.directionRef === "MAGNETIC" ? " magnetisch" : ""}` } : {}),
    });
  } else {
    const why =
      c.directionDeg === null
        ? "keine Richtung in EXIF"
        : c.directionRef !== "TRUE"
          ? "Richtung magnetisch (Missweisung unbekannt; Korrekturprofil mit Missweisung wählen)"
          : "Variante ohne Sucherziel";
    fields.push({ field: "Richtung", value: `Schwenk ${signed(viewfinder.azimuthOffsetDeg, 1)}°`, source: "VARIANTE", note: `${why}; ${fromBase}` });
  }
  fields.push({
    field: "Neigung",
    value: `${signed(viewfinder.elevationOffsetDeg, 1)}°`,
    source: "VARIANTE",
    note: `nicht in EXIF; ${fromBase}`,
  });

  const id = crypto.randomUUID();
  const summary = [`Aus Foto ${photo.fileName}:`, ...fields.map((f) => `${f.field} ${f.value} (${PLAN_SOURCE_TEXT[f.source]}${f.note ? `; ${f.note}` : ""})`)]
    .join("\n")
    .slice(0, 5000);
  const scenario: Scenario = {
    ...structuredClone(base),
    id,
    label: `Aus Foto ${name}`,
    observerId,
    cameraRigId: rigId,
    timeWindow: { startUtc: utc, endUtc: utc, displayTimeZone: base.timeWindow.displayTimeZone },
    viewfinder,
    composition: { ...base.composition, notes: summary },
  };
  const sessions = (project.sessions ?? []).map((s) =>
    s.id !== session.id
      ? s
      : { ...s, scenarioIds: [...s.scenarioIds, id], photos: s.photos.map((p) => (p.id === photo.id ? { ...p, scenarioId: id } : p)) },
  );
  const next = ProjectContract.parse({
    ...project,
    observers,
    cameraRigs,
    ...(equipment.length > 0 ? { equipment } : {}),
    scenarios: [...project.scenarios, scenario],
    activeScenarioId: id,
    sessions,
  });
  return { project: next, scenarioId: id, fields, notes };
}

const round = (v: number, digits: number) => Math.round(v * 10 ** digits) / 10 ** digits;
const signed = (v: number, d = 1) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${fmtNum(Math.abs(v), d)}`;
