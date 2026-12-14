/**
 * PhotoPlanner Pro – P1 Etappe 2: Karte, Standort/Ziel, Sonne/Mond, Höhenmodell, Sichtlinie,
 * Bildwinkel, einfacher Sucher und lokale Projektspeicherung.
 */
import { useCallback, useEffect, useMemo, useState } from "react";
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
  type DemStatus,
  type LineOfSight,
  type ProjectSummary,
  type Result,
  type Scene,
} from "./api.ts";
import { MapView, MAP_STYLE_URL, type MapPoint } from "./MapView.tsx";
import { Profile } from "./Profile.tsx";
import { Viewfinder } from "./Viewfinder.tsx";
import { DISPLAY_TIME_ZONE, fromProjectJson, newPlan, toProjectJson, utcToLocalInput, type PlanState } from "./project.ts";

const MAP_CONSENT_KEY = "photoplanner.onlineMapConsent";
const fmt = (v: number, d = 2) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

type PickMode = "observer" | "target";

export function App() {
  const [plan, setPlan] = useState<PlanState>(newPlan);
  const [localTime, setLocalTime] = useState(() => utcToLocalInput(plan.utc));
  const [pickMode, setPickMode] = useState<PickMode>("observer");
  const [mapConsent, setMapConsent] = useState(() => localStorage.getItem(MAP_CONSENT_KEY) === "yes");
  const [dem, setDem] = useState<DemStatus | null>(null);
  const [sceneRes, setSceneRes] = useState<Result<Scene> | null>(null);
  const [los, setLos] = useState<Result<LineOfSight> | null>(null);
  const [offset, setOffset] = useState({ az: 0, el: 0 });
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
    const obs = plan.observer;
    if (!obs || !dem || dem.tiles.length === 0) {
      setSceneRes(null);
      setLos(null);
      return;
    }
    const camera = { latitudeDeg: obs.latitudeDeg, longitudeDeg: obs.longitudeDeg, heightAboveGroundM: obs.cameraHeightM };
    const target = plan.target
      ? { latitudeDeg: plan.target.latitudeDeg, longitudeDeg: plan.target.longitudeDeg, heightAboveGroundM: 0 }
      : null;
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
            setError(null);
          }
        })
        .catch((e: unknown) => !cancelled && (setSceneRes(null), setError(describeError(e))))
        .finally(() => !cancelled && setBusy(false));
      if (target) {
        lineOfSight(camera, target)
          .then((l) => !cancelled && setLos(l))
          .catch((e: unknown) => !cancelled && (setLos(null), setError(describeError(e))));
      } else setLos(null);
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [plan.observer, plan.target, plan.rig, plan.utc, dem, offset]);

  async function pick(p: MapPoint) {
    const ground = await terrainHeight(p.latitudeDeg, p.longitudeDeg).catch(() => null);
    setPlan((cur) =>
      pickMode === "observer"
        ? {
            ...cur,
            observer: {
              id: cur.observer?.id ?? crypto.randomUUID(),
              latitudeDeg: p.latitudeDeg,
              longitudeDeg: p.longitudeDeg,
              cameraHeightM: cur.observer?.cameraHeightM ?? 1.6,
              groundM: ground,
            },
          }
        : {
            ...cur,
            target: {
              id: cur.target?.id ?? crypto.randomUUID(),
              label: cur.target?.label ?? "Ziel",
              latitudeDeg: p.latitudeDeg,
              longitudeDeg: p.longitudeDeg,
              groundM: ground,
            },
          },
    );
    if (pickMode === "observer") setPickMode("target");
    setOffset({ az: 0, el: 0 });
  }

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
      setLocalTime(utcToLocalInput(p.utc));
      setOffset({ az: 0, el: 0 });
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
                setPlan(p);
                setLocalTime(utcToLocalInput(p.utc));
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
          <h2>Standort und Ziel</h2>
          <div className="row" role="radiogroup" aria-label="Kartenklick setzt">
            {(["observer", "target"] as const).map((m) => (
              <label key={m} className="radio">
                <input type="radio" checked={pickMode === m} onChange={() => setPickMode(m)} />
                {m === "observer" ? "Standort setzen" : "Ziel setzen"}
              </label>
            ))}
          </div>
          <PointFields
            label="Standort"
            point={plan.observer}
            onChange={(p) =>
              setPlan({
                ...plan,
                observer: { id: plan.observer?.id ?? crypto.randomUUID(), cameraHeightM: plan.observer?.cameraHeightM ?? 1.6, groundM: null, ...p },
              })
            }
          />
          {plan.observer && (
            <label>
              Kamerahöhe über Grund [m]
              <input
                type="number"
                min={0}
                max={500}
                step={0.1}
                value={plan.observer.cameraHeightM}
                onChange={(e) => plan.observer && setPlan({ ...plan, observer: { ...plan.observer, cameraHeightM: Number(e.target.value) } })}
              />
            </label>
          )}
          <PointFields
            label="Ziel"
            point={plan.target}
            onChange={(p) =>
              setPlan({ ...plan, target: { id: plan.target?.id ?? crypto.randomUUID(), label: plan.target?.label ?? "Ziel", groundM: null, ...p } })
            }
          />
        </section>

        <section>
          <h2>Zeit ({DISPLAY_TIME_ZONE})</h2>
          <input type="datetime-local" value={localTime} onChange={(e) => void applyLocalTime(e.target.value)} />
          <p className="muted">UTC: {plan.utc}</p>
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
          <button type="button" onClick={() => void importDem()}>
            GeoTIFF importieren …
          </button>
        </section>
      </aside>

      <main className="content">
        <div className="map-wrap">
          {mapConsent ? (
            <MapView observer={plan.observer} target={plan.target} bodies={bodies} tiles={dem?.tiles ?? []} onPick={(p) => void pick(p)} />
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

        <div className="panels">
          <section className="panel">
            <h2>
              Sucher {busy && <span className="muted">· rechnet …</span>}
            </h2>
            {!dem?.tiles.length && <p className="muted">Für Horizont und Sichtlinie zuerst eine Höhenkachel importieren.</p>}
            {s && (
              <>
                <Viewfinder scene={s} />
                <p className="muted">
                  Blick {fmt(s.pointing.azimuthDeg)}° / {fmt(s.pointing.elevationDeg)}°{!s.horizonComplete && " · Horizont unvollständig (Höhendaten fehlen)"}
                </p>
                <div className="row">
                  <label>
                    Schwenk Azimut [°]
                    <input type="number" step={0.1} value={offset.az} onChange={(e) => setOffset({ ...offset, az: Number(e.target.value) })} />
                  </label>
                  <label>
                    Neigung [°]
                    <input type="number" step={0.1} value={offset.el} onChange={(e) => setOffset({ ...offset, el: Number(e.target.value) })} />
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
            <h2>Sichtlinie</h2>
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
              </>
            ) : (
              <p className="muted">Standort und Ziel setzen.</p>
            )}
          </section>
        </div>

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
  label,
  point,
  onChange,
}: {
  label: string;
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
        {label} Breite [°]
        <input value={lat} inputMode="decimal" onChange={(e) => setLat(e.target.value)} onBlur={commit} />
      </label>
      <label>
        Länge [°]
        <input value={lon} inputMode="decimal" onChange={(e) => setLon(e.target.value)} onBlur={commit} />
      </label>
    </div>
  );
}
