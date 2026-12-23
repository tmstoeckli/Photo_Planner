/**
 * Zugriff auf den Rust-Kern über Tauri-Commands (ADR-0008).
 * Eingaben werden vorher mit den Zod-Verträgen geprüft; die Oberfläche rechnet nichts Fachliches selbst.
 */
import { parseObstacleMesh, type ObstacleSolids } from "./obstacle3d.ts";
import { invoke } from "@tauri-apps/api/core";
import { CameraRig, EquipmentProfile, PhotoCalcSettings, RefractionModel, SearchQuery, type PhotoExif } from "@photoplanner/contracts";
import type { PhotoCalcReport } from "./photoCalc.ts";
import type { BBox } from "./offline.ts";
import { parseTerrainMesh, type TerrainMesh } from "./terrain3d.ts";

export { RefractionModel };
/** Standardatmosphäre (k = 0,13; 1010 hPa; 10 °C) – wie P1. */
export const STANDARD_REFRACTION: RefractionModel = { kind: "STANDARD" };

/** Fehler aus dem Kern mit stabilem Code (docs/fehlercodes.md). */
export interface CoreFailure {
  code: string;
  message: string;
}

export interface Warning {
  code: string;
  message: string;
}

export interface Result<T> {
  value: T;
  method: { id: string; description: string; implementationVersion?: string };
  sources: { id: string; version: string }[];
  uncertainty: { status: string; magnitude?: number; unit?: string; note: string };
  warnings: Warning[];
  /** Rechenzeitpunkt (UTC), gesetzt von der Anwendungsschicht (FR-003). */
  calculatedAt?: string;
}

export interface FieldOfView {
  horizontalDeg: number;
  verticalDeg: number;
  diagonalDeg: number;
  frame: {
    widthMm: number;
    heightMm: number;
    focalLengthMm: number;
    /** Radiale Verzeichnung, wenn im Profil angegeben und eingeschaltet (VIS-002). */
    distortion?: { k1: number; k2: number; k3: number; normRadiusMm: number };
  };
}

export interface ProjectSummary {
  id: string;
  title: string;
  schemaVersion: number;
  updatedAt: string;
  /** Ordnerpfad, Kategorie, Favorit, Tags, Anzahl Einsätze (PRJ-001, seit P3 Etappe 6). */
  folder?: string;
  category?: string;
  favorite?: boolean;
  tags?: string[];
  sessions?: number;
}

/** Ein eingelesenes Foto (Kern `pp_photo::exif::PhotoFile`, PRJ-001). */
export interface PhotoFile {
  fileName: string;
  path: string;
  sizeBytes: number;
  exif: PhotoExif;
  captureUtc: string | null;
  captureTimeSource: "EXIF_OFFSET" | "GPS" | "TIME_ZONE" | "NONE";
  notes: string[];
}

export interface PhotoReadItem {
  path: string;
  photo: PhotoFile | null;
  error: string | null;
}

export interface ChecklistTemplateInfo {
  id: string;
  label: string;
  document: string;
}

export interface TileInfo {
  name: string;
  southDeg: number;
  westDeg: number;
  northDeg: number;
  eastDeg: number;
  sourceVersion: string;
  spacingNorthM: number;
  spacingEastM: number;
}

export interface DemStatus {
  tiles: TileInfo[];
  verticalReference: string;
  sourceId: string;
  loading: boolean;
  /** swissALTI3D-Kacheln im Index und davon im Speicher (ADR-0056). */
  swissTiles: number;
  swissResident: number;
}

export interface GroundPoint {
  latitudeDeg: number;
  longitudeDeg: number;
  heightAboveGroundM: number;
}

export interface ProfileSample {
  distanceM: number;
  latitudeDeg: number;
  longitudeDeg: number;
  terrainM: number;
  rayM: number;
  clearanceM: number;
}

export interface LineOfSight {
  visible: boolean;
  distanceM: number;
  azimuthDeg: number;
  elevationGeometricDeg: number;
  elevationApparentDeg: number;
  refractionCoefficient: number;
  sampleSpacingM: number;
  targetZoneM: number;
  minClearanceM: number;
  minClearanceDistanceM: number;
  firstObstruction: ProfileSample | null;
  visibleSegments: [number, number][];
  profile: ProfileSample[];
}

/** Sichtlinie mit einem anderen Refraktionskoeffizienten (TER-005). */
export interface RefractionVariant {
  id: "geometric" | "model" | "bandMin" | "bandMax";
  terrainK: number;
  visible: boolean;
  minClearanceM: number;
  firstObstructionDistanceM: number | null;
  elevationApparentDeg: number;
}

/** Sichtlinie im gewählten Modell plus Vergleich. */
export interface LineOfSightReport extends LineOfSight {
  refraction: RefractionModel;
  variants: RefractionVariant[];
  /** Prüfung gegen Gebäude und Bewuchs (TER-004), wenn angefordert. */
  obstacles?: SightObstacles;
}

// ---- Hindernis-Ebenen Gebäude und Bewuchs (TER-004, P3 Etappe 5) ----

/** Welche Hindernis-Ebenen verwendet werden. */
export interface ObstacleOptions {
  buildings: boolean;
  vegetation: boolean;
  /** Oberfläche (swissSURFACE3D), nur mit geladenen Paketen wirksam. */
  surface: boolean;
}

export const DEFAULT_OBSTACLE_OPTIONS: ObstacleOptions = { buildings: true, vegetation: true, surface: true };

export type Coverage = "NONE" | "PARTIAL" | "COMPLETE";
export type ObstacleKind = "BUILDING" | "VEGETATION";

export interface ObstaclePoint {
  azimuthDeg: number;
  /** −90, wenn in dieser Richtung kein Hindernis bekannt ist. */
  elevationDeg: number;
  distanceM: number;
  heightM: number;
  estimated: boolean;
}

export interface ObstacleLayer {
  kind: ObstacleKind;
  coverage: Coverage;
  coveredFraction: number;
  radiusM: number;
  points: ObstaclePoint[];
  objects: number;
  estimated: number;
  source: { id: string; version: string } | null;
  note: string;
}

export interface ObstacleHorizon {
  stepDeg: number;
  buildings: ObstacleLayer;
  vegetation: ObstacleLayer;
  /** Oberfläche (swisstopo); fehlt in älteren Ergebnissen. */
  surface?: ObstacleLayer;
  statement: string;
}

export interface ObstacleHit {
  distanceM: number;
  heightM: number;
  aboveLineM: number;
  estimated: boolean;
}

export interface LineCheck {
  kind: ObstacleKind;
  coverage: Coverage;
  checkedToM: number;
  blocked: ObstacleHit | null;
  minClearanceM: number | null;
}

export interface SightObstacles {
  buildings: LineCheck;
  vegetation: LineCheck;
  /** Oberfläche (swisstopo); fehlt in älteren Ergebnissen. */
  surface?: LineCheck;
  blocked: boolean;
  statement: string;
}

export type Blocker = "TERRAIN" | "BUILDING" | "VEGETATION" | "SURFACE";

export interface ObstacleSceneView {
  buildings: { azimuthDeg: number; elevationDeg: number; distanceM: number; image: ImagePoint }[];
  vegetation: { azimuthDeg: number; elevationDeg: number; distanceM: number; image: ImagePoint }[];
  stepDeg: number;
  buildingsCoverage: Coverage;
  vegetationCoverage: Coverage;
  buildingsNote: string;
  vegetationNote: string;
  /** Kante der Oberfläche (swisstopo) im Bild; fehlt in älteren Ergebnissen. */
  surface?: { azimuthDeg: number; elevationDeg: number; distanceM: number; image: ImagePoint }[];
  surfaceCoverage?: Coverage;
  surfaceNote?: string;
  statement: string;
  bodies: {
    body: "sun" | "moon";
    obstacleElevationDeg: number;
    obstacleDistanceM: number;
    visibility: Visibility;
    blockedBy: Blocker | null;
  }[];
  target: SightObstacles | null;
}

export interface HorizonMaskPoint {
  azimuthDeg: number;
  elevationDeg: number;
  distanceM: number;
  coverageM: number;
  /** [tiefster, höchster] Höhenwinkel im Refraktionsband; `null` beim geometrischen Modell. */
  elevationBandDeg: [number, number] | null;
}

export interface HorizonMask {
  points: HorizonMaskPoint[];
  stepDeg: number;
  maxDistanceM: number;
  complete: boolean;
  refraction: RefractionModel;
}

export interface Measurement {
  geodesicDistanceM: number;
  azimuthDeg: number;
  reverseAzimuthDeg: number;
  heightDifferenceM: number;
  slantDistanceM: number;
  elevationGeometricDeg: number;
  elevationApparentDeg: number;
  refractionCoefficient: number;
}

export interface CompareCell {
  observerIndex: number;
  targetIndex: number;
  measurement: Measurement | null;
  visible: boolean | null;
  firstObstructionDistanceM: number | null;
  minClearanceM: number | null;
  error: CoreFailure | null;
}

export interface Comparison {
  cells: CompareCell[];
  refractionCoefficient: number;
  sources: { id: string; version: string }[];
}

export interface ImagePoint {
  xMm: number;
  yMm: number;
  u: number;
  v: number;
  inFrame: boolean;
}

export type Visibility = "VISIBLE" | "PARTLY_HIDDEN" | "HIDDEN";

export interface BodyView {
  body: "sun" | "moon";
  azimuthDeg: number;
  elevationAirlessDeg: number;
  elevationApparentDeg: number;
  angularDiameterDeg: number;
  terrainElevationDeg: number;
  visibility: Visibility;
  /** Sichtbarkeit in den Grenzfällen des Refraktionsbands [Körper tief, Körper hoch]. */
  visibilityBand: [Visibility, Visibility] | null;
  image: ImagePoint | null;
  radiusMm: number;
}

export interface TrackImagePoint {
  utc: string;
  offsetMin: number;
  azimuthDeg: number;
  elevationDeg: number;
  image: ImagePoint;
}

export type Limb = "upper" | "center" | "lower";

export interface HorizonCrossing {
  utc: string;
  rising: boolean;
  limb: Limb;
  azimuthDeg: number;
  horizonElevationDeg: number;
}

/** Kontakt am Geländehorizont mit Zeitspanne aus dem Refraktionsband. */
export interface TerrainContact extends HorizonCrossing {
  earliestUtc: string | null;
  latestUtc: string | null;
  grazing: boolean;
}

export interface BodyEvents {
  body: "sun" | "moon";
  astronomical: HorizonCrossing[];
  transits: { utc: string; azimuthDeg: number; elevationAirlessDeg: number }[];
  terrainContacts: TerrainContact[];
}

export interface DayEvents {
  from: string;
  to: string;
  bodies: BodyEvents[];
  moonIllumination: Illumination;
  nextPhases: { phase: "newMoon" | "firstQuarter" | "fullMoon" | "lastQuarter"; utc: string }[];
  nextDistanceExtremes: { kind: "perigee" | "apogee"; utc: string; distanceKm: number }[];
  horizonComplete: boolean;
  /** Helligkeitsbänder der Sonne (AST-002), nach Beginn sortiert. */
  sunBands: BandInterval[];
  /** Durchgänge des Sonnenmittelpunkts durch frei gewählte Höhen. */
  sunElevationCrossings: { levelDeg: number; utc: string; rising: boolean; azimuthDeg: number }[];
  /** Bahnkurven für die Zeitleiste (alle 10 min). */
  timeline: { body: "sun" | "moon"; points: TrackPoint[] }[];
  refraction: RefractionModel;
}

export interface Illumination {
  phaseAngleDeg: number;
  illuminatedFraction: number;
  elongationDeg: number;
  waxing: boolean;
  distanceKm: number;
  angularDiameterDeg: number;
}

/** Beleuchtung des Mondes zu einem Zeitpunkt (leicht, ohne Tagesereignisse). */
export const moonNow = (camera: GroundPoint, utc: string) => invoke<Illumination>("moon_now", { request: { camera, utc } });

export type SunBand = "night" | "astronomicalTwilight" | "nauticalTwilight" | "civilTwilight" | "day" | "blueHour" | "goldenHour";

export interface BandInterval {
  band: SunBand;
  lowerDeg: number;
  upperDeg: number;
  start: string;
  end: string;
  startsBeforeWindow: boolean;
  endsAfterWindow: boolean;
  rising: boolean;
}

export interface TrackPoint {
  utc: string;
  azimuthDeg: number;
  elevationAirlessDeg: number;
  elevationObservedDeg: number;
  angularDiameterDeg: number;
}

export const skyEvents = (
  camera: GroundPoint,
  date: string,
  timeZone: string,
  utc: string,
  sunElevationsDeg: number[] = [],
  refraction: RefractionModel = STANDARD_REFRACTION,
) =>
  invoke<Result<DayEvents>>("sky_events", {
    request: { camera, date, timeZone, utc, maxDistanceM: null, sunElevationsDeg, refraction: RefractionModel.parse(refraction) },
  });

export interface Scene {
  fieldOfView: FieldOfView;
  pointing: { azimuthDeg: number; elevationDeg: number; rollDeg: number };
  horizon: { azimuthDeg: number; elevationDeg: number; distanceM: number; image: ImagePoint }[];
  horizonComplete: boolean;
  bodies: BodyView[];
  target: { azimuthDeg: number; elevationDeg: number; distanceM: number; image: ImagePoint | null } | null;
  tracks: { body: "sun" | "moon"; points: TrackImagePoint[] }[];
  refraction: RefractionModel;
  /** Sternhimmel (AST-005), nur wenn mit `sky` angefordert. */
  sky?: SkyView;
  /** Gebäude und Bewuchs (TER-004), nur wenn mit `obstacles` angefordert. */
  obstacles?: ObstacleSceneView;
  /** Erdschatten am Ort des Mondes während einer Mondfinsternis (VIS-004). */
  lunarShadow?: LunarShadowView;
  /** Waage (VIS-007): zwei Punkte des mathematischen Horizonts. */
  levelLine?: [ImagePoint, ImagePoint];
  /** Mathematischer Horizont als Kurve (nur mit Verzeichnung, VIS-002). */
  levelHorizon?: ImagePoint[];
  /** Planeten (AST-003), nur wenn mit `planets` angefordert. */
  planets?: PlanetSceneView;
  /** Satelliten, Kometen, Radianten (AST-007), nur wenn mit `skyObjects` angefordert. */
  skyObjects?: SkyObjectsView;
}

/** Erdschatten im Sucher (Mondfinsternis). */
export interface LunarShadowView {
  azimuthDeg: number;
  elevationDeg: number;
  image: ImagePoint | null;
  umbraRadiusMm: number;
  penumbraRadiusMm: number;
  umbralMagnitude: number;
  penumbralMagnitude: number;
}

// ---- Finsternisse (VIS-004, P3 Etappe 7) ----

export interface EclipseContact {
  utc: string;
  azimuthDeg: number;
  elevationAirlessDeg: number;
  elevationObservedDeg: number;
}

export type EclipseVisibility = "FULL" | "PARTLY_VISIBLE" | "NOT_VISIBLE";

export interface SolarEclipse {
  kind: "PARTIAL" | "ANNULAR" | "TOTAL";
  c1: EclipseContact;
  c2: EclipseContact | null;
  max: EclipseContact;
  c3: EclipseContact | null;
  c4: EclipseContact;
  magnitude: number;
  obscuration: number;
  centralDurationS: number | null;
  visibility: EclipseVisibility;
}

export interface LunarEclipse {
  kind: "PENUMBRAL" | "PARTIAL" | "TOTAL";
  p1: EclipseContact;
  u1: EclipseContact | null;
  u2: EclipseContact | null;
  max: EclipseContact;
  u3: EclipseContact | null;
  u4: EclipseContact | null;
  p4: EclipseContact;
  umbralMagnitude: number;
  penumbralMagnitude: number;
  visibility: EclipseVisibility;
}

export interface EclipseReport {
  solar: SolarEclipse[];
  lunar: LunarEclipse[];
  notes: string[];
}

// ---- Komposition und Export (VIS-007, P3 Etappe 8) ----

export const aimImagePoint = (
  cameraRig: CameraRig,
  pointing: { azimuthDeg: number; elevationDeg: number },
  from: { u: number; v: number },
  to: { u: number; v: number },
  targetRig: CameraRig | null,
) =>
  invoke<{ azimuthDeg: number; elevationDeg: number }>("aim_image_point", {
    request: { cameraRig, pointing, from, to, targetRig },
  });

export interface ExportMetadata {
  title: string;
  description: string;
  fields: [string, string][];
}

export const exportImage = (path: string, format: "PNG" | "JPEG", dataBase64: string, metadata: ExportMetadata | null) =>
  invoke<number>("export_image", { request: { path, format, dataBase64, metadata } });

export const eclipses = (camera: GroundPoint, fromUtc: string, years: number) =>
  invoke<EclipseReport>("eclipses", { request: { camera, fromUtc, years } });

// ---- Planeten (AST-003, P4 Etappe 1) ----

export type PlanetBody = "mercury" | "venus" | "mars" | "jupiter" | "saturn" | "uranus" | "neptune";
export type AnyBody = "sun" | "moon" | PlanetBody;

export const PLANETS: PlanetBody[] = ["mercury", "venus", "mars", "jupiter", "saturn", "uranus", "neptune"];

export const BODY_NAMES: Record<AnyBody, string> = {
  sun: "Sonne",
  moon: "Mond",
  mercury: "Merkur",
  venus: "Venus",
  mars: "Mars",
  jupiter: "Jupiter",
  saturn: "Saturn",
  uranus: "Uranus",
  neptune: "Neptun",
};

export interface PlanetPosition {
  body: PlanetBody;
  azimuthDeg: number;
  elevationAirlessDeg: number;
  raOfDateDeg: number;
  decOfDateDeg: number;
  distanceAu: number;
  heliocentricDistanceAu: number;
  lightTimeMin: number;
  angularDiameterArcsec: number;
  /** Scheinbare Helligkeit [mag]; null ausserhalb des Gültigkeitsbereichs der Formel (Phasenwinkel). */
  magnitude: number | null;
  phaseAngleDeg: number;
  illuminatedFraction: number;
  elongationDeg: number;
  eastOfSun: boolean;
  ringTiltDeg?: number;
}

export interface PlanetDay {
  body: PlanetBody;
  rise: string | null;
  transit: string | null;
  transitElevationDeg: number | null;
  set: string | null;
}

export interface PlanetTable {
  positions: Result<PlanetPosition[]>;
  days: PlanetDay[];
  notes: string[];
}

export const planetTable = (camera: GroundPoint, utc: string, date: string, timeZone: string) =>
  invoke<PlanetTable>("planet_table", { request: { camera, utc, date, timeZone } });

export type PlanetEventKind =
  | "OPPOSITION"
  | "SOLAR_CONJUNCTION"
  | "INFERIOR_CONJUNCTION"
  | "SUPERIOR_CONJUNCTION"
  | "GREATEST_ELONGATION_EAST"
  | "GREATEST_ELONGATION_WEST"
  | "PLANET_CONJUNCTION"
  | "MOON_CONJUNCTION"
  | "OCCULTATION"
  | "TRANSIT"
  | "SEPARATION";

export interface PlanetEventOptions {
  sun: boolean;
  planets: boolean;
  moon: boolean;
  transits: boolean;
}

export interface BodySight {
  body: AnyBody;
  azimuthDeg: number;
  /** Höhe mit Standardrefraktion [°]. */
  elevationDeg: number;
  magnitude?: number;
}

export interface DiskContact {
  label: string;
  utc: string;
  azimuthDeg: number;
  elevationDeg: number;
  sunElevationDeg: number;
  timeUncertaintyS?: number;
}

export interface PlanetEvent {
  kind: PlanetEventKind;
  bodies: AnyBody[];
  utc: string;
  /** Kennwert [°]: Konjunktion = Breitenunterschied (> 0: erster Körper nördlich); Elongation = Abstand zur Sonne; Opposition = Abstand zur Gegenrichtung der Sonne; Bedeckung, Transit, Winkelabstand = engster Abstand. */
  valueDeg: number;
  closest?: { utc: string; separationDeg: number };
  contacts?: DiskContact[];
  interval?: { start: string; end: string; startOpen: boolean; endOpen: boolean; timeUncertaintyS?: [number, number] };
  sights: BodySight[];
  sunElevationDeg: number;
  timeUncertaintyS?: number;
  angleUncertaintyArcsec: number;
}

export interface PlanetEventReport {
  events: PlanetEvent[];
  resolution: string[];
  notes: string[];
}

export interface SeparationSpec {
  a: AnyBody;
  b: AnyBody;
  angleDeg: number;
}

export const planetEvents = (
  camera: GroundPoint,
  fromUtc: string,
  years: number,
  options: PlanetEventOptions,
  separation: SeparationSpec | null = null,
) => invoke<PlanetEventReport>("planet_events_search", { request: { camera, fromUtc, years, options, separation } });

export const cancelPlanetEvents = () => invoke<void>("planet_events_cancel");

export interface PlanetView {
  body: PlanetBody;
  name: string;
  azimuthDeg: number;
  elevationAirlessDeg: number;
  elevationApparentDeg: number;
  magnitude: number | null;
  angularDiameterArcsec: number;
  illuminatedFraction: number;
  terrainElevationDeg: number;
  visibility: Visibility;
  image: ImagePoint | null;
  radiusMm: number;
}

export interface PlanetSceneView {
  planets: PlanetView[];
  track?: { body: PlanetBody; points: TrackImagePoint[] };
}

// ---- Sternhimmel (AST-005, P3 Etappe 2) ----

export interface SkyOptions {
  stars: boolean;
  /** Grenzhelligkeit [mag], −2 … 12. */
  limitingMagnitude: number;
  lines: boolean;
  borders: boolean;
  labels: boolean;
  /** Schematische Milchstrasse (AST-004). */
  milkyWay: boolean;
  /** Deep-Sky-Objekte aus OpenNGC (AST-006). */
  deepSky: boolean;
  /** Grenzhelligkeit der Deep-Sky-Objekte [mag], −2 … 16. */
  deepSkyMagnitude: number;
  /** Sternspuren: Belichtungsdauer ab dem Zeitpunkt [min], 0 … 720; 0 = keine (VIS-004). */
  trailMinutes: number;
}

export const DEFAULT_SKY_OPTIONS: SkyOptions = {
  stars: true,
  limitingMagnitude: 6,
  lines: true,
  borders: false,
  labels: true,
  milkyWay: true,
  deepSky: true,
  deepSkyMagnitude: 10,
  trailMinutes: 0,
};

export interface MilkyWayView {
  /** Band ±10° als Vierecke. */
  band: [ImagePoint, ImagePoint, ImagePoint, ImagePoint][];
  equator: ImagePoint[][];
  center: { azimuthDeg: number; elevationDeg: number; terrainElevationDeg: number; visible: boolean; image: ImagePoint | null };
}

export interface StarView {
  hip: number;
  mag: number;
  bv: number | null;
  name: string | null;
  azimuthDeg: number;
  elevationDeg: number;
  image: ImagePoint;
  /** Sternspur (erster Punkt = image), nur mit trailMinutes > 0. */
  trail?: ImagePoint[];
  /** Ende der Spur: [Azimut, beobachtete Höhe] in Grad. */
  trailEndDeg?: [number, number];
}

export type SkyHitKind = "STAR" | "CONSTELLATION" | "DEEP_SKY";

/** Deep-Sky-Objekt aus OpenNGC (AST-006). */
export interface DeepSkyObject {
  id: string;
  designation: string;
  /** Typ-Code von OpenNGC (`G`, `OCl`, `GCl`, `PN`, …). */
  kind: string;
  raDeg: number;
  decDeg: number;
  pmRaMas: number;
  pmDecMas: number;
  constellation: string;
  majorArcmin: number | null;
  minorArcmin: number | null;
  positionAngleDeg: number | null;
  vmag: number | null;
  bmag: number | null;
  surfaceBrightness: number | null;
  messier: number | null;
  commonNames: string[];
  nameDe: string | null;
  aliases: string[];
}

/** Deep-Sky-Objekt im Sucher. */
export interface DeepSkyView {
  id: string;
  designation: string;
  name: string | null;
  kind: string;
  messier: boolean;
  mag: number | null;
  majorArcmin: number | null;
  image: ImagePoint;
  /** Ellipse (48 Punkte); leer ohne Grösse. */
  outline: ImagePoint[];
  /** Echte Umrisse (OpenNGC, mehrere Helligkeitsstufen); leer, wenn es keine gibt. Die Zeichnung nimmt sie anstelle der Ellipse. */
  contours?: ImagePoint[][];
}

/** Bildausschnitt aus dem Kameraprofil (Sucher auf das Objekt ausgerichtet). */
export interface Framing {
  frameWidthDeg: number;
  frameHeightDeg: number;
  majorDeg: number;
  minorDeg: number;
  widthFraction: number;
  heightFraction: number;
  fits: boolean;
  orientationDeg: number;
  focalForHalfHeightMm: number;
}

export interface PathPoint {
  utc: string;
  azimuthDeg: number;
  elevationDeg: number;
  image: ImagePoint | null;
}

export interface SkyTargetView {
  id: string;
  label: string;
  kind: SkyHitKind;
  mag: number | null;
  azimuthDeg: number;
  elevationAirlessDeg: number;
  elevationDeg: number;
  raOfDateH: number;
  decOfDateDeg: number;
  terrainElevationDeg: number;
  visible: boolean;
  image: ImagePoint | null;
  fromCatalog: boolean;
  /** Nur bei Deep-Sky-Zielen. */
  deepSky?: { object: DeepSkyObject; kindDe: string; outline: ImagePoint[]; contours?: ImagePoint[][]; framing: Framing | null };
  /** Objektbahn ± 6 h (10-Minuten-Schritte). */
  path: PathPoint[];
}

export interface SkyView {
  options: SkyOptions;
  catalogLoaded: boolean;
  catalogStars: number;
  stars: StarView[];
  lines: ImagePoint[][];
  borders: ImagePoint[][];
  labels: { id: string; name: string; rank: number; image: ImagePoint }[];
  target: SkyTargetView | null;
  milkyWay?: MilkyWayView;
  /** Deep-Sky-Objekte im Bild (AST-006). */
  deepSky: DeepSkyView[];
  notes: string[];
}

export interface SkyHit {
  kind: SkyHitKind;
  /** `HIP 32349`, `IAU Sirius` oder `CON Ori`. */
  id: string;
  label: string;
  mag: number | null;
  constellation: string | null;
  inCatalog: boolean;
  /** Deep-Sky: Typ (deutsch) und Grösse [′]. */
  objectType?: string;
  majorArcmin?: number;
  minorArcmin?: number;
}

export interface StarImport {
  stars: number;
  withoutMagnitude: number;
  positionFromHms: number;
  sizeBytes: number;
}

// ---- Himmelsqualität und Milchstrasse (AST-008, AST-004, P3 Etappe 3) ----

export type Rating = "GOOD" | "FAIR" | "POOR" | "UNKNOWN";

export interface SkyCriterion {
  id: "DARKNESS" | "MOON" | "LIGHT_POLLUTION" | "GALACTIC_CENTER";
  label: string;
  rating: Rating;
  summary: string;
  estimate: boolean;
}

export interface TimeInterval {
  start: string;
  end: string;
}

export interface SkyQualityReport {
  utc: string;
  sunElevationDeg: number;
  sunBand: SunBand;
  moonElevationDeg: number;
  moonIlluminatedFraction: number;
  moonGalacticCenterSeparationDeg: number;
  galacticCenterAzimuthDeg: number;
  galacticCenterElevationDeg: number;
  lightPollution: {
    artificialMcdM2: number;
    ratioToNatural: number;
    zenithSqm: number;
    bortleEstimate: number;
    sourceLabel: string;
  } | null;
  criteria: SkyCriterion[];
  overall: Rating;
  night: {
    from: string;
    to: string;
    stepS: number;
    gcMinElevationDeg: number;
    dark: TimeInterval[];
    galacticCenter: TimeInterval[];
    galacticCenterMoonless: TimeInterval[];
    galacticCenterPeak: { utc: string; azimuthDeg: number; elevationDeg: number } | null;
  };
  notes: string[];
}

export const skyQuality = (
  camera: GroundPoint,
  utc: string,
  date: string,
  timeZone: string,
  refraction: RefractionModel = STANDARD_REFRACTION,
  gcMinElevationDeg: number | null = null,
) =>
  invoke<Result<SkyQualityReport>>("sky_quality", {
    request: { camera, utc, date, timeZone, refraction: RefractionModel.parse(refraction), gcMinElevationDeg },
  });

// ---- Milchstrassenbogen und Panorama-Raster am Himmel (UC-02, AST-004, CAL-004, P3 Etappe 10) ----

export interface ArchSkyPoint {
  lDeg: number;
  azimuthDeg: number;
  /** Beobachtete Höhe [°]. */
  elevationDeg: number;
}

export interface ArchFootPoint {
  azimuthDeg: number;
  elevationDeg: number;
  lDeg: number;
}

export interface ArchExtent {
  azimuthFromDeg: number;
  azimuthToDeg: number;
  elevationFromDeg: number;
  elevationToDeg: number;
}

export interface MilkyWayArch {
  utc: string;
  bandHalfWidthDeg: number;
  equator: ArchSkyPoint[];
  northEdge: ArchSkyPoint[];
  southEdge: ArchSkyPoint[];
  center: { azimuthDeg: number; elevationAirlessDeg: number; elevationDeg: number; terrainDeg: number | null; visible: boolean };
  geometry: {
    poleAzimuthDeg: number;
    poleElevationDeg: number;
    apexAzimuthDeg: number;
    apexElevationDeg: number;
    apexElevationObservedDeg: number;
    apexLDeg: number;
    tiltDeg: number;
    poleTiltDeg: number;
    leansTowardDeg: number;
    feetHorizon: [ArchFootPoint, ArchFootPoint];
    feetTerrain: [ArchFootPoint | null, ArchFootPoint | null];
  };
  proposal: ArchExtent;
}

export interface ArchStep {
  utc: string;
  apexAzimuthDeg: number;
  apexElevationDeg: number;
  tiltDeg: number;
  centerAzimuthDeg: number;
  centerElevationDeg: number;
  centerVisible: boolean;
}

export interface MilkyWayReport {
  arch: MilkyWayArch;
  timeline: ArchStep[];
}

/** Geländekante für den Kern: Höhen der Horizontmaske je Schritt ab 0°. */
export interface TerrainEdge {
  stepDeg: number;
  elevationDeg: number[];
}

export const milkyWay = (
  camera: GroundPoint,
  utc: string,
  date: string,
  timeZone: string,
  refraction: RefractionModel,
  terrain: TerrainEdge | null,
) =>
  invoke<Result<MilkyWayReport>>("milky_way", {
    request: { camera, utc, date, timeZone, refraction: RefractionModel.parse(refraction), terrain },
  });

export interface SkyTile {
  index: number;
  row: number;
  column: number;
  azimuthDeg: number;
  elevationDeg: number;
  /** Umriss (Azimut, Höhe) im Uhrzeigersinn ab oben links. */
  outline: [number, number][];
}

export interface SkyGridRow {
  row: number;
  elevationDeg: number;
  effectiveWidthDeg: number;
  columns: number;
  stepDeg: number;
  overlap: number;
}

export interface SkyGrid {
  extent: ArchExtent;
  frameDeg: [number, number];
  overlap: number;
  fullCircle: boolean;
  rows: SkyGridRow[];
  verticalStepDeg: number;
  verticalOverlap: number;
  tiles: SkyTile[];
  notes: string[];
}

export interface SkyGridReport {
  grid: SkyGrid;
  shootingS: number;
}

export const skyGrid = (cameraRig: CameraRig, overlap: number, extent: ArchExtent, shutterS: number, gapS: number) =>
  invoke<SkyGridReport>("sky_grid", { request: { cameraRig: CameraRig.parse(cameraRig), overlap, extent, shutterS, gapS } });

export interface LightImport {
  id: string;
  rows: number;
  cols: number;
  sizeBytes: number;
  minMcdM2: number;
  maxMcdM2: number;
}

export const lightPollutionImport = (path: string, bbox: BBox, regionName: string) =>
  invoke<LightImport>("lightpollution_import", { path, bbox, regionName });

// ---- Sichtbarkeitsfenster eines Himmelsobjekts (AST-006, UC-03, P3 Etappe 4) ----

export interface ObjectTrackPoint {
  utc: string;
  azimuthDeg: number;
  elevationDeg: number;
  dark: boolean;
  moonDisturbs: boolean;
}

export interface ObjectPeak {
  utc: string;
  azimuthDeg: number;
  elevationDeg: number;
}

export interface ObjectWindow {
  from: string;
  to: string;
  stepS: number;
  minElevationDeg: number;
  dark: TimeInterval[];
  visible: TimeInterval[];
  visibleMoonless: TimeInterval[];
  culmination: ObjectPeak;
  bestInNight: ObjectPeak | null;
  utc: string;
  azimuthDeg: number;
  elevationDeg: number;
  moonSeparationDeg: number;
  moonIlluminatedFraction: number;
  minMoonSeparationInWindowDeg: number | null;
  alwaysAbove: boolean;
  neverAbove: boolean;
  track: ObjectTrackPoint[];
  notes: string[];
}

export const skyObjectWindow = (
  camera: GroundPoint,
  targetId: string,
  utc: string,
  date: string,
  timeZone: string,
  refraction: RefractionModel = STANDARD_REFRACTION,
  minElevationDeg: number | null = null,
) =>
  invoke<Result<ObjectWindow>>("sky_object_window", {
    request: { camera, targetId, utc, date, timeZone, refraction: RefractionModel.parse(refraction), minElevationDeg },
  });

export const skySearch = (query: string) => invoke<SkyHit[]>("sky_search", { query });
export const skyImport = (path: string) => invoke<StarImport>("sky_import", { path });

export function isCoreFailure(e: unknown): e is CoreFailure {
  return typeof e === "object" && e !== null && "code" in e && "message" in e;
}

/** Meldung für Fehler, die der Kern nicht selbst beschreibt (Verbindung zum Kern, Programmfehler). */
export const UNEXPECTED_ERROR = "Das hat nicht geklappt. Bitte versuchen Sie es erneut; falls es bleibt, starten Sie die App neu.";

/**
 * Verständliche Meldung für die Oberfläche: Fehler des Kerns haben schon einen deutschen Text; alles andere
 * (Programmfehler, fehlende Verbindung zum Kern) wird durch eine allgemeine Meldung ersetzt, die technische Angabe
 * folgt nur als Zusatz.
 */
export function friendlyError(e: unknown): string {
  if (isCoreFailure(e)) return e.message;
  const detail = e instanceof Error ? e.message : typeof e === "string" ? e : "";
  return detail ? `${UNEXPECTED_ERROR} (Technisch: ${detail})` : UNEXPECTED_ERROR;
}

export function describeError(e: unknown): string {
  if (isCoreFailure(e)) return `${e.code}: ${e.message}`;
  return friendlyError(e);
}

export const engineInfo = () => invoke<{ version: string; databasePath: string }>("engine_info");

export async function fieldOfView(rig: unknown): Promise<Result<FieldOfView>> {
  return invoke<Result<FieldOfView>>("field_of_view", { cameraRig: CameraRig.parse(rig) });
}

// ---------- Kamera- und Objektivprofile (CAM-001) ----------

export interface EquipmentList {
  /** Mitgelieferte Profile (schreibgeschützt). */
  builtin: EquipmentProfile[];
  /** Eigene und importierte Profile der lokalen Bibliothek. */
  library: EquipmentProfile[];
}

export interface ImportReport {
  added: number;
  replaced: number;
  skippedBuiltin: string[];
}

export const listEquipment = () => invoke<EquipmentList>("list_equipment");
export const saveEquipment = (profile: EquipmentProfile) =>
  invoke<EquipmentProfile>("save_equipment", { profile: EquipmentProfile.parse(profile) });
export const deleteEquipment = (id: string) => invoke<boolean>("delete_equipment", { id });
export const importEquipment = (path: string) => invoke<ImportReport>("import_equipment", { path });
export const exportEquipment = (path: string, ids: string[]) => invoke<number>("export_equipment", { path, ids });

export const listProjects = () => invoke<ProjectSummary[]>("list_projects");
export const saveProject = (document: string) => invoke<ProjectSummary>("save_project", { document });
export const loadProject = (id: string) => invoke<string | null>("load_project", { id });
export const deleteProject = (id: string) => invoke<boolean>("delete_project", { id });

/** EXIF aus eigenen Fotos lesen (PRJ-001); `timeZone` gilt für Kamerazeiten ohne Zeitversatz. */
export const photoRead = (paths: string[], timeZone: string) => invoke<PhotoReadItem[]>("photo_read", { paths, timeZone });

// ---- Foto-Kalibrierung (VIS-005, P5 Etappe 1) ----

export interface LandmarkResidual {
  label: string;
  dxPx: number;
  dyPx: number;
  errorPx: number;
  errorDeg: number;
  predictedUPx: number;
  predictedVPx: number;
}

export interface CalibrationFit {
  azimuthDeg: number;
  elevationDeg: number;
  rollDeg: number;
  focalLengthMm: number;
  focalFitted: boolean;
  residuals: LandmarkResidual[];
  rmsPx: number;
  rmsDeg: number;
  maxPx: number;
  degreesOfFreedom: number;
  degPerPx: number;
  notes: string[];
}

export interface LandmarkGeometry {
  label: string;
  azimuthDeg: number;
  elevationDeg: number;
  rangeM: number;
}

export interface CalibrationReport {
  fit: CalibrationFit;
  frame: { widthMm: number; heightMm: number; focalLengthMm: number; distortion?: { normRadiusMm: number } };
  landmarks: LandmarkGeometry[];
  refractionK: number;
  cameraHeightM: number;
  methodNotes: string[];
}

export interface CalibrationLandmarkInput {
  label: string;
  uPx: number;
  vPx: number;
  latitudeDeg: number;
  longitudeDeg: number;
  /** Absolute Höhe [m]; `null` = Geländehöhe an der Stelle. */
  heightM: number | null;
}

export interface CalibrationRequest {
  camera: GroundPoint;
  cameraRig: unknown;
  widthPx: number;
  heightPx: number;
  focalLengthMm: number | null;
  fitFocalLength: boolean;
  refraction?: RefractionModel;
  landmarks: CalibrationLandmarkInput[];
}

export interface PluginCalculatorInput {
  key: string;
  label: string;
  unit: string;
  default: number;
  min: number;
  max: number;
}

/** Manifest eines Plugins (SEC-002, `plugin.json`). */
export interface PluginManifest {
  schemaVersion: number;
  id: string;
  name: string;
  version: string;
  apiVersion: number;
  kind: "catalog" | "weather" | "map" | "calculator";
  description: string;
  author: string;
  licence: string;
  permissions: { network: string[]; planning?: boolean };
  /** Nur bei Rechnern: die Eingaben der Maske. */
  calculator?: { inputs: PluginCalculatorInput[] };
  wasm: string;
  wasmSha256: string;
}
/** Installiertes Plugin mit Zustand; `problem` bei unlesbarem oder verändertem Plugin. */
export interface PluginInfo {
  id: string;
  manifest: PluginManifest | null;
  state: { enabled: boolean; grantedNetwork: string[]; grantedPlanning?: boolean };
  problem: string | null;
}
export interface PluginProvided<T> {
  pluginId: string;
  pluginName: string;
  pluginVersion: string;
  value: T;
  log: string[];
}
export interface PluginCatalogObject {
  id: string;
  name: string;
  kind: string;
  raDeg: number;
  decDeg: number;
  vmag?: number | null;
  sizeArcmin?: number | null;
  note?: string | null;
}
export interface PluginWeatherSeries {
  model: string;
  issuedUnix: number;
  validToUnix: number;
  points: { timeUnix: number; temperatureC?: number | null; cloudCoverPct?: number | null; precipitationMm?: number | null; windSpeedMs?: number | null }[];
}
/** Kartenausschnitt für Karten-Plugins [°]. */
export interface PluginMapBounds {
  westDeg: number;
  southDeg: number;
  eastDeg: number;
  northDeg: number;
}
export type PluginMapGeometry =
  | { type: "point"; latitudeDeg: number; longitudeDeg: number }
  | { type: "line"; points: [number, number][] }
  | { type: "area"; points: [number, number][] };
export interface PluginMapFeature {
  id: string;
  name: string;
  kind: string;
  geometry: PluginMapGeometry;
  note?: string | null;
}
/** Planungswerte für Rechner-Plugins; sie gehen nur mit Freigabe an das Plugin. */
export interface PluginPlanningContext {
  latitudeDeg: number;
  longitudeDeg: number;
  cameraHeightM: number;
  utc: string;
  /** Ort des Ziels `[Breite, Länge]` oder `null`. */
  target: [number, number] | null;
}
export interface PluginCalcOutput {
  key: string;
  label: string;
  value: number;
  unit: string;
  note?: string | null;
}
export interface PluginCalcResult {
  outputs: PluginCalcOutput[];
  planningUsed: boolean;
}
export const pluginList = () => invoke<PluginInfo[]>("plugin_list");
/** Installiert ein Plugin aus einem Ordner; es bleibt ausgeschaltet und ohne Freigaben. */
export const pluginInstall = (path: string) => invoke<PluginManifest>("plugin_install", { path });
export const pluginRemove = (id: string) => invoke<void>("plugin_remove", { id });
export const pluginSetEnabled = (id: string, enabled: boolean) => invoke<void>("plugin_set_enabled", { id, enabled });
/** Gibt Hosts frei (nur die angefragten); die leere Liste nimmt alle Freigaben zurück. */
export const pluginGrantNetwork = (id: string, hosts: string[]) => invoke<void>("plugin_grant_network", { id, hosts });
/** Gibt Planungswerte frei oder nimmt die Freigabe zurück (nur bei Plugins, die sie angefragt haben). */
export const pluginGrantPlanning = (id: string, granted: boolean) => invoke<void>("plugin_grant_planning", { id, granted });
export const pluginMapFeatures = (id: string, bounds: PluginMapBounds, limit = 200) =>
  invoke<PluginProvided<PluginMapFeature[]>>("plugin_map_features", { id, bounds, limit });
export const pluginCalculate = (id: string, inputs: Record<string, number>, context: PluginPlanningContext | null) =>
  invoke<PluginProvided<PluginCalcResult>>("plugin_calculate", { id, inputs, context });
export const pluginCatalogSearch = (id: string, query: string, limit = 50) =>
  invoke<PluginProvided<PluginCatalogObject[]>>("plugin_catalog_search", { id, query, limit });
export const pluginWeatherForecast = (id: string, latitudeDeg: number, longitudeDeg: number) =>
  invoke<PluginProvided<PluginWeatherSeries>>("plugin_weather_forecast", { id, latitudeDeg, longitudeDeg });

/** Geprüfte Absicht der KI (SRCH-005): nur Felder der Suche, nur gültige Werte; Fehlendes bleibt leer. */
export interface AiSearchIntent {
  mode: "DATES" | "LOCATIONS" | null;
  body: "moon" | "sun" | null;
  target: string | null;
  startDate: string | null;
  endDate: string | null;
  composition: "ON_TOP" | "CENTER" | "ABOVE" | null;
  minIlluminationPct: number | null;
  sunRange: "ANY" | "NIGHT" | "ASTRONOMICAL" | "NAUTICAL" | "BLUE" | "CIVIL" | "GOLDEN" | "DAY" | null;
  distanceMinKm: number | null;
  distanceMaxKm: number | null;
  clearInBand: boolean | null;
  fitInFrame: boolean | null;
  maxResults: number | null;
  unclear: string[];
}
/** Ergebnis der Interpretation: geprüfte Absicht samt dem, was verworfen oder ignoriert wurde. */
export interface AiInterpretation {
  intent: AiSearchIntent;
  rejected: string[];
  ignored: string[];
  model: string;
}
/** Modelle des lokalen Modellservers (nur eigener Rechner). */
export const aiListModels = (endpoint: string) => invoke<string[]>("ai_list_models", { endpoint });
/** Wunsch in Worten → Suchfilter. Gesendet werden nur Wunsch, heutiges Datum und Namen der Ziele. */
export const aiInterpretSearch = (endpoint: string, model: string, text: string, today: string, targetLabels: string[]) =>
  invoke<AiInterpretation>("ai_interpret_search", { endpoint, model, text, today, targetLabels });

/** Anfrage des Geländegitters der 3D-Szene (VIS-003). */
export interface TerrainMeshRequest {
  camera: GroundPoint;
  radiusM?: number;
  rings?: number;
  azimuthSteps?: number;
  refraction?: RefractionModel;
}
/** Geländegitter um den Standort für die 3D-Szene; Lagen aus derselben Richtungsrechnung wie der Sucher. */
export const terrainMesh = async (request: TerrainMeshRequest): Promise<TerrainMesh> =>
  parseTerrainMesh(
    await invoke<ArrayBuffer>("terrain_mesh_3d", {
      request: { ...request, refraction: RefractionModel.parse(request.refraction ?? STANDARD_REFRACTION) },
    }),
  );

/** Gebäude und Bewuchs um den Standort als Körper für die 3D-Szene. */
export const obstacleMesh = async (camera: GroundPoint, refraction: RefractionModel, options: ObstacleOptions): Promise<ObstacleSolids> =>
  parseObstacleMesh(
    await invoke<ArrayBuffer>("obstacle_mesh_3d", {
      request: { camera, refraction: RefractionModel.parse(refraction), options },
    }),
  );

/** Bodenpunkte (Ost, oben, Nord) entlang einer Linie im Rahmen der 3D-Szene. */
export const terrainPath = async (
  camera: GroundPoint,
  refraction: RefractionModel,
  points: { latitudeDeg: number; longitudeDeg: number }[],
): Promise<Float32Array> =>
  new Float32Array(
    await invoke<ArrayBuffer>("terrain_path_3d", { request: { camera, refraction: RefractionModel.parse(refraction), points } }),
  );

/** Bytes eines Fotos (JPEG, PNG, WebP) zur Anzeige. */
export const photoImage = (path: string) => invoke<ArrayBuffer>("photo_image", { path });
/** Blickrichtung (und auf Wunsch Brennweite) eines Fotos aus mindestens drei Landmarken (VIS-005). */
export const photoCalibrate = (request: CalibrationRequest) =>
  invoke<CalibrationReport>("photo_calibrate", {
    request: {
      ...request,
      cameraRig: CameraRig.parse(request.cameraRig),
      refraction: RefractionModel.parse(request.refraction ?? STANDARD_REFRACTION),
    },
  });
export const listChecklistTemplates = () => invoke<ChecklistTemplateInfo[]>("list_checklist_templates");
export const saveChecklistTemplate = (document: string) => invoke<ChecklistTemplateInfo>("save_checklist_template", { document });
export const deleteChecklistTemplate = (id: string) => invoke<boolean>("delete_checklist_template", { id });
/** Korrekturprofile für Fotos (CAM-003, P3 Etappe 9); `document` = Vertrag `CorrectionProfile`. */
export const listCorrectionProfiles = () => invoke<ChecklistTemplateInfo[]>("list_correction_profiles");
export const saveCorrectionProfile = (document: string) => invoke<ChecklistTemplateInfo>("save_correction_profile", { document });
export const deleteCorrectionProfile = (id: string) => invoke<boolean>("delete_correction_profile", { id });

export const localToUtc = (local: string, timeZone: string, policy?: "reject" | "earlier" | "later") =>
  invoke<{ utc: string }>("local_to_utc_cmd", { local, timeZone, policy: policy ?? null });

export const demStatus = () => invoke<DemStatus>("dem_status");
export const demImport = (path: string) => invoke<DemStatus>("dem_import", { path });
export const terrainHeight = (latitudeDeg: number, longitudeDeg: number) =>
  invoke<number | null>("terrain_height", { latitudeDeg, longitudeDeg });

export const lineOfSight = (
  camera: GroundPoint,
  target: GroundPoint,
  refraction: RefractionModel = STANDARD_REFRACTION,
  obstacles: ObstacleOptions | null = null,
) => invoke<Result<LineOfSightReport>>("line_of_sight", { camera, target, refraction: RefractionModel.parse(refraction), obstacles });

/** 360°-Silhouetten von Gebäuden und Bewuchs am Standort (TER-004). */
export const obstacleHorizon = (camera: GroundPoint, refraction: RefractionModel, options: ObstacleOptions) =>
  invoke<Result<ObstacleHorizon>>("obstacle_horizon", {
    request: { camera, refraction: RefractionModel.parse(refraction), options },
  });

export const compare = (observers: GroundPoint[], targets: GroundPoint[], refraction: RefractionModel = STANDARD_REFRACTION) =>
  invoke<Comparison>("compare", { observers, targets, refraction: RefractionModel.parse(refraction) });

/** 360°-Horizontmaske (TER-003) im gewählten Refraktionsmodell. */
export const horizonMask = (camera: GroundPoint, refraction: RefractionModel = STANDARD_REFRACTION, stepDeg = 0.25) =>
  invoke<Result<HorizonMask>>("horizon_mask", {
    request: { camera, stepDeg, maxDistanceM: null, refraction: RefractionModel.parse(refraction) },
  });

export interface SceneRequest {
  camera: GroundPoint;
  target: GroundPoint | null;
  cameraRig: unknown;
  pointing: [number, number] | null;
  utc: string;
  maxDistanceM?: number;
  refraction?: RefractionModel;
  /** Sternhimmel: Einstellungen und gesuchtes Objekt. */
  sky?: { options: SkyOptions; targetId: string | null };
  /** Hindernis-Ebenen (TER-004). */
  obstacles?: ObstacleOptions | null;
  /** Planeten (AST-003): ohne Feld keine; `track` = Planet mit Bahn ± 3 h. */
  planets?: { track: PlanetBody | null } | null;
  /** Satelliten, Kometen, Radianten (AST-007): ohne Feld keine. */
  skyObjects?: SceneSkyObjects | null;
}

export async function scene(request: SceneRequest): Promise<Result<Scene>> {
  return invoke<Result<Scene>>("scene", {
    request: {
      ...request,
      cameraRig: CameraRig.parse(request.cameraRig),
      maxDistanceM: request.maxDistanceM ?? null,
      refraction: RefractionModel.parse(request.refraction ?? STANDARD_REFRACTION),
      sky: request.sky ?? null,
      obstacles: request.obstacles ?? null,
      planets: request.planets ?? null,
      skyObjects: request.skyObjects ?? null,
    },
  });
}

// ---- Rückwärtssuche (SRCH-001/002/003, P2 Etappe 3) ----

export type SearchMode = "DATES" | "LOCATIONS";
export type Visibility3 = "VISIBLE" | "PARTLY_HIDDEN" | "HIDDEN";

export interface SearchCriterion {
  id: "composition" | "sight" | "astronomy" | "accessibility" | "weather";
  label: string;
  weight: number;
  effectiveWeight: number;
  available: boolean;
  explanation: string;
}

export interface SearchCandidate {
  rank: number;
  score: number;
  utc: string;
  windowUtc: [string, string];
  observer: { latitudeDeg: number; longitudeDeg: number };
  groundM: number;
  distanceM: number;
  targetAzimuthDeg: number;
  targetElevationDeg: number;
  bodyAzimuthDeg: number;
  bodyElevationDeg: number;
  bodyDiameterDeg: number;
  offsetDiameters: [number, number];
  errorDiameters: number;
  illumination: number | null;
  sunElevationDeg: number;
  sight: { visible: boolean; clearInBand: boolean; minClearanceM: number };
  bodyVisibility: Visibility3;
  terrainEdgeDeg: number;
  fitsInFrame: boolean | null;
  /** Gehzeit vom Ausgangspunkt [min]; nur mit Erreichbarkeit. */
  walkingMinutes?: number;
  scores: { id: SearchCriterion["id"]; score: number; contribution: number; detail: string }[];
}

export interface SearchReport {
  mode: SearchMode;
  body: "moon" | "sun";
  refraction: RefractionModel;
  targetHeightM: number;
  candidates: SearchCandidate[];
  rejections: { code: string; label: string; count: number; detail: string }[];
  explanation: string[];
  criteria: SearchCriterion[];
  stats: { ephemerisSamples: number; rawCandidates: number; afterPrefilter: number; evaluated: number; durationMs: number };
}

// ---------- Suchaufträge im Hintergrund und Erinnerungen (SRCH-004, P4 Etappe 3) ----------

export type JobState = "QUEUED" | "RUNNING" | "PAUSED" | "INTERRUPTED" | "COMPLETED" | "CANCELLED" | "FAILED";

export interface SearchJobSummary {
  id: string;
  projectId: string | null;
  label: string;
  state: JobState;
  /** Anzahl Monatsabschnitte. */
  chunksTotal: number;
  /** Gespeicherte Monatsabschnitte. */
  chunksDone: number;
  error: string | null;
  createdAt: string;
  updatedAt: string;
  hasResult: boolean;
}

export interface SearchJobView extends SearchJobSummary {
  request: unknown;
  result: Result<SearchReport> | null;
}

/** Fortschritt des laufenden Auftrags (Anteil am ganzen Auftrag). */
export interface JobStatus {
  jobId: string | null;
  fraction: number;
  chunkIndex: number;
  phase: string;
}

export interface Reminder {
  id: string;
  jobId: string | null;
  projectId: string | null;
  title: string;
  description: string | null;
  location: string | null;
  latitudeDeg: number | null;
  longitudeDeg: number | null;
  eventUtc: string;
  remindUtc: string;
  dismissedAt: string | null;
  createdAt: string;
}

export const createSearchJob = (id: string, label: string, projectId: string | null, query: SearchQuery) =>
  invoke<SearchJobSummary>("search_job_create", { id, label, projectId, request: SearchQuery.parse(query) });
export const listSearchJobs = () => invoke<SearchJobSummary[]>("search_jobs_list");
export const loadSearchJob = (id: string) => invoke<SearchJobView>("search_job_load", { id });
export const searchJobStatus = () => invoke<JobStatus>("search_job_status");
export const pauseSearchJob = (id: string) => invoke<void>("search_job_pause", { id });
export const cancelSearchJob = (id: string) => invoke<void>("search_job_cancel", { id });
export const resumeSearchJob = (id: string) => invoke<SearchJobSummary>("search_job_resume", { id });
export const deleteSearchJob = (id: string) => invoke<boolean>("search_job_delete", { id });
export const saveReminder = (reminder: Omit<Reminder, "createdAt" | "dismissedAt">) => invoke<Reminder>("reminder_save", { reminder });
export const listReminders = () => invoke<Reminder[]>("reminders_list");
export const dueReminders = () => invoke<Reminder[]>("reminders_due");
export const dismissReminder = (id: string) => invoke<boolean>("reminder_dismiss", { id });
export const deleteReminder = (id: string) => invoke<boolean>("reminder_delete", { id });

/** Standort und Zeit der aktiven Variante für die Fotorechner (alles optional). */
export interface PhotoCalcContext {
  latitudeDeg?: number;
  pointing?: { azimuthDeg: number; elevationDeg: number };
  utc?: string;
}

/** Fotorechner (CAL-001…005): alle Kombinationen in einem Aufruf; die erste ist die aktive. */
export const photoCalc = (settings: PhotoCalcSettings, context: PhotoCalcContext, setups: { rig: CameraRig; profiles: EquipmentProfile[] }[]) =>
  invoke<Result<PhotoCalcReport>>("photo_calc", {
    request: {
      settings: PhotoCalcSettings.parse(settings),
      context,
      setups: setups.map((s) => ({ rig: CameraRig.parse(s.rig), profiles: s.profiles })),
    },
  });

// ---- Import und Export (PRJ-002, P4 Etappe 2) ----

export interface ExportInfo {
  format: string;
  exportVersion: number;
  application: string;
  applicationVersion: string;
  exportedAt: string;
  projectSchemaVersion: number;
  projectId: string;
  projectTitle: string;
  sha256: string;
}

export interface ExportResult {
  bytes: number;
  info?: ExportInfo;
}

export interface ProjectFile {
  /** Projektdokument (kanonische Form); Vertragsprüfung mit `migrateProject`. */
  projectJson: string;
  /** Angaben der Hülle; `null` bei einem blossen Projektdokument. */
  info: ExportInfo | null;
  notes: string[];
  /** Fotodateien des Projekts, die auf diesem Rechner fehlen. */
  missingPhotos: string[];
}

export type VerticalReferenceId = "ELLIPSOID_WGS84" | "ELLIPSOID_BESSEL_1841" | "LHN95" | "LN02" | "EGM2008" | "UNKNOWN";

export interface GeoPoint {
  kind: "OBSERVER" | "TARGET";
  label: string;
  latitudeDeg: number;
  longitudeDeg: number;
  height: { meters: number; reference: VerticalReferenceId } | null;
  description: string | null;
}

export interface SightLine {
  label: string;
  /** [Breite, Länge] WGS84. */
  from: [number, number];
  to: [number, number];
  description: string | null;
}

export interface ViewFan {
  label: string;
  latitudeDeg: number;
  longitudeDeg: number;
  azimuthDeg: number;
  horizontalFovDeg: number;
  radiusM: number;
}

export interface GeoExport {
  title: string;
  description: string | null;
  exportedUtc: string;
  points: GeoPoint[];
  lines: SightLine[];
  fans: ViewFan[];
  shapes?: ExportShape[];
}

export interface ExportShape {
  label: string;
  closed: boolean;
  /** [Breite, Länge] WGS84. */
  points: [number, number][];
  description: string | null;
}

export interface ImportedPoint {
  label: string;
  latitudeDeg: number;
  longitudeDeg: number;
  elevationM: number | null;
  description: string | null;
  kind: "OBSERVER" | "TARGET" | null;
}

export interface ImportedShape {
  label: string;
  closed: boolean;
  /** [Breite, Länge] WGS84 [°]. */
  points: [number, number][];
  /** Punkte in der Datei vor dem Ausdünnen. */
  originalPoints: number;
}

export interface ImportedPoints {
  format: string;
  points: ImportedPoint[];
  shapes: ImportedShape[];
  notes: string[];
}

export type CsvColumn =
  | { title: string; kind: "TEXT" }
  | { title: string; kind: "NUMBER"; unit?: string; decimals: number }
  | { title: string; kind: "TIME" }
  | { title: string; kind: "POSITION" };

/** Werte je Zeile: Text, Zahl, UTC-Zeit, [Breite, Länge] oder null. */
export type CsvValue = string | number | [number, number] | null;

export interface CsvTable {
  columns: CsvColumn[];
  rows: CsvValue[][];
}

export type CsvSeparator = "COMMA" | "SEMICOLON";

export interface CsvOptions {
  separator: CsvSeparator;
  timeZone: string;
}

export interface CalendarEvent {
  uid: string;
  summary: string;
  description: string | null;
  location: string | null;
  geo: [number, number] | null;
  startUtc: string;
  endUtc: string | null;
  categories: string[];
  /** Alarme: Minuten vor Beginn (VALARM). */
  alarmsMinutesBefore?: number[];
}

export interface Calendar {
  name: string;
  stampUtc: string;
  events: CalendarEvent[];
}

export type ReportBlock =
  | { type: "HEADING"; text: string }
  | { type: "PARAGRAPH"; text: string }
  | { type: "NOTE"; text: string }
  | { type: "KEY_VALUES"; rows: [string, string][] }
  | { type: "TABLE"; columns: { title: string; align?: "LEFT" | "RIGHT" }[]; rows: string[][] }
  | { type: "IMAGE"; jpegBase64: string; caption: string | null; maxHeightMm: number | null };

export interface Report {
  title: string;
  subtitle: string | null;
  footer: string;
  createdUtc: string;
  blocks: ReportBlock[];
}

export const exportProjectFile = (path: string, projectJson: string) => invoke<ExportResult>("export_project_file", { path, projectJson });
export const readProjectFile = (path: string) => invoke<ProjectFile>("read_project_file", { path });
/** Projektdatei für das Telefon (VIS-006): Standorte mit Umriss von Gebäuden und Bäumen, Ziele. */
export interface MobileExportPoint {
  name: string;
  latitudeDeg: number;
  longitudeDeg: number;
  heightAboveGroundM: number;
}
export type MobileCoverage = "COMPLETE" | "PARTIAL" | "NONE";
export interface MobileExportResult {
  bytes: number;
  observers: { name: string; buildings: MobileCoverage; vegetation: MobileCoverage }[];
  targets: number;
}
export const exportMobileProject = (request: {
  path: string;
  title: string;
  observers: MobileExportPoint[];
  targets: MobileExportPoint[];
  refraction: RefractionModel;
}) => invoke<MobileExportResult>("export_mobile_project", { request });
export const exportGeoFile = (path: string, format: "GPX" | "KML", data: GeoExport) => invoke<ExportResult>("export_geo_file", { path, format, data });
export const importGeoFile = (path: string) => invoke<ImportedPoints>("import_geo_file", { path });
export const exportCsvFile = (path: string, table: CsvTable, options: CsvOptions) => invoke<ExportResult>("export_csv_file", { path, table, options });
export const exportIcsFile = (path: string, calendar: Calendar) => invoke<ExportResult>("export_ics_file", { path, calendar });
export const exportPdfFile = (path: string, report: Report) => invoke<ExportResult>("export_pdf_file", { path, report });

// ---------- Datenlebenszyklus und Online-Dienste (OFF-003, EXT-001, P4 Etappe 4) ----------

export type DataState = "CURRENT" | "EXPIRING" | "EXPIRED" | "STALE" | "UNLIMITED";

export interface DataSet {
  id: string;
  label: string;
  category: "PACKAGE" | "DEM_IMPORT" | "BUILTIN";
  registerId: string;
  version: string;
  dataDate: string | null;
  ageDays: number | null;
  validUntil: string | null;
  state: DataState;
  reason: string;
  fallback: string;
  update: "BASEMAP" | "LEAP_SECONDS" | "SATELLITES" | "COMETS" | "WEATHER" | null;
  sizeBytes: number | null;
}

export interface LifecycleRules {
  basemapStaleDays: number;
  expiringDays: number;
}

export interface DataInventory {
  nowUtc: string;
  rules: LifecycleRules;
  datasets: DataSet[];
}

export interface DataLogEntry {
  utc: string;
  action: "INSTALL" | "REPLACE" | "DELETE" | "IMPORT" | "BLOCKED" | "CHECKED";
  id: string;
  label: string;
  detail: string;
}

export interface ProviderSettings {
  enabled: boolean;
  dailyQuota: number | null;
  warnAtFraction: number;
}

export interface ProviderView {
  id: string;
  label: string;
  purpose: string;
  hosts: string[];
  cost: string;
  location: string;
  fallback: string;
  counted: boolean;
  needsKey: boolean;
  settings: ProviderSettings;
  usedToday: number;
  day: string;
  state: "OK" | "WARN" | "EXHAUSTED" | "DISABLED";
  keyStored: boolean;
  keyReference: string;
  keyError: string | null;
}

export interface LeapUpdate {
  installed: boolean;
  version: string;
  validUntil: string;
  message: string;
}

export const dataInventory = () => invoke<DataInventory>("data_inventory");
export const dataSetRules = (rules: LifecycleRules) => invoke<DataInventory>("data_set_rules", { rules });
export const dataLog = (limit?: number) => invoke<DataLogEntry[]>("data_log", { limit: limit ?? null });
export const providersStatus = () => invoke<ProviderView[]>("providers_status");
export const providerSet = (id: string, settings: ProviderSettings) => invoke<ProviderView[]>("provider_set", { id, settings });
export const credentialSet = (providerId: string, secret: string) => invoke<ProviderView[]>("credential_set", { providerId, secret });
export const credentialDelete = (providerId: string) => invoke<ProviderView[]>("credential_delete", { providerId });
export const leapSecondsUpdate = () => invoke<LeapUpdate>("leap_seconds_update");
export const leapSecondsImport = (path: string) => invoke<LeapUpdate>("leap_seconds_import", { path });

// ---- Satelliten, Kometen, Meteorströme, Mondkonstellationen (AST-007, P4 Etappe 5) ----

export interface SceneSkyObjects {
  /** NORAD-Nummer des Satelliten, dessen Bahn ± 10 min gezeigt wird. */
  satellite: number | null;
  standardMagnitude: number | null;
  /** Kometen (Bezeichnung wie im MPC-Bestand), höchstens 10. */
  comets: string[];
  radiants: boolean;
}

export interface SatelliteImagePoint {
  utc: string;
  offsetS: number;
  azimuthDeg: number;
  elevationDeg: number;
  sunlit: boolean;
  magnitude?: number;
  image: ImagePoint;
}

export interface SkyMarker {
  label: string;
  azimuthDeg: number;
  elevationDeg: number;
  detail: string;
  tailPositionAngleDeg?: number;
  image: ImagePoint | null;
}

export interface SkyObjectsView {
  satellite?: {
    name: string;
    noradId: number;
    elementAgeDays: number;
    points: SatelliteImagePoint[];
    /** Richtung zur eingestellten Zeit, auch unter dem Horizont oder hinter der Kamera. */
    now?: { azimuthDeg: number; elevationDeg: number };
  };
  comets: SkyMarker[];
  radiants: SkyMarker[];
}

export type AgeState = "CURRENT" | "STALE" | "EXPIRED";

export interface SatelliteInfo {
  noradId: number;
  name: string;
  epoch: string;
  ageDays: number;
  state: AgeState;
}

export interface OrbitCatalog {
  satellites: SatelliteInfo[];
  satellitePackage: string | null;
  cometCount: number;
  cometPackage: string | null;
  cometDataDate: string | null;
  staleAfterDays: number;
  expiredAfterDays: number;
}

export interface OrbitUpdate {
  count: number;
  skipped: string[];
  dataDate: string;
  expiresAt: string;
  message: string;
}

export interface PassPoint {
  utc: string;
  azimuthDeg: number;
  elevationAirlessDeg: number;
  elevationDeg: number;
  rangeKm: number;
  sunlit: boolean;
  phaseAngleDeg: number;
  sunElevationDeg: number;
  magnitude?: number;
}

export interface BodyTransit {
  body: "sun" | "moon";
  utc: string;
  separationDeg: number;
  bodyRadiusDeg: number;
  ingress?: string;
  egress?: string;
  durationS?: number;
  rangeKm: number;
  bodyAzimuthDeg: number;
  bodyElevationDeg: number;
  centerlineOffsetKm: number;
  centerlineAzimuthDeg: number;
}

export interface SatellitePass {
  noradId: number;
  name: string;
  rise: PassPoint;
  culmination: PassPoint;
  set: PassPoint;
  startOpen: boolean;
  endOpen: boolean;
  visible: { start: PassPoint; end: PassPoint; brightestMagnitude?: number }[];
  transits: BodyTransit[];
  elementAgeDays: number;
}

export interface PassReport {
  passes: SatellitePass[];
  resolution: string[];
  notes: string[];
}

export interface PassQuery {
  camera: GroundPoint;
  date: string;
  timeZone: string;
  days: number;
  noradIds: number[];
  minElevationDeg: number;
  transits: boolean;
  standardMagnitudes: Record<string, number>;
}

export interface CometPosition {
  designation: string;
  azimuthDeg: number;
  elevationAirlessDeg: number;
  elevationDeg: number;
  raOfDateDeg: number;
  decOfDateDeg: number;
  raIcrsDeg: number;
  decIcrsDeg: number;
  distanceAu: number;
  sunDistanceAu: number;
  elongationDeg: number;
  tailPositionAngleDeg: number;
  magnitude?: number;
  daysFromEpoch?: number;
}

export interface CometReport {
  comets: CometPosition[];
  total: number;
  notes: string[];
}

export interface ShowerMoment {
  utc: string;
  radiantAzimuthDeg: number;
  radiantElevationDeg: number;
  sunElevationDeg: number;
  moonElevationDeg: number;
  moonIlluminatedFraction: number;
  hourlyRate?: number;
}

export interface ShowerReport {
  code: string;
  iauNumber: number;
  name: string;
  cycle: { code: string; begin: string; peak: string; end: string };
  zhrText: string;
  velocityKmS: number;
  populationIndex: number;
  radiantRaDeg: number;
  radiantDecDeg: number;
  best?: ShowerMoment;
  atPeak: ShowerMoment;
}

export interface ShowerTable {
  reports: ShowerReport[];
  source: string;
  notes: string[];
}

export type MoonSpecialKind =
  | "SUPERMOON"
  | "MINIMOON"
  | "SUPER_NEW_MOON"
  | "MINI_NEW_MOON"
  | "BLUE_MOON_MONTHLY"
  | "BLUE_MOON_SEASONAL"
  | "YOUNG_CRESCENT"
  | "OLD_CRESCENT"
  | "STAR_APPROACH"
  | "STAR_OCCULTATION";

export interface MoonSpecial {
  kind: MoonSpecialKind;
  utc: string;
  distanceKm: number;
  star?: string;
  separationDeg?: number;
  disappearance?: string;
  reappearance?: string;
  ageH?: number;
  moonElevationDeg: number;
  moonAzimuthDeg: number;
  sunElevationDeg: number;
  illuminatedFraction: number;
  elongationDeg: number;
  reference?: string;
}

export interface MoonSpecialOptions {
  distance: boolean;
  blueMoon: boolean;
  crescent: boolean;
  stars: boolean;
}

export interface MoonSpecialReport {
  events: MoonSpecial[];
  notes: string[];
}

export const orbitCatalog = () => invoke<OrbitCatalog>("orbit_catalog");
export const satellitesUpdate = () => invoke<OrbitUpdate>("satellites_update");
export const cometsUpdate = () => invoke<OrbitUpdate>("comets_update");
export const satellitesImport = (path: string) => invoke<OrbitUpdate>("satellites_import", { path });
export const cometsImport = (path: string) => invoke<OrbitUpdate>("comets_import", { path });
export const satellitePasses = (request: PassQuery) => invoke<PassReport>("satellite_passes_search", { request });
export const cometTable = (camera: GroundPoint, utc: string, maxMagnitude: number, selected: string[]) =>
  invoke<CometReport>("comet_table", { request: { camera, utc, maxMagnitude, selected } });
export const meteorShowers = (camera: GroundPoint, year: number, timeZone: string) =>
  invoke<ShowerTable>("meteor_showers", { request: { camera, year, timeZone } });
export const moonSpecialsSearch = (camera: GroundPoint, from: string, to: string, timeZone: string, options: MoonSpecialOptions) =>
  invoke<MoonSpecialReport>("moon_specials_search", { request: { camera, from, to, timeZone, options } });

// ---- Wetter (MET-001, MET-004, P4 Etappe 6) ----

export type WeatherState = "CURRENT" | "STALE" | "EXPIRED" | "EXPIRING" | "UNLIMITED";

export interface WeatherForecastInfo {
  id: string;
  label: string;
  latitudeDeg: number;
  longitudeDeg: number;
  dataDate: string;
  expiresAt: string | null;
  state: WeatherState;
  reason: string;
  ageH: number | null;
}

export interface WeatherModelInfo {
  id: string;
  metaId: string;
  label: string;
  provider: string;
  licence: string;
  pressureLevels: boolean;
  licenceStatus: string;
}

export interface WeatherCatalog {
  forecasts: WeatherForecastInfo[];
  models: WeatherModelInfo[];
  staleAfterH: number;
  expiresAfterH: number;
  shortRangeH: number;
  maxDistanceKm: number;
  attribution: string;
}

export interface WeatherUpdate {
  id: string;
  latitudeDeg: number;
  longitudeDeg: number;
  models: number;
  dataDate: string;
  expiresAt: string;
  horizonEnd: string;
  message: string;
}

export type WeatherAgreement = "AGREE" | "DIFFER" | "SINGLE" | "NONE";
export type WeatherRegimeKind = "BEFORE" | "PAST" | "SHORT" | "MEDIUM" | "BEYOND";

export interface WeatherModelStatus {
  id: string;
  label: string;
  provider: string;
  licence: string;
  licenceStatus: string;
  pressureLevels: boolean;
  runInit: string | null;
  resolutionH: number | null;
  horizonEnd: string | null;
  covers: boolean;
}

export interface WeatherParameterRow {
  key: string;
  api: string;
  label: string;
  unit: string;
  decimals: number;
  agreeSpread: number;
  values: (number | null)[];
  min: number | null;
  max: number | null;
  spread: number | null;
  agreement: WeatherAgreement;
}

export interface WeatherProfilePoint {
  label: string;
  heightM: number;
  temperatureC: number;
  humidityPct: number | null;
}

export interface WeatherModelFog {
  modelId: string;
  label: string;
  status: "NO_DATA" | "NO_FOG" | "FOG";
  lowerM: number | null;
  upperM: number | null;
  profile: WeatherProfilePoint[];
  note: string;
}

export interface WeatherDaySeries {
  key: string;
  label: string;
  unit: string;
  decimals: number;
  hours: { utc: string; values: (number | null)[] }[];
}

export interface WeatherReport {
  available: boolean;
  message: string | null;
  forecast: WeatherForecastInfo | null;
  distanceKm: number | null;
  modelElevationM: number | null;
  regime: { kind: WeatherRegimeKind; text: string } | null;
  models: WeatherModelStatus[];
  parameters: WeatherParameterRow[];
  fog: WeatherModelFog[];
  day: WeatherDaySeries | null;
  notes: string[];
}

export interface WeatherQuery {
  latitudeDeg: number;
  longitudeDeg: number;
  utc: string;
  date: string;
  timeZone: string;
  parameter: string;
}

export const weatherCatalog = () => invoke<WeatherCatalog>("weather_catalog");
export const weatherUpdate = (latitudeDeg: number, longitudeDeg: number) =>
  invoke<WeatherUpdate>("weather_update", { latitudeDeg, longitudeDeg });
export const weatherImport = (path: string) => invoke<WeatherUpdate>("weather_import", { path });
export const weatherReport = (request: WeatherQuery) => invoke<WeatherReport>("weather_report", { request });

export type ChanceLevel = "LOW" | "MEDIUM" | "HIGH";
export type ChanceKind = "FOG_SEA" | "ALPENGLOW" | "CLOUD_BREAKS" | "BACKLIGHT" | "DRAMATIC_CLOUDS";
export type ChanceReliability = "AGREE" | "DIFFER" | "SINGLE" | "NONE";
export type IndicatorRating = "POOR" | "MODERATE" | "GOOD";

export interface WeatherModelChance {
  modelId: string;
  label: string;
  level: ChanceLevel | null;
  reason: string;
}

export interface WeatherChance {
  kind: ChanceKind;
  label: string;
  level: ChanceLevel | null;
  reliability: ChanceReliability;
  models: WeatherModelChance[];
  summary: string;
}

export interface WeatherEventChances {
  event: "SUNRISE" | "SUNSET" | "APP_TIME";
  label: string;
  t: number;
  sunElevationDeg: number;
  sunAzimuthDeg: number;
  regime: { kind: WeatherRegimeKind; text: string };
  chances: WeatherChance[];
}

export interface WeatherRange {
  values: (number | null)[];
  min: number | null;
  max: number | null;
}

export interface WeatherAstroHour {
  t: number;
  sunElevationDeg: number;
  dark: boolean;
  moonElevationDeg: number;
  moonIllumination: number;
  cloud: WeatherRange;
  wind: WeatherRange;
  jetWind: WeatherRange;
  transparencyModels: (IndicatorRating | null)[];
  transparency: IndicatorRating | null;
  windRating: IndicatorRating | null;
  airUnrestHint: IndicatorRating | null;
  cloudReliability: ChanceReliability;
  seeing: null;
}

export interface WeatherOutlook {
  available: boolean;
  message: string | null;
  observerHeightM: number | null;
  events?: WeatherEventChances[];
  night?: WeatherAstroHour[];
  bestHour?: number | null;
  seeing: string;
  notes: string[];
}

export interface WeatherOutlookQuery {
  latitudeDeg: number;
  longitudeDeg: number;
  date: string;
  timeZone: string;
  utc: string;
  heightAboveGroundM: number;
  viewAzimuthDeg: number | null;
}

export const weatherOutlook = (request: WeatherOutlookQuery) => invoke<WeatherOutlook>("weather_outlook", { request });

// ---------- Sicherung und Sync (PRJ-003, P4 Etappe 8) ----------

export interface SafetySettings {
  versionsKeep: number;
  backupDays: number;
  trashDays: number;
}
export interface BackupFile {
  name: string;
  date: string;
  sizeBytes: number;
}
export interface TrashItem {
  id: string;
  title: string;
  updatedAt: string;
  deletedAt: string;
  reason: string;
}
export type ConflictKind = "BOTH_CHANGED" | "DELETED_REMOTE_CHANGED_LOCAL" | "DELETED_LOCAL_CHANGED_REMOTE";
export type ConflictChoice = "LOCAL" | "REMOTE" | "BOTH";
export interface ConflictInfo {
  projectId: string;
  kind: ConflictKind;
  localTitle: string | null;
  localUpdatedAt: string | null;
  remoteTitle: string | null;
  remoteUpdatedAt: string | null;
  detectedAt: string;
}
export interface SafetyStatus {
  settings: SafetySettings;
  backupDir: string;
  backups: BackupFile[];
  trash: TrashItem[];
  syncFolder: string | null;
  /** Verschlüsselung des Sync-Ordners (null ohne Ordner oder wenn er nicht erreichbar ist). */
  syncEncryption: FolderEncryption | null;
  /** Die Passphrase liegt im Anmeldeinformationstresor dieses Geräts. */
  syncPassphraseStored: boolean;
  /** Abgleich im Hintergrund eingeschaltet. */
  syncAuto: boolean;
  /** Letzter Lauf im Hintergrund. */
  auto: AutoSyncStatus;
  conflicts: ConflictInfo[];
}
export interface FolderEncryption {
  encrypted: boolean;
  unlocked: boolean;
  /** Ein Schlüsselwechsel ist begonnen, aber nicht abgeschlossen; der Abgleich ruht, bis er wiederholt wurde. */
  changing: boolean;
}
export interface AutoSyncOutcome {
  at: string;
  report: SyncReport | null;
  /** `E_SYNC_LOCKED`: die Passphrase fehlt oder passt nicht. */
  errorCode: string | null;
  error: string | null;
  /** Der Lauf hat lokale Projekte oder Einträge verändert. */
  localChanged: boolean;
}
export interface AutoSyncStatus {
  counter: number;
  last: AutoSyncOutcome | null;
}
export interface SyncItem {
  id: string;
  title: string;
}
export interface SyncReport {
  pushed: SyncItem[];
  pulled: SyncItem[];
  trashed: SyncItem[];
  removed: SyncItem[];
  tombstoned: SyncItem[];
  unchanged: number;
  conflicts: ConflictInfo[];
  problems: string[];
  foreignFiles: number;
}
export interface RestoreReport {
  projects: number;
  replaced: number;
  movedToTrash: number;
  libraryAdded: number;
}
export interface VersionInfo {
  projectId: string;
  versionNo: number;
  savedAt: string;
  title: string;
  updatedAt: string;
  reason: string;
}

export const safetyStatus = () => invoke<SafetyStatus>("safety_status");
export const safetySetSettings = (settings: SafetySettings) => invoke<SafetySettings>("safety_set_settings", { settings });
export const backupNow = () => invoke<string>("backup_now");
export const backupRestore = (name: string) => invoke<RestoreReport>("backup_restore", { name });
export const projectVersions = (id: string) => invoke<VersionInfo[]>("project_versions", { id });
export const projectRestoreVersion = (id: string, versionNo: number) =>
  invoke<ProjectSummary>("project_restore_version", { id, versionNo });
export const trashRestore = (id: string) => invoke<ProjectSummary>("trash_restore", { id });
export const trashDelete = (id: string) => invoke<boolean>("trash_delete", { id });
export const syncSetFolder = (path: string | null) => invoke<string | null>("sync_set_folder", { path });
export const syncRun = () => invoke<SyncReport>("sync_run");
/** Verschlüsselt den Sync-Ordner (ADR-0057); liefert die Zahl der umgestellten Dateien. */
export const syncEncryptionEnable = (passphrase: string) => invoke<number>("sync_encryption_enable", { passphrase });
export const syncEncryptionUnlock = (passphrase: string) => invoke<void>("sync_encryption_unlock", { passphrase });
export const syncEncryptionDisable = () => invoke<number>("sync_encryption_disable");
export const syncEncryptionChange = (old: string, next: string) =>
  invoke<number>("sync_encryption_change", { old, new: next });

/** Art eines Eintrags der Sammlung. */
export type LibraryKind = "equipment" | "checklist" | "correction" | "place" | "shape";
/** Frühere Fassung eines Eintrags der Sammlung (ADR-0058). */
export interface LibraryVersion {
  kind: LibraryKind;
  kindLabel: string;
  entryId: string;
  versionNo: number;
  savedAt: string;
  title: string;
  reason: string;
  /** Felder, die sich gegenüber dem aktuellen Eintrag unterscheiden. */
  changed: string[];
  /** Der Eintrag existiert noch (sonst liegt er im Papierkorb der Sammlung). */
  exists: boolean;
}
/** Gelöschter Eintrag der Sammlung. */
export interface LibraryTrashItem {
  kind: LibraryKind;
  kindLabel: string;
  entryId: string;
  title: string;
  deletedAt: string;
  reason: string;
}
export const libraryVersions = () => invoke<LibraryVersion[]>("library_versions");
export const libraryVersionRestore = (kind: LibraryKind, id: string, versionNo: number) =>
  invoke<void>("library_version_restore", { kind, id, versionNo });
export const libraryTrash = () => invoke<LibraryTrashItem[]>("library_trash");
export const libraryTrashRestore = (kind: LibraryKind, id: string) => invoke<void>("library_trash_restore", { kind, id });
export const syncPassphraseForget = () => invoke<void>("sync_passphrase_forget");
export const syncSetAuto = (on: boolean) => invoke<boolean>("sync_set_auto", { on });
/** Meldet, dass ein Projekt gespeichert wurde (der Abgleich im Hintergrund folgt nach kurzer Ruhe). */
export const syncNudge = () => invoke<void>("sync_nudge");
export const syncResolve = (id: string, choice: ConflictChoice) =>
  invoke<{ copyId: string | null }>("sync_resolve", { id, choice });
