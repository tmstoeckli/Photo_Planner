/**
 * PhotoPlanner Pro – P1: Karte mit schaltbaren Ebenen, mehrere Standorte und Ziele mit Vergleich,
 * Sonne/Mond, Höhenmodell, Sichtlinie, Bildwinkel, Sucher und lokale Projektspeicherung
 * (inkl. Ansichtszustand, FR-001). P2 Etappe 1: wählbares Refraktionsmodell mit Unsicherheitsband
 * (TER-005), 360°-Horizont (TER-003), eigene Sonnenhöhen im Projekt.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import type { CameraRig, EquipmentProfile } from "@photoplanner/contracts";
import {
  demImport,
  demStatus,
  deleteProject,
  describeError,
  fieldOfView,
  listEquipment,
  type EquipmentList,
  type FieldOfView,
  engineInfo,
  lineOfSight,
  obstacleHorizon,
  type ObstacleHorizon,
  type ObstacleOptions,
  listProjects,
  loadProject,
  localToUtc,
  saveProject,
  syncNudge,
  scene as computeScene,
  terrainHeight,
  compare,
  skyEvents,
  moonNow,
  horizonMask,
  photoCalc,
  createSearchJob,
  listSearchJobs,
  loadSearchJob,
  searchJobStatus,
  pauseSearchJob,
  cancelSearchJob,
  listReminders,
  dueReminders,
  dismissReminder,
  saveReminder,
  dataInventory,
  type JobStatus,
  type Reminder,
  type SearchJobSummary,
  type SearchCandidate,
  type SearchReport,
  type Comparison,
  type HorizonMask,
  type LineOfSightReport,
  type RefractionModel,
  type Visibility,
  type DayEvents,
  type Illumination,
  type DemStatus,
  type GroundPoint,
  type ProjectSummary,
  type Result,
  type Scene,
  BODY_NAMES,
  DEFAULT_SKY_OPTIONS,
  PLANETS,
  type SkyHit,
  type SkyOptions,
  skyObjectWindow,
  skyQuality,
  milkyWay,
  skyGrid,
  type ArchExtent,
  type MilkyWayReport,
  type SkyGridReport,
  type ObjectWindow,
  type SkyQualityReport,
} from "./api.ts";
import { MilkyWayPanel, type MilkyWayCamera } from "./MilkyWayPanel.tsx";
import { terrainEdge } from "./milkyWay.ts";
import { SkyControls } from "./SkyControls.tsx";
import { ObstaclePanel } from "./ObstaclePanel.tsx";
import { EclipsePanel } from "./EclipsePanel.tsx";
import { PlanetEventPanel, PlanetTablePanel } from "./PlanetPanel.tsx";
import { ExchangePanel } from "./ExchangePanel.tsx";
import { candidateReminder, type ReportInput } from "./exchange.ts";
import { DueReminders, JobsPanel, RemindersPanel, jobPercent, jobStatusText } from "./JobsPanel.tsx";
import { parsePlanetOptions, type PlanetOptions } from "./planets.ts";
import { parseSkyObjectOptions, sceneSkyObjects, type SkyObjectOptions } from "./skyobjects.ts";
import { CometPanel, MeteorPanel, MoonSpecialPanel, SatellitePanel, useOrbitCatalog } from "./SkyObjectsPanel.tsx";
import { WeatherPanel } from "./WeatherPanel.tsx";
import { PhotoCalibrationPanel } from "./PhotoCalibrationPanel.tsx";
import { PluginsPanel } from "./PluginsPanel.tsx";
import { Terrain3DPanel } from "./Terrain3DPanel.tsx";
import { ProjectBrowser } from "./ProjectBrowser.tsx";
import { ScenarioPanel } from "./ScenarioPanel.tsx";
import { SessionsPanel } from "./SessionsPanel.tsx";
import { parseFolder, parseTags, PLAN_SOURCE_TEXT, planFromPhoto } from "./sessions.ts";
import { BLOCKER_TEXT, parseObstacleOptions } from "./obstacles.ts";
import { SkyQualityPanel } from "./SkyQualityPanel.tsx";
import { followPosition, nightDate, offsetFor, trailFromAstro, type FollowId } from "./sky.ts";
import { MapArea, type MapAreaActions, type MapAreaState } from "./MapArea.tsx";
import { bearingDeg } from "./mapGeometry.ts";
import type { MapPoint, PluginMapOverlay, SightLine } from "./MapView.tsx";
import { SearchPanel } from "./SearchPanel.tsx";
import { OfflinePanel } from "./OfflinePanel.tsx";
import { SafetyPanel } from "./SafetyPanel.tsx";
import { DataPanel, attentionText, type BasemapUpdate } from "./DataPanel.tsx";
import { PlaceSearch } from "./PlaceSearch.tsx";
import { ShapesPanel } from "./ShapesPanel.tsx";
import { addPoint, mapShapes, movePointOfShape, shapesOfProject, type Shape } from "./shapes.ts";
import { alignedRig, type Alignment } from "./photoCalibration.ts";
import { asSavedPlace, listSavedPlaces, samePlace, savePlace } from "./places.ts";
import { foldAttrs, FoldToggle, ThemeSelect, useFold, useLayout, WORKSPACES } from "./layout.tsx";
import { grantConsent, loadOnlineLayers, setOnlineLayer } from "./onlineLayers.ts";
import { BASEMAP_MODE_KEY, coverageAreas, loadBasemapMode, offlineStyle, tileBase, type BasemapMode, type BBox, type OfflineStatus } from "./offline.ts";
import { buildQuery, defaultForm, formFromQuery, toSearchJob, type SearchForm } from "./search.ts";
import { HorizonPanorama, type PanoramaTarget } from "./HorizonPanorama.tsx";
import { CameraPanel } from "./CameraPanel.tsx";
import { PhotoCalcPanel } from "./PhotoCalcPanel.tsx";
import { type PhotoCalcReport, sectionValue } from "./photoCalc.ts";
import { EquipmentManager } from "./EquipmentManager.tsx";
import { SettingsGroup } from "./SettingsGroup.tsx";
import { distortionSummary, lookupIn, usedProfiles } from "./equipment.ts";
import { Profile } from "./Profile.tsx";
import { ResultDetails } from "./ResultDetails.tsx";
import { terrainCredit } from "./credit.ts";
import { SkyEvents } from "./SkyEvents.tsx";
import { Timeline } from "./Timeline.tsx";
import { parseLevels, shiftCalendar, shiftUtc, STEP_SECONDS, utcToLocalSeconds, type Step } from "./timeline.ts";
import { memo } from "react";
import { VIEWFINDER_ID, Viewfinder } from "./Viewfinder.tsx";
import { wrap180 } from "./viewfinderDrag.ts";
import { wideRig } from "./wideView.ts";
import { cropInfo, fitCrop, parseCrop, type Crop } from "./crop.ts";
import { ViewfinderPane, type ViewfinderActions, type ViewfinderState, type WideScene } from "./ViewfinderPane.tsx";
import { LosPane, type PaneAction, type PaneStates } from "./PaneApp.tsx";
import { PANE_TITLE, inTauri, outsideWindow, readPanePrefs, withOpen, writePanePrefs, type PaneKind } from "./paneWindows.ts";
import { closePane, listenHere, openPane, sendState } from "./paneHost.ts";
import { CompositionSection } from "./CompositionPanel.tsx";
import { DEFAULT_GUIDES, type GuideOptions } from "./composition.ts";
import {
  buildProject,
  deleteScenario,
  duplicateScenario,
  renameScenario,
  switchScenario,
  activeObserver,
  applyProject,
  DISPLAY_TIME_ZONE,
  fromProjectJson,
  newPlan,
  nowUtc,
  toProjectJson,
  viewTarget,
  type MapViewState,
  type ObserverState,
  type PlanState,
  type TargetState,
} from "./project.ts";

const MAP_CONSENT_KEY = "photoplanner.onlineMapConsent";
const SKY_OPTIONS_KEY = "photoplanner.skyOptions";
const PLANET_OPTIONS_KEY = "photoplanner.planetOptions";
const SKY_OBJECT_OPTIONS_KEY = "photoplanner.skyObjects";
const OBJECT_MIN_ELEVATION_KEY = "photoplanner.objectMinElevationDeg";
const OBSTACLE_OPTIONS_KEY = "photoplanner.obstacleLayers";
const fmt = (v: number, d = 2) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

type PickMode = "observer" | "target" | "none" | "area" | "exclusion" | "shape";

/** Kachel, die einen Punkt abdeckt (nur Anzeige; gerechnet wird im Kern). */
function tileAt(dem: DemStatus | null, p: MapPoint | null) {
  if (!dem || !p) return null;
  return (
    dem.tiles.find((t) => p.latitudeDeg >= t.southDeg && p.latitudeDeg <= t.northDeg && p.longitudeDeg >= t.westDeg && p.longitudeDeg <= t.eastDeg) ??
    null
  );
}

const groundPoint = (p: MapPoint, heightAboveGroundM: number): GroundPoint => ({
  latitudeDeg: p.latitudeDeg,
  longitudeDeg: p.longitudeDeg,
  heightAboveGroundM,
});

/** Verständliche Meldung für Fehler an der Datengrenze (GEO-005). */
function explain(e: unknown): string {
  const text = describeError(e);
  return text.startsWith("E_DEM_NO_DATA")
    ? `${text} – Punkt liegt ausserhalb der importierten Höhendaten; ohne Daten wird kein Gelände angenommen.`
    : text;
}

const levelsText = (levels: number[]) => levels.map((v) => v.toLocaleString("de-CH")).join("; ");

const VIS_TEXT: Record<Visibility, string> = { VISIBLE: "frei", PARTLY_HIDDEN: "teilweise verdeckt", HIDDEN: "verdeckt" };

type BodyObstacle = NonNullable<Scene["obstacles"]>["bodies"][number];

/** Höhenwinkel der Hinderniskante in Richtung des Körpers (Gebäude oder Bewuchs, TER-004). */
function obstacleCell(o: BodyObstacle | undefined): string {
  if (!o) return "–";
  return o.obstacleElevationDeg > -89 ? `${fmt(o.obstacleElevationDeg)}° (${fmt(o.obstacleDistanceM, 0)} m)` : "keine";
}

/** Sicht gegen Gelände und, wenn berechnet, Hindernisse. */
function visibilityCell(terrain: Visibility, o: BodyObstacle | undefined): string {
  if (!o) return VIS_TEXT[terrain];
  return o.blockedBy ? `${VIS_TEXT[o.visibility]} (${BLOCKER_TEXT[o.blockedBy]})` : VIS_TEXT[o.visibility];
}

/** Sichtbarkeit im Band: «sicher», sonst die Spanne der Grenzfälle. */
function bandText(nominal: Visibility, band: [Visibility, Visibility] | null): string {
  if (!band) return "–";
  if (band[0] === nominal && band[1] === nominal) return "sicher";
  return `unsicher: ${VIS_TEXT[band[0]]} … ${VIS_TEXT[band[1]]}`;
}

const VARIANT_TEXT = { geometric: "geometrisch (ohne Refraktion)", model: "gewähltes Modell", bandMin: "Band: k klein", bandMax: "Band: k gross" } as const;

export function App() {
  const layout = useLayout();
  const fold = (id: string) => foldAttrs(layout.isFolded(id), id);
  const [plan, setPlan] = useState<PlanState>(newPlan);
  const [localTime, setLocalTime] = useState(() => utcToLocalSeconds(plan.utc));
  const [sunLevelsText, setSunLevelsText] = useState("");
  const sunLevels = useMemo(() => parseLevels(sunLevelsText), [sunLevelsText]);
  const sunLevelsKey = plan.sunLevels.join(" ");
  const [mask, setMask] = useState<Result<HorizonMask> | null>(null);
  const [maskBusy, setMaskBusy] = useState(false);
  const [moon, setMoon] = useState<Illumination | null>(null);
  const [sceneUtc, setSceneUtc] = useState<string | null>(null);
  /** Schwenk/Neigung, mit denen die gezeigte Szene gerechnet wurde (Vorschau beim Ziehen, G2). */
  const [sceneOffset, setSceneOffset] = useState<{ az: number; el: number } | null>(null);
  /** Umgebung im Sucher (G2): kürzere Brennweite nur für die Anzeige; `null` = gewählte Brennweite. */
  const [wideFocal, setWideFocal] = useState<number | null>(null);
  /** Szene der Umgebung mit Schwenk/Neigung, mit denen sie gerechnet wurde. */
  const [wideRes, setWideRes] = useState<WideScene | null>(null);
  const [pickMode, setPickMode] = useState<PickMode>("observer");
  const [restore, setRestore] = useState({ key: 0, view: plan.map });
  /** Zählt geöffnete Projekte, damit das Foto-Overlay auch beim erneuten Öffnen neu übernommen wird. */
  const [openCount, setOpenCount] = useState(0);
  // Linien und Flächen (GEO-002): Entwurf; während des Zeichnens gehen Kartenklicks in den Entwurf.
  const [shapes, setShapes] = useState<Shape[]>([]);
  const [shapeDraft, setShapeDraft] = useState<Shape | null>(null);
  const pickBeforeShape = useRef<PickMode>("none");
  const [comparison, setComparison] = useState<Comparison | null>(null);
  const [events, setEvents] = useState<Result<DayEvents> | null>(null);
  const [eventsBusy, setEventsBusy] = useState(false);
  // Himmelsqualität und Milchstrasse (AST-008, AST-004)
  const [quality, setQuality] = useState<Result<SkyQualityReport> | null>(null);
  // Milchstrassenbogen und Panorama-Raster im 360°-Horizont (UC-02, P3 Etappe 10)
  const [mwShow, setMwShow] = useState({ band: false, grid: false });
  const [mwRes, setMwRes] = useState<Result<MilkyWayReport> | null>(null);
  const [mwExtent, setMwExtent] = useState<ArchExtent | null>(null);
  const [mwGrid, setMwGrid] = useState<SkyGridReport | null>(null);
  const [mwGridError, setMwGridError] = useState<string | null>(null);
  const [mwCamera, setMwCamera] = useState<MilkyWayCamera | null>(null);
  const [qualityBusy, setQualityBusy] = useState(false);
  const [mapConsent, setMapConsent] = useState(() => localStorage.getItem(MAP_CONSENT_KEY) === "yes");
  const [dem, setDem] = useState<DemStatus | null>(null);
  const [basemapMode, setBasemapMode] = useState<BasemapMode>(loadBasemapMode);
  const [onlineLayers, setOnlineLayers] = useState(() => loadOnlineLayers(localStorage));
  const [offStatus, setOffStatus] = useState<OfflineStatus | null>(null);
  // OFF-003: Hinweis auf abgelaufene/veraltete Daten; Vorgabe für das Neuladen einer Grundkarte.
  const [dataHint, setDataHint] = useState<string | null>(null);
  const [offlinePreset, setOfflinePreset] = useState<(BasemapUpdate & { nonce: number }) | null>(null);
  useEffect(() => {
    void dataInventory()
      .then((i) => setDataHint(attentionText(i.datasets)))
      .catch(() => undefined);
  }, [offStatus]);
  const [mapBounds, setMapBounds] = useState<BBox | null>(null);
  // Objekte aus Karten-Plugins (nur auf Knopfdruck geholt, nicht Teil des Projekts).
  const [pluginMap, setPluginMap] = useState<PluginMapOverlay[]>([]);
  const [sceneRes, setSceneRes] = useState<Result<Scene> | null>(null);
  // Sternhimmel im Sucher (AST-005): Einstellungen lokal gespeichert, gewähltes Objekt nur in der Sitzung.
  const [skyOptions, setSkyOptions] = useState<SkyOptions>(() => {
    try {
      return { ...DEFAULT_SKY_OPTIONS, ...(JSON.parse(localStorage.getItem(SKY_OPTIONS_KEY) ?? "{}") as Partial<SkyOptions>) };
    } catch {
      return DEFAULT_SKY_OPTIONS;
    }
  });
  // Das gewählte Himmelsobjekt gehört zum Projekt (Variante) und wird mit ihm gespeichert.
  const skyTarget = plan.skyTarget;
  const setSkyTarget = (t: SkyHit | null) => setPlan((cur) => ({ ...cur, skyTarget: t }));
  // «Objekt folgen» (AST-005): `followOffset` ist der zuletzt vom Folgen gesetzte Schwenk; jeder andere beendet es.
  const [follow, setFollow] = useState<FollowId | null>(null);
  const followOffset = useRef<PlanState["offset"] | null>(null);
  const startFollow = (id: FollowId | null) => {
    followOffset.current = null;
    setFollow(id);
  };
  // Hilfslinien im Sucher (VIS-007), lokal gespeichert.
  const [guides, setGuides] = useState<GuideOptions>(() => {
    try {
      return { ...DEFAULT_GUIDES, ...(JSON.parse(localStorage.getItem("photoplanner.guides") ?? "{}") as Partial<GuideOptions>) };
    } catch {
      return DEFAULT_GUIDES;
    }
  });
  const changeGuides = (g: GuideOptions) => {
    setGuides(g);
    localStorage.setItem("photoplanner.guides", JSON.stringify(g));
  };
  const changeSkyOptions = (o: SkyOptions) => {
    setSkyOptions(o);
    localStorage.setItem(SKY_OPTIONS_KEY, JSON.stringify(o));
  };
  // Sichtbarkeitsfenster des gewählten Himmelsobjekts (AST-006, UC-03); Mindesthöhe lokal gespeichert (Vorgabe 30°).
  const [objectWindow, setObjectWindow] = useState<ObjectWindow | null>(null);
  const [objectWindowBusy, setObjectWindowBusy] = useState(false);
  const [objectMinElevation, setObjectMinElevation] = useState<number>(() => {
    const v = Number(localStorage.getItem(OBJECT_MIN_ELEVATION_KEY) ?? "30");
    return Number.isFinite(v) ? v : 30;
  });
  const changeObjectMinElevation = (v: number) => {
    setObjectMinElevation(v);
    localStorage.setItem(OBJECT_MIN_ELEVATION_KEY, String(v));
  };
  const [los, setLos] = useState<Result<LineOfSightReport> | null>(null);
  // Hindernis-Ebenen Gebäude und Bewuchs (TER-004): Auswahl lokal gespeichert, beide Vorgabe ein.
  const [obstacleOptions, setObstacleOptions] = useState<ObstacleOptions>(() =>
    parseObstacleOptions(localStorage.getItem(OBSTACLE_OPTIONS_KEY)),
  );
  const changeObstacleOptions = (o: ObstacleOptions) => {
    setObstacleOptions(o);
    localStorage.setItem(OBSTACLE_OPTIONS_KEY, JSON.stringify(o));
  };
  const [obstacleHor, setObstacleHor] = useState<Result<ObstacleHorizon> | null>(null);
  // Planeten im Sucher und im Horizont (AST-003), lokal gespeichert.
  const [planetOptions, setPlanetOptions] = useState<PlanetOptions>(() => parsePlanetOptions(localStorage.getItem(PLANET_OPTIONS_KEY)));
  const changePlanetOptions = (o: PlanetOptions) => {
    setPlanetOptions(o);
    localStorage.setItem(PLANET_OPTIONS_KEY, JSON.stringify(o));
  };
  // Satelliten, Kometen, Radianten (AST-007), lokal gespeichert.
  const [skyObjectOptions, setSkyObjectOptions] = useState<SkyObjectOptions>(() => parseSkyObjectOptions(localStorage.getItem(SKY_OBJECT_OPTIONS_KEY)));
  const changeSkyObjectOptions = (o: SkyObjectOptions) => {
    setSkyObjectOptions(o);
    localStorage.setItem(SKY_OBJECT_OPTIONS_KEY, JSON.stringify(o));
  };
  const orbits = useOrbitCatalog();
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  // Projektorganisation (PRJ-001): Eingabetexte für Ordner und Tags (geprüft beim Verlassen des Felds).
  const [folderText, setFolderText] = useState("");
  const [tagsText, setTagsText] = useState("");
  /** «Mehr Angaben» im Projektformular: zu, ausser beim Öffnen eines Projekts, das solche Angaben enthält. */
  const [moreOpen, setMoreOpen] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [equipment, setEquipment] = useState<EquipmentList>({ builtin: [], library: [] });
  const [fovRes, setFovRes] = useState<Result<FieldOfView> | null>(null);
  const [calcRes, setCalcRes] = useState<Result<PhotoCalcReport> | null>(null);
  const [calcError, setCalcError] = useState<string | null>(null);
  const [searchForm, setSearchForm] = useState<SearchForm>(() => defaultForm(utcToLocalSeconds(plan.utc).slice(0, 10)));
  const [searchResult, setSearchResult] = useState<Result<SearchReport> | null>(null);
  // Suchaufträge im Hintergrund (SRCH-004): Liste, Fortschritt des laufenden, angezeigter Auftrag.
  const [jobs, setJobs] = useState<SearchJobSummary[]>([]);
  const [jobStatus, setJobStatus] = useState<JobStatus | null>(null);
  const [viewedJobId, setViewedJobId] = useState<string | null>(plan.searchJob?.id ?? null);
  const [reminders, setReminders] = useState<Reminder[]>([]);
  const [due, setDue] = useState<Reminder[]>([]);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [selectedRank, setSelectedRank] = useState<number | null>(null);
  const [pickBefore, setPickBefore] = useState<PickMode>("none");

  const refreshJobs = useCallback(() => {
    void listSearchJobs()
      .then(setJobs)
      .catch(() => undefined);
    void searchJobStatus()
      .then(setJobStatus)
      .catch(() => undefined);
  }, []);
  const refreshReminders = useCallback(() => {
    void listReminders()
      .then(setReminders)
      .catch(() => undefined);
    void dueReminders()
      .then(setDue)
      .catch(() => undefined);
  }, []);
  useEffect(() => {
    refreshJobs();
    refreshReminders();
    const t = setInterval(refreshReminders, 60_000);
    return () => clearInterval(t);
  }, [refreshJobs, refreshReminders]);
  // Beim Wechsel des Projekts die zusätzlichen Angaben nur aufklappen, wenn welche vorhanden sind.
  const hasMoreFields = Boolean(plan.folder || plan.favorite || plan.category || plan.tags.length || plan.description);
  useEffect(() => {
    setMoreOpen(hasMoreFields);
    // nur beim Wechsel des Projekts, nicht bei jeder Eingabe
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [plan.projectId]);
  // Solange ein Auftrag wartet oder rechnet: Liste und Fortschritt jede Sekunde.
  const jobsActive = jobs.some((j) => j.state === "QUEUED" || j.state === "RUNNING");
  useEffect(() => {
    if (!jobsActive) return;
    const t = setInterval(refreshJobs, 1000);
    return () => clearInterval(t);
  }, [jobsActive, refreshJobs]);
  const viewedJob = jobs.find((j) => j.id === viewedJobId) ?? null;
  // Zwischenergebnis nachladen, sobald ein weiterer Monat gespeichert ist.
  const viewedKey = viewedJob ? `${viewedJob.id}:${viewedJob.chunksDone}:${viewedJob.state}` : null;
  useEffect(() => {
    if (!viewedJobId || !viewedKey) return;
    let stale = false;
    loadSearchJob(viewedJobId)
      .then((v) => {
        if (!stale) setSearchResult(v.result);
      })
      .catch((e: unknown) => setSearchError(describeError(e)));
    return () => {
      stale = true;
    };
  }, [viewedJobId, viewedKey]);
  // Zustand des Auftrags im Projekt mitführen (nur im Arbeitsstand; gespeichert wird von Hand).
  useEffect(() => {
    if (!viewedJob) return;
    const map = { QUEUED: "QUEUED", RUNNING: "RUNNING", PAUSED: "PAUSED", INTERRUPTED: "PAUSED", COMPLETED: "COMPLETED", CANCELLED: "CANCELLED", FAILED: "FAILED" } as const;
    const next = map[viewedJob.state];
    setPlan((cur) => (cur.searchJob && cur.searchJob.id === viewedJob.id && cur.searchJob.state !== next ? { ...cur, searchJob: { ...cur.searchJob, state: next } } : cur));
  }, [viewedJob]);

  const refreshEquipment = useCallback(
    () => listEquipment().then(setEquipment).catch((e: unknown) => setError(describeError(e))),
    [],
  );
  // Bibliothek vor Projekt vor Mitgeliefertem (gleiche ID: Bibliothek gewinnt).
  const findProfile = useMemo(
    () => lookupIn(equipment.library, plan.equipment, equipment.builtin),
    [equipment, plan.equipment],
  );
  const knownIds = useMemo(
    () => new Set([...equipment.library, ...equipment.builtin].map((p) => p.id.toLowerCase())),
    [equipment],
  );
  const projectOnly = plan.equipment.filter((p) => !knownIds.has(p.id.toLowerCase()));
  const allProfiles = [...equipment.library, ...projectOnly, ...equipment.builtin];

  // Bildwinkel unabhängig von Standort und Ziel (CAM-001).
  useEffect(() => {
    let cancelled = false;
    fieldOfView(plan.rig)
      .then((r) => !cancelled && setFovRes(r))
      .catch((e: unknown) => !cancelled && setError(describeError(e)));
    return () => {
      cancelled = true;
    };
  }, [plan.rig]);

  // Fotorechner (CAL-005): alle Kombinationen gemeinsam, aktive zuerst; Standort, Ausrichtung, Zeit der Variante.
  const calcObserver = activeObserver(plan);
  const calcPointing = sceneRes?.value.pointing ?? null;
  const calcContext = useMemo(
    () => ({
      ...(calcObserver ? { latitudeDeg: calcObserver.latitudeDeg } : {}),
      ...(calcPointing ? { pointing: { azimuthDeg: calcPointing.azimuthDeg, elevationDeg: calcPointing.elevationDeg } } : {}),
      utc: plan.utc,
    }),
    [calcObserver?.latitudeDeg, calcPointing?.azimuthDeg, calcPointing?.elevationDeg, plan.utc], // eslint-disable-line react-hooks/exhaustive-deps
  );
  useEffect(() => {
    let cancelled = false;
    const rigs = [plan.rig, ...plan.otherRigs];
    const t = setTimeout(() => {
      photoCalc(
        plan.photoCalc,
        calcContext,
        rigs.map((rig) => ({ rig, profiles: usedProfiles(rig, findProfile) })),
      )
        .then((r) => !cancelled && (setCalcRes(r), setCalcError(null)))
        .catch((e: unknown) => !cancelled && setCalcError(describeError(e)));
    }, 150);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [plan.rig, plan.otherRigs, plan.photoCalc, calcContext, findProfile]);

  const refreshDem = useCallback(() => demStatus().then(setDem).catch((e: unknown) => setError(describeError(e))), []);

  useEffect(() => {
    engineInfo()
      .then((i) => setStatus(`Kern ${i.version}`))
      .catch((e: unknown) => setError(describeError(e)));
    listProjects()
      .then(setProjects)
      .catch((e: unknown) => setError(describeError(e)));
    void refreshDem();
    void refreshEquipment();
  }, [refreshDem, refreshEquipment]);

  // Während des Ladens der Kacheln beim Start den Status nachführen.
  useEffect(() => {
    if (!dem?.loading) return;
    const t = setTimeout(() => void refreshDem(), 1000);
    return () => clearTimeout(t);
  }, [dem, refreshDem]);

  const demVersion = dem && dem.tiles.length ? `GLO-30 (${dem.tiles.length} Kacheln)` : null;

  // Szene und Sichtlinie neu berechnen, wenn sich die Planung ändert.
  useEffect(() => {
    const obs = activeObserver(plan);
    if (!obs || !dem || dem.tiles.length === 0) {
      setSceneRes(null);
      setLos(null);
      return;
    }
    const camera = { latitudeDeg: obs.latitudeDeg, longitudeDeg: obs.longitudeDeg, heightAboveGroundM: obs.cameraHeightM };
    const tgt = viewTarget(plan);
    const target = tgt ? groundPoint(tgt, 0) : null;
    const offset = plan.offset;
    const utc = plan.utc;
    const refraction = plan.refraction;
    const sky = { options: skyOptions, targetId: skyTarget?.id ?? null };
    const obstacles = obstacleOptions;
    const planets = planetOptions.show ? { track: planetOptions.track } : null;
    const skyObjects = sceneSkyObjects(skyObjectOptions);
    // Von Hand geschwenkt, neues Ziel oder anderes Projekt: nicht mehr folgen.
    const following = follow !== null && (followOffset.current === null || followOffset.current === offset) ? follow : null;
    if (follow !== null && following === null) startFollow(null);
    let cancelled = false;
    const t = setTimeout(() => {
      setBusy(true);
      computeScene({ camera, target, cameraRig: plan.rig, pointing: null, utc: plan.utc, refraction, sky, obstacles, planets, skyObjects })
        .then(async (s) => {
          let res = s;
          if (following) {
            const at = followPosition(s.value, following);
            if (!at) {
              if (!cancelled) startFollow(null);
            } else {
              const next = offsetFor(s.value.pointing, { az: 0, el: 0 }, at);
              if (next.az !== offset.az || next.el !== offset.el) {
                if (!cancelled) {
                  followOffset.current = next;
                  setPlan((cur) => (cur.offset === offset ? { ...cur, offset: next } : cur));
                }
                return;
              }
              followOffset.current = offset;
            }
          }
          // Neigung ausserhalb dessen, was der Kern rechnet (−89° … 89°): auf die Grenze setzen statt kein Bild.
          const elMax = EL_LIMIT - s.value.pointing.elevationDeg;
          const elMin = -EL_LIMIT - s.value.pointing.elevationDeg;
          if (offset.el > elMax || offset.el < elMin) {
            const el = Math.round(Math.max(elMin, Math.min(elMax, offset.el)) * 100) / 100;
            if (!cancelled) setPlan((cur) => (cur.offset === offset ? { ...cur, offset: { ...offset, el } } : cur));
            return;
          }
          if (offset.az !== 0 || offset.el !== 0) {
            res = await computeScene({
              camera,
              target,
              cameraRig: plan.rig,
              pointing: [s.value.pointing.azimuthDeg + offset.az, s.value.pointing.elevationDeg + offset.el],
              utc: plan.utc,
              refraction,
              sky,
              obstacles,
              planets,
              skyObjects,
            });
          }
          // Umgebung: gleiche Ausrichtung, kürzere Brennweite (nur Anzeige im Sucher).
          let wide: WideScene | null = null;
          if (wideFocal !== null && wideFocal < plan.rig.focalLengthMm) {
            const w = await computeScene({
              camera,
              target,
              cameraRig: wideRig(plan.rig, wideFocal),
              pointing: [res.value.pointing.azimuthDeg, res.value.pointing.elevationDeg],
              utc: plan.utc,
              refraction,
              sky,
              obstacles,
              planets,
              skyObjects,
            });
            wide = { scene: w.value, offset, focal: wideFocal };
          }
          if (!cancelled) {
            setSceneRes(res);
            setWideRes(wide);
            setSceneOffset(offset);
            setSceneUtc(utc);
            setError(null);
          }
        })
        .catch((e: unknown) => !cancelled && (setSceneRes(null), setError(explain(e))))
        .finally(() => !cancelled && setBusy(false));
      if (target) {
        lineOfSight(camera, target, refraction, obstacles)
          .then((l) => !cancelled && setLos(l))
          .catch((e: unknown) => !cancelled && (setLos(null), setError(explain(e))));
      } else setLos(null);
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // Absichtlich nur die Felder, die die Rechnung beeinflussen (nicht Kartenausschnitt/Ebenen).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [plan.observers, plan.targets, plan.activeObserverId, plan.viewTargetId, plan.offset, plan.rig, plan.utc, plan.refraction, dem, skyOptions, skyTarget, obstacleOptions, planetOptions, skyObjectOptions, offStatus, wideFocal, follow]);

  // Tagesereignisse von Sonne und Mond am aktiven Standort (AST-001).
  const eventDate = localTime.slice(0, 10);
  const eventObserver = activeObserver(plan);
  useEffect(() => {
    const obs = eventObserver;
    if (!obs || !dem || dem.tiles.length === 0 || dem.loading || !/^\d{4}-\d{2}-\d{2}$/.test(eventDate)) {
      setEvents(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      setEventsBusy(true);
      skyEvents(groundPoint(obs, obs.cameraHeightM), eventDate, DISPLAY_TIME_ZONE, plan.utc, plan.sunLevels, plan.refraction)
        .then((e) => !cancelled && setEvents(e))
        .catch((e: unknown) => !cancelled && (setEvents(null), setError(explain(e))))
        .finally(() => !cancelled && setEventsBusy(false));
    }, 400);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // Neu rechnen nur bei anderem Standort, Datum, Höhenmodell oder anderen Sonnenhöhen; die Uhrzeit
    // ändert nur die Beleuchtung des Mondes (eigene, leichte Abfrage unten), damit die Wiedergabe flüssig bleibt.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [eventObserver?.id, eventObserver?.latitudeDeg, eventObserver?.longitudeDeg, eventObserver?.cameraHeightM, eventDate, dem, sunLevelsKey, plan.refraction]);

  // Sichtbarkeitsfenster des gewählten Himmelsobjekts in der Nacht des Zeitpunkts (AST-006, UC-03).
  const windowNight = nightDate(plan.utc, DISPLAY_TIME_ZONE);
  useEffect(() => {
    const obs = eventObserver;
    if (!skyTarget || !obs || !dem || dem.tiles.length === 0 || dem.loading) {
      setObjectWindow(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      setObjectWindowBusy(true);
      skyObjectWindow(
        groundPoint(obs, obs.cameraHeightM),
        skyTarget.id,
        plan.utc,
        windowNight,
        DISPLAY_TIME_ZONE,
        plan.refraction,
        objectMinElevation,
      )
        .then((r) => !cancelled && setObjectWindow(r.value))
        .catch((e: unknown) => !cancelled && (setObjectWindow(null), setError(explain(e))))
        .finally(() => !cancelled && setObjectWindowBusy(false));
    }, 500);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [skyTarget?.id, eventObserver?.id, eventObserver?.latitudeDeg, eventObserver?.longitudeDeg, eventObserver?.cameraHeightM, plan.utc, windowNight, dem, plan.refraction, objectMinElevation]);

  // Himmelsqualität zum gewählten Zeitpunkt und Fenster der zugehörigen Nacht (AST-008, AST-004).
  const qualityNight = nightDate(plan.utc, DISPLAY_TIME_ZONE);
  useEffect(() => {
    const obs = eventObserver;
    if (!obs || !dem || dem.tiles.length === 0 || dem.loading) {
      setQuality(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      setQualityBusy(true);
      skyQuality(groundPoint(obs, obs.cameraHeightM), plan.utc, qualityNight, DISPLAY_TIME_ZONE, plan.refraction)
        .then((q) => !cancelled && setQuality(q))
        .catch((e: unknown) => !cancelled && (setQuality(null), setError(explain(e))))
        .finally(() => !cancelled && setQualityBusy(false));
    }, 500);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [eventObserver?.id, eventObserver?.latitudeDeg, eventObserver?.longitudeDeg, eventObserver?.cameraHeightM, plan.utc, qualityNight, dem, plan.refraction, offStatus]);

  // Milchstrassenbogen (UC-02): nur, wenn Band oder Raster eingeschaltet sind; mit der Geländekante der Maske.
  const mwOn = mwShow.band || mwShow.grid;
  useEffect(() => {
    const obs = eventObserver;
    if (!mwOn || !obs || !dem || dem.tiles.length === 0 || dem.loading) {
      setMwRes(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      milkyWay(groundPoint(obs, obs.cameraHeightM), plan.utc, qualityNight, DISPLAY_TIME_ZONE, plan.refraction, mask ? terrainEdge(mask.value) : null)
        .then((r) => !cancelled && setMwRes(r))
        .catch((e: unknown) => !cancelled && (setMwRes(null), setError(explain(e))));
    }, 300);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mwOn, eventObserver?.id, eventObserver?.latitudeDeg, eventObserver?.longitudeDeg, eventObserver?.cameraHeightM, plan.utc, qualityNight, dem, plan.refraction, mask]);

  // Raster am Himmel: eigener Ausschnitt oder Vorschlag aus dem Bogen.
  const mwUsedExtent = mwExtent ?? mwRes?.value.arch.proposal ?? null;
  useEffect(() => {
    if (!mwShow.grid || !mwUsedExtent) {
      setMwGrid(null);
      setMwGridError(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      skyGrid(plan.rig, plan.photoCalc.panorama.overlap, mwUsedExtent, plan.photoCalc.shot.shutterS, plan.photoCalc.astro.sequenceGapS)
        .then((g) => !cancelled && (setMwGrid(g), setMwGridError(null)))
        .catch((e: unknown) => !cancelled && (setMwGrid(null), setMwGridError(describeError(e))));
    }, 200);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mwShow.grid, mwUsedExtent?.azimuthFromDeg, mwUsedExtent?.azimuthToDeg, mwUsedExtent?.elevationFromDeg, mwUsedExtent?.elevationToDeg, plan.rig, plan.photoCalc]);

  // Kameraeinstellungen für den Bogen: NPF am Himmelsäquator (δ = 0°, strengste Stelle) für die aktive Kombination.
  useEffect(() => {
    if (!mwOn) {
      setMwCamera(null);
      return;
    }
    let cancelled = false;
    const settings = { ...plan.photoCalc, astro: { ...plan.photoCalc.astro, declination: { mode: "MANUAL" as const, deg: 0 } } };
    const t = setTimeout(() => {
      photoCalc(settings, { utc: plan.utc }, [{ rig: plan.rig, profiles: usedProfiles(plan.rig, findProfile) }])
        .then((r) => {
          if (cancelled) return;
          const c = r.value.combos[0];
          const astro = c && c.astro.status === "OK" ? c.astro.value : null;
          setMwCamera(
            c && astro
              ? {
                  label: c.label,
                  focalMm: plan.rig.focalLengthMm,
                  apertureF: plan.photoCalc.shot.apertureF,
                  iso: plan.photoCalc.shot.iso,
                  shutterS: plan.photoCalc.shot.shutterS,
                  gapS: plan.photoCalc.astro.sequenceGapS,
                  npfS: astro.npfS,
                  rule500S: astro.rule500S,
                  exceedsNpf: astro.exceedsNpf,
                }
              : null,
          );
        })
        .catch((e: unknown) => !cancelled && (setMwCamera(null), setError(describeError(e))));
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mwOn, plan.rig, plan.photoCalc, findProfile]);

  // 360°-Horizontmaske am aktiven Standort (TER-003) im gewählten Refraktionsmodell.
  useEffect(() => {
    const obs = eventObserver;
    if (!obs || !dem || dem.tiles.length === 0 || dem.loading) {
      setMask(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      setMaskBusy(true);
      horizonMask(groundPoint(obs, obs.cameraHeightM), plan.refraction)
        .then((m) => !cancelled && setMask(m))
        .catch((e: unknown) => !cancelled && (setMask(null), setError(explain(e))))
        .finally(() => !cancelled && setMaskBusy(false));
      obstacleHorizon(groundPoint(obs, obs.cameraHeightM), plan.refraction, obstacleOptions)
        .then((h) => !cancelled && setObstacleHor(h))
        .catch((e: unknown) => !cancelled && (setObstacleHor(null), setError(explain(e))));
    }, 400);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [eventObserver?.id, eventObserver?.latitudeDeg, eventObserver?.longitudeDeg, eventObserver?.cameraHeightM, dem, plan.refraction, obstacleOptions, offStatus]);

  // Beleuchtung des Mondes zum gewählten Zeitpunkt.
  useEffect(() => {
    const obs = eventObserver;
    if (!obs || !dem || dem.tiles.length === 0 || dem.loading) {
      setMoon(null);
      return;
    }
    let cancelled = false;
    moonNow(groundPoint(obs, obs.cameraHeightM), plan.utc)
      .then((m) => !cancelled && setMoon(m))
      .catch(() => !cancelled && setMoon(null));
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [eventObserver?.id, eventObserver?.latitudeDeg, eventObserver?.longitudeDeg, eventObserver?.cameraHeightM, dem, plan.utc]);

  // Vergleich aller Standorte mit allen Zielen (GEO-002).
  useEffect(() => {
    if (!dem || dem.tiles.length === 0 || plan.observers.length === 0 || plan.targets.length === 0) {
      setComparison(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      compare(
        plan.observers.map((o) => groundPoint(o, o.cameraHeightM)),
        plan.targets.map((x) => groundPoint(x, 0)),
        plan.refraction,
      )
        .then((c) => !cancelled && setComparison(c))
        .catch((e: unknown) => !cancelled && (setComparison(null), setError(explain(e))));
    }, 300);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [plan.observers, plan.targets, plan.refraction, dem]);

  function editShape(next: Shape | null) {
    if (next && !shapeDraft) {
      pickBeforeShape.current = pickMode;
      setPickMode("shape");
    } else if (!next && shapeDraft) setPickMode(pickBeforeShape.current);
    setShapeDraft(next);
  }

  async function pick(p: MapPoint) {
    if (pickMode === "none") return;
    if (pickMode === "shape") {
      setShapeDraft((d) => (d ? addPoint(d, p) : d));
      return;
    }
    if (pickMode === "area" || pickMode === "exclusion") {
      const v = { latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg };
      setSearchForm((f) =>
        pickMode === "area"
          ? { ...f, area: [...f.area, v] }
          : { ...f, exclusions: f.exclusions.length ? [...f.exclusions.slice(0, -1), [...(f.exclusions.at(-1) ?? []), v]] : [[v]] },
      );
      return;
    }
    const ground = await terrainHeight(p.latitudeDeg, p.longitudeDeg).catch(() => null);
    const id = crypto.randomUUID();
    if (pickMode === "observer") {
      setPlan((cur) => ({
        ...cur,
        observers: [
          ...cur.observers,
          { id, label: `Standort ${cur.observers.length + 1}`, latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg, cameraHeightM: 1.6, groundM: ground },
        ],
        activeObserverId: id,
        offset: { az: 0, el: 0 },
      }));
      setPickMode("target");
    } else {
      setPlan((cur) => ({
        ...cur,
        targets: [...cur.targets, { id, label: `Ziel ${cur.targets.length + 1}`, latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg, groundM: ground }],
        viewTargetId: cur.viewTargetId ?? id,
      }));
    }
  }

  /** Ort aus der Ortssuche als Standort oder Ziel übernehmen. */
  /** Gesetzten Standort oder gesetztes Ziel auf der Karte verschoben (G1): neue Lage, Geländehöhe neu. */
  async function movePoint(kind: "observer" | "target" | "shape" | "aim", id: string, p: MapPoint) {
    // Griff des Sichtkegels: der Sucher richtet sich auf diese Richtung aus (Höhenwinkel bleibt).
    if (kind === "aim") {
      const from = activeObserver(plan);
      if (from) aim(Math.round(bearingDeg(from, p) * 10) / 10);
      return;
    }
    if (kind === "shape") return setShapeDraft((d) => (d ? movePointOfShape(d, Number(id), p) : d));
    const r = (v: number) => Math.round(v * 1e6) / 1e6;
    const at = { latitudeDeg: r(p.latitudeDeg), longitudeDeg: r(p.longitudeDeg) };
    const ground = await terrainHeight(at.latitudeDeg, at.longitudeDeg).catch(() => null);
    if (kind === "observer") updateObserver(id, { ...at, groundM: ground });
    else updateTarget(id, { ...at, groundM: ground });
  }

  async function addPlace(kind: "observer" | "target", p: MapPoint, label: string) {
    const ground = await terrainHeight(p.latitudeDeg, p.longitudeDeg).catch(() => null);
    const id = crypto.randomUUID();
    if (kind === "observer")
      setPlan((cur) => ({
        ...cur,
        observers: [...cur.observers, { id, label, latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg, cameraHeightM: 1.6, groundM: ground }],
        activeObserverId: id,
        offset: { az: 0, el: 0 },
      }));
    else
      setPlan((cur) => ({
        ...cur,
        targets: [...cur.targets, { id, label, latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg, groundM: ground }],
        viewTargetId: cur.viewTargetId ?? id,
      }));
    showOnMap(p);
  }

  /** Karte auf einen Punkt setzen (Zoom mindestens 13). */
  function showOnMap(p: MapPoint) {
    const view: MapViewState = {
      centerLatitudeDeg: p.latitudeDeg,
      centerLongitudeDeg: p.longitudeDeg,
      zoom: Math.max(13, plan.map?.zoom ?? 13),
      bearingDeg: plan.map?.bearingDeg ?? 0,
    };
    // Die Karte springt beim neuen Schlüssel auf `plan.map` (siehe MapView-Aufruf), daher beides setzen.
    setPlan((cur) => ({ ...cur, map: view }));
    setRestore((r) => ({ key: r.key + 1, view }));
  }

  /** Zählt gemerkte Orte, damit die Liste in der Ortssuche nachzieht (GEO-002). */
  const [placesVersion, setPlacesVersion] = useState(0);
  // Sync oder Wiederherstellung kann die eigene Sammlung ändern (PRJ-003).
  const [libraryVersion, setLibraryVersion] = useState(0);
  const reloadLibrary = () => {
    setLibraryVersion((v) => v + 1);
    setPlacesVersion((v) => v + 1);
    void refreshEquipment();
  };
  const keepPlace = (p: { label: string; latitudeDeg: number; longitudeDeg: number }) => {
    const place = asSavedPlace({ name: p.label, latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg, elevationM: null });
    void listSavedPlaces()
      .then(async (all) => {
        const known = all.find((s) => samePlace(s, place));
        if (known) return setStatus(`Ort ist schon gemerkt: «${known.name}».`);
        await savePlace(place);
        setPlacesVersion((v) => v + 1);
        setStatus(`Ort gemerkt: «${place.name}».`);
      })
      .catch((e: unknown) => setError(describeError(e)));
  };

  const updateObserver = (id: string, patch: Partial<ObserverState>) =>
    setPlan((cur) => ({ ...cur, observers: cur.observers.map((o) => (o.id === id ? { ...o, ...patch } : o)) }));
  const updateTarget = (id: string, patch: Partial<TargetState>) =>
    setPlan((cur) => ({ ...cur, targets: cur.targets.map((t) => (t.id === id ? { ...t, ...patch } : t)) }));

  async function applyLocalTime(value: string) {
    setLocalTime(value);
    try {
      const { utc } = await localToUtc(value, DISPLAY_TIME_ZONE);
      setPlan((cur) => ({ ...cur, utc }));
      setError(null);
    } catch (e) {
      setError(describeError(e));
    }
  }

  // Zeitleiste (AST-002): ein Zeitpunkt für Sucher, Karte, Ereignisse und Zeitleiste.
  const utcRef = useRef(plan.utc);
  utcRef.current = plan.utc;
  const setUtc = useCallback((utc: string) => {
    utcRef.current = utc;
    setPlan((cur) => ({ ...cur, utc }));
    setLocalTime(utcToLocalSeconds(utc));
  }, []);
  const step = useCallback(
    async (st: Step, direction: 1 | -1) => {
      const seconds = STEP_SECONDS[st.unit];
      if (seconds !== undefined) {
        setUtc(shiftUtc(utcRef.current, seconds * st.n * direction));
        return;
      }
      try {
        const local = shiftCalendar(utcToLocalSeconds(utcRef.current), st.unit as "day" | "month" | "year", st.n * direction);
        // Gibt es die lokale Zeit nicht oder doppelt (Zeitumstellung), gilt die frühere Zuordnung.
        const { utc } = await localToUtc(local, DISPLAY_TIME_ZONE, "earlier");
        setUtc(utc);
      } catch (e) {
        setError(describeError(e));
      }
    },
    [setUtc],
  );

  function draw(mode: "area" | "exclusion" | null) {
    if (mode) {
      if (pickMode !== "area" && pickMode !== "exclusion") setPickBefore(pickMode);
      setPickMode(mode);
    } else setPickMode(pickBefore);
  }

  async function startSearch() {
    const target = plan.targets.find((t) => t.id === searchForm.targetId);
    if (!target) return setSearchError("Ziel wählen (links unter «Ziele» anlegen).");
    if (!dem || dem.tiles.length === 0) return setSearchError("Keine Höhendaten importiert – ohne Gelände wird nicht gesucht.");
    draw(null);
    try {
      const startUtc = (await localToUtc(`${searchForm.startDate}T00:00:00`, DISPLAY_TIME_ZONE, "earlier")).utc;
      const endUtc = (await localToUtc(shiftCalendar(`${searchForm.endDate}T00:00:00`, "day", 1), DISPLAY_TIME_ZONE, "earlier")).utc;
      const q = buildQuery(searchForm, { target, observer: obs, observers: plan.observers, startUtc, endUtc, refraction: plan.refraction, rig: plan.rig });
      if (typeof q === "string") return setSearchError(q);
      const label = `${searchForm.body === "moon" ? "Mond" : "Sonne"} über ${target.label} (${searchForm.mode === "DATES" ? "Termine" : "Standorte"})`;
      // Jeder Start legt einen neuen Auftrag an; frühere bleiben in der Auftragsliste.
      const jobId = crypto.randomUUID();
      await createSearchJob(jobId, label, plan.projectId, q);
      setPlan((cur) => ({ ...cur, searchJob: toSearchJob(q, jobId, label, "QUEUED") }));
      setViewedJobId(jobId);
      setSearchResult(null);
      setSearchError(null);
      setSelectedRank(null);
      refreshJobs();
    } catch (e) {
      setSearchError(describeError(e));
    }
  }

  /** Erinnerung an einen Treffer des angezeigten Auftrags. */
  async function remind(c: SearchCandidate, leadMinutes: number) {
    const r = searchResult?.value;
    if (!r) return;
    try {
      await saveReminder(
        candidateReminder(c, leadMinutes, {
          id: crypto.randomUUID(),
          jobId: viewedJob?.id ?? null,
          projectId: viewedJob?.projectId ?? null,
          jobLabel: viewedJob?.label ?? "Suche",
          place: obs?.label ?? null,
          mode: r.mode,
        }),
      );
      refreshReminders();
      setStatus(`Erinnerung angelegt: Treffer ${c.rank}`);
    } catch (e) {
      setSearchError(describeError(e));
    }
  }

  /** Treffer übernehmen: Zeit, Ziel im Sucher und (Standortsuche) neuer Standort. */
  function applyCandidate(c: SearchCandidate) {
    const r = searchResult?.value;
    if (!r) return;
    setSelectedRank(c.rank);
    setPlan((cur) => {
      const next = { ...cur, viewTargetId: searchForm.targetId ?? cur.viewTargetId, offset: { az: 0, el: 0 } };
      if (r.mode !== "LOCATIONS") return next;
      const id = crypto.randomUUID();
      return {
        ...next,
        observers: [
          ...cur.observers,
          {
            id,
            label: `Treffer ${c.rank} (${utcToLocalSeconds(c.utc).slice(0, 10).split("-").reverse().join(".")})`,
            latitudeDeg: c.observer.latitudeDeg,
            longitudeDeg: c.observer.longitudeDeg,
            cameraHeightM: searchForm.cameraHeightM,
            groundM: c.groundM,
          },
        ],
        activeObserverId: id,
      };
    });
    setUtc(c.utc);
  }

  async function importDem() {
    const selected = await open({ multiple: true, filters: [{ name: "GeoTIFF", extensions: ["tif", "tiff"] }] });
    const files = selected === null ? [] : Array.isArray(selected) ? selected : [selected];
    for (const f of files) {
      setStatus(`Importiere ${f} …`);
      try {
        setDem(await demImport(f));
      } catch (e) {
        setError(describeError(e));
      }
    }
    setStatus("");
  }

  async function save() {
    try {
      const doc = toProjectJson({ ...plan, demVersion });
      await saveProject(doc);
      void syncNudge().catch(() => undefined);
      // Gespeicherter Stand wird Basis für Felder ausserhalb der Oberfläche (verlustfrei).
      const saved = fromProjectJson(doc);
      setPlan((cur) => ({ ...cur, base: saved.base }));
      setProjects(await listProjects());
      setStatus(`Gespeichert: ${plan.title}`);
      setError(null);
    } catch (e) {
      setError(describeError(e));
    }
  }

  async function openProject(id: string) {
    try {
      const doc = await loadProject(id);
      if (!doc) return;
      const p = fromProjectJson(doc);
      setPlan(p);
      setOpenCount((n) => n + 1);
      setFolderText(p.folder ?? "");
      setTagsText(p.tags.join(", "));
      setSunLevelsText(levelsText(p.sunLevels));
      setLocalTime(utcToLocalSeconds(p.utc));
      setRestore((r) => ({ key: r.key + 1, view: p.map }));
      const q = p.searchJob?.query;
      setSearchForm(
        q
          ? formFromQuery(q, p.targets, {
              startDate: utcToLocalSeconds(q.startUtc).slice(0, 10),
              endDate: utcToLocalSeconds(shiftUtc(q.endUtc, -1)).slice(0, 10),
            })
          : defaultForm(utcToLocalSeconds(p.utc).slice(0, 10)),
      );
      setSearchResult(null);
      setViewedJobId(p.searchJob?.id ?? null);
      setSearchError(null);
      setSelectedRank(null);
      setStatus(`Geöffnet: ${p.title}`);
    } catch (e) {
      setError(describeError(e));
    }
  }

  /** Wechsel der aktiven Variante o. Ä.: Arbeitszustand übernehmen, Zeitfelder nachführen. */
  function applyScenarioChange(change: (p: typeof plan) => typeof plan) {
    try {
      const next = change({ ...plan, demVersion });
      setPlan(next);
      setSunLevelsText(levelsText(next.sunLevels));
      setLocalTime(utcToLocalSeconds(next.utc));
      setError(null);
    } catch (e) {
      setError(describeError(e));
    }
  }

  async function removeProject(id: string) {
    try {
      await deleteProject(id);
      setProjects(await listProjects());
    } catch (e) {
      setError(describeError(e));
    }
  }

  // Geprüftes Projekt aus dem Arbeitszustand (Varianten, Einsätze); null, solange es ungültig ist.
  const project = useMemo(() => {
    try {
      return buildProject({ ...plan, demVersion });
    } catch {
      return null;
    }
  }, [plan, demVersion]);

  /** «Variante aus Foto» (CAM-003): Felder zeigen, nach Bestätigung neue Variante erzeugen und aktiv setzen. */
  const planFromPhotoConfirmed = async (sessionId: string, photoId: string) => {
    let base;
    try {
      base = buildProject({ ...plan, demVersion });
    } catch (e) {
      setError(`Projekt ungültig: ${describeError(e)}`);
      return;
    }
    const r = planFromPhoto(base, sessionId, photoId, allProfiles, findProfile);
    if ("error" in r) {
      setError(r.error);
      return;
    }
    const label = r.project.scenarios.find((x) => x.id === r.scenarioId)?.label ?? "";
    const ok = await layout.confirm({
      title: "Variante aus Foto erzeugen?",
      ok: "Variante erzeugen",
      body: (
        <>
          <p>
            Neue Variante «{label}» (wird aktiv). Bestehende Varianten, Standorte und Kamera-Kombinationen bleiben unverändert; das Foto wird der neuen
            Variante zugeordnet, seine EXIF-Werte bleiben.
          </p>
          <table className="bodies">
            <tbody>
              {r.fields.map((f) => (
                <tr key={f.field}>
                  <td>{f.field}</td>
                  <td>{f.value}</td>
                  <td className={f.source === "VARIANTE" ? "error" : "muted"}>
                    {PLAN_SOURCE_TEXT[f.source]}
                    {f.note ? ` · ${f.note}` : ""}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {r.notes.length > 0 && <p className="notice">{r.notes.join(" ")}</p>}
        </>
      ),
    });
    if (ok) setPlan((cur) => applyProject(cur, r.project));
  };

  const s = sceneRes?.value;

  /** Angaben für den PDF-Bericht (PRJ-002) aus dem Arbeitsstand und dem Sucherbild. */
  function reportInput(scene: Scene): ReportInput {
    const o = activeObserver(plan);
    const t = viewTarget(plan);
    const cell = comparison?.cells.find((c) => plan.observers[c.observerIndex]?.id === o?.id && plan.targets[c.targetIndex]?.id === t?.id);
    const m = cell?.measurement ?? null;
    const scenario = plan.base?.scenarios.find((x) => x.id === plan.scenarioId);
    return {
      plan,
      scenarioLabel: scenario?.label ?? null,
      observer: o,
      target: t,
      measurement: m
        ? { distanceM: m.geodesicDistanceM, azimuthDeg: m.azimuthDeg, elevationDeg: m.elevationApparentDeg, visible: cell?.visible ?? null }
        : null,
      rig: {
        label: plan.rig.label,
        focalLengthMm: scene.fieldOfView.frame.focalLengthMm,
        hFovDeg: scene.fieldOfView.horizontalDeg,
        vFovDeg: scene.fieldOfView.verticalDeg,
      },
      pointing: scene.pointing,
      bodies: scene.bodies,
      planets: scene.planets?.planets ?? [],
      sources: scenario?.sourceVersions ?? {},
      createdUtc: nowUtc(),
    };
  }

  /** Neue Standorte und Ziele aus GPX/KML; Geländehöhe danach aus dem Höhenmodell. */
  function addImportedPoints(observers: ObserverState[], targets: TargetState[]) {
    setPlan((cur) => ({
      ...cur,
      observers: [...cur.observers, ...observers],
      targets: [...cur.targets, ...targets],
      activeObserverId: cur.activeObserverId ?? observers[0]?.id ?? null,
      viewTargetId: cur.viewTargetId ?? targets[0]?.id ?? null,
    }));
    for (const o of observers)
      void terrainHeight(o.latitudeDeg, o.longitudeDeg)
        .then((g) => updateObserver(o.id, { groundM: g }))
        .catch(() => undefined);
    for (const t of targets)
      void terrainHeight(t.latitudeDeg, t.longitudeDeg)
        .then((g) => updateTarget(t.id, { groundM: g }))
        .catch(() => undefined);
  }
  // Sucher (G1–G3): Bedienung in ViewfinderPane; hier Zustand, Bedienungen und Begrenzungen.
  // Gewählte Brennweite geändert: Umgebung nur behalten, wenn sie noch kürzer ist.
  useEffect(() => {
    setWideFocal((cur) => (cur !== null && cur < plan.rig.focalLengthMm * 0.999 ? cur : null));
  }, [plan.rig.focalLengthMm]);
  const [crop, setCropState] = useState<Crop | null>(() => parseCrop(localStorage.getItem("photoplanner.crop")));
  const [cropEditing, setCropEditing] = useState(false);
  const setCrop = (c: Crop | null) => {
    setCropState(c);
    if (c) localStorage.setItem("photoplanner.crop", JSON.stringify(c));
    else localStorage.removeItem("photoplanner.crop");
  };
  const frameAspect = s ? s.fieldOfView.frame.widthMm / s.fieldOfView.frame.heightMm : 1.5;
  const shownCrop = crop ? fitCrop(crop, frameAspect) : null;
  const r2 = (v: number) => Math.round(v * 100) / 100;
  const vfState: ViewfinderState = {
    scene: s ?? null,
    credit: terrainCredit(sceneRes?.sources),
    wide: wideRes,
    sceneOffset,
    planOffset: plan.offset,
    rollDeg: plan.rig.rollDeg,
    focalMm: plan.rig.focalLengthMm,
    wideFocal,
    crop,
    cropEditing,
    guides,
    busy,
    cropText: s && shownCrop ? cropText(shownCrop, s, plan.rig, allProfiles) : null,
  };
  /** Kalibriertes Foto (VIS-005): Sucher auf dessen Blickrichtung, Kamerasatz auf Brennweite, Roll und Format. */
  const applyAlignment = (a: Alignment) => {
    if (!s || !sceneOffset) return;
    startFollow(null);
    setPlan((cur) => ({ ...cur, rig: alignedRig(cur.rig, a), offset: offsetFor(s.pointing, sceneOffset, a, 6) }));
    if (a.utc) setUtc(a.utc);
  };
  const vfActions: ViewfinderActions = {
    move: (dAz, dEl) => {
      if (!s || !sceneOffset) return;
      // Der Kern rechnet nur Neigungen von −89° bis 89° (sonst kein Bild): Schwenk-Neigung relativ zur Grundrichtung
      // so begrenzen, dass die gesamte Neigung in diesem Bereich bleibt.
      const baseEl = s.pointing.elevationDeg - sceneOffset.el;
      const lo = -EL_LIMIT - baseEl;
      const hi = EL_LIMIT - baseEl;
      setPlan((cur) => ({
        ...cur,
        offset: { az: r2(wrap180(cur.offset.az + dAz)), el: r2(Math.max(lo, Math.min(hi, cur.offset.el + dEl))) },
      }));
    },
    roll: (d) => setPlan((cur) => ({ ...cur, rig: { ...cur.rig, rollDeg: r2(wrap180(cur.rig.rollDeg + d)) } })),
    setCrop,
    setCropEditing,
    setWideFocal,
  };
  const [vfFull, setVfFull] = useState(false);
  useEffect(() => {
    if (!vfFull) return;
    const key = (e: KeyboardEvent) => e.key === "Escape" && setVfFull(false);
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [vfFull]);
  const splitDrag = useRef<{ id: number; y: number; vh: number } | null>(null);
  const sideDrag = useRef<{ id: number; x: number; px: number } | null>(null);
  const obs = activeObserver(plan);
  const vt = viewTarget(plan);
  const obsTile = tileAt(dem, obs);
  const outside =
    dem && dem.tiles.length > 0 && !dem.loading
      ? [...plan.observers, ...plan.targets].filter((p) => !tileAt(dem, p)).map((p) => p.label)
      : [];
  const sightLines: SightLine[] = obs
    ? plan.targets.map((t, ti) => {
        const oi = plan.observers.findIndex((o) => o.id === obs.id);
        const cell = comparison?.cells.find((c) => c.observerIndex === oi && c.targetIndex === ti);
        return { from: obs, to: t, visible: cell?.visible ?? null };
      })
    : [];
  const bodies = s?.bodies ?? [];
  const panoramaTargets: PanoramaTarget[] = obs
    ? plan.targets.flatMap((t, ti) => {
        const oi = plan.observers.findIndex((o) => o.id === obs.id);
        const m = comparison?.cells.find((c) => c.observerIndex === oi && c.targetIndex === ti)?.measurement;
        return m ? [{ label: t.label, azimuthDeg: m.azimuthDeg, elevationDeg: m.elevationApparentDeg }] : [];
      })
    : [];
  /** Richtet den Sucher auf einen Azimut aus (Schwenk relativ zur Ausrichtung auf Ziel bzw. Mond). */
  const aim = (azimuthDeg: number) => {
    if (!s) return;
    const base = s.pointing.azimuthDeg - plan.offset.az;
    const az = ((((azimuthDeg - base) % 360) + 540) % 360) - 180;
    setPlan((cur) => ({ ...cur, offset: { ...cur.offset, az: Math.round(az * 10) / 10 } }));
  };
  const warnings = useMemo(
    () => [...(sceneRes?.warnings ?? []), ...(los?.warnings ?? [])].filter((w, i, a) => a.findIndex((x) => x.code === w.code) === i),
    [sceneRes, los],
  );

  // Karte (Hauptfenster und gelöstes Kartenfenster gleich): Zustand zum Anzeigen, Rückrufe zum Bedienen.
  const coverage = useMemo(() => coverageAreas(offStatus?.packages ?? []), [offStatus]);
  const mapState: MapAreaState = {
    coverage,
    basemapMode,
    consent: mapConsent,
    onlineLayers,
    basemap: offStatus
      ? { basemapBounds: offStatus.basemapBounds, basemapMaxZoom: offStatus.basemapMaxZoom, glyphs: offStatus.glyphs }
      : null,
    search: {
      area: searchForm.mode === "LOCATIONS" ? searchForm.area : [],
      exclusions: searchForm.mode === "LOCATIONS" ? searchForm.exclusions : [],
      candidates:
        searchResult?.value.mode === "LOCATIONS" ? searchResult.value.candidates.map((c) => ({ ...c.observer, rank: c.rank })) : [],
      selectedRank,
    },
    observers: plan.observers,
    targets: plan.targets,
    shapes: mapShapes(shapesOfProject(shapes, plan.projectId), shapeDraft),
    activeObserverId: obs?.id ?? null,
    viewTargetId: vt?.id ?? null,
    sightLines: plan.layers.sightLines ? sightLines : [],
    cone:
      plan.layers.sightLines && obs && s
        ? { origin: obs, azimuthDeg: s.pointing.azimuthDeg, horizontalFovDeg: s.fieldOfView.horizontalDeg, radiusM: s.target?.distanceM ?? 10_000 }
        : null,
    bodies,
    tiles: dem?.tiles ?? [],
    layers: plan.layers,
    restore: { key: restore.key, view: plan.map ?? restore.view },
    pluginFeatures: pluginMap,
  };
  const mapActions: MapAreaActions = {
    onConsent: () => {
      localStorage.setItem(MAP_CONSENT_KEY, "yes");
      setMapConsent(true);
    },
    onOnlineLayer: (id, on) => setOnlineLayers((cur) => setOnlineLayer(localStorage, cur, id, on)),
    onBounds: setMapBounds,
    onLayersChange: (layers) => setPlan((cur) => ({ ...cur, layers })),
    onViewChange: (map) => setPlan((cur) => ({ ...cur, map })),
    onPick: (p) => void pick(p),
    onMove: (kind, id, p) => void movePoint(kind, id, p),
  };

  // G3: gelöste Fenster. Beim Start die zuletzt gelösten wieder öffnen.
  const [panes, setPanes] = useState<PaneKind[]>(() => (inTauri() ? readPanePrefs().open : []));
  const detached = (k: PaneKind) => panes.includes(k);
  const markPane = useCallback((k: PaneKind, open: boolean) => {
    writePanePrefs(withOpen(readPanePrefs(), k, open));
    setPanes((cur) => (open ? [...cur.filter((x) => x !== k), k] : cur.filter((x) => x !== k)));
  }, []);
  const detach = useCallback(
    (k: PaneKind, at?: { x: number; y: number }) => {
      if (!inTauri()) return;
      markPane(k, true);
      void openPane(k, () => markPane(k, false), at);
    },
    [markPane],
  );
  const reattach = (k: PaneKind) => {
    void closePane(k);
    markPane(k, false);
  };
  useEffect(() => {
    if (!inTauri()) return;
    for (const k of readPanePrefs().open) void openPane(k, () => markPane(k, false));
  }, [markPane]);
  const paneStates: PaneStates = {
    viewfinder: vfState,
    los: {
      title: `Sichtlinie${obs && vt ? ` ${obs.label} → ${vt.label}` : ""}`,
      summary: los
        ? `${los.value.visible ? "Ziel sichtbar" : "Ziel verdeckt"} · ${fmt(los.value.distanceM / 1000)} km · Azimut ${fmt(los.value.azimuthDeg)}° · Höhenwinkel ${fmt(los.value.elevationApparentDeg)}°`
        : null,
      visible: los?.value.visible ?? false,
      los: los?.value ?? null,
    },
    horizon: mask
      ? {
          mask: mask.value,
          obstacles: obstacleHor?.value ?? null,
          events: events?.value ?? null,
          bodies: s && sceneUtc === plan.utc ? s.bodies : null,
          targets: panoramaTargets,
          view: s
            ? {
                azimuthDeg: s.pointing.azimuthDeg,
                elevationDeg: s.pointing.elevationDeg,
                horizontalDeg: s.fieldOfView.horizontalDeg,
                verticalDeg: s.fieldOfView.verticalDeg,
              }
            : null,
          milkyWay: mwShow.band ? (mwRes?.value.arch ?? null) : null,
          grid: mwShow.grid ? (mwGrid?.grid ?? null) : null,
          planets: s && sceneUtc === plan.utc ? (s.planets?.planets ?? null) : null,
        }
      : null,
    timeline: events ? { events: events.value, utc: plan.utc, bodies: s && sceneUtc === plan.utc ? s.bodies : null } : null,
    scene: {
      camera: obs ? groundPoint(obs, obs.cameraHeightM) : null,
      refraction: plan.refraction,
      scene: s ? { bodies: s.bodies, pointing: s.pointing, fieldOfView: s.fieldOfView } : null,
      hasDem: !!obsTile,
      texture: { available: basemapMode === "online", consent: onlineLayers.aerial.consent },
      obstacles: obstacleOptions,
      lines: shapesOfProject(shapes, plan.projectId).filter((x) => x.kind === "line"),
    },
    photo: {
      camera: obs ? groundPoint(obs, obs.cameraHeightM) : null,
      cameraLabel: obs?.label ?? "",
      rig: plan.rig,
      refraction: plan.refraction,
      targets: plan.targets.map((t) => ({ id: t.id, label: t.label, latitudeDeg: t.latitudeDeg, longitudeDeg: t.longitudeDeg, groundM: t.groundM })),
      utc: plan.utc,
      timeZone: DISPLAY_TIME_ZONE,
      saved: plan.photoOverlay,
      projectKey: `${plan.projectId}:${openCount}`,
    },
    map: mapState,
    weather: {
      location: obs ? { latitudeDeg: obs.latitudeDeg, longitudeDeg: obs.longitudeDeg } : null,
      utc: plan.utc,
      cameraHeightM: obs?.cameraHeightM ?? 0,
      viewAzimuthDeg: calcPointing ? calcPointing.azimuthDeg : null,
    },
  };
  // Daten an die gelösten Fenster schicken, sobald sie sich ändern (und wenn ein Fenster «bereit» meldet).
  const [readyTick, setReadyTick] = useState(0);
  const sentRef = useRef<Partial<Record<PaneKind, string>>>({});
  useEffect(() => {
    for (const k of panes) {
      const json = JSON.stringify(paneStates[k]);
      if (sentRef.current[k] === json) continue;
      sentRef.current[k] = json;
      sendState(k, paneStates[k]);
    }
  });
  // Bedienungen aus den Fenstern (immer mit den neuesten Funktionen dieses Renders).
  const actionRef = useRef<(k: PaneKind, a: PaneAction) => void>(() => {});
  actionRef.current = (_k, a) => {
    switch (a.type) {
      case "move":
        return vfActions.move(a.dAz, a.dEl);
      case "roll":
        return vfActions.roll(a.d);
      case "crop":
        return setCrop(a.crop);
      case "cropEditing":
        return setCropEditing(a.on);
      case "wideFocal":
        return setWideFocal(a.f);
      case "aim":
        return aim(a.az);
      case "setUtc":
        return setUtc(a.utc);
      case "textureConsent":
        return setOnlineLayers((cur) => grantConsent(localStorage, cur, "aerial"));
      case "mapConsent":
        return mapActions.onConsent();
      case "mapOnlineLayer":
        return mapActions.onOnlineLayer(a.id, a.on);
      case "mapBounds":
        return mapActions.onBounds(a.bounds);
      case "mapLayers":
        return mapActions.onLayersChange(a.layers);
      case "photoApply":
        return applyAlignment(a.alignment);
      case "photoOverlay":
        return setPlan((cur) => ({ ...cur, photoOverlay: a.overlay }));
      case "mapView":
        return mapActions.onViewChange(a.view);
      case "mapPick":
        return mapActions.onPick(a.point);
      case "mapMove":
        return mapActions.onMove(a.kind, a.id, a.point);
      case "step":
        return void step(a.step, a.dir);
    }
  };
  useEffect(() => {
    let offA = () => {};
    let offR = () => {};
    void listenHere<{ kind: PaneKind; action: PaneAction }>("pane-action", ({ kind, action }) => actionRef.current(kind, action)).then((u) => (offA = u));
    void listenHere<{ kind: PaneKind }>("pane-ready", ({ kind }) => {
      delete sentRef.current[kind];
      setReadyTick((t) => t + 1);
    }).then((u) => (offR = u));
    return () => {
      offA();
      offR();
    };
  }, []);
  void readyTick;
  /** Kopfzeile einer Ansicht: über den Rand des Hauptfensters ziehen löst sie an dieser Stelle (G3). */
  const headDrag = useRef<{ id: number } | null>(null);
  const headBind = (k: PaneKind): React.HTMLAttributes<HTMLDivElement> =>
    inTauri()
      ? {
          title: "Kopfzeile über den Rand des Fensters ziehen: als eigenes Fenster lösen",
          onPointerDown: (e) => {
            if (e.button !== 0 || (e.target instanceof Element && e.target.closest("button, select, input, label"))) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            headDrag.current = { id: e.pointerId };
          },
          onPointerUp: (e) => {
            if (headDrag.current?.id !== e.pointerId) return;
            headDrag.current = null;
            if (outsideWindow(e.clientX, e.clientY, window.innerWidth, window.innerHeight)) detach(k, { x: e.screenX - 60, y: e.screenY - 16 });
          },
          onPointerCancel: () => {
            headDrag.current = null;
          },
        }
      : {};
  const detachButton = (k: PaneKind) =>
    inTauri() ? (
      <button type="button" className="detach" title={`${PANE_TITLE[k]} als eigenes Fenster öffnen`} onClick={() => detach(k)}>
        ↗ Eigenes Fenster
      </button>
    ) : null;
  const detachedNote = (k: PaneKind) => (
    <p className="muted detached-note">
      {PANE_TITLE[k]} ist in einem eigenen Fenster.{" "}
      <button type="button" onClick={() => reattach(k)}>
        Zurückholen
      </button>
    </p>
  );

  const bothDetached = detached("viewfinder") && detached("los");
  const ws = layout.prefs.workspace;
  const mapShown = ws === "plan" || ws === "search";
  /** Trennlinie ziehen: Höhe der Karte bzw. von Sucher/Sichtlinie in Prozent der Fensterhöhe. */
  const splitter = (pane: "map" | "viewer") => ({
    onPointerDown: (e: React.PointerEvent<HTMLDivElement>) => {
      e.currentTarget.setPointerCapture(e.pointerId);
      splitDrag.current = { id: e.pointerId, y: e.clientY, vh: pane === "map" ? layout.prefs.mapVh : layout.prefs.viewerVh };
    },
    onPointerMove: (e: React.PointerEvent<HTMLDivElement>) => {
      const d = splitDrag.current;
      if (!d || d.id !== e.pointerId || window.innerHeight <= 0) return;
      layout.setPaneHeight(pane, d.vh + ((e.clientY - d.y) / window.innerHeight) * 100);
    },
    onPointerUp: (e: React.PointerEvent<HTMLDivElement>) => {
      if (splitDrag.current?.id === e.pointerId) splitDrag.current = null;
    },
    onPointerCancel: () => {
      splitDrag.current = null;
    },
  });

  return (
    <div className="app">
      <header className="topbar">
        <button
          type="button"
          className="icon"
          aria-label={layout.prefs.sidebarHidden ? "Seitenleiste einblenden" : "Seitenleiste ausblenden"}
          title={layout.prefs.sidebarHidden ? "Seitenleiste einblenden" : "Seitenleiste ausblenden"}
          onClick={layout.toggleSidebar}
        >
          {layout.prefs.sidebarHidden ? "⇥" : "⇤"}
        </button>
        <h1>PhotoPlanner Pro</h1>
        <nav className="workspaces" aria-label="Arbeitsbereiche">
          {WORKSPACES.map(([id, label, title]) => (
            <button
              key={id}
              type="button"
              className={ws === id ? "active" : undefined}
              aria-current={ws === id ? "page" : undefined}
              title={title}
              onClick={() => layout.setWorkspace(id)}
            >
              {label}
            </button>
          ))}
        </nav>
        <span className="muted topbar-status" title={status}>
          {status}
        </span>
      </header>
      <div
        className={layout.prefs.sidebarHidden ? "layout no-sidebar" : "layout"}
        style={layout.prefs.sidebarHidden ? undefined : { gridTemplateColumns: `${layout.prefs.sidebarPx}px 6px minmax(0, 1fr)` }}
      >
      <aside className="sidebar" hidden={layout.prefs.sidebarHidden}>

        <section {...fold("project")}>
          <h2>
            <FoldToggle id="project" label="Projekt" />
            Projekt
          </h2>
          <label>
            Titel
            <input value={plan.title} onChange={(e) => setPlan({ ...plan, title: e.target.value })} />
          </label>
          <details className="more-fields" open={moreOpen} onToggle={(e) => setMoreOpen(e.currentTarget.open)}>
            <summary>Mehr Angaben (Ordner, Favorit, Kategorie, Tags, Notizen)</summary>
          <div className="row">
            <label>
              Ordner
              <input
                value={folderText}
                placeholder="z. B. Landschaft/Berner Oberland"
                onChange={(e) => setFolderText(e.target.value)}
                onBlur={() => {
                  const r = parseFolder(folderText);
                  if (r.error) setError(r.error);
                  else {
                    setPlan((cur) => ({ ...cur, folder: r.folder }));
                    setFolderText(r.folder ?? "");
                  }
                }}
              />
            </label>
            <label className="check" title="Favorit">
              <input type="checkbox" checked={plan.favorite} onChange={(e) => setPlan({ ...plan, favorite: e.target.checked })} /> ★ Favorit
            </label>
          </div>
          <div className="row">
            <label>
              Kategorie
              <input
                value={plan.category ?? ""}
                placeholder="z. B. Mond, Astro"
                maxLength={200}
                onChange={(e) => setPlan({ ...plan, category: e.target.value.trim() ? e.target.value : null })}
              />
            </label>
            <label>
              Tags
              <input
                value={tagsText}
                placeholder="mit Komma getrennt"
                onChange={(e) => setTagsText(e.target.value)}
                onBlur={() => {
                  const tags = parseTags(tagsText);
                  setPlan((cur) => ({ ...cur, tags }));
                  setTagsText(tags.join(", "));
                }}
              />
            </label>
          </div>
          <label>
            Notizen
            <textarea rows={2} value={plan.description} maxLength={20000} onChange={(e) => setPlan({ ...plan, description: e.target.value })} />
          </label>
          </details>
          <div className="row">
            <button type="button" onClick={() => void save()}>
              Speichern
            </button>
            <button
              type="button"
              onClick={() => {
                const p = newPlan();
                setPlan({ ...p, map: plan.map, layers: plan.layers });
                setFolderText("");
                setTagsText("");
                setSunLevelsText("");
                setLocalTime(utcToLocalSeconds(p.utc));
                setSearchForm(defaultForm(utcToLocalSeconds(p.utc).slice(0, 10)));
                setSearchResult(null);
                setViewedJobId(null);
                setSelectedRank(null);
              }}
            >
              Neu
            </button>
          </div>
          <ProjectBrowser
            projects={projects}
            activeId={plan.projectId}
            onOpen={(id) => void openProject(id)}
            onDelete={(p) =>
              void layout
                .confirm({
                  title: "Projekt löschen?",
                  ok: "Projekt löschen",
                  danger: true,
                  body: (
                    <p>
                      «{p.title}»{p.sessions ? ` mit ${p.sessions === 1 ? "einem Einsatz" : `${p.sessions} Einsätzen`}` : ""} wird in den Papierkorb gelegt und lässt sich dort wiederherstellen (siehe «Sicherung und Sync»). Fotodateien
                      bleiben unberührt.
                    </p>
                  ),
                })
                .then((ok) => {
                  if (ok) void removeProject(p.id);
                })
            }
          />
        </section>

        <section {...fold("points")}>
          <h2>
            <FoldToggle id="points" label="Standorte und Ziele" />
            Standorte und Ziele
          </h2>
          <PlaceSearch onShow={showOnMap} onAdd={(k, p, label) => void addPlace(k, p, label)} version={placesVersion} />
          <div className="row" role="radiogroup" aria-label="Kartenklick">
            {(
              [
                ["observer", "+ Standort"],
                ["target", "+ Ziel"],
                ["none", "nur ansehen"],
              ] as const
            ).map(([m, text]) => (
              <label key={m} className="radio">
                <input type="radio" checked={pickMode === m} disabled={shapeDraft !== null} onChange={() => setPickMode(m)} />
                {text}
              </label>
            ))}
          </div>
          <p className="muted">Kartenklick fügt einen Punkt hinzu; Koordinaten lassen sich auch von Hand eingeben.</p>
          <h3>Standorte</h3>
          <ul className="points">
            {plan.observers.map((o) => (
              <li key={o.id} className={o.id === obs?.id ? "active" : ""}>
                <div className="head">
                  <input
                    type="radio"
                    name="active-observer"
                    aria-label={`${o.label} aktiv`}
                    title="aktiver Standort (Sucher, Sichtlinie)"
                    checked={o.id === obs?.id}
                    onChange={() => setPlan({ ...plan, activeObserverId: o.id })}
                  />
                  <input type="text" aria-label="Name" value={o.label} onChange={(e) => updateObserver(o.id, { label: e.target.value })} />
                  <button type="button" className="link" aria-label={`${o.label} merken`} title="Ort merken" onClick={() => keepPlace(o)}>
                    ☆
                  </button>
                  <button
                    type="button"
                    className="link danger"
                    aria-label={`${o.label} entfernen`}
                    onClick={() => setPlan({ ...plan, observers: plan.observers.filter((x) => x.id !== o.id) })}
                  >
                    ×
                  </button>
                </div>
                <PointFields point={o} onChange={(p) => updateObserver(o.id, { ...p, groundM: null })} />
                <label>
                  Kamerahöhe über Grund [m]
                  <input
                    type="number"
                    min={0}
                    max={500}
                    step={0.1}
                    value={o.cameraHeightM}
                    onChange={(e) => updateObserver(o.id, { cameraHeightM: Number(e.target.value) })}
                  />
                </label>
              </li>
            ))}
          </ul>
          <button
            type="button"
            onClick={() => {
              const id = crypto.randomUUID();
              const ref = obs ?? { latitudeDeg: 46.6122, longitudeDeg: 7.9416 };
              setPlan({
                ...plan,
                observers: [
                  ...plan.observers,
                  { id, label: `Standort ${plan.observers.length + 1}`, latitudeDeg: ref.latitudeDeg, longitudeDeg: ref.longitudeDeg, cameraHeightM: 1.6, groundM: null },
                ],
                activeObserverId: id,
              });
            }}
          >
            Standort von Hand
          </button>
          <h3>Ziele</h3>
          <ul className="points">
            <li className={vt === null ? "active" : ""}>
              <label className="check">
                <input type="radio" name="view-target" checked={vt === null} onChange={() => setPlan({ ...plan, viewTargetId: null, offset: { az: 0, el: 0 } })} />
                Sucher auf den Mond ausrichten
              </label>
            </li>
            {plan.targets.map((t) => (
              <li key={t.id} className={t.id === vt?.id ? "active" : ""}>
                <div className="head">
                  <input
                    type="radio"
                    name="view-target"
                    aria-label={`${t.label} im Sucher`}
                    title="Ziel im Sucher"
                    checked={t.id === vt?.id}
                    onChange={() => setPlan({ ...plan, viewTargetId: t.id, offset: { az: 0, el: 0 } })}
                  />
                  <input type="text" aria-label="Name" value={t.label} onChange={(e) => updateTarget(t.id, { label: e.target.value })} />
                  <button type="button" className="link" aria-label={`${t.label} merken`} title="Ort merken" onClick={() => keepPlace(t)}>
                    ☆
                  </button>
                  <button
                    type="button"
                    className="link danger"
                    aria-label={`${t.label} entfernen`}
                    onClick={() =>
                      setPlan({
                        ...plan,
                        targets: plan.targets.filter((x) => x.id !== t.id),
                        viewTargetId: plan.viewTargetId === t.id ? null : plan.viewTargetId,
                      })
                    }
                  >
                    ×
                  </button>
                </div>
                <PointFields point={t} onChange={(p) => updateTarget(t.id, { ...p, groundM: null })} />
              </li>
            ))}
          </ul>
          <button
            type="button"
            onClick={() => {
              const id = crypto.randomUUID();
              const ref = obs ?? { latitudeDeg: 46.5775, longitudeDeg: 8.0053 };
              setPlan({
                ...plan,
                targets: [
                  ...plan.targets,
                  { id, label: `Ziel ${plan.targets.length + 1}`, latitudeDeg: ref.latitudeDeg, longitudeDeg: ref.longitudeDeg, groundM: null },
                ],
              });
            }}
          >
            Ziel von Hand
          </button>
        </section>

        <ShapesPanel
          draft={shapeDraft}
          onDraft={editShape}
          saved={shapes}
          onSaved={setShapes}
          onShow={showOnMap}
          version={libraryVersion}
          projectId={plan.projectId}
          projects={projects}
        />
        <section {...fold("time")}>
          <h2>
            <FoldToggle id="time" label="Zeit" />
            Zeit ({DISPLAY_TIME_ZONE})
          </h2>
          <input type="datetime-local" step={1} value={localTime} onChange={(e) => void applyLocalTime(e.target.value)} />
          <p className="muted">UTC: {plan.utc}</p>
          <label>
            Eigene Sonnenhöhen [°]
            <input
              type="text"
              placeholder="z. B. 3; 10; -2,5"
              value={sunLevelsText}
              onChange={(e) => {
                setSunLevelsText(e.target.value);
                const parsed = parseLevels(e.target.value);
                if (!parsed.error) setPlan((cur) => ({ ...cur, sunLevels: parsed.levels }));
              }}
            />
          </label>
          {sunLevels.error ? (
            <p className="error">{sunLevels.error}</p>
          ) : (
            <p className="muted">Mittelpunkt der Sonne, ohne Refraktion; erscheinen in Zeitleiste und Tagesereignissen und werden im Projekt gespeichert.</p>
          )}
        </section>


        <CameraPanel
          rig={plan.rig}
          combos={[plan.rig, ...plan.otherRigs]}
          profiles={allProfiles}
          find={findProfile}
          fov={fovRes}
          calc={plan.photoCalc}
          onCalcChange={(photoCalc) => setPlan((cur) => ({ ...cur, photoCalc }))}
          onSelectCombo={(id) =>
            setPlan((cur) => {
              const i = cur.otherRigs.findIndex((r) => r.id === id);
              const next = cur.otherRigs[i];
              if (!next) return cur;
              // Die bisher aktive tritt an den Platz der gewählten (aktive steht immer zuerst).
              return { ...cur, rig: next, otherRigs: cur.otherRigs.map((r, j) => (j === i ? cur.rig : r)) };
            })
          }
          onAddCombo={() =>
            setPlan((cur) => {
              const copy = { ...structuredClone(cur.rig), id: crypto.randomUUID() };
              return { ...cur, rig: copy, otherRigs: [...cur.otherRigs, cur.rig] };
            })
          }
          onRemoveCombo={() =>
            setPlan((cur) => {
              const [next, ...rest] = cur.otherRigs;
              return next ? { ...cur, rig: next, otherRigs: rest } : cur;
            })
          }
          onManage={() => layout.setWorkspace("settings")}
          onChange={(rig, used) =>
            setPlan((cur) => ({
              ...cur,
              rig,
              // Kopien der verwendeten Profile ins Projekt (bestehende Kopien gleicher ID werden ersetzt).
              equipment: [...cur.equipment.filter((e) => !used.some((u) => u.id === e.id)), ...used],
            }))
          }
        />

      </aside>
      {!layout.prefs.sidebarHidden && (
        <div
          className="sidebar-resizer"
          role="separator"
          aria-orientation="vertical"
          aria-label="Breite der Seitenleiste ändern"
          title="Ziehen: Breite der Seitenleiste ändern"
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            sideDrag.current = { id: e.pointerId, x: e.clientX, px: layout.prefs.sidebarPx };
          }}
          onPointerMove={(e) => {
            const d = sideDrag.current;
            if (d && d.id === e.pointerId) layout.setSidebarWidth(d.px + e.clientX - d.x);
          }}
          onPointerUp={() => (sideDrag.current = null)}
          onPointerCancel={() => (sideDrag.current = null)}
          onDoubleClick={() => layout.setSidebarWidth(320)}
        />
      )}

      <main className={`content ws-${ws}`}>
        <DueReminders due={due} onDismiss={(id) => void dismissReminder(id).then(refreshReminders)} />
        {dataHint && ws !== "settings" && (
          <p className="data-hint warnings" role="status">
            {dataHint} –{" "}
            <button type="button" className="link" onClick={() => layout.setWorkspace("settings")}>
              Einstellungen › Daten
            </button>
          </p>
        )}
        {ws === "plan" && plan.observers.length === 0 && (
          <section className="start-guide" aria-label="So beginnen Sie">
            <h2>So beginnen Sie</h2>
            <ol>
              <li>
                <strong>Standort wählen:</strong> auf der Karte klicken (links «+ Standort» gewählt), einen Ort im Feld «Ort, Gipfel oder Koordinate» suchen oder Koordinaten eingeben.
              </li>
              <li>
                <strong>Ziel wählen:</strong> «+ Ziel» wählen und den Berg oder Punkt anklicken, oder «Sucher auf den Mond ausrichten» gewählt lassen.
              </li>
              <li>
                <strong>Zeit einstellen:</strong> links im Abschnitt «Zeit» Datum und Uhrzeit wählen; Sucher und Sichtlinie folgen.
              </li>
            </ol>
            <p className="row">
              <button
                type="button"
                onClick={() => {
                  void addPlace("observer", { latitudeDeg: 46.6244, longitudeDeg: 8.0414 }, "Beispiel: Grindelwald");
                  void addPlace("target", { latitudeDeg: 46.5776, longitudeDeg: 8.0053 }, "Beispiel: Eiger");
                }}
              >
                Beispiel laden (Grindelwald → Eiger)
              </button>
              <span className="muted">Die Punkte lassen sich danach ändern oder löschen.</span>
            </p>
          </section>
        )}
        <div className="split" hidden={!mapShown}>
          <div className="split-map" style={{ height: `${layout.prefs.mapVh}vh` }}>
          {detached("map") ? (
            detachedNote("map")
          ) : (
            <>
              {inTauri() && <div className="map-tools">{detachButton("map")}</div>}
              <MapArea state={mapState} actions={mapActions} />
            </>
          )}

          </div>
          <div
            className="splitter"
            role="separator"
            aria-orientation="horizontal"
            aria-label="Trennlinie zwischen Karte und Sucher verschieben"
            title="Ziehen: Höhe der Karte ändern"
            {...splitter("map")}
          />
          <div className={`split-bottom ws-${ws}`} style={ws === "plan" && !bothDetached ? { height: `${layout.prefs.viewerVh}vh` } : undefined}>
            {ws === "plan" && (
              <div className="viewers">
                {detached("viewfinder") ? (
                  <div className="viewer vf-viewer detached-card">{detachedNote("viewfinder")}</div>
                ) : (
                  <div className={vfFull ? "viewer vf-viewer fullscreen" : "viewer vf-viewer"}>
                    <ViewfinderPane
                      state={vfState}
                      actions={vfActions}
                      headBind={headBind("viewfinder")}
                      headExtra={
                        <>
                          <button type="button" onClick={() => setVfFull((v) => !v)} title="Sucher über das ganze Fenster (Esc beendet)">
                            {vfFull ? "Vollbild beenden" : "Vollbild"}
                          </button>
                          {detachButton("viewfinder")}
                        </>
                      }
                    />
                  </div>
                )}
                {detached("los") ? (
                  <div className="viewer los-viewer detached-card">{detachedNote("los")}</div>
                ) : (
                  <LosPane state={paneStates.los} headBind={headBind("los")} headExtra={detachButton("los")} />
                )}
              </div>
            )}
            {ws === "search" && (
              <div className="split-scroll">
                <SearchPanel
                  form={searchForm}
                  onChange={setSearchForm}
                  targets={plan.targets}
                  observers={plan.observers.map((o) => ({ id: o.id, label: o.label }))}
                  observerLabel={obs?.label ?? null}
                  drawing={pickMode === "area" || pickMode === "exclusion" ? pickMode : null}
                  onDraw={draw}
                  running={viewedJob !== null && (viewedJob.state === "QUEUED" || viewedJob.state === "RUNNING")}
                  progress={
                    viewedJob
                      ? {
                          fraction: jobPercent(viewedJob, jobStatus) / 100,
                          phase:
                            viewedJob.state === "QUEUED"
                              ? "wartet"
                              : `Monat ${(jobStatus?.jobId === viewedJob.id ? jobStatus.chunkIndex : viewedJob.chunksDone) + 1}/${viewedJob.chunksTotal}${jobStatus?.jobId === viewedJob.id && jobStatus.phase ? ` · ${jobStatus.phase}` : ""}`,
                        }
                      : null
                  }
                  status={viewedJob ? `${viewedJob.label}: ${jobStatusText(viewedJob, jobStatus)}` : null}
                  result={searchResult}
                  error={searchError}
                  selectedRank={selectedRank}
                  onStart={() => void startSearch()}
                  onPause={() => viewedJob && void pauseSearchJob(viewedJob.id).then(refreshJobs)}
                  onCancel={() => viewedJob && void cancelSearchJob(viewedJob.id).then(refreshJobs)}
                  onRemind={(c, lead) => void remind(c, lead)}
                  onSelect={(c) => setSelectedRank(c.rank)}
                  onApply={applyCandidate}
                />
                <section className="panel" {...fold("searchJobs")}>
                  <h2>
                    <FoldToggle id="searchJobs" label="Suchaufträge" />
                    Suchaufträge {jobs.length > 0 && <span className="muted">· {jobs.length}</span>}
                  </h2>
                  {!layout.isFolded("searchJobs") && (
                    <JobsPanel
                      jobs={jobs}
                      status={jobStatus}
                      viewedId={viewedJobId}
                      onView={(id) => {
                        setViewedJobId(id);
                        setSelectedRank(null);
                      }}
                      onChanged={refreshJobs}
                      confirmDelete={(label) =>
                        layout.confirm({
                          title: "Suchauftrag löschen?",
                          ok: "Löschen",
                          danger: true,
                          body: <p>«{label}» und sein Ergebnis werden gelöscht. Projekte und Erinnerungen bleiben.</p>,
                        })
                      }
                    />
                  )}
                </section>
                <section className="panel" {...fold("reminders")}>
                  <h2>
                    <FoldToggle id="reminders" label="Erinnerungen" />
                    Erinnerungen {reminders.length > 0 && <span className="muted">· {reminders.filter((r) => !r.dismissedAt).length} offen</span>}
                  </h2>
                  {!layout.isFolded("reminders") && <RemindersPanel reminders={reminders} onChanged={refreshReminders} />}
                </section>

              </div>
            )}
          </div>
          {s && <ExportCopy scene={s} guides={guides} />}
          {ws === "plan" && !bothDetached && (
            <div
              className="splitter"
              role="separator"
              aria-orientation="horizontal"
              aria-label="Trennlinie unter Sucher und Sichtlinie verschieben"
              title="Ziehen: Höhe von Sucher und Sichtlinie ändern"
              {...splitter("viewer")}
            />
          )}
        </div>

        {ws === "plan" && (
          <>
          <section className="panel" {...fold("viewfinder")}>
              <h2>
                <FoldToggle id="viewfinder" label="Bildgestaltung" />
                Bildgestaltung: Ausrichtung, Himmel, Komposition und Export
              </h2>
              {!dem?.tiles.length && <p className="muted">Für Horizont und Sichtlinie zuerst eine Höhenkachel importieren.</p>}
              {obs && dem && dem.tiles.length > 0 && !dem.loading && !obsTile && (
                <p className="notice">
                  {obs.label} liegt ausserhalb der importierten Höhendaten. Horizont und Sichtlinie werden dort nicht berechnet; es wird
                  kein Gelände angenommen. Passende Kachel importieren oder Standort verschieben.
                </p>
              )}
              {s && (
                <>
                  <SettingsGroup title="Ausrichtung" hint="Blickrichtung, Roll und Folgen">
                  <div className="vf-fields">
                    <label>
                      Schwenk Azimut [°]
                      <input
                        type="number"
                        step={0.1}
                        value={plan.offset.az}
                        onChange={(e) => setPlan({ ...plan, offset: { ...plan.offset, az: Number(e.target.value) } })}
                      />
                    </label>
                    <label>
                      Neigung [°]
                      <input
                        type="number"
                        step={0.1}
                        value={plan.offset.el}
                        onChange={(e) => setPlan({ ...plan, offset: { ...plan.offset, el: Number(e.target.value) } })}
                      />
                    </label>
                    <label title="Drehung der Kamera um die optische Achse, von hinten gesehen; positiv = im Uhrzeigersinn (der Horizont erscheint dann rechts höher). −180° bis 180°.">
                      Drehung (Roll) [°]
                      <input
                        type="number"
                        step={0.5}
                        min={-180}
                        max={180}
                        value={plan.rig.rollDeg}
                        onChange={(e) => {
                          const v = Number(e.target.value);
                          if (Number.isFinite(v) && v >= -180 && v <= 180) setPlan((cur) => ({ ...cur, rig: { ...cur.rig, rollDeg: v } }));
                        }}
                      />
                    </label>
                  </div>
                  <div className="row">
                    <label title="Der Sucher bleibt beim Ändern der Zeit auf den Körper gerichtet. Schwenken von Hand beendet das Folgen.">
                      Folgen
                      <select value={follow ?? ""} onChange={(e) => startFollow((e.target.value || null) as FollowId | null)}>
                        <option value="">aus</option>
                        <option value="sun">Sonne</option>
                        <option value="moon">Mond</option>
                        {skyTarget && <option value="object">{skyTarget.label}</option>}
                        {planetOptions.show &&
                          PLANETS.map((b) => (
                            <option key={b} value={b}>
                              {BODY_NAMES[b]}
                            </option>
                          ))}
                        {skyObjectOptions.trackSatellite !== null && <option value="satellite">{s.skyObjects?.satellite?.name ?? "Satellit"}</option>}
                        {skyObjectOptions.comets.map((c) => (
                          <option key={c} value={`comet:${c}`}>
                            {c}
                          </option>
                        ))}
                      </select>
                    </label>
                    {follow && (followPosition(s, follow)?.elevationDeg ?? 0) < 0 && <span className="muted">unter dem Horizont</span>}
                  </div>
                  <p className="muted">
                    Blick {fmt(s.pointing.azimuthDeg)}° / {fmt(s.pointing.elevationDeg)}°{!s.horizonComplete && " · Horizont unvollständig (Höhendaten fehlen)"}
                  </p>
                  </SettingsGroup>
                  <SettingsGroup title="Komposition und Export" hint="Hilfslinien, Beschnitt, Bericht">
                  <CompositionSection
                    scene={s}
                    rig={plan.rig}
                    onRig={(rig) => setPlan((cur) => ({ ...cur, rig }))}
                    guides={guides}
                    onGuides={changeGuides}
                    onAim={(azimuthDeg, elevationDeg) =>
                      setPlan((cur) => ({ ...cur, offset: offsetFor(s.pointing, cur.offset, { azimuthDeg, elevationDeg }, 6) }))
                    }
                    targetLabel={vt?.label ?? null}
                    title={plan.title}
                    utc={plan.utc}
                    latitudeDeg={obs?.latitudeDeg ?? null}
                    longitudeDeg={obs?.longitudeDeg ?? null}
                    crop={shownCrop}
                    report={() => reportInput(s)}
                  />
                  </SettingsGroup>
                  <SettingsGroup title="Himmel und Planeten">
                  <SkyControls
                    options={skyOptions}
                    onOptions={changeSkyOptions}
                    target={skyTarget}
                    onTarget={setSkyTarget}
                    view={s.sky ?? null}
                    onAim={(azimuthDeg, elevationDeg) =>
                      setPlan((cur) => ({ ...cur, offset: offsetFor(s.pointing, cur.offset, { azimuthDeg, elevationDeg }) }))
                    }
                    objectWindow={objectWindow}
                    windowBusy={objectWindowBusy}
                    minElevationDeg={objectMinElevation}
                    onMinElevation={changeObjectMinElevation}
                    onPick={setUtc}
                    rigLabel={plan.rig.label}
                    astroTrail={trailFromAstro(
                      sectionValue((calcRes?.value.combos.find((x) => x.rigId === plan.rig.id) ?? calcRes?.value.combos[0])?.astro),
                    )}
                  />
                  <div className="row">
                    <label className="check" title="Planeten im Sucher und im Horizont 360° (AST-003)">
                      <input
                        type="checkbox"
                        checked={planetOptions.show}
                        onChange={(e) => changePlanetOptions({ ...planetOptions, show: e.target.checked })}
                      />{" "}
                      Planeten
                    </label>
                    <label title="Bahn eines Planeten ± 3 h im Sucher">
                      Bahn
                      <select
                        value={planetOptions.track ?? ""}
                        disabled={!planetOptions.show}
                        onChange={(e) => changePlanetOptions({ ...planetOptions, track: (e.target.value || null) as PlanetOptions["track"] })}
                      >
                        <option value="">keine</option>
                        {PLANETS.map((b) => (
                          <option key={b} value={b}>
                            {BODY_NAMES[b]}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>
                  </SettingsGroup>
                  <SettingsGroup title="Hindernisse" hint="Gebäude, Bewuchs, Oberfläche">
                  <ObstaclePanel options={obstacleOptions} onOptions={changeObstacleOptions} view={s.obstacles ?? null} />
                  </SettingsGroup>
                  <SettingsGroup title="Objektiv">
                  <div className="row">
                    <label
                      className="check"
                      title="Objektivprofil (VIS-002): radiale Verzeichnung aus den eigenen Werten des Objektivprofils. Gilt für alle Lagen im Sucher, für «… legen auf», den Export und den Bildwinkel im Rechner; Azimut und Höhe ändern sich nicht."
                    >
                      <input
                        type="checkbox"
                        disabled={!plan.rig.distortion}
                        checked={plan.rig.distortion?.enabled ?? false}
                        onChange={(e) =>
                          setPlan((cur) =>
                            cur.rig.distortion ? { ...cur, rig: { ...cur.rig, distortion: { ...cur.rig.distortion, enabled: e.target.checked } } } : cur,
                          )
                        }
                      />
                      Objektivprofil (Verzeichnung) anwenden
                    </label>
                    <span className="muted">
                      {distortionSummary(plan.rig)}
                      {plan.rig.distortion && !plan.rig.distortion.enabled ? " · aus (Lochkamera)" : ""}
                    </span>
                  </div>
                  </SettingsGroup>
                  <SettingsGroup title="Sonne und Mond: Sichtbarkeit">
                  <table className="bodies">
                    <thead>
                      <tr>
                        <th />
                        <th>Azimut</th>
                        <th>Höhe (scheinbar)</th>
                        <th>Gelände</th>
                        <th>Hindernis</th>
                        <th>Sicht</th>
                        <th>Refraktionsband</th>
                      </tr>
                    </thead>
                    <tbody>
                      {bodies.map((b) => (
                        <tr key={b.body}>
                          <td>{b.body === "sun" ? "Sonne" : "Mond"}</td>
                          <td>{fmt(b.azimuthDeg)}°</td>
                          <td>{fmt(b.elevationApparentDeg)}°</td>
                          <td>{fmt(b.terrainElevationDeg)}°</td>
                          <td>{obstacleCell(s.obstacles?.bodies.find((o) => o.body === b.body))}</td>
                          <td>{visibilityCell(b.visibility, s.obstacles?.bodies.find((o) => o.body === b.body))}</td>
                          <td className={bandText(b.visibility, b.visibilityBand).startsWith("unsicher") ? "warn" : ""}>
                            {bandText(b.visibility, b.visibilityBand)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  {sceneRes && <ResultDetails result={sceneRes} />}
                  </SettingsGroup>
                </>
              )}
            </section>


            <section className="panel" {...fold("scene3d")}>
              <h2>
                <FoldToggle id="scene3d" label="3D-Szene" />
                3D-Szene: Relief, Sonne und Mond{obs ? ` · ${obs.label}` : ""}
                {detachButton("scene")}
              </h2>
              {!layout.isFolded("scene3d") && detached("scene") && detachedNote("scene")}
              {!layout.isFolded("scene3d") && !detached("scene") && (
                <Terrain3DPanel
                  camera={obs ? groundPoint(obs, obs.cameraHeightM) : null}
                  refraction={plan.refraction}
                  scene={s ?? null}
                  hasDem={!!obsTile}
                  texture={{ available: basemapMode === "online", consent: onlineLayers.aerial.consent }}
                  obstacles={obstacleOptions}
                  lines={shapesOfProject(shapes, plan.projectId).filter((x) => x.kind === "line")}
                  onTextureConsent={() => setOnlineLayers((cur) => grantConsent(localStorage, cur, "aerial"))}
                />
              )}
            </section>

            <section className="panel" {...fold("los")}>
              <h2>
                <FoldToggle id="los" label="Sichtlinie: Einzelheiten" />
                Sichtlinie: Einzelheiten{obs && vt ? ` ${obs.label} → ${vt.label}` : ""}
              </h2>
              {los ? (
                <>
                  {los.value.obstacles && (
                    <p className={los.value.obstacles.blocked ? "error" : "notice"}>
                      Gebäude, Bewuchs, Oberfläche: {los.value.obstacles.statement}
                    </p>
                  )}
                  <p className="muted">
                    Kleinste Freiheit {fmt(los.value.minClearanceM, 1)} m bei {fmt(los.value.minClearanceDistanceM / 1000)} km
                    {los.value.firstObstruction && ` · erste Abschattung bei ${fmt(los.value.firstObstruction.distanceM / 1000)} km`} · Refraktion
                    k = {fmt(los.value.refractionCoefficient)}
                  </p>
                  <table className="compare">
                    <thead>
                      <tr>
                        <th>Refraktion</th>
                        <th>k</th>
                        <th>Höhenwinkel</th>
                        <th>Kleinste Freiheit</th>
                        <th>Sicht</th>
                      </tr>
                    </thead>
                    <tbody>
                      {los.value.variants.map((v) => (
                        <tr key={v.id} className={v.id === "model" ? "current" : ""}>
                          <td>{VARIANT_TEXT[v.id]}</td>
                          <td>{fmt(v.terrainK)}</td>
                          <td>{fmt(v.elevationApparentDeg, 3)}°</td>
                          <td>{fmt(v.minClearanceM, 1)} m</td>
                          <td className={v.visible ? "ok" : "error"}>
                            {v.visible ? "frei" : `verdeckt ab ${fmt((v.firstObstructionDistanceM ?? 0) / 1000)} km`}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  <p className="muted">
                    Höhenmodell: {los.sources.map((x) => `${x.id} ${x.version}`).join(", ")}
                    {obsTile && ` · Raster ${fmt(obsTile.spacingNorthM, 1)} m × ${fmt(obsTile.spacingEastM, 1)} m`} · Abtastung{" "}
                    {fmt(los.value.sampleSpacingM, 1)} m
                  </p>
                  <ResultDetails result={los} />
                </>
              ) : (
                <p className="muted">Standort und Ziel (im Sucher) setzen.</p>
              )}
            </section>

            <section className="panel" {...fold("timeline")}>
              <h2>
                <FoldToggle id="timeline" label="Zeitleiste" />
                Zeitleiste {eventDate.split("-").reverse().join(".")} {eventsBusy && <span className="muted">· rechnet …</span>}
                {!detached("timeline") && detachButton("timeline")}
              </h2>
              {detached("timeline") ? (
                detachedNote("timeline")
              ) : events ? (
                <Timeline
                  events={events.value}
                  utc={plan.utc}
                  bodies={s && sceneUtc === plan.utc ? s.bodies : null}
                  onSet={setUtc}
                  onStep={(st, d) => void step(st, d)}
                />
              ) : (
                <p className="muted">Standort und Höhenkachel setzen.</p>
              )}
            </section>

            <section className="panel" {...fold("horizon")}>
              <h2>
                <FoldToggle id="horizon" label="Horizont" />
                Horizont 360°{obs ? ` · ${obs.label}` : ""} {maskBusy && <span className="muted">· rechnet …</span>}
                {!detached("horizon") && detachButton("horizon")}
              </h2>
              {mask ? (
                <>
                  {detached("horizon") ? (
                    detachedNote("horizon")
                  ) : (
                  <HorizonPanorama
                    mask={mask.value}
                    obstacles={obstacleHor?.value ?? null}
                    events={events?.value ?? null}
                    bodies={s && sceneUtc === plan.utc ? s.bodies : null}
                    targets={panoramaTargets}
                    view={
                      s
                        ? {
                            azimuthDeg: s.pointing.azimuthDeg,
                            elevationDeg: s.pointing.elevationDeg,
                            horizontalDeg: s.fieldOfView.horizontalDeg,
                            verticalDeg: s.fieldOfView.verticalDeg,
                          }
                        : null
                    }
                    milkyWay={mwShow.band ? (mwRes?.value.arch ?? null) : null}
                    grid={mwShow.grid ? (mwGrid?.grid ?? null) : null}
                    planets={s && sceneUtc === plan.utc ? (s.planets?.planets ?? null) : null}
                    skyObjects={s && sceneUtc === plan.utc ? (s.skyObjects ?? null) : null}
                    onAim={aim}
                  />
                  )}
                  <ResultDetails result={mask} />
                  <MilkyWayPanel
                    report={mwRes?.value ?? null}
                    quality={quality?.value ?? null}
                    showBand={mwShow.band}
                    showGrid={mwShow.grid}
                    onShow={(band, grid) => setMwShow({ band, grid })}
                    extent={mwUsedExtent}
                    isProposal={mwExtent === null}
                    onExtent={setMwExtent}
                    overlap={plan.photoCalc.panorama.overlap}
                    onOverlap={(overlap) => setPlan((cur) => ({ ...cur, photoCalc: { ...cur.photoCalc, panorama: { ...cur.photoCalc.panorama, overlap } } }))}
                    grid={mwShow.grid ? mwGrid : null}
                    gridError={mwShow.grid ? mwGridError : null}
                    camera={mwCamera}
                    onPick={setUtc}
                  />
                  {mwRes && mwOn && <ResultDetails result={mwRes} />}
                </>
              ) : (
                <p className="muted">Standort und Höhenkachel setzen.</p>
              )}
            </section>

          </>
        )}

        {ws === "sky" && (
          <>
            <section className="panel" {...fold("events")}>
              <h2>
                <FoldToggle id="events" label="Sonne und Mond" />
                Sonne und Mond am {eventDate.split("-").reverse().join(".")}
                {obs ? ` · ${obs.label}` : ""} {eventsBusy && <span className="muted">· rechnet …</span>}
              </h2>
              {events ? (
                <>
                  <SkyEvents events={events.value} moon={moon} onPick={setUtc} />
                  <ResultDetails result={events} />
                </>
              ) : (
                <p className="muted">Standort und Höhenkachel setzen.</p>
              )}
            </section>

            <section className="panel" {...fold("planets")}>
              <h2>
                <FoldToggle id="planets" label="Planeten" />
                Planeten{obs ? ` · ${obs.label}` : ""}
              </h2>
              {!layout.isFolded("planets") && (
                <PlanetTablePanel camera={obs ? groundPoint(obs, obs.cameraHeightM) : null} utc={plan.utc} date={eventDate} onPick={setUtc} />
              )}
            </section>

            <section className="panel" {...fold("planetEvents")}>
              <h2>
                <FoldToggle id="planetEvents" label="Planetenereignisse" />
                Planetenereignisse{obs ? ` · ${obs.label}` : ""}
              </h2>
              {!layout.isFolded("planetEvents") && (
                <PlanetEventPanel camera={obs ? groundPoint(obs, obs.cameraHeightM) : null} place={obs?.label} fromUtc={plan.utc} onPick={setUtc} />
              )}
            </section>

            <section className="panel" {...fold("weather")}>
              <h2>
                <FoldToggle id="weather" label="Wetter" />
                Wetter{obs ? ` · ${obs.label}` : ""}
                {detachButton("weather")}
              </h2>
              {!layout.isFolded("weather") && detached("weather") && detachedNote("weather")}
              {!layout.isFolded("weather") && !detached("weather") && (
                <WeatherPanel
                  location={obs ? { latitudeDeg: obs.latitudeDeg, longitudeDeg: obs.longitudeDeg } : null}
                  utc={plan.utc}
                  cameraHeightM={obs?.cameraHeightM ?? 0}
                  viewAzimuthDeg={calcPointing ? calcPointing.azimuthDeg : null}
                  onPick={setUtc}
                />
              )}
            </section>

            <section className="panel" {...fold("satellites")}>
              <h2>
                <FoldToggle id="satellites" label="Satelliten" />
                Satelliten{obs ? ` · ${obs.label}` : ""}
              </h2>
              {!layout.isFolded("satellites") && (
                <SatellitePanel
                  camera={obs ? groundPoint(obs, obs.cameraHeightM) : null}
                  utc={plan.utc}
                  options={skyObjectOptions}
                  onOptions={changeSkyObjectOptions}
                  onPick={setUtc}
                  catalog={orbits.catalog}
                  refresh={orbits.refresh}
                />
              )}
            </section>

            <section className="panel" {...fold("comets")}>
              <h2>
                <FoldToggle id="comets" label="Kometen" />
                Kometen{obs ? ` · ${obs.label}` : ""}
              </h2>
              {!layout.isFolded("comets") && (
                <CometPanel
                  camera={obs ? groundPoint(obs, obs.cameraHeightM) : null}
                  utc={plan.utc}
                  options={skyObjectOptions}
                  onOptions={changeSkyObjectOptions}
                  catalog={orbits.catalog}
                  refresh={orbits.refresh}
                />
              )}
            </section>

            <section className="panel" {...fold("meteors")}>
              <h2>
                <FoldToggle id="meteors" label="Meteorströme" />
                Meteorströme{obs ? ` · ${obs.label}` : ""}
              </h2>
              {!layout.isFolded("meteors") && (
                <MeteorPanel
                  camera={obs ? groundPoint(obs, obs.cameraHeightM) : null}
                  utc={plan.utc}
                  options={skyObjectOptions}
                  onOptions={changeSkyObjectOptions}
                  onPick={setUtc}
                />
              )}
            </section>

            <section className="panel" {...fold("moonSpecials")}>
              <h2>
                <FoldToggle id="moonSpecials" label="Mondkonstellationen" />
                Besondere Mondkonstellationen{obs ? ` · ${obs.label}` : ""}
              </h2>
              {!layout.isFolded("moonSpecials") && (
                <MoonSpecialPanel camera={obs ? groundPoint(obs, obs.cameraHeightM) : null} utc={plan.utc} onPick={setUtc} />
              )}
            </section>

            <section className="panel" {...fold("eclipses")}>
              <h2>
                <FoldToggle id="eclipses" label="Finsternisse" />
                Finsternisse{obs ? ` · ${obs.label}` : ""}
              </h2>
              {!layout.isFolded("eclipses") && (
                <EclipsePanel camera={obs ? groundPoint(obs, obs.cameraHeightM) : null} place={obs?.label} fromUtc={plan.utc} onPick={setUtc} />
              )}
            </section>

            <section className="panel" {...fold("skyquality")}>
              <h2>
                <FoldToggle id="skyquality" label="Himmelsqualität" />
                Himmelsqualität und Milchstrasse
                {obs ? ` · ${obs.label}` : ""} {qualityBusy && <span className="muted">· rechnet …</span>}
              </h2>
              {quality ? (
                <>
                  <SkyQualityPanel report={quality.value} onPick={setUtc} />
                  <ResultDetails result={quality} />
                </>
              ) : (
                <p className="muted">Standort und Höhenkachel setzen.</p>
              )}
            </section>

          </>
        )}

        {ws === "calc" && (
          <>
              <PhotoCalcPanel
                settings={plan.photoCalc}
                onChange={(photoCalc) => setPlan((cur) => ({ ...cur, photoCalc }))}
                result={calcRes}
                error={calcError}
                activeRigId={plan.rig.id}
                contextText={[
                  calcObserver ? `Standort ${calcObserver.label} (Breite ${fmt(calcObserver.latitudeDeg, 3)}°)` : "kein Standort",
                  calcPointing
                    ? `Ausrichtung Sucher ${fmt(calcPointing.azimuthDeg, 1)}° / ${fmt(calcPointing.elevationDeg, 1)}°`
                    : "keine Sucher-Ausrichtung (braucht Standort und Höhenmodell)",
                  `Zeit ${new Date(plan.utc).toLocaleString("de-CH")}`,
                ].join(" · ")}
              />
          </>
        )}

        {ws === "project" && (
          <>
            <section className="panel" {...fold("scenarios")}>
              <h2>
                <FoldToggle id="scenarios" label="Varianten" />
                Varianten {project ? <span className="muted">· {project.scenarios.length}</span> : null}
              </h2>
              <ScenarioPanel
                project={project}
                onActivate={(id) => applyScenarioChange((p) => switchScenario(p, id))}
                onDuplicate={(label) => applyScenarioChange((p) => duplicateScenario(p, label))}
                onRename={(id, label) => applyScenarioChange((p) => renameScenario(p, id, label))}
                onDelete={(id) => applyScenarioChange((p) => deleteScenario(p, id))}
              />
            </section>

            <section className="panel" {...fold("sessions")}>
              <h2>
                <FoldToggle id="sessions" label="Einsätze" />
                Fotoeinsätze {plan.sessions.length > 0 && <span className="muted">· {plan.sessions.length}</span>}
              </h2>
              <SessionsPanel
                libraryVersion={libraryVersion}
                project={project}
                sessions={plan.sessions}
                onChange={(sessions) => setPlan((cur) => ({ ...cur, sessions }))}
                activeScenarioId={project?.activeScenarioId ?? null}
                activePosition={obs ? { latitudeDeg: obs.latitudeDeg, longitudeDeg: obs.longitudeDeg } : null}
                onPick={setUtc}
                onError={setError}
                find={findProfile}
                onPlanFromPhoto={(sid, pid) => void planFromPhotoConfirmed(sid, pid)}
              />
            </section>

            <section className="panel" {...fold("photocal")}>
              <h2>
                <FoldToggle id="photocal" label="Foto-Overlay" />
                Foto-Overlay und Kalibrierung
                {detachButton("photo")}
              </h2>
              {!layout.isFolded("photocal") && detached("photo") && detachedNote("photo")}
              {!layout.isFolded("photocal") && !detached("photo") && (
                <PhotoCalibrationPanel
                  camera={obs ? groundPoint(obs, obs.cameraHeightM) : null}
                  cameraLabel={obs?.label ?? ""}
                  rig={plan.rig}
                  refraction={plan.refraction}
                  targets={plan.targets.map((t) => ({
                    id: t.id,
                    label: t.label,
                    latitudeDeg: t.latitudeDeg,
                    longitudeDeg: t.longitudeDeg,
                    groundM: t.groundM,
                  }))}
                  utc={plan.utc}
                  timeZone={DISPLAY_TIME_ZONE}
                  saved={plan.photoOverlay}
                  projectKey={`${plan.projectId}:${openCount}`}
                  onSave={(photoOverlay) => setPlan((cur) => ({ ...cur, photoOverlay }))}
                  onApply={applyAlignment}
                />
              )}
            </section>

            <section className="panel" {...fold("exchange")}>
              <h2>
                <FoldToggle id="exchange" label="Import und Export" />
                Import und Export
              </h2>
              {!layout.isFolded("exchange") && (
                <ExchangePanel
                  plan={plan}
                  projectJson={() => toProjectJson({ ...plan, demVersion })}
                  projects={projects}
                  comparison={comparison}
                  fan={
                    s
                      ? {
                          label: `Bildwinkel ${plan.rig.label}`,
                          azimuthDeg: s.pointing.azimuthDeg,
                          horizontalFovDeg: s.fieldOfView.horizontalDeg,
                          radiusM: s.target?.distanceM ?? 10_000,
                        }
                      : null
                  }
                  onImportProject={async (proj) => {
                    await saveProject(JSON.stringify(proj, null, 2));
                    void syncNudge().catch(() => undefined);
                    setProjects(await listProjects());
                    await openProject(proj.id);
                  }}
                  onAddPoints={addImportedPoints}
                  onShapesSaved={() => setLibraryVersion((v) => v + 1)}
                  confirmOverwrite={(title) =>
                    layout.confirm({
                      title: "Projekt ersetzen?",
                      ok: "Ersetzen",
                      danger: true,
                      body: <p>«{title}» in der Projektdatenbank wird durch den Inhalt der Datei ersetzt. Fotodateien bleiben unberührt.</p>,
                    })
                  }
                />
              )}
            </section>

            <section className="panel" {...fold("compare")}>
              <h2>
                <FoldToggle id="compare" label="Vergleich" />
                Vergleich Standorte × Ziele
              </h2>
              {outside.length > 0 && (
                <p className="notice">
                  Ausserhalb der importierten Höhendaten: {outside.join(", ")}. Für diese Punkte gibt es keine Höhen-, Winkel- oder
                  Sichtangaben; es wird kein Gelände angenommen.
                </p>
              )}
              {comparison ? (
                <>
                  <table className="compare">
                    <thead>
                      <tr>
                        <th>Standort</th>
                        <th>Ziel</th>
                        <th>Distanz</th>
                        <th>Azimut</th>
                        <th>Höhenunterschied</th>
                        <th>Höhenwinkel</th>
                        <th>Sicht</th>
                      </tr>
                    </thead>
                    <tbody>
                      {comparison.cells.map((c) => {
                        const o = plan.observers[c.observerIndex];
                        const t = plan.targets[c.targetIndex];
                        if (!o || !t) return null;
                        const m = c.measurement;
                        return (
                          <tr key={`${o.id}-${t.id}`} className={o.id === obs?.id && t.id === vt?.id ? "current" : ""}>
                            <td>{o.label}</td>
                            <td>{t.label}</td>
                            {m ? (
                              <>
                                <td>{fmt(m.geodesicDistanceM / 1000, 3)} km</td>
                                <td>{fmt(m.azimuthDeg, 2)}°</td>
                                <td>{fmt(m.heightDifferenceM, 1)} m</td>
                                <td>{fmt(m.elevationApparentDeg, 2)}°</td>
                                <td className={c.visible ? "ok" : "error"}>
                                  {c.visible ? "frei" : `verdeckt${c.firstObstructionDistanceM !== null ? ` ab ${fmt(c.firstObstructionDistanceM / 1000, 1)} km` : ""}`}
                                </td>
                              </>
                            ) : (
                              <td colSpan={5} className="muted">
                                {c.error?.code === "E_DEM_NO_DATA" ? "keine Höhendaten – keine Aussage" : c.error ? explain(c.error) : "–"}
                              </td>
                            )}
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                  <p className="muted">
                    Distanz und Azimut auf dem WGS84-Ellipsoid (Geodäte), Höhenwinkel scheinbar mit Refraktion k = {fmt(comparison.refractionCoefficient)},
                    Ziel auf Geländehöhe, Kamera über Grund. Höhen aus {comparison.sources.map((x) => `${x.id} ${x.version}`).join(", ")} (EGM2008;
                    Geoidneigung nicht berücksichtigt).
                  </p>
                </>
              ) : (
                <p className="muted">Mindestens einen Standort, ein Ziel und eine Höhenkachel setzen.</p>
              )}
            </section>

          </>
        )}

        {ws === "settings" && (
          <>
            <section className="panel" {...fold("theme")}>
              <h2>
                <FoldToggle id="theme" label="Farbschema" />
                Farbschema
              </h2>
              <ThemeSelect />
              <p className="muted">«Rotlicht» schont das Nachtsehen; «System» folgt der Einstellung von Windows.</p>
            </section>
            <section className="panel" {...fold("equipment")}>
              <h2>
                <FoldToggle id="equipment" label="Kamera- und Objektivprofile" />
                Kamera- und Objektivprofile
              </h2>
              <EquipmentManager list={equipment} projectOnly={projectOnly} onChanged={refreshEquipment} inline heading={false} />
            </section>
            <section className="panel" {...fold("plugins")}>
              <h2>
                <FoldToggle id="plugins" label="Plugins" />
                Plugins
              </h2>
              {!layout.isFolded("plugins") && (
                <PluginsPanel
                  location={obs ? { latitudeDeg: obs.latitudeDeg, longitudeDeg: obs.longitudeDeg, label: obs.label } : null}
                  bounds={
                    mapBounds
                      ? { westDeg: mapBounds.minLongitudeDeg, southDeg: mapBounds.minLatitudeDeg, eastDeg: mapBounds.maxLongitudeDeg, northDeg: mapBounds.maxLatitudeDeg }
                      : null
                  }
                  mapOverlays={pluginMap}
                  onMapOverlay={(pluginId, overlay) =>
                    setPluginMap((cur) => {
                      const rest = cur.filter((o) => o.pluginId !== pluginId);
                      return overlay ? [...rest, overlay] : rest.length === cur.length ? cur : rest;
                    })
                  }
                  planning={
                    obs
                      ? {
                          latitudeDeg: obs.latitudeDeg,
                          longitudeDeg: obs.longitudeDeg,
                          cameraHeightM: obs.cameraHeightM,
                          utc: plan.utc,
                          target: vt ? [vt.latitudeDeg, vt.longitudeDeg] : null,
                        }
                      : null
                  }
                />
              )}
            </section>
            <section className="panel" {...fold("dem")}>
              <h2>
                <FoldToggle id="dem" label="Höhenmodell" />
                Höhenmodell
              </h2>
              <p className="muted">
                Copernicus DEM GLO-30, {dem?.tiles.length ?? 0} Kachel(n){dem?.loading ? ", wird geladen …" : ""}. Kacheln von Hand
                herunterladen und hier importieren; Lizenz siehe Register.
              </p>
              {dem && dem.tiles.length > 0 && (
                <ul className="muted">
                  {dem.tiles.map((t) => (
                    <li key={t.name}>
                      {t.sourceVersion}: {fmt(t.southDeg, 0)}–{fmt(t.northDeg, 0)}° N, {fmt(t.westDeg, 0)}–{fmt(t.eastDeg, 0)}° O · Raster{" "}
                      {fmt(t.spacingNorthM, 1)} m × {fmt(t.spacingEastM, 1)} m
                    </li>
                  ))}
                </ul>
              )}
              <p className="muted">Höhenbezug {dem?.verticalReference ?? "EGM2008"} (Geoid), Quelle {dem?.sourceId ?? "copernicus-dem"}.</p>
              <button type="button" onClick={() => void importDem()}>
                GeoTIFF importieren …
              </button>
            </section>
            <div className="panel">
              <RefractionSettings value={plan.refraction} onChange={(refraction) => setPlan((cur) => ({ ...cur, refraction }))} />
            </div>
            <OfflinePanel
              mode={basemapMode}
              onModeChange={(m) => {
                localStorage.setItem(BASEMAP_MODE_KEY, m);
                setBasemapMode(m);
              }}
              mapBounds={mapBounds}
              center={obs ? { latitudeDeg: obs.latitudeDeg, longitudeDeg: obs.longitudeDeg } : null}
              onChanged={(s) => {
                setOffStatus(s);
                void refreshDem();
              }}
              preset={offlinePreset}
            />
            <DataPanel
              packages={offStatus?.packages ?? []}
              onUpdateBasemap={(u) => setOfflinePreset({ ...u, nonce: Date.now() })}
              onChanged={(i) => setDataHint(attentionText(i.datasets))}
            />
            <SafetyPanel
              projects={projects}
              onLibraryChanged={reloadLibrary}
              onProjectsChanged={() => void listProjects().then(setProjects).catch((e: unknown) => setError(describeError(e)))}
            />

          </>
        )}

        {warnings.length > 0 && (
          <ul className="warnings">
            {warnings.map((w) => (
              <li key={w.code}>
                <strong>{w.code}</strong>: {w.message}
              </li>
            ))}
          </ul>
        )}
        {error && (
          <p className="error" role="alert">
            Fehler: {error}
          </p>
        )}
      </main>
      </div>
    </div>
  );
}

/** Unsichtbare Kopie des Suchers ohne Lupe und Umgebung, aus der «Komposition und Export» das Bild nimmt (G1–G3). */
const ExportCopy = memo(function ExportCopy({ scene, guides }: { scene: Scene; guides: GuideOptions }) {
  return (
    <div hidden>
      <Viewfinder scene={scene} guides={guides} id={VIEWFINDER_ID} />
    </div>
  );
});

/** Grösste Neigung beim Ziehen im Sucher; der Kern lässt −89° bis 89° zu (Rundung auf 0,01° bleibt darin). */
const EL_LIMIT = 88.99;

/** Kennzahlen des Beschnittrahmens (G2): Brennweite mit gleichem Bildwinkel, Bildwinkel, Pixel. */
function cropText(c: Crop, scene: Scene, rig: CameraRig, profiles: EquipmentProfile[]): string {
  const body = profiles.find((p) => p.id === rig.cameraBodyId);
  const px = body && body.kind === "CAMERA_BODY" && body.pixelsWide && body.pixelsHigh ? { w: body.pixelsWide, h: body.pixelsHigh } : null;
  const sensor = px ? (rig.orientation === "PORTRAIT" ? { wide: px.h, high: px.w } : { wide: px.w, high: px.h }) : null;
  const i = cropInfo(c, rig.focalLengthMm, scene.fieldOfView, sensor);
  const f1 = (v: number) => v.toLocaleString("de-CH", { maximumFractionDigits: 1 });
  return (
    `Beschnitt ${Math.round(c.w * 100)} % × ${Math.round(c.h * 100)} % · wie ${f1(i.equivalentFocalMm)} mm · Bildwinkel ${f1(i.horizontalDeg)}° × ${f1(i.verticalDeg)}° (mittig)` +
    (i.pixels ? ` · ${i.pixels.wide} × ${i.pixels.high} px (${f1(i.pixels.megapixels)} MP)` : " · Pixelzahl unbekannt (Kameraprofil)")
  );
}

function PointFields({
  point,
  onChange,
}: {
  point: MapPoint | null;
  onChange: (p: MapPoint) => void;
}) {
  const [lat, setLat] = useState(point ? String(point.latitudeDeg) : "");
  const [lon, setLon] = useState(point ? String(point.longitudeDeg) : "");
  useEffect(() => {
    setLat(point ? point.latitudeDeg.toFixed(5) : "");
    setLon(point ? point.longitudeDeg.toFixed(5) : "");
  }, [point?.latitudeDeg, point?.longitudeDeg]);
  const commit = () => {
    const la = Number(lat);
    const lo = Number(lon);
    if (lat !== "" && lon !== "" && Number.isFinite(la) && Number.isFinite(lo) && Math.abs(la) <= 90 && Math.abs(lo) <= 180)
      onChange({ latitudeDeg: la, longitudeDeg: lo });
  };
  return (
    <div className="row">
      <label>
        Breite [°]
        <input value={lat} inputMode="decimal" onChange={(e) => setLat(e.target.value)} onBlur={commit} />
      </label>
      <label>
        Länge [°]
        <input value={lon} inputMode="decimal" onChange={(e) => setLon(e.target.value)} onBlur={commit} />
      </label>
    </div>
  );
}

const STANDARD_MANUAL = { pressureHpa: 1010, temperatureC: 10, terrainK: 0.13 };

/** Auswahl des Refraktionsmodells (TER-005); Werte werden im Kern geprüft und im Projekt gespeichert. */
function RefractionSettings({ value, onChange }: { value: RefractionModel; onChange: (m: RefractionModel) => void }) {
  const manual = value.kind === "MANUAL" ? value : null;
  const [draft, setDraft] = useState(() => {
    const m = manual ?? STANDARD_MANUAL;
    return { pressureHpa: String(m.pressureHpa), temperatureC: String(m.temperatureC), terrainK: String(m.terrainK) };
  });
  useEffect(() => {
    if (manual)
      setDraft({ pressureHpa: String(manual.pressureHpa), temperatureC: String(manual.temperatureC), terrainK: String(manual.terrainK) });
  }, [manual?.pressureHpa, manual?.temperatureC, manual?.terrainK]);
  const num = (t: string) => Number(t.replace(",", ".").replace("−", "-"));
  const limits = { pressureHpa: [500, 1100], temperatureC: [-50, 50], terrainK: [-0.5, 1] } as const;
  const invalid = (Object.keys(limits) as (keyof typeof limits)[]).filter((k) => {
    const v = num(draft[k]);
    return draft[k].trim() === "" || !Number.isFinite(v) || v < limits[k][0] || v > limits[k][1];
  });
  const commit = (d: typeof draft) => {
    const p = num(d.pressureHpa);
    const t = num(d.temperatureC);
    const k = num(d.terrainK);
    if ([p, t, k].every(Number.isFinite) && p >= 500 && p <= 1100 && t >= -50 && t <= 50 && k >= -0.5 && k <= 1)
      onChange({ kind: "MANUAL", pressureHpa: p, temperatureC: t, terrainK: k });
  };
  const field = (key: keyof typeof draft, label: string, step: number) => (
    <label>
      {label}
      <input
        inputMode="decimal"
        step={step}
        value={draft[key]}
        aria-invalid={invalid.includes(key)}
        onChange={(e) => setDraft({ ...draft, [key]: e.target.value })}
        onBlur={() => commit(draft)}
      />
    </label>
  );
  return (
    <section {...useFold("refraction")}>
      <h2>
        <FoldToggle id="refraction" label="Refraktion" />
        Refraktion
      </h2>
      <select
        aria-label="Refraktionsmodell"
        value={value.kind}
        onChange={(e) => {
          const kind = e.target.value as RefractionModel["kind"];
          if (kind === "MANUAL") commit(draft);
          else onChange({ kind });
        }}
      >
        <option value="STANDARD">Standardatmosphäre (k = 0,13; 1010 hPa; 10 °C)</option>
        <option value="MANUAL">Eigene Werte</option>
        <option value="GEOMETRIC">Geometrisch (ohne Refraktion)</option>
      </select>
      {value.kind === "MANUAL" && (
        <>
          <div className="row">
            {field("pressureHpa", "Druck [hPa]", 1)}
            {field("temperatureC", "Temperatur [°C]", 0.5)}
          </div>
          {field("terrainK", "Gelände-Koeffizient k", 0.01)}
          {invalid.length > 0 ? (
            <p className="error">Bereich: Druck 500–1100 hPa, Temperatur −50 bis 50 °C, k −0,5 bis 1.</p>
          ) : (
            <p className="muted">Druck und Temperatur wirken auf Sonne/Mond; k (vom Temperaturgradienten am Boden abhängig) auf Gelände und Ziele.</p>
          )}
        </>
      )}
      <p className="muted">
        {value.kind === "GEOMETRIC"
          ? "Vergleichsfall ohne Atmosphäre: kein Unsicherheitsband."
          : "Unsicherheitsband für aussergewöhnliche Refraktion: k ± 0,1 und astronomisch ± 20 % (Annahme, ADR-0013)."}
      </p>
    </section>
  );
}
