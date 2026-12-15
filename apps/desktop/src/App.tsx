/**
 * PhotoPlanner Pro – P1: Karte mit schaltbaren Ebenen, mehrere Standorte und Ziele mit Vergleich,
 * Sonne/Mond, Höhenmodell, Sichtlinie, Bildwinkel, Sucher und lokale Projektspeicherung
 * (inkl. Ansichtszustand, FR-001).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  demImport,
  demStatus,
  deleteProject,
  describeError,
  engineInfo,
  lineOfSight,
  listProjects,
  loadProject,
  localToUtc,
  saveProject,
  scene as computeScene,
  terrainHeight,
  compare,
  skyEvents,
  moonNow,
  type Comparison,
  type DayEvents,
  type Illumination,
  type DemStatus,
  type GroundPoint,
  type LineOfSight,
  type ProjectSummary,
  type Result,
  type Scene,
} from "./api.ts";
import { MapView, MAP_STYLE_URL, type MapPoint, type SightLine } from "./MapView.tsx";
import { Profile } from "./Profile.tsx";
import { ResultDetails } from "./ResultDetails.tsx";
import { SkyEvents } from "./SkyEvents.tsx";
import { Timeline } from "./Timeline.tsx";
import { parseLevels, shiftCalendar, shiftUtc, STEP_SECONDS, utcToLocalSeconds, type Step } from "./timeline.ts";
import { Viewfinder } from "./Viewfinder.tsx";
import {
  activeObserver,
  DISPLAY_TIME_ZONE,
  fromProjectJson,
  newPlan,
  toProjectJson,
  viewTarget,
  type ObserverState,
  type PlanState,
  type TargetState,
} from "./project.ts";

const MAP_CONSENT_KEY = "photoplanner.onlineMapConsent";
const fmt = (v: number, d = 2) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

type PickMode = "observer" | "target" | "none";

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

export function App() {
  const [plan, setPlan] = useState<PlanState>(newPlan);
  const [localTime, setLocalTime] = useState(() => utcToLocalSeconds(plan.utc));
  const [sunLevelsText, setSunLevelsText] = useState("");
  const sunLevels = useMemo(() => parseLevels(sunLevelsText), [sunLevelsText]);
  const sunLevelsKey = sunLevels.levels.join(" ");
  const [moon, setMoon] = useState<Illumination | null>(null);
  const [sceneUtc, setSceneUtc] = useState<string | null>(null);
  const [pickMode, setPickMode] = useState<PickMode>("observer");
  const [restore, setRestore] = useState({ key: 0, view: plan.map });
  const [comparison, setComparison] = useState<Comparison | null>(null);
  const [events, setEvents] = useState<Result<DayEvents> | null>(null);
  const [eventsBusy, setEventsBusy] = useState(false);
  const [mapConsent, setMapConsent] = useState(() => localStorage.getItem(MAP_CONSENT_KEY) === "yes");
  const [dem, setDem] = useState<DemStatus | null>(null);
  const [sceneRes, setSceneRes] = useState<Result<Scene> | null>(null);
  const [los, setLos] = useState<Result<LineOfSight> | null>(null);
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [status, setStatus] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refreshDem = useCallback(() => demStatus().then(setDem).catch((e: unknown) => setError(describeError(e))), []);

  useEffect(() => {
    engineInfo()
      .then((i) => setStatus(`Kern ${i.version}`))
      .catch((e: unknown) => setError(describeError(e)));
    listProjects()
      .then(setProjects)
      .catch((e: unknown) => setError(describeError(e)));
    void refreshDem();
  }, [refreshDem]);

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
    let cancelled = false;
    const t = setTimeout(() => {
      setBusy(true);
      computeScene({ camera, target, cameraRig: plan.rig, pointing: null, utc: plan.utc })
        .then(async (s) => {
          let res = s;
          if (offset.az !== 0 || offset.el !== 0) {
            res = await computeScene({
              camera,
              target,
              cameraRig: plan.rig,
              pointing: [s.value.pointing.azimuthDeg + offset.az, s.value.pointing.elevationDeg + offset.el],
              utc: plan.utc,
            });
          }
          if (!cancelled) {
            setSceneRes(res);
            setSceneUtc(utc);
            setError(null);
          }
        })
        .catch((e: unknown) => !cancelled && (setSceneRes(null), setError(explain(e))))
        .finally(() => !cancelled && setBusy(false));
      if (target) {
        lineOfSight(camera, target)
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
  }, [plan.observers, plan.targets, plan.activeObserverId, plan.viewTargetId, plan.offset, plan.rig, plan.utc, dem]);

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
      skyEvents(groundPoint(obs, obs.cameraHeightM), eventDate, DISPLAY_TIME_ZONE, plan.utc, sunLevelsKey ? sunLevelsKey.split(" ").map(Number) : [])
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
  }, [eventObserver?.id, eventObserver?.latitudeDeg, eventObserver?.longitudeDeg, eventObserver?.cameraHeightM, eventDate, dem, sunLevelsKey]);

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
      )
        .then((c) => !cancelled && setComparison(c))
        .catch((e: unknown) => !cancelled && (setComparison(null), setError(explain(e))));
    }, 300);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [plan.observers, plan.targets, dem]);

  async function pick(p: MapPoint) {
    if (pickMode === "none") return;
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
      setLocalTime(utcToLocalSeconds(p.utc));
      setRestore((r) => ({ key: r.key + 1, view: p.map }));
      setStatus(`Geöffnet: ${p.title}`);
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

  const s = sceneRes?.value;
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
  const warnings = useMemo(
    () => [...(sceneRes?.warnings ?? []), ...(los?.warnings ?? [])].filter((w, i, a) => a.findIndex((x) => x.code === w.code) === i),
    [sceneRes, los],
  );

  return (
    <div className="layout">
      <aside className="sidebar">
        <h1>PhotoPlanner Pro</h1>
        <p className="muted">P1 · {status}</p>

        <section>
          <h2>Projekt</h2>
          <label>
            Titel
            <input value={plan.title} onChange={(e) => setPlan({ ...plan, title: e.target.value })} />
          </label>
          <div className="row">
            <button type="button" onClick={() => void save()}>
              Speichern
            </button>
            <button
              type="button"
              onClick={() => {
                const p = newPlan();
                setPlan({ ...p, map: plan.map, layers: plan.layers });
                setLocalTime(utcToLocalSeconds(p.utc));
              }}
            >
              Neu
            </button>
          </div>
          <ul className="projects">
            {projects.map((p) => (
              <li key={p.id}>
                <button type="button" className="link" onClick={() => void openProject(p.id)}>
                  {p.title}
                </button>
                <button type="button" className="link danger" aria-label={`${p.title} löschen`} onClick={() => void removeProject(p.id)}>
                  ×
                </button>
              </li>
            ))}
          </ul>
        </section>

        <section>
          <h2>Standorte und Ziele</h2>
          <div className="row" role="radiogroup" aria-label="Kartenklick">
            {(
              [
                ["observer", "+ Standort"],
                ["target", "+ Ziel"],
                ["none", "nur ansehen"],
              ] as const
            ).map(([m, text]) => (
              <label key={m} className="radio">
                <input type="radio" checked={pickMode === m} onChange={() => setPickMode(m)} />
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

        <section>
          <h2>Zeit ({DISPLAY_TIME_ZONE})</h2>
          <input type="datetime-local" step={1} value={localTime} onChange={(e) => void applyLocalTime(e.target.value)} />
          <p className="muted">UTC: {plan.utc}</p>
          <label>
            Eigene Sonnenhöhen [°]
            <input type="text" placeholder="z. B. 3; 10; -2,5" value={sunLevelsText} onChange={(e) => setSunLevelsText(e.target.value)} />
          </label>
          {sunLevels.error ? (
            <p className="error">{sunLevels.error}</p>
          ) : (
            <p className="muted">Mittelpunkt der Sonne, ohne Refraktion; erscheinen in Zeitleiste und Tagesereignissen.</p>
          )}
        </section>

        <section>
          <h2>Kamera</h2>
          <div className="row">
            <label>
              Sensor B [mm]
              <input
                type="number"
                step={0.1}
                value={plan.rig.sensorWidthMm}
                onChange={(e) => setPlan({ ...plan, rig: { ...plan.rig, sensorWidthMm: Number(e.target.value) } })}
              />
            </label>
            <label>
              Sensor H [mm]
              <input
                type="number"
                step={0.1}
                value={plan.rig.sensorHeightMm}
                onChange={(e) => setPlan({ ...plan, rig: { ...plan.rig, sensorHeightMm: Number(e.target.value) } })}
              />
            </label>
          </div>
          <div className="row">
            <label>
              Brennweite [mm]
              <input
                type="number"
                min={1}
                value={plan.rig.focalLengthMm}
                onChange={(e) => setPlan({ ...plan, rig: { ...plan.rig, focalLengthMm: Number(e.target.value) } })}
              />
            </label>
            <label>
              Format
              <select
                value={plan.rig.orientation}
                onChange={(e) => setPlan({ ...plan, rig: { ...plan.rig, orientation: e.target.value as "LANDSCAPE" | "PORTRAIT" } })}
              >
                <option value="LANDSCAPE">Quer</option>
                <option value="PORTRAIT">Hoch</option>
              </select>
            </label>
          </div>
          {s && (
            <p className="muted">
              Bildwinkel {fmt(s.fieldOfView.horizontalDeg, 3)}° × {fmt(s.fieldOfView.verticalDeg, 3)}°
            </p>
          )}
        </section>

        <section>
          <h2>Höhenmodell</h2>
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
      </aside>

      <main className="content">
        <div className="map-wrap">
          {mapConsent ? (
            <MapView
              observers={plan.observers}
              targets={plan.targets}
              activeObserverId={obs?.id ?? null}
              viewTargetId={vt?.id ?? null}
              sightLines={plan.layers.sightLines ? sightLines : []}
              bodies={bodies}
              tiles={dem?.tiles ?? []}
              layers={plan.layers}
              onLayersChange={(layers) => setPlan((cur) => ({ ...cur, layers }))}
              restore={restore}
              onViewChange={(map) => setPlan((cur) => ({ ...cur, map }))}
              onPick={(p) => void pick(p)}
            />
          ) : (
            <div className="map consent">
              <p>
                Die Karte lädt Kartenkacheln von <strong>OpenFreeMap</strong> ({new URL(MAP_STYLE_URL).host}). Der Anbieter sieht
                dabei, welchen Kartenausschnitt du anschaust. Ohne Karte kannst du Koordinaten links von Hand eingeben.
              </p>
              <button
                type="button"
                onClick={() => {
                  localStorage.setItem(MAP_CONSENT_KEY, "yes");
                  setMapConsent(true);
                }}
              >
                Online-Karte aktivieren
              </button>
            </div>
          )}
        </div>

        <section className="panel">
          <h2>
            Zeitleiste {eventDate.split("-").reverse().join(".")} {eventsBusy && <span className="muted">· rechnet …</span>}
          </h2>
          {events ? (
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

        <div className="panels">
          <section className="panel">
            <h2>
              Sucher {busy && <span className="muted">· rechnet …</span>}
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
                <Viewfinder scene={s} />
                {sceneRes && <ResultDetails result={sceneRes} />}
                <p className="muted">
                  Blick {fmt(s.pointing.azimuthDeg)}° / {fmt(s.pointing.elevationDeg)}°{!s.horizonComplete && " · Horizont unvollständig (Höhendaten fehlen)"}
                </p>
                <div className="row">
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
                </div>
                <table className="bodies">
                  <thead>
                    <tr>
                      <th />
                      <th>Azimut</th>
                      <th>Höhe (scheinbar)</th>
                      <th>Gelände</th>
                      <th>Sicht</th>
                    </tr>
                  </thead>
                  <tbody>
                    {bodies.map((b) => (
                      <tr key={b.body}>
                        <td>{b.body === "sun" ? "Sonne" : "Mond"}</td>
                        <td>{fmt(b.azimuthDeg)}°</td>
                        <td>{fmt(b.elevationApparentDeg)}°</td>
                        <td>{fmt(b.terrainElevationDeg)}°</td>
                        <td>{{ VISIBLE: "frei", PARTLY_HIDDEN: "teilweise verdeckt", HIDDEN: "verdeckt" }[b.visibility]}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </>
            )}
          </section>

          <section className="panel">
            <h2>
              Sichtlinie{obs && vt ? ` ${obs.label} → ${vt.label}` : ""}
            </h2>
            {los ? (
              <>
                <p className={los.value.visible ? "ok" : "error"}>
                  {los.value.visible ? "Ziel sichtbar" : "Ziel verdeckt"} · {fmt(los.value.distanceM / 1000)} km · Azimut{" "}
                  {fmt(los.value.azimuthDeg)}° · Höhenwinkel {fmt(los.value.elevationApparentDeg)}°
                </p>
                <Profile los={los.value} />
                <p className="muted">
                  Kleinste Freiheit {fmt(los.value.minClearanceM, 1)} m bei {fmt(los.value.minClearanceDistanceM / 1000)} km
                  {los.value.firstObstruction && ` · erste Abschattung bei ${fmt(los.value.firstObstruction.distanceM / 1000)} km`} · Refraktion
                  k = {los.value.refractionCoefficient}
                </p>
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
        </div>

        <section className="panel">
          <h2>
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

        <section className="panel">
          <h2>Vergleich Standorte × Ziele</h2>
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
                Distanz und Azimut auf dem WGS84-Ellipsoid (Geodäte), Höhenwinkel scheinbar mit Refraktion k = {comparison.refractionCoefficient},
                Ziel auf Geländehöhe, Kamera über Grund. Höhen aus {comparison.sources.map((x) => `${x.id} ${x.version}`).join(", ")} (EGM2008;
                Geoidneigung nicht berücksichtigt).
              </p>
            </>
          ) : (
            <p className="muted">Mindestens einen Standort, ein Ziel und eine Höhenkachel setzen.</p>
          )}
        </section>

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
