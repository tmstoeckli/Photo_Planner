/**
 * Projektorganisation und Fotoeinsätze (PRJ-001, P3 Etappe 6): reine Hilfsfunktionen für Projektliste,
 * Ordner, Einsätze, Checklisten, Zeitablauf und eingelesene Fotos. Speichern und EXIF-Lesen macht der Kern.
 */
import {
  ChecklistTemplate,
  FolderPath,
  type CameraRig,
  type ChecklistItem,
  type Observer,
  type Project,
  type Scenario,
  type Session,
  type SessionPhoto,
  type Target,
} from "@photoplanner/contracts";
import type { PhotoFile, ProjectSummary } from "./api.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";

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

export function photoDeviation(photo: SessionPhoto, project: Project): PhotoDeviation | null {
  const scenario = project.scenarios.find((s) => s.id === photo.scenarioId);
  if (!scenario) return null;
  const observer: Observer | undefined = project.observers.find((o) => o.id === scenario.observerId);
  const rig: CameraRig | undefined = project.cameraRigs.find((r) => r.id === scenario.cameraRigId);
  const targetId = scenario.viewfinder?.targetId ?? scenario.targetIds[0];
  const target: Target | undefined = project.targets.find((t) => t.id === targetId);
  const pos = photoPosition(photo);
  const distance = pos && observer ? distanceM(pos, observer) : null;
  const time =
    photo.captureUtc !== null ? (Date.parse(photo.captureUtc) - Date.parse(scenario.timeWindow.startUtc)) / 60_000 : null;
  const focal = photo.exif.focalLengthMm !== null && rig ? photo.exif.focalLengthMm - rig.focalLengthMm : null;
  const g = photo.exif.gps;
  let direction: number | null = null;
  if (g?.imgDirectionDeg != null && g.directionRef === "TRUE" && target) {
    const from = pos ?? observer;
    if (from) direction = ((((g.imgDirectionDeg - bearingDeg(from, target.geometry)) % 360) + 540) % 360) - 180;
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
