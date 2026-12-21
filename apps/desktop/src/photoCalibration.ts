/**
 * Foto-Kalibrierung (VIS-005, P5 Etappe 1, ADR-0037): Hilfen der Oberfläche. Gerechnet wird im Kern; hier nur
 * Umrechnung der Mausposition in Bildpixel, Prüfung der Eingaben, Kamerasatz für die Überlagerung und der
 * Berichtstext.
 */
import type { CameraRig, PhotoOverlay } from "@photoplanner/contracts";
import type { CalibrationLandmarkInput, CalibrationReport } from "./api.ts";

/** Mindestzahl Landmarken. */
export const MIN_LANDMARKS = 3;

/** Höchste Zahl Landmarken (wie im Kern und im Projektvertrag). */
export const MAX_LANDMARKS = 40;

/** Eingaben des Panels als speicherbares Foto-Overlay; Längen werden auf die Grenzen des Vertrags gekürzt. */
export function toOverlay(
  photo: { fileName: string; path: string; widthPx: number; heightPx: number },
  focal: string,
  fitFocalLength: boolean,
  landmarks: LandmarkDraft[],
): PhotoOverlay {
  const f = parseNumber(focal);
  return {
    fileName: photo.fileName.slice(0, 260) || "Foto",
    path: photo.path,
    widthPx: photo.widthPx,
    heightPx: photo.heightPx,
    focalLengthMm: f !== null && f > 0 && f <= 5000 ? f : null,
    fitFocalLength,
    landmarks: landmarks.slice(0, MAX_LANDMARKS).map((l) => ({
      id: l.id,
      label: l.label.slice(0, 200),
      uPx: l.uPx,
      vPx: l.vPx,
      latitude: l.latitude.slice(0, 40),
      longitude: l.longitude.slice(0, 40),
      height: l.height.slice(0, 40),
    })),
  };
}

/** Landmarke im Bearbeitungszustand (Texte der Eingabefelder). */
export interface LandmarkDraft {
  id: string;
  label: string;
  uPx: number;
  vPx: number;
  latitude: string;
  longitude: string;
  /** Absolute Höhe in m; leer = Geländehöhe. */
  height: string;
}

/** Zahl aus einem Eingabefeld (Punkt oder Komma); `null`, wenn leer oder ungültig. */
export function parseNumber(text: string): number | null {
  const t = text.trim().replace(",", ".");
  if (t === "") return null;
  const v = Number(t);
  return Number.isFinite(v) ? v : null;
}

/** Bildpixel für eine Mausposition im Anzeigebereich des Fotos (der Bereich zeigt das ganze Foto). */
export function clientToPixel(
  rect: { left: number; top: number; width: number; height: number },
  clientX: number,
  clientY: number,
  widthPx: number,
  heightPx: number,
): { uPx: number; vPx: number } | null {
  if (rect.width <= 0 || rect.height <= 0) return null;
  const u = ((clientX - rect.left) / rect.width) * widthPx;
  const v = ((clientY - rect.top) / rect.height) * heightPx;
  if (u < 0 || v < 0 || u > widthPx || v > heightPx) return null;
  return { uPx: Math.round(u * 10) / 10, vPx: Math.round(v * 10) / 10 };
}

/** Eingabe für den Kern oder `null`, wenn Breite oder Länge fehlt oder ausserhalb liegt. */
export function toInput(l: LandmarkDraft): CalibrationLandmarkInput | null {
  const lat = parseNumber(l.latitude);
  const lon = parseNumber(l.longitude);
  if (lat === null || lon === null || Math.abs(lat) > 90 || Math.abs(lon) > 180) return null;
  const h = parseNumber(l.height);
  return { label: l.label.trim() || "Landmarke", uPx: l.uPx, vPx: l.vPx, latitudeDeg: lat, longitudeDeg: lon, heightM: h };
}

/** Meldung, was zur Kalibrierung noch fehlt, oder `null`, wenn sie möglich ist. */
export function missingForCalibration(landmarks: LandmarkDraft[]): string | null {
  const ready = landmarks.filter((l) => toInput(l) !== null);
  if (landmarks.length < MIN_LANDMARKS) return `Mindestens ${MIN_LANDMARKS} Landmarken im Foto setzen (jetzt ${landmarks.length}).`;
  const open = landmarks.length - ready.length;
  if (open > 0) return open === 1 ? "Bei einer Landmarke fehlt die Position (Breite/Länge)." : `Bei ${open} Landmarken fehlt die Position (Breite/Länge).`;
  return null;
}

/**
 * Kamerasatz für die Überlagerung: das Aufnahmefenster des Fotos, die Brennweite und der Roll aus der Kalibrierung.
 * Die Verzeichnung bleibt nur, wenn ihr Normierungsradius zum Fenster passt (sonst weicht die Randlage ab).
 */
export function overlayRig(rig: CameraRig, report: CalibrationReport): { rig: CameraRig; distortionKept: boolean } {
  const f = report.frame;
  const { distortion, aspectRatio: _a, focusDistanceM: _d, focusBreathing: _b, customCropFactor: _c, ...rest } = rig;
  void _a;
  void _b;
  void _c;
  void _d;
  const keep = !!distortion?.enabled && !!f.distortion && Math.abs(f.distortion.normRadiusMm - Math.hypot(f.widthMm, f.heightMm) / 2) < 1e-6;
  const out = {
    ...rest,
    sensorWidthMm: f.widthMm,
    sensorHeightMm: f.heightMm,
    focalLengthMm: report.fit.focalLengthMm,
    cropMode: "FULL_SENSOR" as const,
    orientation: f.widthMm >= f.heightMm ? ("LANDSCAPE" as const) : ("PORTRAIT" as const),
    rollDeg: Math.max(-180, Math.min(180, report.fit.rollDeg)),
    ...(keep && distortion ? { distortion } : {}),
  } as CameraRig;
  return { rig: out, distortionKept: keep };
}

/** Was aus der Kalibrierung in die Planung übernommen wird. */
export interface Alignment {
  azimuthDeg: number;
  elevationDeg: number;
  rollDeg: number;
  focalLengthMm: number;
  orientation: "LANDSCAPE" | "PORTRAIT";
  /** Aufnahmezeit; `null` lässt die Zeit der Planung stehen. */
  utc: string | null;
}

export function alignmentOf(report: CalibrationReport, utc: string | null): Alignment {
  const r = (v: number, d: number) => Math.round(v * 10 ** d) / 10 ** d;
  return {
    azimuthDeg: report.fit.azimuthDeg,
    elevationDeg: report.fit.elevationDeg,
    rollDeg: r(Math.max(-180, Math.min(180, report.fit.rollDeg)), 3),
    focalLengthMm: r(report.fit.focalLengthMm, 2),
    orientation: report.frame.widthMm >= report.frame.heightMm ? "LANDSCAPE" : "PORTRAIT",
    utc,
  };
}

/** Kamerasatz der Planung mit Brennweite, Roll und Hoch-/Querformat des Fotos; alles andere bleibt. */
export const alignedRig = (rig: CameraRig, a: Alignment): CameraRig => ({ ...rig, focalLengthMm: a.focalLengthMm, rollDeg: a.rollDeg, orientation: a.orientation });

/** Zahl mit `d` Nachkommastellen; ein Wert, der auf null rundet, erscheint ohne Minus. */
export const fixed = (v: number, d: number) =>
  (Math.abs(v) < 0.5 * 10 ** -d ? 0 : v).toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const n1 = (v: number) => fixed(v, 1);
const n2 = (v: number) => fixed(v, 2);
const n3 = (v: number) => fixed(v, 3);

/** Bewertung des Fehlers in Worten (ohne Garantie): nach dem Fehler in Pixeln und der Überbestimmung. */
export function qualityText(report: CalibrationReport, longSidePx: number): string {
  const { rmsPx, degreesOfFreedom } = report.fit;
  const share = rmsPx / longSidePx;
  const base = share < 0.002 ? "gut" : share < 0.01 ? "brauchbar" : "schwach";
  return degreesOfFreedom <= 2 ? `${base} (wenig überbestimmt)` : base;
}

/** Berichtstext zur Dokumentation der Abweichungen (zum Kopieren oder Speichern). */
export function reportText(
  report: CalibrationReport,
  info: { photoName: string; widthPx: number; heightPx: number; cameraLabel: string; capture: string | null },
): string {
  const f = report.fit;
  const lines = [
    `Foto-Kalibrierung: ${info.photoName} (${info.widthPx} × ${info.heightPx} px)`,
    `Standort: ${info.cameraLabel}, Kamerahöhe ${n1(report.cameraHeightM)} m`,
    ...(info.capture ? [`Aufnahmezeit: ${info.capture}`] : []),
    `Blickrichtung: Azimut ${n3(f.azimuthDeg)}°, Elevation ${n3(f.elevationDeg)}°, Roll ${n3(f.rollDeg)}°`,
    `Brennweite: ${n1(f.focalLengthMm)} mm${f.focalFitted ? " (mitbestimmt)" : " (angegeben)"}`,
    `Abweichung: Mittel ${n2(f.rmsPx)} px = ${n3(f.rmsDeg)}°, grösste ${n2(f.maxPx)} px; Überbestimmung ${f.degreesOfFreedom}; 1 px = ${n3(f.degPerPx * 60)}′`,
    "",
    "Landmarke | Bild x/y [px] | Abweichung dx/dy [px] | Abweichung [px] | [°] | Entfernung [km]",
    ...f.residuals.map((r, i) => {
      const g = report.landmarks[i];
      return `${r.label} | ${n1(r.predictedUPx - r.dxPx)} / ${n1(r.predictedVPx - r.dyPx)} | ${n1(r.dxPx)} / ${n1(r.dyPx)} | ${n2(r.errorPx)} | ${n3(r.errorDeg)} | ${g ? n2(g.rangeM / 1000) : "–"}`;
    }),
    "",
    ...f.notes,
    ...report.methodNotes,
  ];
  return lines.join("\n");
}
