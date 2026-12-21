/**
 * Import und Export (PRJ-002, P4 Etappe 2): Inhalte für GPX/KML, CSV, ICS und den PDF-Bericht aus dem Arbeitszustand.
 * Die Dateien schreibt und liest der Kern (`pp_exchange`); hier wird nur zusammengestellt, was hineinkommt.
 */
import type { MobileExportResult } from "./api.ts";
import type { Project, Session } from "@photoplanner/contracts";
import {
  BODY_NAMES,
  type BodyView,
  type Calendar,
  type CalendarEvent,
  type Comparison,
  type CsvTable,
  type CsvValue,
  type EclipseReport,
  type GeoExport,
  type GeoPoint,
  type ImportedPoint,
  type PlanetEvent,
  type PlanetView,
  type Reminder,
  type Report,
  type ReportBlock,
  type SearchCandidate,
  type SearchReport,
  type SightLine,
} from "./api.ts";
import { eclipseRows } from "./eclipses.ts";
import { eventLabel, eventValueDeg, fmtUncertainty } from "./planets.ts";
import { DISPLAY_TIME_ZONE, type ObserverState, type PlanState, type TargetState } from "./project.ts";

export const CSV_SEPARATOR_KEY = "photoplanner.csvSeparator";

const num = (v: number, d: number) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

/** Ortszeit mit Zeitzonenkürzel, z. B. «20.02.2027, 17:52:10 MEZ». */
export function localText(utc: string, timeZone = DISPLAY_TIME_ZONE): string {
  return new Date(utc).toLocaleString("de-CH", {
    timeZone,
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    timeZoneName: "short",
  });
}

/** UTC als «16:52:10 UTC». */
export function utcClock(utc: string): string {
  return `${utc.slice(11, 19)} UTC`;
}

const MOBILE_COVERAGE = { COMPLETE: "erfasst", PARTIAL: "teilweise", NONE: "keine Daten" } as const;

/** Abdeckung der Verdeckung je Standort nach dem Export für das Telefon. */
export function mobileCoverageText(r: MobileExportResult): string {
  return r.observers.map((o) => `${o.name}: Gebäude ${MOBILE_COVERAGE[o.buildings]}, Bäume ${MOBILE_COVERAGE[o.vegetation]}.`).join(" ");
}

/** Dateiname aus einem Titel: ohne in Windows unzulässige Zeichen, höchstens 80 Zeichen. */
export function safeFileName(title: string, extension: string): string {
  const base = title
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/[. ]+$/, "")
    .slice(0, 80);
  return `${base || "PhotoPlanner"}.${extension}`;
}

// ---- Projekt ----

/** Kopie eines importierten Projekts mit neuer ID (die IDs der Teile gelten nur innerhalb des Projekts). */
export function projectCopy(p: Project, newId: string, nowUtc: string): Project {
  const title = `${p.title} (Kopie)`.slice(0, 200);
  return { ...p, id: newId, title, updatedAt: Date.parse(nowUtc) < Date.parse(p.createdAt) ? p.createdAt : nowUtc };
}

// ---- GPX und KML ----

type HeightRef = NonNullable<GeoPoint["height"]>["reference"];

/** Höhenbezug: aus dem geladenen Dokument, solange Ort und Höhe unverändert sind; sonst Höhenmodell (EGM2008). */
function referenceOf(
  groundM: number,
  at: { latitudeDeg: number; longitudeDeg: number },
  previous: { meters: number; reference: HeightRef; latitudeDeg: number; longitudeDeg: number } | null,
): HeightRef {
  return previous &&
    previous.reference !== "UNKNOWN" &&
    previous.meters === groundM &&
    previous.latitudeDeg === at.latitudeDeg &&
    previous.longitudeDeg === at.longitudeDeg
    ? previous.reference
    : "EGM2008";
}

function observerPoint(o: ObserverState, base: Project | null): GeoPoint {
  const b = base?.observers.find((x) => x.id === o.id);
  return {
    kind: "OBSERVER",
    label: o.label,
    latitudeDeg: o.latitudeDeg,
    longitudeDeg: o.longitudeDeg,
    height:
      o.groundM === null
        ? null
        : { meters: o.groundM, reference: referenceOf(o.groundM, o, b ? { meters: b.groundHeightM, reference: b.verticalReference, ...b } : null) },
    description: `Kamera ${num(o.cameraHeightM, 1)} m über Grund`,
  };
}

function targetPoint(t: TargetState, base: Project | null): GeoPoint {
  const b = base?.targets.find((x) => x.id === t.id);
  const prev = b?.elevation ? { ...b.elevation, latitudeDeg: b.geometry.latitudeDeg, longitudeDeg: b.geometry.longitudeDeg } : null;
  return {
    kind: "TARGET",
    label: t.label,
    latitudeDeg: t.latitudeDeg,
    longitudeDeg: t.longitudeDeg,
    height: t.groundM === null ? null : { meters: t.groundM, reference: referenceOf(t.groundM, t, prev) },
    description: null,
  };
}

/** Höhe mit Bezug als Text, z. B. «2061,0 m ü. M. (LN02)». */
export function heightText(p: GeoPoint): string {
  if (!p.height) return "Höhe unbekannt";
  const r = p.height.reference;
  const above = r === "LN02" || r === "LHN95" || r === "EGM2008";
  return `${num(p.height.meters, 1)} m ${above ? "ü. M. " : ""}(${r === "ELLIPSOID_WGS84" ? "ellipsoidisch WGS84" : r})`;
}

export interface FanInput {
  azimuthDeg: number;
  horizontalFovDeg: number;
  radiusM: number;
  label: string;
}

/** Punkte, Sichtlinien (aus dem Vergleich Standorte × Ziele) und Bildwinkel des aktiven Standorts. */
export function geoExportFromPlan(plan: PlanState, comparison: Comparison | null, fan: FanInput | null, exportedUtc: string): GeoExport {
  const lines: SightLine[] = [];
  for (const c of comparison?.cells ?? []) {
    const o = plan.observers[c.observerIndex];
    const t = plan.targets[c.targetIndex];
    if (!o || !t) continue;
    const m = c.measurement;
    const sight =
      c.visible === null
        ? "Sicht unbekannt"
        : c.visible
          ? "frei"
          : `verdeckt${c.firstObstructionDistanceM !== null ? ` ab ${num(c.firstObstructionDistanceM / 1000, 1)} km` : ""}`;
    lines.push({
      label: `${o.label} → ${t.label}`,
      from: [o.latitudeDeg, o.longitudeDeg],
      to: [t.latitudeDeg, t.longitudeDeg],
      description: m ? `${sight}; ${num(m.geodesicDistanceM / 1000, 2)} km, Azimut ${num(m.azimuthDeg, 1)}°` : sight,
    });
  }
  if (lines.length === 0) {
    // Ohne Vergleich: Linien vom aktiven Standort zu allen Zielen (ohne Sichtangabe).
    const o = plan.observers.find((x) => x.id === plan.activeObserverId) ?? plan.observers[0];
    if (o)
      for (const t of plan.targets)
        lines.push({ label: `${o.label} → ${t.label}`, from: [o.latitudeDeg, o.longitudeDeg], to: [t.latitudeDeg, t.longitudeDeg], description: null });
  }
  const active = plan.observers.find((x) => x.id === plan.activeObserverId) ?? null;
  return {
    title: plan.title,
    description: plan.description.trim() || null,
    exportedUtc,
    points: [...plan.observers.map((o) => observerPoint(o, plan.base)), ...plan.targets.map((t) => targetPoint(t, plan.base))],
    lines,
    fans:
      active && fan
        ? [
            {
              label: fan.label,
              latitudeDeg: active.latitudeDeg,
              longitudeDeg: active.longitudeDeg,
              azimuthDeg: ((fan.azimuthDeg % 360) + 360) % 360,
              horizontalFovDeg: Math.min(359, Math.max(0.01, fan.horizontalFovDeg)),
              radiusM: Math.min(200_000, Math.max(10, fan.radiusM)),
            },
          ]
        : [],
  };
}

export type PointChoice = "observer" | "target" | null;

/** Vorschlag je importiertem Punkt: Art laut Datei, sonst Ziel. */
export function defaultChoice(p: ImportedPoint): PointChoice {
  return p.kind === "OBSERVER" ? "observer" : "target";
}

/** Gewählte Punkte als neue Standorte und Ziele; die Geländehöhe rechnet die App danach aus dem Höhenmodell. */
export function importedToPlan(
  points: ImportedPoint[],
  choices: PointChoice[],
  newId: () => string,
): { observers: ObserverState[]; targets: TargetState[] } {
  const observers: ObserverState[] = [];
  const targets: TargetState[] = [];
  points.forEach((p, i) => {
    const c = choices[i];
    const label = p.label.trim().slice(0, 200) || `Punkt ${i + 1}`;
    const at = { latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg };
    if (c === "observer") observers.push({ id: newId(), label, ...at, cameraHeightM: 1.6, groundM: null });
    if (c === "target") targets.push({ id: newId(), label, ...at, groundM: null });
  });
  return { observers, targets };
}

// ---- CSV ----

const camPos = (c: { latitudeDeg: number; longitudeDeg: number }): [number, number] => [c.latitudeDeg, c.longitudeDeg];

export function planetEventsTable(events: PlanetEvent[], camera: { latitudeDeg: number; longitudeDeg: number }, thresholdDeg: number | null): CsvTable {
  return {
    columns: [
      { title: "Ereignis", kind: "TEXT" },
      { title: "Zeit", kind: "TIME" },
      { title: "Unsicherheit", kind: "NUMBER", unit: "s", decimals: 0 },
      { title: "Abstand", kind: "NUMBER", unit: "°", decimals: 4 },
      { title: "Sonnenhöhe", kind: "NUMBER", unit: "°", decimals: 1 },
      { title: "Beginn", kind: "TIME" },
      { title: "Ende", kind: "TIME" },
      { title: "Standort", kind: "POSITION" },
    ],
    rows: events.map((e): CsvValue[] => [
      eventLabel(e, thresholdDeg),
      e.utc,
      e.timeUncertaintyS ?? null,
      eventValueDeg(e),
      e.sunElevationDeg,
      e.interval?.start ?? e.contacts?.[0]?.utc ?? null,
      e.interval?.end ?? e.contacts?.at(-1)?.utc ?? null,
      camPos(camera),
    ]),
  };
}

export function eclipsesTable(r: EclipseReport, camera: { latitudeDeg: number; longitudeDeg: number }): CsvTable {
  return {
    columns: [
      { title: "Finsternis", kind: "TEXT" },
      { title: "Beginn", kind: "TIME" },
      { title: "Maximum", kind: "TIME" },
      { title: "Ende", kind: "TIME" },
      { title: "Grösse", kind: "TEXT" },
      { title: "Sichtbarkeit", kind: "TEXT" },
      { title: "Standort", kind: "POSITION" },
    ],
    rows: eclipseRows(r).map((row): CsvValue[] => {
      const e = row.eclipse;
      const [start, end] = "c1" in e ? [e.c1.utc, e.c4.utc] : [e.p1.utc, e.p4.utc];
      const vis = row.visibility === "FULL" ? "ganz sichtbar" : row.visibility === "PARTLY_VISIBLE" ? "teilweise sichtbar" : "nicht sichtbar";
      return [row.label, start, row.maxUtc, end, row.size, vis, camPos(camera)];
    }),
  };
}

export function searchTable(r: SearchReport): CsvTable {
  return {
    columns: [
      { title: "Rang", kind: "NUMBER", decimals: 0 },
      { title: "Bewertung", kind: "NUMBER", decimals: 3 },
      { title: "Zeit", kind: "TIME" },
      { title: "Fenster Beginn", kind: "TIME" },
      { title: "Fenster Ende", kind: "TIME" },
      { title: "Standort", kind: "POSITION" },
      { title: "Geländehöhe (EGM2008)", kind: "NUMBER", unit: "m", decimals: 1 },
      { title: "Distanz zum Ziel", kind: "NUMBER", unit: "km", decimals: 3 },
      { title: `Azimut ${BODY_NAMES[r.body]}`, kind: "NUMBER", unit: "°", decimals: 2 },
      { title: `Höhe ${BODY_NAMES[r.body]}`, kind: "NUMBER", unit: "°", decimals: 2 },
      { title: "Sonnenhöhe", kind: "NUMBER", unit: "°", decimals: 1 },
      { title: "Sicht", kind: "TEXT" },
    ],
    rows: r.candidates.map((c): CsvValue[] => [
      c.rank,
      c.score,
      c.utc,
      c.windowUtc[0],
      c.windowUtc[1],
      camPos(c.observer),
      c.groundM,
      c.distanceM / 1000,
      c.bodyAzimuthDeg,
      c.bodyElevationDeg,
      c.sunElevationDeg,
      c.sight.visible ? "frei" : "verdeckt",
    ]),
  };
}

export function comparisonTable(plan: PlanState, comparison: Comparison): CsvTable {
  return {
    columns: [
      { title: "Standort", kind: "TEXT" },
      { title: "Standort", kind: "POSITION" },
      { title: "Ziel", kind: "TEXT" },
      { title: "Ziel", kind: "POSITION" },
      { title: "Distanz (Geodäte)", kind: "NUMBER", unit: "km", decimals: 3 },
      { title: "Azimut", kind: "NUMBER", unit: "°", decimals: 2 },
      { title: "Höhenunterschied", kind: "NUMBER", unit: "m", decimals: 1 },
      { title: "Höhenwinkel scheinbar", kind: "NUMBER", unit: "°", decimals: 2 },
      { title: "Sicht", kind: "TEXT" },
    ],
    rows: comparison.cells.flatMap((c): CsvValue[][] => {
      const o = plan.observers[c.observerIndex];
      const t = plan.targets[c.targetIndex];
      if (!o || !t) return [];
      const m = c.measurement;
      const sight = !m ? "keine Höhendaten" : c.visible ? "frei" : c.visible === false ? "verdeckt" : "unbekannt";
      return [
        [
          o.label,
          camPos(o),
          t.label,
          camPos(t),
          m ? m.geodesicDistanceM / 1000 : null,
          m?.azimuthDeg ?? null,
          m?.heightDifferenceM ?? null,
          m?.elevationApparentDeg ?? null,
          sight,
        ],
      ];
    }),
  };
}

// ---- ICS ----

const geoOf = (c: { latitudeDeg: number; longitudeDeg: number } | null | undefined): [number, number] | null =>
  c ? [c.latitudeDeg, c.longitudeDeg] : null;

export function planetEventsCalendar(
  events: PlanetEvent[],
  place: string,
  camera: { latitudeDeg: number; longitudeDeg: number },
  thresholdDeg: number | null,
  stampUtc: string,
): Calendar {
  return {
    name: `PhotoPlanner – Planetenereignisse ${place}`,
    stampUtc,
    events: events.map(
      (e): CalendarEvent => ({
        uid: `planet-${e.kind}-${e.bodies.join("-")}-${e.utc}`,
        summary: eventLabel(e, thresholdDeg),
        description: [
          `Zeit ${localText(e.utc)} (${utcClock(e.utc)})${e.timeUncertaintyS !== undefined ? `, Unsicherheit ${fmtUncertainty(e.timeUncertaintyS)}` : ""}.`,
          `Kennwert ${num(eventValueDeg(e), 3)}°; Sonnenhöhe ${num(e.sunElevationDeg, 1)}°.`,
          "Ephemeride SOFA plan94 (ADR-0029).",
        ].join("\n"),
        location: place,
        geo: geoOf(camera),
        startUtc: e.interval?.start && e.kind === "SEPARATION" ? e.interval.start : (e.contacts?.[0]?.utc ?? e.utc),
        endUtc: e.interval?.end && e.kind === "SEPARATION" ? e.interval.end : (e.contacts?.at(-1)?.utc ?? null),
        categories: ["Planeten"],
      }),
    ),
  };
}

export function eclipsesCalendar(r: EclipseReport, place: string, camera: { latitudeDeg: number; longitudeDeg: number }, stampUtc: string): Calendar {
  return {
    name: `PhotoPlanner – Finsternisse ${place}`,
    stampUtc,
    events: eclipseRows(r).map((row): CalendarEvent => {
      const e = row.eclipse;
      const [start, end] = "c1" in e ? [e.c1.utc, e.c4.utc] : [e.p1.utc, e.p4.utc];
      return {
        uid: `eclipse-${row.body}-${row.maxUtc}`,
        summary: row.label,
        description: [`Maximum ${localText(row.maxUtc)} (${utcClock(row.maxUtc)}).`, `Grösse ${row.size}.`, row.note ?? ""].filter(Boolean).join("\n"),
        location: place,
        geo: geoOf(camera),
        startUtc: start,
        endUtc: end,
        categories: ["Finsternis"],
      };
    }),
  };
}

export function searchCalendar(r: SearchReport, title: string, stampUtc: string): Calendar {
  return {
    name: `PhotoPlanner – Suchtreffer ${title}`,
    stampUtc,
    events: r.candidates.map(
      (c): CalendarEvent => ({
        uid: `search-${c.rank}-${c.utc}`,
        summary: `${title}: Treffer ${c.rank} (${BODY_NAMES[r.body]})`,
        description: `Bestzeit ${localText(c.utc)} (${utcClock(c.utc)}); Bewertung ${num(c.score, 3)}; ${BODY_NAMES[r.body]} Azimut ${num(c.bodyAzimuthDeg, 2)}°, Höhe ${num(c.bodyElevationDeg, 2)}°.`,
        location: `${num(c.observer.latitudeDeg, 5)}° N, ${num(c.observer.longitudeDeg, 5)}° O (WGS84)`,
        geo: geoOf(c.observer),
        startUtc: c.windowUtc[0],
        endUtc: c.windowUtc[1],
        categories: ["Suche"],
      }),
    ),
  };
}

/** Fotoeinsätze mit Beginn; Ort aus der ersten zugeordneten Variante, deren Standort im Projekt ist. */
export function sessionsCalendar(sessions: Session[], plan: PlanState, base: Project | null, stampUtc: string): { calendar: Calendar; skipped: number } {
  const observerOf = (s: Session): ObserverState | null => {
    for (const id of s.scenarioIds) {
      const sc = base?.scenarios.find((x) => x.id === id);
      const o = sc && plan.observers.find((x) => x.id === sc.observerId);
      if (o) return o;
    }
    return null;
  };
  const events: CalendarEvent[] = [];
  let skipped = 0;
  for (const s of sessions) {
    if (!s.startUtc || s.status === "CANCELLED") {
      skipped++;
      continue;
    }
    const o = observerOf(s);
    const lines: string[] = [];
    if (s.timeline.length)
      lines.push("Zeitablauf:", ...s.timeline.map((t) => `${localText(t.utc, s.displayTimeZone)} ${t.label}${t.note ? ` – ${t.note}` : ""}`));
    if (s.checklist.length) lines.push("Checkliste:", ...s.checklist.map((c) => `${c.done ? "[x]" : "[ ]"} ${c.text}`));
    if (s.notes?.trim()) lines.push("Notizen:", s.notes.trim());
    events.push({
      uid: `session-${s.id}`,
      summary: `Fotoeinsatz: ${s.label}`,
      description: lines.join("\n") || null,
      location: o?.label ?? null,
      geo: geoOf(o),
      startUtc: s.startUtc,
      endUtc: s.endUtc ?? null,
      categories: ["Fotoeinsatz"],
    });
  }
  return { calendar: { name: `PhotoPlanner – ${plan.title}`, stampUtc, events }, skipped };
}

// ---- PDF-Bericht ----

export interface ReportInput {
  plan: PlanState;
  scenarioLabel: string | null;
  observer: ObserverState | null;
  target: TargetState | null;
  /** Messung Standort → Ziel, falls gerechnet. */
  measurement: { distanceM: number; azimuthDeg: number; elevationDeg: number; visible: boolean | null } | null;
  rig: { label: string; focalLengthMm: number; hFovDeg: number; vFovDeg: number };
  pointing: { azimuthDeg: number; elevationDeg: number; rollDeg: number };
  bodies: BodyView[];
  planets: PlanetView[];
  /** Datenquellen der Variante (Quelle → Version). */
  sources: Record<string, string>;
  createdUtc: string;
}

const VIS = { VISIBLE: "sichtbar", PARTLY_HIDDEN: "teilweise verdeckt", HIDDEN: "verdeckt" } as const;
const pos = (p: { latitudeDeg: number; longitudeDeg: number }) =>
  `${num(Math.abs(p.latitudeDeg), 6)}° ${p.latitudeDeg >= 0 ? "N" : "S"}, ${num(Math.abs(p.longitudeDeg), 6)}° ${p.longitudeDeg >= 0 ? "O" : "W"} (WGS84)`;

export function buildReport(r: ReportInput, viewfinderJpeg: string | null): Report {
  const p = r.plan;
  const kv: [string, string][] = [
    ["Zeit", `${localText(p.utc)} = ${p.utc.slice(0, 10)} ${utcClock(p.utc)}`],
    ["Zeitzone", `${DISPLAY_TIME_ZONE} (MEZ = UTC+1, MESZ = UTC+2)`],
  ];
  if (r.observer)
    kv.push([
      "Standort",
      `${r.observer.label} · ${pos(r.observer)} · Gelände ${heightText(observerPoint(r.observer, p.base))}, Kamera ${num(r.observer.cameraHeightM, 1)} m über Grund`,
    ]);
  if (r.target) kv.push(["Ziel", `${r.target.label} · ${pos(r.target)} · ${heightText(targetPoint(r.target, p.base))}`]);
  if (r.measurement)
    kv.push([
      "Standort → Ziel",
      `${num(r.measurement.distanceM / 1000, 3)} km (Geodäte WGS84), Azimut ${num(r.measurement.azimuthDeg, 2)}°, Höhenwinkel ${num(r.measurement.elevationDeg, 2)}° (scheinbar)${r.measurement.visible === null ? "" : r.measurement.visible ? ", Sicht frei" : ", Sicht verdeckt"}`,
    ]);
  kv.push(["Kamera", `${r.rig.label} · ${num(r.rig.focalLengthMm, 0)} mm · Bildwinkel ${num(r.rig.hFovDeg, 2)}° × ${num(r.rig.vFovDeg, 2)}°`]);
  kv.push([
    "Ausrichtung",
    `Azimut ${num(r.pointing.azimuthDeg, 2)}°, Höhe ${num(r.pointing.elevationDeg, 2)}°, Drehung ${num(r.pointing.rollDeg, 1)}°`,
  ]);
  const blocks: ReportBlock[] = [{ type: "HEADING", text: "Planung" }, { type: "KEY_VALUES", rows: kv }];
  if (viewfinderJpeg)
    blocks.push({
      type: "IMAGE",
      jpegBase64: viewfinderJpeg,
      caption: `Sucher zum Zeitpunkt der Planung (${localText(p.utc)}), ${r.rig.label}.`,
      maxHeightMm: 110,
    });
  if (r.bodies.length)
    blocks.push(
      { type: "HEADING", text: "Sonne und Mond" },
      {
        type: "TABLE",
        columns: [
          { title: "Körper" },
          { title: "Azimut", align: "RIGHT" },
          { title: "Höhe scheinbar", align: "RIGHT" },
          { title: "Höhe ohne Refraktion", align: "RIGHT" },
          { title: "Durchmesser", align: "RIGHT" },
          { title: "Geländekante", align: "RIGHT" },
          { title: "Sicht" },
        ],
        rows: r.bodies.map((b) => [
          BODY_NAMES[b.body],
          `${num(b.azimuthDeg, 2)}°`,
          `${num(b.elevationApparentDeg, 2)}°`,
          `${num(b.elevationAirlessDeg, 2)}°`,
          `${num(b.angularDiameterDeg * 60, 1)}′`,
          `${num(b.terrainElevationDeg, 2)}°`,
          VIS[b.visibility],
        ]),
      },
    );
  const planets = r.planets.filter((x) => x.elevationApparentDeg > 0);
  if (planets.length)
    blocks.push(
      { type: "HEADING", text: "Planeten über dem Horizont" },
      {
        type: "TABLE",
        columns: [
          { title: "Planet" },
          { title: "Azimut", align: "RIGHT" },
          { title: "Höhe scheinbar", align: "RIGHT" },
          { title: "Helligkeit", align: "RIGHT" },
          { title: "Sicht" },
        ],
        rows: planets.map((x) => [
          BODY_NAMES[x.body],
          `${num(x.azimuthDeg, 1)}°`,
          `${num(x.elevationApparentDeg, 1)}°`,
          x.magnitude === null ? "–" : `${num(x.magnitude, 1)} mag`,
          VIS[x.visibility],
        ]),
      },
    );
  if (p.description.trim()) blocks.push({ type: "HEADING", text: "Notizen" }, { type: "PARAGRAPH", text: p.description.trim() });
  const src = Object.entries(r.sources);
  blocks.push({
    type: "NOTE",
    text:
      "Rechenwerte ohne Wetter. Winkel in Grad; Azimut von Norden über Osten. Koordinaten WGS84 (EPSG:4326); Höhen mit Bezug " +
      `(EGM2008 = Höhenmodell, LN02/LHN95 = Schweizer Landeshöhen).${src.length ? ` Datenquellen: ${src.map(([k, v]) => `${k} ${v}`).join(", ")}.` : ""}`,
  });
  return {
    title: p.title,
    subtitle: `${r.scenarioLabel ? `Variante «${r.scenarioLabel}» · ` : ""}erstellt ${localText(r.createdUtc)}`,
    footer: `PhotoPlanner Pro · ${p.title} · Zeiten ${DISPLAY_TIME_ZONE}`,
    createdUtc: r.createdUtc,
    blocks,
  };
}

// ---- Erinnerungen (SRCH-004) ----

/** Längster Vorlauf eines Kalender-Alarms [min] (wie im Kern: 4 Wochen). */
export const MAX_ALARM_MINUTES = 40_320;

/** Offene Erinnerungen als Termine mit Alarm (VALARM) zum Erinnerungszeitpunkt. */
export function remindersCalendar(reminders: Reminder[], stampUtc: string): Calendar {
  return {
    name: "PhotoPlanner – Erinnerungen",
    stampUtc,
    events: reminders
      .filter((r) => r.dismissedAt === null)
      .map((r) => {
        const lead = Math.round((Date.parse(r.eventUtc) - Date.parse(r.remindUtc)) / 60_000);
        return {
          uid: `reminder-${r.id}`,
          summary: r.title,
          description: r.description,
          location: r.location,
          geo: r.latitudeDeg !== null && r.longitudeDeg !== null ? ([r.latitudeDeg, r.longitudeDeg] as [number, number]) : null,
          startUtc: r.eventUtc,
          endUtc: null,
          categories: ["PhotoPlanner", "Erinnerung"],
          alarmsMinutesBefore: [Math.min(MAX_ALARM_MINUTES, Math.max(0, lead))],
        };
      }),
  };
}

/** Erinnerung an einen Suchtreffer. */
export function candidateReminder(
  c: SearchCandidate,
  leadMinutes: number,
  ctx: { id: string; jobId: string | null; projectId: string | null; jobLabel: string; place: string | null; mode: "DATES" | "LOCATIONS" },
): Omit<Reminder, "createdAt" | "dismissedAt"> {
  const remind = new Date(Date.parse(c.utc) - leadMinutes * 60_000).toISOString().slice(0, 19) + "Z";
  const where = ctx.mode === "LOCATIONS" ? `${num(c.observer.latitudeDeg, 5)}, ${num(c.observer.longitudeDeg, 5)}` : ctx.place;
  return {
    id: ctx.id,
    jobId: ctx.jobId,
    projectId: ctx.projectId,
    title: `${ctx.jobLabel} – Treffer ${c.rank}`,
    description: `Zeit ${localText(c.utc)} (${utcClock(c.utc)} UTC), Fenster ${localText(c.windowUtc[0])} bis ${localText(c.windowUtc[1])}; Score ${num(c.score, 3)}, Abweichung ${num(c.errorDiameters, 2)} D.`,
    location: where,
    latitudeDeg: c.observer.latitudeDeg,
    longitudeDeg: c.observer.longitudeDeg,
    eventUtc: c.utc,
    remindUtc: remind,
  };
}
