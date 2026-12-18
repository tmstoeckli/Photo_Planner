/**
 * Höhenprofil der Sichtlinie (TER-002): Gelände, Lichtstrahl, erste Abschattung. Seit der Gestaltungs-Etappe G1
 * füllt das Profil den verfügbaren Platz und lässt sich wie der Sucher vergrössern und verschieben (nur Darstellung);
 * die Achsenbeschriftung zeigt den sichtbaren Ausschnitt.
 */
import { useRef } from "react";
import type { LineOfSight } from "./api.ts";
import { useElementSize } from "./useElementSize.ts";
import { ZoomButtons, useZoomPan } from "./ZoomPan.tsx";
import { unzx, unzy, zx, zy } from "./zoom.ts";

const PAD = 32;
const MIN_W = 320;
const MIN_H = 160;

export function Profile({ los, fill = false }: { los: LineOfSight; fill?: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  const size = useElementSize(box);
  const W = Math.max(MIN_W, Math.round(size?.width ?? 720));
  const H = fill ? Math.max(MIN_H, Math.round(size?.height ?? 200)) : 200;
  const { zoom, reset, step, bind, ref } = useZoomPan(W, H);
  const p = los.profile;
  if (p.length < 2) return null;
  const heights = p.flatMap((s) => [s.terrainM, s.rayM]);
  const minH = Math.min(...heights);
  const maxH = Math.max(...heights);
  const span = Math.max(maxH - minH, 1);
  // Zeichnungskoordinaten (ganze Zeichnung), dann Zoom.
  const x0 = (d: number) => PAD + (d / los.distanceM) * (W - 2 * PAD);
  const y0 = (h: number) => H - PAD - ((h - minH) / span) * (H - 2 * PAD);
  const x = (d: number) => zx(zoom, x0(d));
  const y = (h: number) => zy(zoom, y0(h));
  // Sichtbarer Ausschnitt für die Achsen.
  const dAt = (sx: number) => Math.min(los.distanceM, Math.max(0, ((unzx(zoom, sx) - PAD) / (W - 2 * PAD)) * los.distanceM));
  const hAt = (sy: number) => minH + ((H - PAD - unzy(zoom, sy)) / (H - 2 * PAD)) * span;
  const bottom = zy(zoom, H - PAD);
  const terrain = `M ${x(0)},${bottom} ${p.map((s) => `L ${x(s.distanceM).toFixed(1)},${y(s.terrainM).toFixed(1)}`).join(" ")} L ${x(los.distanceM)},${bottom} Z`;
  const ray = p.map((s, i) => `${i ? "L" : "M"} ${x(s.distanceM).toFixed(1)},${y(s.rayM).toFixed(1)}`).join(" ");
  const o = los.firstObstruction;
  const km = (m: number) => (m / 1000).toFixed(2);
  return (
    <div className={fill ? "profile-box fill" : "profile-box"}>
      <div className="zoom-bar">
        <ZoomButtons zoom={zoom} onStep={step} onReset={reset} />
      </div>
      <div ref={box} className="profile-area">
        <svg
          ref={ref}
          className={zoom.s > 1.0001 ? "profile zoomed" : "profile"}
          viewBox={`0 0 ${W} ${H}`}
          width={W}
          height={H}
          role="img"
          aria-label="Höhenprofil zwischen Standort und Ziel"
          {...bind}
        >
          <defs>
            <clipPath id="pf-clip">
              <rect x={0} y={0} width={W} height={H} />
            </clipPath>
          </defs>
          <g clipPath="url(#pf-clip)">
            <path d={terrain} className="pf-terrain" />
            <path d={ray} className={los.visible ? "pf-ray" : "pf-ray pf-blocked"} />
            {o && <circle cx={x(o.distanceM)} cy={y(o.terrainM)} r={5} className="pf-obstruction" />}
          </g>
          <text x={PAD} y={H - 8} className="pf-label">
            {km(dAt(PAD))} km
          </text>
          <text x={W - PAD} y={H - 8} textAnchor="end" className="pf-label">
            {km(dAt(W - PAD))} km
          </text>
          <text x={4} y={PAD + 4} className="pf-label">
            {Math.round(hAt(PAD))} m
          </text>
          <text x={4} y={H - PAD} className="pf-label">
            {Math.round(hAt(H - PAD))} m
          </text>
        </svg>
      </div>
    </div>
  );
}
