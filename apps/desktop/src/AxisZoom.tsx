/**
 * Maus-Bedienung für den Zoom auf der waagrechten Achse (G2): Mausrad vergrössert um den Mauszeiger, Ziehen mit der
 * rechten Maustaste (bzw. nach Wahl des Aufrufers) verschiebt, Knöpfe «+», «−» und «ganz».
 */
import { useEffect, useRef, useState } from "react";
import { FULL, isZoomedAxis, panAxis, zoomAxis, type AxisWindow } from "./axisZoom.ts";
import { wheelFactor } from "./zoom.ts";

/** Anteil (0 … 1) der Mauslage über der Breite des Elements. */
export function pointerFraction(el: Element, clientX: number): number {
  const r = el.getBoundingClientRect();
  return r.width > 0 ? Math.min(1, Math.max(0, (clientX - r.left) / r.width)) : 0.5;
}

export function useAxisZoom(minSpan: number) {
  const [el, ref] = useState<SVGSVGElement | null>(null);
  const [win, setWin] = useState<AxisWindow>(FULL);
  const drag = useRef<{ id: number; x: number; moved: boolean } | null>(null);

  useEffect(() => {
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const at = pointerFraction(el, e.clientX);
      setWin((w) => zoomAxis(w, wheelFactor(e.deltaY, e.deltaMode), at, minSpan));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [el, minSpan]);

  /** Verschieben beginnen (Aufrufer entscheidet, welcher Druck verschiebt). */
  const startPan = (e: React.PointerEvent<SVGSVGElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { id: e.pointerId, x: e.clientX, moved: false };
  };
  /** Während des Verschiebens; gibt true zurück, wenn verschoben wurde. */
  const movePan = (e: React.PointerEvent<SVGSVGElement>): boolean => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return false;
    const r = e.currentTarget.getBoundingClientRect();
    const dx = e.clientX - d.x;
    if (!d.moved && Math.abs(dx) < 3) return false;
    d.moved = true;
    d.x = e.clientX;
    if (r.width > 0) setWin((w) => panAxis(w, dx / r.width, minSpan));
    return true;
  };
  /** Ende; gibt zurück, ob verschoben wurde (dann kein Klick). */
  const endPan = (e: React.PointerEvent<SVGSVGElement>): boolean => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return false;
    drag.current = null;
    return d.moved;
  };
  const panning = () => drag.current !== null;

  return {
    win,
    setWin,
    ref,
    startPan,
    movePan,
    endPan,
    panning,
    zoomIn: () => setWin((w) => zoomAxis(w, 1.5, 0.5, minSpan)),
    zoomOut: () => setWin((w) => zoomAxis(w, 1 / 1.5, 0.5, minSpan)),
    reset: () => setWin(FULL),
    zoomed: isZoomedAxis(win),
  };
}

/** Knöpfe zum Zoomen einer Achse. */
export function AxisZoomButtons({ z, label }: { z: ReturnType<typeof useAxisZoom>; label: string }) {
  return (
    <span className="zoom-buttons">
      <button type="button" className="icon" title="Vergrössern (Mausrad)" aria-label="Vergrössern" onClick={z.zoomIn}>
        +
      </button>
      <button type="button" className="icon" title="Verkleinern (Mausrad)" aria-label="Verkleinern" onClick={z.zoomOut} disabled={!z.zoomed}>
        −
      </button>
      <button type="button" title="Ganze Achse" onClick={z.reset} disabled={!z.zoomed}>
        ganz
      </button>
      <span className="muted zoom-scale">{label}</span>
    </span>
  );
}
