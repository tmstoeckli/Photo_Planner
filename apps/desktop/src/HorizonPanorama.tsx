/**
 * 360°-Horizont (TER-003): Geländekante rund um den Standort aus der Horizontmaske des Kerns, mit dem
 * Unsicherheitsband der Refraktion (TER-005), den Tagesbahnen von Sonne und Mond (dieselben Bahnpunkte
 * wie die Zeitleiste), den Zielen und dem Bildfeld des Suchers. Ein Klick richtet den Sucher auf diesen
 * Azimut aus. Seit P3 Etappe 5 zusätzlich die Silhouetten von Gebäuden (grau) und Bewuchs (grün, TER-004).
 *
 * Gerechnet wird im Kern; hier wird nur gezeichnet. Ob ein Bahnpunkt vor oder hinter dem Gelände liegt,
 * wird für die Darstellung zwischen zwei Maskenpunkten linear interpoliert – massgebend für Zeiten sind
 * die Kontakte in «Sonne und Mond» (Kern, feineres Raster).
 */
import { useRef, useState } from "react";
import type { BodyView, DayEvents, HorizonMask, ObstacleHorizon, TrackPoint } from "./api.ts";
import { edgeText, obstacleAt, obstacleRuns } from "./obstacles.ts";
import { localTime } from "./SkyEvents.tsx";

const W = 1000;
const H = 230;
const TOP = 8;
const BOTTOM = 205;
const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

/** Höhenwinkel der Geländekante bei `az` (lineare Interpolation zwischen Maskenpunkten, nur Darstellung). */
export function maskAt(mask: HorizonMask, az: number): number {
  const n = mask.points.length;
  if (n === 0) return -90;
  const x = (((az % 360) + 360) % 360) / mask.stepDeg;
  const i0 = Math.floor(x) % n;
  const i1 = (i0 + 1) % n;
  const f = x - Math.floor(x);
  const a = mask.points[i0]!.elevationDeg;
  const b = mask.points[i1]!.elevationDeg;
  return a + f * (b - a);
}

export interface TrackSegment {
  visible: boolean;
  points: TrackPoint[];
}

/**
 * Teilt eine Bahn in Abschnitte vor bzw. hinter dem Gelände und am Nordsprung (0°/360°), damit keine
 * Linie quer über das Bild gezogen wird.
 */
export function trackSegments(points: TrackPoint[], mask: HorizonMask): TrackSegment[] {
  const out: TrackSegment[] = [];
  let cur: TrackSegment | null = null;
  let prev: TrackPoint | null = null;
  for (const p of points) {
    const visible = p.elevationObservedDeg >= maskAt(mask, p.azimuthDeg);
    const wrap = prev !== null && Math.abs(p.azimuthDeg - prev.azimuthDeg) > 180;
    if (!cur || cur.visible !== visible || wrap) {
      // Abschnitte überlappen um einen Punkt, damit die Linie durchgehend bleibt (nicht am Nordsprung).
      cur = { visible, points: prev && !wrap ? [prev] : [] };
      out.push(cur);
    }
    cur.points.push(p);
    prev = p;
  }
  return out;
}

export interface PanoramaTarget {
  label: string;
  azimuthDeg: number;
  elevationDeg: number;
}

interface Props {
  mask: HorizonMask;
  /** Silhouetten von Gebäuden und Bewuchs (TER-004), falls berechnet. */
  obstacles?: ObstacleHorizon | null;
  events: DayEvents | null;
  bodies: BodyView[] | null;
  targets: PanoramaTarget[];
  /** Blickrichtung und Bildwinkel des Suchers. */
  view: { azimuthDeg: number; elevationDeg: number; horizontalDeg: number; verticalDeg: number } | null;
  onAim: (azimuthDeg: number) => void;
}

const COMPASS = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"];

export function HorizonPanorama({ mask, obstacles = null, events, bodies, targets, view, onAim }: Props) {
  const svg = useRef<SVGSVGElement>(null);
  const [hover, setHover] = useState<number | null>(null);
  const pts = mask.points.filter((p) => p.elevationDeg > -89);
  // Nahe Hindernisse können sehr hoch stehen; die Skala reicht für sie höchstens bis 45°.
  const obstacleMax = obstacles
    ? Math.min(45, Math.max(-90, ...obstacles.buildings.points.map((p) => p.elevationDeg), ...obstacles.vegetation.points.map((p) => p.elevationDeg)))
    : -90;
  const maxH = Math.max(
    0,
    obstacleMax,
    ...pts.map((p) => p.elevationBandDeg?.[1] ?? p.elevationDeg),
    ...targets.map((t) => t.elevationDeg),
  );
  const minH = Math.min(-1, ...pts.map((p) => p.elevationDeg));
  const lo = Math.floor(minH) - 1;
  const hi = Math.max(10, Math.ceil(maxH + 8));
  const x = (az: number) => ((((az % 360) + 360) % 360) / 360) * W;
  const y = (el: number) => TOP + ((hi - Math.max(lo - 2, Math.min(hi + 2, el))) / (hi - lo)) * (BOTTOM - TOP);
  const edge = (p: { elevationDeg: number }) => (p.elevationDeg > -89 ? p.elevationDeg : lo - 2);

  const n = mask.points.length;
  const closed = n > 0 ? [...mask.points, { ...mask.points[0]!, azimuthDeg: 360 }] : [];
  const terrain = `M0,${BOTTOM} ${closed.map((p) => `L${x(p.azimuthDeg === 360 ? 359.9999 : p.azimuthDeg).toFixed(1)},${y(edge(p)).toFixed(1)}`).join(" ")} L${W},${y(edge(closed.at(-1) ?? { elevationDeg: -90 })).toFixed(1)} L${W},${BOTTOM} Z`;
  const band = closed.every((p) => p.elevationBandDeg)
    ? `M${closed.map((p) => `${x(p.azimuthDeg === 360 ? 359.9999 : p.azimuthDeg).toFixed(1)},${y(p.elevationBandDeg![1]).toFixed(1)}`).join(" L")} L${[...closed]
        .reverse()
        .map((p) => `${x(p.azimuthDeg === 360 ? 359.9999 : p.azimuthDeg).toFixed(1)},${y(p.elevationBandDeg![0]).toFixed(1)}`)
        .join(" L")} Z`
    : null;
  const gaps = mask.points.filter((p) => p.coverageM < mask.maxDistanceM);

  function azFromPointer(e: React.PointerEvent): number | null {
    const r = svg.current?.getBoundingClientRect();
    if (!r || r.width === 0) return null;
    return Math.min(359.99, Math.max(0, ((e.clientX - r.left) / r.width) * 360));
  }

  const hoverEdge = hover === null ? null : maskAt(mask, hover);
  const hoverPoint = hover === null ? null : mask.points[Math.round(hover / mask.stepDeg) % n];

  return (
    <div className="panorama">
      <svg
        ref={svg}
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        role="img"
        aria-label="360°-Horizont: Klick richtet den Sucher auf diesen Azimut aus"
        onPointerMove={(e) => setHover(azFromPointer(e))}
        onPointerLeave={() => setHover(null)}
        onPointerDown={(e) => {
          const az = azFromPointer(e);
          if (az !== null) onAim(Math.round(az * 10) / 10);
        }}
      >
        <rect className="pn-sky" x={0} y={0} width={W} height={BOTTOM} />
        {view && (
          <rect
            className="pn-view"
            x={x(view.azimuthDeg - view.horizontalDeg / 2)}
            y={y(view.elevationDeg + view.verticalDeg / 2)}
            width={Math.max(2, (view.horizontalDeg / 360) * W)}
            height={Math.max(2, y(view.elevationDeg - view.verticalDeg / 2) - y(view.elevationDeg + view.verticalDeg / 2))}
          />
        )}
        <line className="pn-zero" x1={0} x2={W} y1={y(0)} y2={y(0)} />
        {band && <path className="pn-band" d={band} />}
        <path className="pn-terrain" d={terrain} />
        {obstacles &&
          (["vegetation", "buildings"] as const).map((kind) =>
            obstacleRuns(obstacles[kind].points, obstacles.stepDeg).map((run, i) => {
              const a = run[0]!;
              const b = run[run.length - 1]!;
              const d = `M${x(a.azimuthDeg).toFixed(1)},${BOTTOM} ${run
                .map((p) => `L${x(p.azimuthDeg).toFixed(1)},${y(p.elevationDeg).toFixed(1)}`)
                .join(" ")} L${(x(b.azimuthDeg) + (obstacles.stepDeg / 360) * W).toFixed(1)},${y(b.elevationDeg).toFixed(1)} L${(
                x(b.azimuthDeg) +
                (obstacles.stepDeg / 360) * W
              ).toFixed(1)},${BOTTOM} Z`;
              return <path key={`${kind}${i}`} className={`pn-obstacle pn-obstacle-${kind}`} d={d} />;
            }),
          )}
        {gaps.map((p) => (
          <rect key={p.azimuthDeg} className="pn-gap" x={x(p.azimuthDeg)} y={BOTTOM - 4} width={Math.max(1, (mask.stepDeg / 360) * W)} height={4} />
        ))}
        {events?.timeline.map((c) =>
          trackSegments(c.points, mask).map((s, i) => (
            <polyline
              key={`${c.body}-${i}`}
              className={`pn-track pn-track-${c.body} ${s.visible ? "" : "pn-hidden"}`}
              points={s.points.map((p) => `${x(p.azimuthDeg).toFixed(1)},${y(p.elevationObservedDeg).toFixed(1)}`).join(" ")}
            />
          )),
        )}
        {events?.timeline.flatMap((c) =>
          c.points
            .filter((p, i) => i % 6 === 0 && p.elevationObservedDeg > lo && p.elevationObservedDeg < hi)
            .map((p) => (
              <g key={`${c.body}-h-${p.utc}`} className={`pn-hour pn-hour-${c.body}`}>
                <circle cx={x(p.azimuthDeg)} cy={y(p.elevationObservedDeg)} r={2.5} />
                <text x={x(p.azimuthDeg) + 4} y={y(p.elevationObservedDeg) - 3}>
                  {localTime(p.utc).slice(0, 2)}
                </text>
              </g>
            )),
        )}
        {targets.map((t) => (
          <g key={t.label} className="pn-target">
            <line x1={x(t.azimuthDeg)} x2={x(t.azimuthDeg)} y1={y(t.elevationDeg) - 10} y2={y(t.elevationDeg) + 4} />
            <text x={x(t.azimuthDeg)} y={y(t.elevationDeg) - 12} textAnchor="middle">
              {t.label}
            </text>
          </g>
        ))}
        {bodies?.map((b) => (
          <circle key={b.body} className={`pn-dot-${b.body}`} cx={x(b.azimuthDeg)} cy={y(b.elevationApparentDeg)} r={b.body === "sun" ? 6 : 5} />
        ))}
        {COMPASS.map((c, i) => (
          <text key={c} className="pn-compass" x={x(i * 45) + (i === 0 ? 4 : 0)} y={H - 6} textAnchor={i === 0 ? "start" : "middle"}>
            {c}
          </text>
        ))}
        {hover !== null && <line className="pn-cursor" x1={x(hover)} x2={x(hover)} y1={0} y2={BOTTOM} />}
      </svg>
      <p className="muted pn-readout">
        {hover !== null && hoverEdge !== null && hoverPoint ? (
          <>
            Azimut {fmt(hover)}° · Geländekante {hoverEdge > -89 ? `${fmt(hoverEdge, 2)}°` : "keine (Kimm)"}
            {hoverPoint.elevationDeg > -89 && ` · ${fmt(hoverPoint.distanceM / 1000)} km entfernt`}
            {hoverPoint.elevationBandDeg && ` · Band ${fmt(hoverPoint.elevationBandDeg[0], 2)}° … ${fmt(hoverPoint.elevationBandDeg[1], 2)}°`}
            {hoverPoint.coverageM < mask.maxDistanceM && ` · Höhendaten nur bis ${fmt(hoverPoint.coverageM / 1000)} km`}
            {obstacles && ` · ${edgeText("Gebäude", obstacleAt(obstacles.buildings.points, obstacles.stepDeg, hover))}`}
            {obstacles && ` · ${edgeText("Bewuchs", obstacleAt(obstacles.vegetation.points, obstacles.stepDeg, hover), "Lage unsicher")}`} · Klick richtet
            den Sucher aus
          </>
        ) : (
          <>
            Gelände bis {fmt(mask.maxDistanceM / 1000, 0)} km, Schritt {fmt(mask.stepDeg, 2)}°
            {band ? ", heller Saum = Refraktionsband" : ""}; Bahnen: durchgezogen vor, gestrichelt hinter dem Gelände; Punkte = volle Stunden
            {!mask.complete && " · rote Marken unten: Höhendaten fehlen vor der Suchdistanz"}
            {obstacles && " · grau: Gebäude, grün: Bewuchs"}
          </>
        )}
      </p>
    </div>
  );
}
