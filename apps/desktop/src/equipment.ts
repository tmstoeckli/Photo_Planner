/**
 * Kamera- und Objektivprofile in der Oberfläche (CAM-001).
 *
 * Hier wird nur zusammengestellt, welche Zahlen ins `CameraRig` kommen (Sensor, Brennweite inkl.
 * Konverter, Crop, Format, Fokus). Bildwinkel und Breathing rechnet der Kern.
 */
import {
  ACCESSORY_KINDS,
  CameraRig,
  EquipmentProfile,
  type AdapterProfile,
  type AspectRatio,
  type CameraBodyProfile,
  type LensProfile,
  type ShootingProfile,
  type TeleconverterProfile,
} from "@photoplanner/contracts";

export type { AspectRatio, CameraBodyProfile, EquipmentProfile, LensProfile, ShootingProfile, TeleconverterProfile };

export type AccessoryKind = (typeof ACCESSORY_KINDS)[number];
export { ACCESSORY_KINDS };
export const isAccessory = (p: EquipmentProfile): boolean => (ACCESSORY_KINDS as readonly string[]).includes(p.kind);

/** Produkt der Adapter-Faktoren (1 = kein Adapter oder ohne Optik). */
export function adapterFactor(accessories: EquipmentProfile[]): number {
  return accessories.filter((p): p is AdapterProfile => p.kind === "ADAPTER").reduce((f, a) => f * a.factor, 1);
}

export const ASPECT_RATIOS: AspectRatio[] = ["NATIVE", "3:2", "4:3", "16:9", "1:1"];

/** Gewählte Kombination; `null` = von Hand eingegeben. */
export interface RigChoice {
  body: CameraBodyProfile | null;
  lens: LensProfile | null;
  tc: TeleconverterProfile | null;
  /** Nur ohne Kameraprofil. */
  sensorWidthMm: number;
  sensorHeightMm: number;
  /** Brennweite am Objektiv (ohne Konverter). */
  lensFocalMm: number;
  /** Crop-Modus der Kamera aktiv. */
  crop: boolean;
  orientation: CameraRig["orientation"];
  aspectRatio: AspectRatio;
  /** `null` = Unendlich. */
  focusDistanceM: number | null;
  /** Zubehör (CAM-002): Filter, Halter, Stativ/Kopf, Startracker, Adapter. */
  accessories: EquipmentProfile[];
  /** Zubehör-IDs ohne Profil (bleiben erhalten). */
  missingAccessoryIds: string[];
  /** Aufnahmeprofil (CAM-002). */
  shooting: ShootingProfile | null;
}

export type Lookup = (id: string | undefined) => EquipmentProfile | undefined;

/** Sucht ein Profil der verlangten Art. */
function ofKind<K extends EquipmentProfile["kind"]>(
  find: Lookup,
  id: string | undefined,
  kind: K,
): Extract<EquipmentProfile, { kind: K }> | null {
  const p = find(id);
  return p && p.kind === kind ? (p as Extract<EquipmentProfile, { kind: K }>) : null;
}

/** Auswahl aus einem gespeicherten CameraRig zurückgewinnen. */
export function choiceFromRig(rig: CameraRig, find: Lookup): RigChoice {
  const tc = ofKind(find, rig.teleconverterId, "TELECONVERTER");
  const accessories = (rig.accessoryIds ?? []).map((id) => find(id)).filter((p): p is EquipmentProfile => p !== undefined && isAccessory(p));
  const known = new Set(accessories.map((p) => p.id.toLowerCase()));
  return {
    body: ofKind(find, rig.cameraBodyId, "CAMERA_BODY"),
    lens: ofKind(find, rig.lensId, "LENS"),
    tc,
    sensorWidthMm: rig.sensorWidthMm,
    sensorHeightMm: rig.sensorHeightMm,
    lensFocalMm: rig.focalLengthMm / ((tc?.factor ?? 1) * adapterFactor(accessories)),
    crop: rig.cropMode !== "FULL_SENSOR",
    orientation: rig.orientation,
    aspectRatio: rig.aspectRatio ?? "NATIVE",
    focusDistanceM: rig.focusDistanceM ?? null,
    accessories,
    missingAccessoryIds: (rig.accessoryIds ?? []).filter((id) => !known.has(id.toLowerCase())),
    shooting: ofKind(find, rig.shootingProfileId, "SHOOTING_PROFILE"),
  };
}

const num = (v: number, digits = 1) =>
  v.toLocaleString("de-CH", { maximumFractionDigits: digits, useGrouping: false });

/**
 * Baut das CameraRig aus der Auswahl. Unpassende Werte werden angeglichen und in `notes` gemeldet
 * (Brennweite ausserhalb des Zoombereichs, Konverter nicht verwendbar, Format nicht angeboten …).
 */
export function composeRig(prev: CameraRig, c: RigChoice): { rig: CameraRig; notes: string[] } {
  const notes: string[] = [];
  const { body, lens } = c;
  let tc = c.tc;
  if (tc && (!lens || !lens.teleconverterCompatible)) {
    notes.push(lens ? `${lens.label}: kein Telekonverter verwendbar.` : "Telekonverter nur mit Objektivprofil.");
    tc = null;
  }
  let lensFocal = Number.isFinite(c.lensFocalMm) && c.lensFocalMm > 0 ? c.lensFocalMm : (lens?.focalLengthMaxMm ?? 50);
  if (lens) {
    const clamped = Math.min(lens.focalLengthMaxMm, Math.max(lens.focalLengthMinMm, lensFocal));
    if (clamped !== lensFocal)
      notes.push(
        `Brennweite auf ${num(clamped)} mm gesetzt (Bereich ${num(lens.focalLengthMinMm)}–${num(lens.focalLengthMaxMm)} mm).`,
      );
    lensFocal = clamped;
  }
  const accessories = c.accessories ?? [];
  const adapter = adapterFactor(accessories);
  if (accessories.filter((p) => p.kind === "ADAPTER").length > 1) notes.push("Mehr als ein Adapter gewählt: Faktoren werden multipliziert.");
  const focal = Math.round(lensFocal * (tc?.factor ?? 1) * adapter * 1e6) / 1e6;

  let cropMode: CameraRig["cropMode"] = "FULL_SENSOR";
  let customCropFactor: number | undefined;
  if (body) {
    if (c.crop && body.cropModeFactor !== undefined) {
      if (body.cropModeFactor === 1.5) cropMode = "APS_C";
      else {
        cropMode = "CUSTOM";
        customCropFactor = body.cropModeFactor;
      }
    } else if (c.crop) notes.push(`${body.label}: kein Crop-Modus.`);
  } else {
    cropMode = prev.cropMode;
    customCropFactor = prev.customCropFactor;
  }

  let aspectRatio = c.aspectRatio;
  if (body && !body.aspectRatios.includes(aspectRatio)) {
    notes.push(`${body.label}: Bildformat ${aspectRatio} nicht angeboten, Sensorformat verwendet.`);
    aspectRatio = "NATIVE";
  }

  let focus = c.focusDistanceM;
  if (focus !== null) {
    const nearest = Math.max(lens?.minFocusDistanceM ?? 0, (1.06 * focal) / 1000);
    if (!(focus >= nearest)) {
      notes.push(`Fokusdistanz auf ${num(nearest, 2)} m gesetzt (Naheinstellgrenze).`);
      focus = nearest;
    }
  }

  const sensor = body ? `${body.label}` : `${num(c.sensorWidthMm)} × ${num(c.sensorHeightMm)} mm`;
  const optic = lens ? `${lens.label} bei ${num(lensFocal)} mm` : `${num(lensFocal)} mm`;
  const factor = (tc?.factor ?? 1) * adapter;
  const label = [sensor, optic, factor !== 1 ? `× ${num(factor, 2)} = ${num(focal)} mm` : null].filter(Boolean).join(" · ");
  const accessoryIds = [...accessories.map((p) => p.id), ...(c.missingAccessoryIds ?? [])];

  const rig: CameraRig = {
    schemaVersion: 1,
    id: prev.id,
    label: label.length > 200 ? `${label.slice(0, 199)}…` : label,
    sensorWidthMm: body ? body.sensorWidthMm : c.sensorWidthMm,
    sensorHeightMm: body ? body.sensorHeightMm : c.sensorHeightMm,
    focalLengthMm: focal,
    cropMode,
    ...(customCropFactor !== undefined ? { customCropFactor } : {}),
    orientation: c.orientation,
    rollDeg: prev.rollDeg,
    distortionProfileId: prev.distortionProfileId,
    ...(body ? { cameraBodyId: body.id } : {}),
    ...(lens ? { lensId: lens.id } : {}),
    ...(tc ? { teleconverterId: tc.id } : {}),
    ...(aspectRatio !== "NATIVE" ? { aspectRatio } : {}),
    ...(focus !== null ? { focusDistanceM: Math.round(focus * 1000) / 1000 } : {}),
    ...(focus !== null && lens?.focusBreathing ? { focusBreathing: lens.focusBreathing } : {}),
    ...(accessoryIds.length > 0 ? { accessoryIds } : {}),
    ...(c.shooting ? { shootingProfileId: c.shooting.id } : {}),
  };
  return { rig, notes };
}

/** Profile, auf die ein Rig verweist (für die Kopie im Projekt). */
export function usedProfiles(rig: CameraRig, find: Lookup): EquipmentProfile[] {
  return [rig.cameraBodyId, rig.lensId, rig.teleconverterId, ...(rig.accessoryIds ?? []), rig.shootingProfileId]
    .map((id) => find(id))
    .filter((p): p is EquipmentProfile => p !== undefined);
}

/** Lookup über mehrere Listen; frühere gewinnen. */
export function lookupIn(...lists: EquipmentProfile[][]): Lookup {
  const map = new Map<string, EquipmentProfile>();
  for (const list of [...lists].reverse()) for (const p of list) map.set(p.id.toLowerCase(), p);
  return (id) => (id ? map.get(id.toLowerCase()) : undefined);
}

export const KIND_LABEL: Record<EquipmentProfile["kind"], string> = {
  CAMERA_BODY: "Kamera",
  LENS: "Objektiv",
  TELECONVERTER: "Telekonverter",
  FILTER: "Filter",
  FILTER_HOLDER: "Filterhalter",
  SUPPORT: "Stativ und Kopf",
  STAR_TRACKER: "Startracker",
  ADAPTER: "Adapter",
  SHOOTING_PROFILE: "Aufnahmeprofil",
};

export const GENRE_LABEL: Record<ShootingProfile["genre"], string> = {
  LANDSCAPE: "Landschaft",
  MOON: "Mond",
  MILKY_WAY: "Milchstrasse",
  STAR_TRAILS: "Sternspuren",
  TIMELAPSE: "Zeitraffer",
  OTHER: "Andere",
};

export function sourceText(p: EquipmentProfile): string {
  const kind = { BUILTIN: "mitgeliefert", USER: "eigenes Profil", IMPORTED: "importiert" }[p.source.kind];
  return `${kind}, ${p.source.verified ? "geprüft" : "ungeprüft"}`;
}

/** Leeres Profil zum Anlegen. */
export function blankProfile(kind: EquipmentProfile["kind"]): EquipmentProfile {
  const common = {
    schemaVersion: 1 as const,
    id: crypto.randomUUID(),
    source: { kind: "USER" as const, note: "", verified: false },
  };
  switch (kind) {
    case "CAMERA_BODY":
      return {
        ...common,
        kind,
        label: "Neue Kamera",
        sensorWidthMm: 36,
        sensorHeightMm: 24,
        aspectRatios: ["NATIVE"],
      };
    case "LENS":
      return {
        ...common,
        kind,
        label: "Neues Objektiv",
        focalLengthMinMm: 50,
        focalLengthMaxMm: 50,
        teleconverterCompatible: false,
      };
    case "TELECONVERTER":
      return { ...common, kind, label: "Neuer Telekonverter", factor: 1.4 };
    case "FILTER":
      return { ...common, kind, label: "Neuer Filter", filterType: "ND", stops: 3 };
    case "FILTER_HOLDER":
      return { ...common, kind, label: "Neuer Filterhalter", sizeMm: 100, slots: 3 };
    case "SUPPORT":
      return { ...common, kind, label: "Neues Stativ", supportType: "TRIPOD_WITH_HEAD" };
    case "STAR_TRACKER":
      return { ...common, kind, label: "Neuer Startracker", maxLoadKg: 3 };
    case "ADAPTER":
      return { ...common, kind, label: "Neuer Adapter", factor: 1 };
    case "SHOOTING_PROFILE":
      return {
        ...common,
        kind,
        label: "Neues Aufnahmeprofil",
        genre: "OTHER",
        iso: 100,
        shutterS: 1 / 125,
        apertureF: 8,
        focus: "INFINITY",
        fileFormat: "RAW",
      };
  }
}

/** Kopie als eigenes, bearbeitbares Profil (neue ID). */
export function duplicateProfile(p: EquipmentProfile): EquipmentProfile {
  return {
    ...structuredClone(p),
    id: crypto.randomUUID(),
    label: `${p.label} (Kopie)`.slice(0, 200),
    source: { ...p.source, kind: "USER" },
  };
}

/** Prüft ein Profil mit dem Vertrag; liefert lesbare Fehler. */
export function checkProfile(p: unknown): { profile: EquipmentProfile | null; errors: string[] } {
  const r = EquipmentProfile.safeParse(p);
  if (r.success) return { profile: r.data, errors: [] };
  return { profile: null, errors: r.error.issues.map((i) => `${i.path.join(".") || "Profil"}: ${i.message}`) };
}

/** Verzeichnung als Text: je Zeile «Brennweite k1 k2 k3». */
export function distortionToText(p: LensProfile): string {
  return (p.distortion ?? []).map((d) => `${d.focalLengthMm} ${d.k1} ${d.k2} ${d.k3}`).join("\n");
}

export function distortionFromText(text: string): { value: LensProfile["distortion"]; error: string | null } {
  const lines = text
    .split(/\n/)
    .map((l) => l.trim())
    .filter((l) => l.length > 0);
  const out: NonNullable<LensProfile["distortion"]> = [];
  for (const [i, line] of lines.entries()) {
    const parts = line.split(/[\s;]+/).map((x) => Number(x.replace(",", ".")));
    if (parts.length !== 4 || parts.some((x) => !Number.isFinite(x)))
      return { value: undefined, error: `Zeile ${i + 1}: vier Zahlen erwartet (Brennweite k1 k2 k3)` };
    const [focalLengthMm, k1, k2, k3] = parts as [number, number, number, number];
    out.push({ focalLengthMm, k1, k2, k3 });
  }
  return { value: out.length > 0 ? out : undefined, error: null };
}
