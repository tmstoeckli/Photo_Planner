/**
 * Sucher mit Bedienung (G1–G3): Kopfzeile, Zeichnung, Hinweiszeile. Läuft im Hauptfenster und, seit G3, in einem
 * eigenen Fenster. Gerechnet wird nur im Hauptfenster: Die Komponente bekommt Szenen und Planungswerte als
 * `state` und meldet Bedienungen über `actions` (im eigenen Fenster als Ereignis an das Hauptfenster).
 *
 * - Ziehen: Schwenk und Neigung (Inhalt folgt der Maus), Shift + Ziehen: Roll, rechte Maustaste oder Leertaste +
 *   Ziehen: Ausschnitt der Lupe verschieben, Mausrad: Lupe, unter 1:1 Umgebung mit Rahmen der Brennweite,
 *   Doppelklick: zurück auf das Bildfeld.
 * - Beschnittrahmen in Anteilen des Bildfelds.
 */
import { useEffect, useRef } from "react";
import type { Scene } from "./api.ts";
import type { GuideOptions } from "./composition.ts";
import { CROP_RATIOS, centeredCrop, dragCrop, fitCrop, type Crop, type CropRatio, type Handle } from "./crop.ts";
import { VIEWFINDER_WIDTH, Viewfinder, viewfinderHeight } from "./Viewfinder.tsx";
import { panTilt, previewShift, rollDelta, wrap180, type DragView } from "./viewfinderDrag.ts";
import { cropInView, frameFraction, minWideFocal, stepWideFocal } from "./wideView.ts";
import { unzx, unzy } from "./zoom.ts";
import { ZoomButtons, useZoomPan } from "./ZoomPan.tsx";

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

export interface WideScene {
  scene: Scene;
  /** Schwenk/Neigung, mit denen sie gerechnet wurde. */
  offset: { az: number; el: number };
  focal: number;
}

/** Alles, was der Sucher zeigt (serialisierbar, damit es an ein eigenes Fenster gehen kann). */
export interface ViewfinderState {
  /** Szene der gewählten Brennweite. */
  scene: Scene | null;
  /** Quellenangabe der Höhendaten (swisstopo), sichtbar unter dem Sucher. */
  credit?: string | null;
  /** Umgebung mit kürzerer Brennweite (nur Anzeige), falls gerechnet. */
  wide: WideScene | null;
  /** Schwenk/Neigung, mit denen `scene` gerechnet wurde. */
  sceneOffset: { az: number; el: number } | null;
  /** Aktuelle Werte der Planung (für die Vorschau beim Ziehen). */
  planOffset: { az: number; el: number };
  rollDeg: number;
  focalMm: number;
  /** Gewünschte Umgebungsbrennweite; `null` = Bildfeld. */
  wideFocal: number | null;
  crop: Crop | null;
  cropEditing: boolean;
  guides: GuideOptions;
  busy: boolean;
  /** Kennzahlen des Beschnitts (aus dem Hauptfenster, braucht die Geräteprofile). */
  cropText: string | null;
}

export interface ViewfinderActions {
  /** Schwenk/Neigung um diese Winkel ändern (das Hauptfenster begrenzt die Neigung). */
  move: (dAzDeg: number, dElDeg: number) => void;
  roll: (dDeg: number) => void;
  setCrop: (c: Crop | null) => void;
  setCropEditing: (on: boolean) => void;
  setWideFocal: (f: number | null) => void;
}

interface Props {
  state: ViewfinderState;
  actions: ViewfinderActions;
  /** Zusätzliche Knöpfe in der Kopfzeile (Vollbild, eigenes Fenster). */
  headExtra?: React.ReactNode;
  /** Kopfzeile ziehen (Hauptfenster: über den Rand ziehen löst den Sucher, G3). */
  headBind?: React.HTMLAttributes<HTMLDivElement>;
}

export function ViewfinderPane({ state, actions, headExtra, headBind }: Props) {
  const s = state.scene;
  const spaceDown = useRef(false);
  useEffect(() => {
    const typing = (t: EventTarget | null) => t instanceof HTMLElement && (t.isContentEditable || ["INPUT", "SELECT", "TEXTAREA"].includes(t.tagName));
    const down = (e: KeyboardEvent) => {
      if (e.code === "Space" && !typing(e.target)) spaceDown.current = true;
    };
    const up = (e: KeyboardEvent) => {
      if (e.code === "Space") spaceDown.current = false;
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
    };
  }, []);

  // Zuletzt verlangte Umgebungsbrennweite (mehrere Mausradschritte vor der Antwort des Hauptfensters).
  const wideReq = useRef<number | null>(state.wideFocal);
  useEffect(() => {
    wideReq.current = state.wideFocal;
  }, [state.wideFocal]);
  const vfHeight = s ? viewfinderHeight(s) : VIEWFINDER_WIDTH;
  const wideMin = s ? minWideFocal(state.focalMm, s.fieldOfView.horizontalDeg) : 1;
  const widen = (f: number): boolean => {
    if (!s) return false;
    if (f < 1 || wideReq.current !== null) {
      const next = stepWideFocal(wideReq.current, f, state.focalMm, wideMin);
      wideReq.current = next;
      actions.setWideFocal(next);
      return true;
    }
    return false;
  };
  const vfZoom = useZoomPan(
    VIEWFINDER_WIDTH,
    vfHeight,
    (e) => e.button === 2 || (e.button === 0 && spaceDown.current),
    (f, zoomed) => !zoomed && widen(f),
  );
  const wideShown = state.wideFocal !== null && state.wide !== null && s ? state.wide : null;
  const vs = wideShown ? wideShown.scene : s;
  const vsOffset = wideShown ? wideShown.offset : state.sceneOffset;
  const camFrame = wideShown && s ? frameFraction(s.fieldOfView, wideShown.scene.fieldOfView) : null;
  const reset = () => {
    vfZoom.reset();
    wideReq.current = null;
    actions.setWideFocal(null);
  };

  const frameAspect = s ? s.fieldOfView.frame.widthMm / s.fieldOfView.frame.heightMm : 1.5;
  // Beschnitt beim Ziehen sofort hier nachführen (die Antwort des Hauptfensters kann einen Takt später kommen).
  const cropLocal = useRef<Crop | null>(state.crop);
  useEffect(() => {
    cropLocal.current = state.crop;
  }, [state.crop]);
  const shownCrop = state.crop ? fitCrop(state.crop, frameAspect) : null;
  const viewCrop = shownCrop && camFrame ? cropInView(shownCrop, camFrame) : shownCrop;
  const setCrop = (c: Crop | null) => {
    cropLocal.current = c;
    actions.setCrop(c);
  };

  const dragView: DragView | null = vs
    ? { w: VIEWFINDER_WIDTH, h: vfHeight, hFovDeg: vs.fieldOfView.horizontalDeg, rollDeg: vs.pointing.rollDeg, elevationDeg: vs.pointing.elevationDeg }
    : null;
  const preview = (() => {
    if (!vs || !dragView || !vsOffset) return null;
    const dAz = state.planOffset.az - vsOffset.az;
    const dEl = state.planOffset.el - vsOffset.el;
    const dRoll = wrap180(state.rollDeg - vs.pointing.rollDeg);
    if (Math.abs(dAz) < 1e-6 && Math.abs(dEl) < 1e-6 && Math.abs(dRoll) < 1e-6) return null;
    return previewShift(dragView, dAz, dEl, dRoll);
  })();

  const camDrag = useRef<{ id: number; last: [number, number]; start: [number, number]; moved: boolean; mode: "pan" | "roll" | Handle } | null>(null);
  const lastClick = useRef<{ t: number; x: number; y: number } | null>(null);
  const point = (e: React.PointerEvent<SVGSVGElement>): [number, number] | null => {
    const m = e.currentTarget.getScreenCTM();
    if (!m) return null;
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return [unzx(vfZoom.zoom, p.x), unzy(vfZoom.zoom, p.y)];
  };
  const bind = {
    ...vfZoom.bind,
    onPointerDown: (e: React.PointerEvent<SVGSVGElement>) => {
      if (e.button === 2 || (e.button === 0 && spaceDown.current)) return vfZoom.bind.onPointerDown(e);
      if (e.button !== 0 || !s) return;
      // Doppelklick (zweiter Druck innert 400 ms an fast gleicher Stelle): zurück auf das Bildfeld, kein Ziehen.
      const prev = lastClick.current;
      if (prev && e.timeStamp - prev.t < 400 && Math.hypot(e.clientX - prev.x, e.clientY - prev.y) < 6) {
        lastClick.current = null;
        reset();
        return;
      }
      lastClick.current = { t: e.timeStamp, x: e.clientX, y: e.clientY };
      const p = point(e);
      if (!p) return;
      const handle = state.cropEditing && e.target instanceof Element ? (e.target.getAttribute("data-handle") as Handle | null) : null;
      e.currentTarget.setPointerCapture(e.pointerId);
      camDrag.current = { id: e.pointerId, last: p, start: [e.clientX, e.clientY], moved: false, mode: handle ?? (e.shiftKey ? "roll" : "pan") };
    },
    onPointerMove: (e: React.PointerEvent<SVGSVGElement>) => {
      vfZoom.bind.onPointerMove(e);
      const d = camDrag.current;
      if (!d || d.id !== e.pointerId || !dragView) return;
      // Erst ab 3 px Bewegung ziehen, damit ein Klick oder Doppelklick die Kamera nicht verstellt.
      if (!d.moved && Math.hypot(e.clientX - d.start[0], e.clientY - d.start[1]) < 3) return;
      d.moved = true;
      lastClick.current = null;
      const p = point(e);
      if (!p) return;
      const last = d.last;
      d.last = p;
      if (d.mode === "pan") {
        const { dAzDeg, dElDeg } = panTilt(dragView, last, p);
        actions.move(dAzDeg, dElDeg);
      } else if (d.mode === "roll") {
        actions.roll(rollDelta(dragView, last, p));
      } else {
        const base = cropLocal.current ? fitCrop(cropLocal.current, frameAspect) : null;
        if (!base) return;
        const fw = camFrame?.w ?? 1;
        const fh = camFrame?.h ?? 1;
        setCrop(dragCrop(base, d.mode, (p[0] - last[0]) / dragView.w / fw, (p[1] - last[1]) / dragView.h / fh, frameAspect));
      }
    },
    onPointerUp: (e: React.PointerEvent<SVGSVGElement>) => {
      vfZoom.bind.onPointerUp(e);
      if (camDrag.current?.id === e.pointerId) camDrag.current = null;
    },
    onPointerCancel: () => {
      vfZoom.bind.onPointerCancel();
      camDrag.current = null;
    },
  };

  return (
    <>
      <div className="viewer-head" {...headBind}>
        <strong>Sucher</strong>
        {state.busy && <span className="muted">rechnet …</span>}
        {s && (
          <span className="muted">
            Blick {fmt(s.pointing.azimuthDeg, 1)}° / {fmt(s.pointing.elevationDeg, 1)}° · Bildwinkel {fmt(s.fieldOfView.horizontalDeg, 1)}° ×{" "}
            {fmt(s.fieldOfView.verticalDeg, 1)}°
          </span>
        )}
        <label className="crop-select" title="Beschnittrahmen: späterer Beschnitt des Fotos, kleiner als das Bildfeld">
          Beschnitt
          <select
            value={state.crop?.ratio ?? "off"}
            onChange={(e) => {
              const v = e.target.value;
              if (v === "off") {
                setCrop(null);
                actions.setCropEditing(false);
              } else {
                const r = v as CropRatio;
                setCrop(shownCrop ? fitCrop({ ...shownCrop, ratio: r }, frameAspect) : centeredCrop(r, frameAspect));
                actions.setCropEditing(true);
              }
            }}
          >
            <option value="off">aus</option>
            {CROP_RATIOS.map(([r, t]) => (
              <option key={r} value={r}>
                {t}
              </option>
            ))}
          </select>
        </label>
        {state.crop && (
          <button type="button" className={state.cropEditing ? "active" : undefined} onClick={() => actions.setCropEditing(!state.cropEditing)}>
            {state.cropEditing ? "Rahmen fertig" : "Rahmen bearbeiten"}
          </button>
        )}
        <ZoomButtons
          zoom={vfZoom.zoom}
          onStep={(f) => {
            if (!vfZoom.zoomed && widen(f)) return;
            vfZoom.step(f);
          }}
          onReset={reset}
          outEnabled={vfZoom.zoomed || (s !== null && (state.wideFocal ?? state.focalMm) > wideMin * 1.001)}
          resetEnabled={vfZoom.zoomed || state.wideFocal !== null}
        >
          {state.wideFocal !== null && <span className="muted">Umgebung wie {fmt(state.wideFocal, 0)} mm</span>}
          {headExtra}
        </ZoomButtons>
      </div>
      <div className="viewer-area">
        {s && vs ? (
          <Viewfinder
            scene={vs}
            guides={wideShown ? { ...state.guides, thirds: false, golden: false, diagonals: false, center: false } : state.guides}
            zoom={vfZoom.zoom}
            id={null}
            svgRef={vfZoom.ref}
            bind={bind}
            className={state.cropEditing ? "aiming crop-editing" : "aiming"}
            preview={preview}
            crop={viewCrop ? { crop: viewCrop, editing: state.cropEditing } : null}
            cameraFrame={camFrame && wideShown ? { ...camFrame, label: `${fmt(state.focalMm, 0)} mm (Umgebung wie ${fmt(wideShown.focal, 0)} mm)` } : null}
          />
        ) : (
          <p className="muted">Standort und Ziel setzen; für das Gelände eine Höhenkachel importieren.</p>
        )}
      </div>
      {state.credit && <p className="muted credit">{state.credit}</p>}
      <p className="muted viewer-hint">
        {state.cropEditing
          ? "Rahmen ziehen: verschieben · Ecken: Grösse · Mausrad: Lupe"
          : "Ziehen: Schwenk und Neigung · Shift + Ziehen: Drehen (Roll) · Mausrad: Lupe, unter 1:1 Umgebung mit Rahmen der Brennweite · rechte Maustaste oder Leertaste + Ziehen: Ausschnitt verschieben · Doppelklick: zurück auf das Bildfeld"}
        {state.cropText && <span className="crop-info"> · {state.cropText}</span>}
      </p>
    </>
  );
}
