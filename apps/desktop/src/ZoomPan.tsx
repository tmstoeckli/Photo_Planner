/**
 * Maus-Bedienung für Zeichnungen (Sucher, Sichtlinie): Mausrad vergrössert um den Mauszeiger, Ziehen verschiebt,
 * Doppelklick setzt zurück. Nur Darstellung (siehe zoom.ts).
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { NO_ZOOM, clampZoom, isZoomed, panBy, wheelFactor, zoomAt, type Zoom } from "./zoom.ts";

/** Bildschirmpunkt in Einheiten der viewBox. */
function svgPoint(svg: SVGSVGElement, clientX: number, clientY: number): [number, number] | null {
  const m = svg.getScreenCTM();
  if (!m) return null;
  const p = new DOMPoint(clientX, clientY).matrixTransform(m.inverse());
  return [p.x, p.y];
}

/**
 * `ref` gehört an das SVG (Callback-Ref, auch wenn das SVG erst später erscheint). `panWhen` entscheidet, welcher
 * Mausdruck den Ausschnitt verschiebt (Vorgabe: linke Taste); im Sucher (G2) rechte Taste oder Leertaste + Ziehen.
 */
export function useZoomPan(
  w: number,
  h: number,
  panWhen: (e: React.PointerEvent<SVGSVGElement>) => boolean = (e) => e.button === 0,
  /**
   * Mausrad zuerst an den Aufrufer (Sucher: Umgebung mit kürzerer Brennweite, G2). Gibt `true` zurück, wenn der
   * Schritt dort verarbeitet wurde; `zoomed` = Lupe aktiv.
   */
  beyond?: (factor: number, zoomed: boolean) => boolean,
) {
  const [svg, ref] = useState<SVGSVGElement | null>(null);
  const [zoom, setZoom] = useState<Zoom>(NO_ZOOM);
  const zoomRef = useRef(zoom);
  zoomRef.current = zoom;
  const beyondRef = useRef(beyond);
  beyondRef.current = beyond;
  const drag = useRef<{ id: number; x: number; y: number } | null>(null);
  const size = useRef({ w, h });
  size.current = { w, h };

  // Grösse der Zeichnung geändert (anderer Sensor, Fenster): Ausschnitt wieder einpassen.
  useEffect(() => setZoom((z) => clampZoom(z, w, h)), [w, h]);

  useEffect(() => {
    if (!svg) return;
    const onWheel = (e: WheelEvent) => {
      const p = svgPoint(svg, e.clientX, e.clientY);
      if (!p) return;
      e.preventDefault();
      const f = wheelFactor(e.deltaY, e.deltaMode);
      if (beyondRef.current?.(f, isZoomed(zoomRef.current))) return;
      const { w: cw, h: ch } = size.current;
      setZoom((z) => zoomAt(z, f, p[0], p[1], cw, ch));
    };
    svg.addEventListener("wheel", onWheel, { passive: false });
    return () => svg.removeEventListener("wheel", onWheel);
  }, [svg]);

  const reset = useCallback(() => setZoom(NO_ZOOM), []);
  const step = useCallback(
    (f: number) => setZoom((z) => zoomAt(z, f, size.current.w / 2, size.current.h / 2, size.current.w, size.current.h)),
    [],
  );

  const bind = {
    onPointerDown: (e: React.PointerEvent<SVGSVGElement>) => {
      if (!panWhen(e) || !isZoomed(zoom)) return;
      const p = svgPoint(e.currentTarget, e.clientX, e.clientY);
      if (!p) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      drag.current = { id: e.pointerId, x: p[0], y: p[1] };
    },
    onPointerMove: (e: React.PointerEvent<SVGSVGElement>) => {
      const d = drag.current;
      if (!d || d.id !== e.pointerId) return;
      const p = svgPoint(e.currentTarget, e.clientX, e.clientY);
      if (!p) return;
      const [dx, dy] = [p[0] - d.x, p[1] - d.y];
      drag.current = { id: d.id, x: p[0], y: p[1] };
      setZoom((z) => panBy(z, dx, dy, size.current.w, size.current.h));
    },
    onPointerUp: (e: React.PointerEvent<SVGSVGElement>) => {
      if (drag.current?.id === e.pointerId) drag.current = null;
    },
    onPointerCancel: () => {
      drag.current = null;
    },
    onDoubleClick: reset,
    /** Kein Kontextmenü, wenn die rechte Taste verschiebt. */
    onContextMenu: (e: React.MouseEvent<SVGSVGElement>) => e.preventDefault(),
  };

  return { zoom, reset, step, bind, ref, zoomed: isZoomed(zoom) };
}

/** Knöpfe zum Vergrössern und Zurücksetzen. */
export function ZoomButtons({
  zoom,
  onStep,
  onReset,
  children,
  outEnabled,
  resetEnabled,
}: {
  zoom: Zoom;
  onStep: (f: number) => void;
  onReset: () => void;
  children?: React.ReactNode;
  /** Sucher: «−» und «1:1» auch ohne Lupe (Umgebung, G2); fehlt = nur mit Lupe. */
  outEnabled?: boolean;
  resetEnabled?: boolean;
}) {
  return (
    <span className="zoom-buttons">
      <button type="button" className="icon" title="Vergrössern (Mausrad)" aria-label="Vergrössern" onClick={() => onStep(1.5)}>
        +
      </button>
      <button type="button" className="icon" title="Verkleinern (Mausrad)" aria-label="Verkleinern" onClick={() => onStep(1 / 1.5)} disabled={!(outEnabled ?? isZoomed(zoom))}>
        −
      </button>
      <button type="button" title="Ganze Zeichnung (Doppelklick)" onClick={onReset} disabled={!(resetEnabled ?? isZoomed(zoom))}>
        1:1
      </button>
      <span className="muted zoom-scale">{zoom.s.toLocaleString("de-CH", { maximumFractionDigits: 1 })}×</span>
      {children}
    </span>
  );
}
