/** Höhenprofil der Sichtlinie (TER-002): Gelände, Lichtstrahl, erste Abschattung. */
import type { LineOfSight } from "./api.ts";

const W = 720;
const H = 200;
const PAD = 32;

export function Profile({ los }: { los: LineOfSight }) {
  const p = los.profile;
  if (p.length < 2) return null;
  const heights = p.flatMap((s) => [s.terrainM, s.rayM]);
  const minH = Math.min(...heights);
  const maxH = Math.max(...heights);
  const span = Math.max(maxH - minH, 1);
  const x = (d: number) => PAD + (d / los.distanceM) * (W - 2 * PAD);
  const y = (h: number) => H - PAD - ((h - minH) / span) * (H - 2 * PAD);
  const terrain = `M ${x(0)},${H - PAD} ${p.map((s) => `L ${x(s.distanceM).toFixed(1)},${y(s.terrainM).toFixed(1)}`).join(" ")} L ${x(los.distanceM)},${H - PAD} Z`;
  const ray = p.map((s, i) => `${i ? "L" : "M"} ${x(s.distanceM).toFixed(1)},${y(s.rayM).toFixed(1)}`).join(" ");
  const o = los.firstObstruction;
  return (
    <svg className="profile" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Höhenprofil zwischen Standort und Ziel">
      <path d={terrain} className="pf-terrain" />
      <path d={ray} className={los.visible ? "pf-ray" : "pf-ray pf-blocked"} />
      {o && <circle cx={x(o.distanceM)} cy={y(o.terrainM)} r={5} className="pf-obstruction" />}
      <text x={PAD} y={H - 8} className="pf-label">
        0 km
      </text>
      <text x={W - PAD} y={H - 8} textAnchor="end" className="pf-label">
        {(los.distanceM / 1000).toFixed(2)} km
      </text>
      <text x={4} y={y(maxH) + 4} className="pf-label">
        {Math.round(maxH)} m
      </text>
      <text x={4} y={y(minH)} className="pf-label">
        {Math.round(minH)} m
      </text>
    </svg>
  );
}
