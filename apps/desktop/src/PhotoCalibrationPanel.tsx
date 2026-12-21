/**
 * Foto-Overlay und Kalibrierung (VIS-005, P5 Etappe 1, ADR-0037): eigenes Foto öffnen, mindestens drei Landmarken im
 * Foto anklicken und ihnen eine Position geben (Ortssuche, Ziel der Planung oder Koordinaten). Der Kern bestimmt daraus
 * die Blickrichtung des Fotos und weist die Abweichung jedes Punkts in Pixeln und Grad aus; danach lässt sich der
 * berechnete Geländehorizont samt Sonne und Mond über das Foto legen.
 */
import type { CameraRig, PhotoOverlay } from "@photoplanner/contracts";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  friendlyError,
  photoCalibrate,
  photoImage,
  photoRead,
  scene as fetchScene,
  type CalibrationReport,
  type GroundPoint,
  type PhotoFile,
  type RefractionModel,
  type Scene,
} from "./api.ts";
import { placeSearch, type PlaceHit } from "./places.ts";
import {
  alignmentOf,
  clientToPixel,
  fixed,
  MAX_LANDMARKS,
  MIN_LANDMARKS,
  missingForCalibration,
  overlayRig,
  parseNumber,
  qualityText,
  reportText,
  toInput,
  toOverlay,
  type Alignment,
  type LandmarkDraft,
} from "./photoCalibration.ts";
import { Viewfinder } from "./Viewfinder.tsx";

const EXTENSIONS = ["jpg", "jpeg", "png", "webp"];

export interface CalibrationTarget {
  id: string;
  label: string;
  latitudeDeg: number;
  longitudeDeg: number;
  groundM: number | null;
}

interface Props {
  /** Standort der Aufnahme (aktiver Standort der Planung) mit Kamerahöhe; `null`, wenn keiner gesetzt ist. */
  camera: GroundPoint | null;
  cameraLabel: string;
  rig: CameraRig;
  refraction: RefractionModel;
  targets: CalibrationTarget[];
  /** Zeit der Planung (UTC), wenn das Foto keine Aufnahmezeit hat. */
  utc: string;
  timeZone: string;
  /** Im Projekt gespeichertes Overlay. */
  saved: PhotoOverlay | null;
  /** Wechselt, wenn ein anderes Projekt geladen wird; dann gilt `saved` neu. */
  projectKey: string;
  onSave: (overlay: PhotoOverlay | null) => void;
  /** Berechnete Ausrichtung in die Planung (Sucher) übernehmen. */
  onApply: (alignment: Alignment) => void;
}

interface Photo {
  file: PhotoFile;
  url: string;
  widthPx: number;
  heightPx: number;
}

const n = (v: number, d = 2) => fixed(v, d);

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("Das Foto lässt sich nicht anzeigen"));
    img.src = url;
  });
}

const mimeOf = (path: string) => (/\.png$/i.test(path) ? "image/png" : /\.webp$/i.test(path) ? "image/webp" : "image/jpeg");

export function PhotoCalibrationPanel({ camera, cameraLabel, rig, refraction, targets, utc, timeZone, saved, projectKey, onSave, onApply }: Props) {
  const [photo, setPhoto] = useState<Photo | null>(null);
  const [landmarks, setLandmarks] = useState<LandmarkDraft[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  /** `new` = der nächste Klick setzt eine neue Landmarke, eine Id = der nächste Klick setzt deren Lage neu. */
  const [armed, setArmed] = useState<"new" | string | null>(null);
  const [focal, setFocal] = useState("");
  const [fitFocal, setFitFocal] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useState<CalibrationReport | null>(null);
  const [view, setView] = useState<"markers" | "overlay">("markers");
  const [overlay, setOverlay] = useState<{ scene: Scene; distortionKept: boolean } | null>(null);
  const [copied, setCopied] = useState(false);
  /** Foto laut Projekt, das sich nicht laden liess. */
  const [missingFile, setMissingFile] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Nach dem Wiederherstellen einmal selbst kalibrieren.
  const [autoCalibrate, setAutoCalibrate] = useState(false);
  const [withTime, setWithTime] = useState(true);
  const [applied, setApplied] = useState(false);
  /** Standort, für den die Kalibrierung gerechnet wurde. */
  const [calibratedFor, setCalibratedFor] = useState("");
  const loadRun = useRef(0);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const urlRef = useRef<string | null>(null);
  const counter = useRef(0);

  // Blob-Adresse freigeben, wenn ein anderes Foto kommt oder das Panel verschwindet.
  useEffect(
    () => () => {
      if (urlRef.current) URL.revokeObjectURL(urlRef.current);
    },
    [],
  );

  const resetResult = () => {
    setReport(null);
    setOverlay(null);
    setView("markers");
    setCopied(false);
    setApplied(false);
  };

  /** Liest das Foto; `null`, wenn inzwischen ein anderes geladen wird. */
  async function loadPhoto(path: string): Promise<Photo | null> {
    const run = ++loadRun.current;
    const [items, bytes] = await Promise.all([photoRead([path], timeZone), photoImage(path)]);
    const item = items[0];
    if (!item?.photo) throw new Error(item?.error ?? "Foto nicht lesbar");
    const url = URL.createObjectURL(new Blob([bytes], { type: mimeOf(path) }));
    let img: HTMLImageElement;
    try {
      img = await loadImage(url);
    } catch (e) {
      URL.revokeObjectURL(url);
      throw e;
    }
    if (run !== loadRun.current) {
      URL.revokeObjectURL(url);
      return null;
    }
    if (urlRef.current) URL.revokeObjectURL(urlRef.current);
    urlRef.current = url;
    return { file: { ...item.photo, path }, url, widthPx: img.naturalWidth, heightPx: img.naturalHeight };
  }

  function clear() {
    loadRun.current += 1;
    setPhoto(null);
    setLandmarks([]);
    setSelected(null);
    setArmed(null);
    setFocal("");
    setFitFocal(false);
    setMissingFile(null);
    setNotice(null);
    setError(null);
    setAutoCalibrate(false);
    resetResult();
  }

  async function restore(o: PhotoOverlay) {
    clear();
    // Die Eingaben gelten auch dann, wenn die Datei fehlt.
    setLandmarks(o.landmarks);
    setFocal(o.focalLengthMm === null ? "" : String(o.focalLengthMm));
    setFitFocal(o.fitFocalLength);
    setBusy(true);
    try {
      const loaded = await loadPhoto(o.path);
      if (!loaded) return;
      setPhoto(loaded);
      if (loaded.widthPx !== o.widthPx || loaded.heightPx !== o.heightPx)
        setNotice(`Das Foto ist heute ${loaded.widthPx} × ${loaded.heightPx} px gross, gespeichert waren ${o.widthPx} × ${o.heightPx} px. Lage der Landmarken prüfen.`);
      else setAutoCalibrate(true);
    } catch (e) {
      setMissingFile(o.path);
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  // Beim Einblenden und beim Laden eines Projekts das gespeicherte Overlay übernehmen.
  useEffect(() => {
    if (saved) void restore(saved);
    else clear();
    // Nur beim Projektwechsel; eigene Änderungen kommen nicht als Echo zurück ins Panel.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projectKey]);

  /** `keep`: die gespeicherten Landmarken gehören zu diesem (verschobenen) Foto. */
  async function chooseFile(keep = false) {
    const selectedPath = await open({ multiple: false, filters: [{ name: "Foto (JPEG, PNG, WebP)", extensions: EXTENSIONS }] });
    if (typeof selectedPath !== "string") return;
    setBusy(true);
    setError(null);
    try {
      const loaded = await loadPhoto(selectedPath);
      if (!loaded) return;
      setPhoto(loaded);
      setMissingFile(null);
      setNotice(null);
      setSelected(null);
      setArmed(null);
      if (!keep) {
        setLandmarks([]);
        const f = loaded.file.exif.focalLengthMm;
        setFocal(f ? String(f) : "");
        setFitFocal(false);
      }
      resetResult();
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  // Jede Änderung in das Projekt übernehmen (gespeichert wird mit «Speichern» des Projekts).
  useEffect(() => {
    if (!photo) return;
    const next = toOverlay({ ...photo.file, widthPx: photo.widthPx, heightPx: photo.heightPx }, focal, fitFocal, landmarks);
    // Die Bildgrösse allein ist keine Änderung: sonst verschwände der Hinweis auf ein ausgetauschtes Foto.
    const inputs = (o: PhotoOverlay) => JSON.stringify([o.path, o.focalLengthMm, o.fitFocalLength, o.landmarks]);
    if (!saved || inputs(next) !== inputs(saved)) onSave(next);
    // `saved` und `onSave` lösen nichts aus: nur eigene Eingaben werden übernommen.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [photo, focal, fitFocal, landmarks]);

  function onPhotoClick(e: React.MouseEvent<SVGSVGElement>) {
    if (!photo || !armed) return;
    const p = clientToPixel(e.currentTarget.getBoundingClientRect(), e.clientX, e.clientY, photo.widthPx, photo.heightPx);
    if (!p) return;
    resetResult();
    if (armed === "new") {
      counter.current += 1;
      const id = `lm${Date.now()}-${counter.current}`;
      setLandmarks((cur) => [...cur, { id, label: `Landmarke ${cur.length + 1}`, ...p, latitude: "", longitude: "", height: "" }]);
      setSelected(id);
    } else {
      setLandmarks((cur) => cur.map((l) => (l.id === armed ? { ...l, ...p } : l)));
    }
    setArmed(null);
  }

  const update = (id: string, patch: Partial<LandmarkDraft>) => {
    resetResult();
    setLandmarks((cur) => cur.map((l) => (l.id === id ? { ...l, ...patch } : l)));
  };
  const remove = (id: string) => {
    resetResult();
    setLandmarks((cur) => cur.filter((l) => l.id !== id));
    if (selected === id) setSelected(null);
  };

  const missing = missingForCalibration(landmarks);
  const focalValue = parseNumber(focal);
  const focalInvalid = focal.trim() !== "" && (focalValue === null || focalValue <= 0 || focalValue > 5000);

  async function calibrate() {
    if (!photo || !camera || missing || focalInvalid) return;
    setBusy(true);
    setError(null);
    resetResult();
    try {
      const inputs = landmarks.map((l) => toInput(l)).filter((l): l is NonNullable<typeof l> => l !== null);
      const r = await photoCalibrate({
        camera,
        cameraRig: rig,
        widthPx: photo.widthPx,
        heightPx: photo.heightPx,
        focalLengthMm: focalValue,
        fitFocalLength: fitFocal,
        refraction,
        landmarks: inputs,
      });
      setReport(r);
      setCalibratedFor(JSON.stringify(camera));
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (!autoCalibrate || !photo || !camera) return;
    setAutoCalibrate(false);
    if (!missing && !focalInvalid) void calibrate();
    // Einmal nach dem Wiederherstellen.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [autoCalibrate, photo, camera]);

  // Überlagerung rechnen, sobald sie gewünscht wird.
  const captureUtc = photo?.file.captureUtc ?? null;
  useEffect(() => {
    if (view !== "overlay" || !report || !camera) return;
    let stale = false;
    const { rig: orig, distortionKept } = overlayRig(rig, report);
    setError(null);
    fetchScene({
      camera,
      target: null,
      cameraRig: orig,
      pointing: [report.fit.azimuthDeg, report.fit.elevationDeg],
      utc: captureUtc ?? utc,
      refraction,
    })
      .then((r) => !stale && setOverlay({ scene: r.value, distortionKept }))
      .catch((e: unknown) => {
        if (!stale) {
          setError(friendlyError(e));
          setView("markers");
        }
      });
    return () => {
      stale = true;
    };
  }, [view, report, camera, rig, refraction, utc, captureUtc]);

  const text = useMemo(
    () =>
      report && photo
        ? reportText(report, {
            photoName: photo.file.fileName,
            widthPx: photo.widthPx,
            heightPx: photo.heightPx,
            cameraLabel,
            capture: captureUtc,
          })
        : "",
    [report, photo, cameraLabel, captureUtc],
  );

  async function copyReport() {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch (e) {
      setError(friendlyError(e));
    }
  }

  const w = photo?.widthPx ?? 1;
  const h = photo?.heightPx ?? 1;
  const unit = Math.max(w, h) / 160;

  return (
    <div className="photocal">
      <p className="muted">
        Eigenes Foto laden, drei oder mehr bekannte Punkte (Gipfel, Türme) darin anklicken und ihnen eine Position geben. Daraus wird die Blickrichtung des Fotos
        berechnet; die Abweichung jedes Punkts steht in Pixeln und Grad. Der Standort ist der aktive Standort der Planung.
      </p>
      {!camera && <p className="warn">Zuerst in der Planung einen Standort setzen: Die Kalibrierung braucht den Aufnahmeort.</p>}
      <div className="row">
        <button type="button" onClick={() => void chooseFile()} disabled={busy}>
          Foto öffnen …
        </button>
        {(photo || missingFile) && (
          <button
            type="button"
            onClick={() => {
              clear();
              onSave(null);
            }}
          >
            Foto entfernen
          </button>
        )}
        {photo && (
          <span className="muted">
            {photo.file.fileName} · {photo.widthPx} × {photo.heightPx} px
            {photo.file.exif.model ? ` · ${photo.file.exif.model}` : ""}
          </span>
        )}
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}

      {missingFile && !photo && (
        <p className="warn">
          Das im Projekt gespeicherte Foto lässt sich nicht öffnen: {missingFile}. Die {landmarks.length} Landmarken bleiben erhalten.{" "}
          <button type="button" onClick={() => void chooseFile(true)} disabled={busy}>
            Datei neu zuordnen …
          </button>
        </p>
      )}
      {notice && <p className="notice">{notice}</p>}
      {photo && <p className="muted">Foto-Verweis und Landmarken gehören zum Projekt und werden mit «Speichern» gesichert; das Foto selbst wird nicht kopiert.</p>}

      {photo && (
        <>
          <div className="row">
            <label>
              Brennweite des Fotos [mm]
              <input
                className="num"
                inputMode="decimal"
                value={focal}
                placeholder={`Kamerasatz ${rig.focalLengthMm}`}
                aria-invalid={focalInvalid}
                onChange={(e) => {
                  resetResult();
                  setFocal(e.target.value);
                }}
              />
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={fitFocal}
                onChange={(e) => {
                  resetResult();
                  setFitFocal(e.target.checked);
                }}
              />
              Brennweite mitbestimmen
            </label>
          </div>
          <p className="muted">
            {photo.file.exif.focalLengthMm
              ? `Aus den EXIF-Daten: ${photo.file.exif.focalLengthMm} mm.`
              : "Das Foto nennt keine Brennweite; die des Kamerasatzes gilt, wenn das Feld leer ist."}{" "}
            Das Foto füllt das Aufnahmefenster über die lange Seite (Sensor- und Crop-Angaben des Kamerasatzes).
            {focalInvalid && <span className="error"> Brennweite: Zahl über 0 bis 5000.</span>}
          </p>

          {report && (
            <div className="row" role="group" aria-label="Ansicht">
              <label className="radio">
                <input type="radio" checked={view === "markers"} onChange={() => setView("markers")} /> Markierungen und Abweichungen
              </label>
              <label className="radio">
                <input type="radio" checked={view === "overlay"} onChange={() => setView("overlay")} /> Overlay: Horizont, Sonne und Mond
              </label>
            </div>
          )}

          {view === "overlay" && overlay ? (
            <>
              <Viewfinder scene={overlay.scene} id={null} photo={{ href: photo.url, opacity: 1 }} />
              <p className="muted">
                Gelb: berechneter Geländehorizont; Sonne und Mond zur Aufnahmezeit ({captureUtc ? "aus dem Foto" : "Zeit der Planung, das Foto nennt keine"}).
                {!overlay.distortionKept && " Eine Verzeichnung des Objektivprofils ist in dieser Ansicht nicht berücksichtigt."} Liegt die Linie neben dem
                sichtbaren Horizont, passen Standort, Höhendaten oder Landmarken nicht.
              </p>
            </>
          ) : (
            <div className="photo-stage">
              <svg
                ref={svgRef}
                className={armed ? "photo-view" : "photo-view idle"}
                viewBox={`0 0 ${w} ${h}`}
                role="img"
                aria-label="Foto mit Landmarken. Ein Klick setzt die gewählte Landmarke."
                onClick={onPhotoClick}
              >
                <image href={photo.url} x={0} y={0} width={w} height={h} preserveAspectRatio="none" />
                {landmarks.map((l, i) => {
                  const res = report?.fit.residuals[i];
                  const on = l.id === selected;
                  return (
                    <g key={l.id} className="lm-mark" pointerEvents="none">
                      {res && (
                        <>
                          <line x1={l.uPx} y1={l.vPx} x2={res.predictedUPx} y2={res.predictedVPx} stroke="#ff5a5a" strokeWidth={unit * 0.5} />
                          <circle cx={res.predictedUPx} cy={res.predictedVPx} r={unit * 1.4} fill="none" stroke="#ff5a5a" strokeWidth={unit * 0.5} />
                        </>
                      )}
                      <circle cx={l.uPx} cy={l.vPx} r={unit * 2} fill="none" stroke={on ? "#ffd400" : "#5ad1ff"} strokeWidth={unit * 0.7} />
                      <line x1={l.uPx - unit * 3.5} y1={l.vPx} x2={l.uPx + unit * 3.5} y2={l.vPx} stroke={on ? "#ffd400" : "#5ad1ff"} strokeWidth={unit * 0.4} />
                      <line x1={l.uPx} y1={l.vPx - unit * 3.5} x2={l.uPx} y2={l.vPx + unit * 3.5} stroke={on ? "#ffd400" : "#5ad1ff"} strokeWidth={unit * 0.4} />
                      <text x={l.uPx + unit * 2.8} y={l.vPx - unit * 2.4} fontSize={unit * 4.5} fill="#fff" stroke="#000" strokeWidth={unit * 0.5} paintOrder="stroke">
                        {i + 1}
                      </text>
                    </g>
                  );
                })}
              </svg>
              {report && <p className="muted">Blau: gesetzte Landmarke · Rot: berechnete Lage nach der Kalibrierung (Linie = Abweichung, nicht vergrössert).</p>}
            </div>
          )}

          <h3>Landmarken ({landmarks.length})</h3>
          <div className="row">
            <button type="button" onClick={() => setArmed(armed === "new" ? null : "new")} aria-pressed={armed === "new"} disabled={landmarks.length >= MAX_LANDMARKS}>
              {armed === "new" ? "Abbrechen: jetzt ins Foto klicken …" : "+ Landmarke im Foto setzen"}
            </button>
            <span className="muted">Mindestens {MIN_LANDMARKS}, nicht auf einer Linie, über das Bild verteilt.</span>
          </div>
          {landmarks.map((l, i) => (
            <LandmarkRow
              key={l.id}
              index={i + 1}
              landmark={l}
              selected={l.id === selected}
              armed={armed === l.id}
              targets={targets}
              onSelect={() => setSelected(l.id)}
              onChange={(patch) => update(l.id, patch)}
              onArm={() => setArmed(armed === l.id ? null : l.id)}
              onRemove={() => remove(l.id)}
            />
          ))}

          <div className="row">
            <button type="button" onClick={() => void calibrate()} disabled={busy || !camera || missing !== null || focalInvalid}>
              {busy ? "Rechnet …" : "Kalibrieren"}
            </button>
            {missing && <span className="muted">{missing}</span>}
          </div>
        </>
      )}

      {report && photo && (
        <div role="status" aria-live="polite">
          <h3>Ergebnis</h3>
          <p className="muted">
            Standort «{cameraLabel}», Kamerahöhe {n(report.cameraHeightM, 1)} m, Refraktion k = {n(report.refractionK)}.
          </p>
          <p>
            Blickrichtung: Azimut <strong>{n(report.fit.azimuthDeg, 3)}°</strong>, Elevation <strong>{n(report.fit.elevationDeg, 3)}°</strong>, Roll{" "}
            <strong>{n(report.fit.rollDeg, 3)}°</strong>. Brennweite {n(report.fit.focalLengthMm, 1)} mm{report.fit.focalFitted ? " (mitbestimmt)" : ""}
            .
          </p>
          <p>
            Abweichung der Landmarken: im Mittel <strong>{n(report.fit.rmsPx)} px</strong> = <strong>{n(report.fit.rmsDeg, 3)}°</strong>, grösste{" "}
            {n(report.fit.maxPx)} px. Überbestimmung {report.fit.degreesOfFreedom}.{" "}
            <span className={`quality-${qualityText(report, Math.max(photo.widthPx, photo.heightPx)).split(" ")[0]}`}>
              Passung: {qualityText(report, Math.max(photo.widthPx, photo.heightPx))}.
            </span>
          </p>
          <table className="residuals">
            <caption className="muted">Abweichung je Landmarke (berechnet minus gesetzt)</caption>
            <thead>
              <tr>
                <th scope="col">Landmarke</th>
                <th scope="col">dx [px]</th>
                <th scope="col">dy [px]</th>
                <th scope="col">Fehler [px]</th>
                <th scope="col">Fehler [°]</th>
                <th scope="col">Entfernung [km]</th>
              </tr>
            </thead>
            <tbody>
              {report.fit.residuals.map((r, i) => (
                <tr key={`${r.label}-${i}`}>
                  <td>
                    {i + 1} {r.label}
                  </td>
                  <td>{n(r.dxPx, 1)}</td>
                  <td>{n(r.dyPx, 1)}</td>
                  <td>{n(r.errorPx)}</td>
                  <td>{n(r.errorDeg, 3)}</td>
                  <td>{report.landmarks[i] ? n(report.landmarks[i].rangeM / 1000) : "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {report.fit.notes.map((t) => (
            <p key={t} className="notice">
              {t}
            </p>
          ))}
          {report.methodNotes.map((t) => (
            <p key={t} className="muted">
              {t}
            </p>
          ))}
          <div className="row">
            <button
              type="button"
              disabled={!camera || JSON.stringify(camera) !== calibratedFor}
              onClick={() => {
                onApply(alignmentOf(report, withTime ? captureUtc : null));
                setApplied(true);
              }}
            >
              Ausrichtung in die Planung übernehmen
            </button>
            {captureUtc && (
              <label className="check">
                <input type="checkbox" checked={withTime} onChange={(e) => setWithTime(e.target.checked)} /> auch Aufnahmezeit
              </label>
            )}
            {applied && <span className="ok">Übernommen: Blickrichtung, Roll, Brennweite{withTime && captureUtc ? " und Zeit" : ""}.</span>}
          </div>
          {camera && JSON.stringify(camera) !== calibratedFor && <p className="warn">Der Standort hat sich geändert: zuerst neu kalibrieren.</p>}
          <div className="row">
            <button type="button" onClick={() => void copyReport()}>
              Bericht kopieren
            </button>
            {copied && <span className="ok">Kopiert.</span>}
          </div>
        </div>
      )}
    </div>
  );
}

interface RowProps {
  index: number;
  landmark: LandmarkDraft;
  selected: boolean;
  armed: boolean;
  targets: CalibrationTarget[];
  onSelect: () => void;
  onChange: (patch: Partial<LandmarkDraft>) => void;
  onArm: () => void;
  onRemove: () => void;
}

function LandmarkRow({ index, landmark: l, selected, armed, targets, onSelect, onChange, onArm, onRemove }: RowProps) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<PlaceHit[]>([]);
  const [searchError, setSearchError] = useState<string | null>(null);

  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) {
      setHits([]);
      return;
    }
    let stale = false;
    const t = window.setTimeout(() => {
      placeSearch(q)
        .then((r) => {
          if (stale) return;
          setSearchError(null);
          setHits(r.places);
        })
        .catch((e: unknown) => !stale && setSearchError(friendlyError(e)));
    }, 200);
    return () => {
      stale = true;
      window.clearTimeout(t);
    };
  }, [query]);

  const pick = (name: string, lat: number, lon: number) => {
    onChange({ label: name, latitude: lat.toFixed(5), longitude: lon.toFixed(5), height: "" });
    setQuery("");
    setHits([]);
  };
  const num = (v: string) => {
    const x = parseNumber(v);
    return x === null ? 0 : x;
  };

  return (
    <div className={selected ? "lm-row selected" : "lm-row"} onClick={onSelect}>
      <div className="row">
        <strong>{index}</strong>
        <label>
          Name
          <input value={l.label} onChange={(e) => onChange({ label: e.target.value })} />
        </label>
        <label>
          Bild x [px]
          <input className="num" type="number" step="0.1" value={l.uPx} onChange={(e) => onChange({ uPx: num(e.target.value) })} />
        </label>
        <label>
          Bild y [px]
          <input className="num" type="number" step="0.1" value={l.vPx} onChange={(e) => onChange({ vPx: num(e.target.value) })} />
        </label>
        <button type="button" onClick={onArm} aria-pressed={armed}>
          {armed ? "Abbrechen: ins Foto klicken …" : "Lage neu setzen"}
        </button>
        <button type="button" className="link danger" aria-label={`Landmarke ${index} entfernen`} onClick={onRemove}>
          ×
        </button>
      </div>
      <div className="row">
        <label>
          Breite [°]
          <input className="num" inputMode="decimal" value={l.latitude} placeholder="46.5775" onChange={(e) => onChange({ latitude: e.target.value })} />
        </label>
        <label>
          Länge [°]
          <input className="num" inputMode="decimal" value={l.longitude} placeholder="8.0053" onChange={(e) => onChange({ longitude: e.target.value })} />
        </label>
        <label>
          Höhe [m] (leer = Gelände)
          <input className="num" inputMode="decimal" value={l.height} onChange={(e) => onChange({ height: e.target.value })} />
        </label>
        {targets.length > 0 && (
          <label>
            Aus Ziel der Planung
            <select
              value=""
              onChange={(e) => {
                const t = targets.find((x) => x.id === e.target.value);
                if (t) {
                  onChange({
                    label: t.label,
                    latitude: t.latitudeDeg.toFixed(5),
                    longitude: t.longitudeDeg.toFixed(5),
                    height: t.groundM === null ? "" : String(Math.round(t.groundM)),
                  });
                }
              }}
            >
              <option value="">wählen …</option>
              {targets.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.label}
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      <label>
        Ort oder Gipfel suchen (Namen aus den Kartenpaketen)
        <input type="search" value={query} placeholder="z. B. Eiger" onChange={(e) => setQuery(e.target.value)} />
      </label>
      {searchError && <p className="error">{searchError}</p>}
      {hits.length > 0 && (
        <ul className="hits">
          {hits.slice(0, 8).map((p) => (
            <li key={`${p.name}-${p.latitudeDeg}-${p.longitudeDeg}`}>
              <button type="button" className="link" onClick={() => pick(p.name, p.latitudeDeg, p.longitudeDeg)}>
                {p.name}
              </button>{" "}
              <span className="muted">
                {p.kindLabel}
                {p.elevationM !== null ? ` · ${Math.round(p.elevationM)} m` : ""}
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
