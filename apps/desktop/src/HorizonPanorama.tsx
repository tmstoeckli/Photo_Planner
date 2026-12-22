/**
 * 360°-Horizont (TER-003): Geländekante rund um den Standort aus der Horizontmaske des Kerns, mit dem
 * Unsicherheitsband der Refraktion (TER-005), den Tagesbahnen von Sonne und Mond (dieselben Bahnpunkte
 * wie die Zeitleiste), den Zielen und dem Bildfeld des Suchers. Ein Klick richtet den Sucher auf diesen
 * Azimut aus. Seit P3 Etappe 5 zusätzlich die Silhouetten von Gebäuden (grau) und Bewuchs (grün, TER-004).
 * Seit P3 Etappe 10 (UC-02): Milchstrassenband ±10°, galaktischer Äquator, Zentrum, Scheitel und Fusspunkte des
 * Bogens sowie das Panorama-Raster als gerade Rahmen (Breite = schmalste Stelle des Bildes, Höhe = vertikaler
 * Bildwinkel; der tatsächliche Rand ist trapezförmig); die Höhenachse reicht dann bis über den Bogen (Gelände
 * bleibt davor), die Zeichnung wird entsprechend höher.
 *
 * Gerechnet wird im Kern; hier wird nur gezeichnet. Ob ein Bahnpunkt vor oder hinter dem Gelände liegt,
 * wird für die Darstellung zwischen zwei Maskenpunkten linear interpoliert – massgebend für Zeiten sind
 * die Kontakte in «Sonne und Mond» (Kern, feineres Raster).
 */
import { useState } from "react";
import type { BodyView, DayEvents, HorizonMask, MilkyWayArch, ObstacleHorizon, PlanetView, SkyGrid, SkyObjectsView, TrackPoint } from "./api.ts";
import { bandQuads, tileRect, tileTitle, wrappedPolygons, wrapRuns } from "./milkyWay.ts";
import { edgeText, obstacleAt, obstacleRuns } from "./obstacles.ts";
import { localTime } from "./SkyEvents.tsx";
import { fromView, tickStep, toView } from "./axisZoom.ts";
import { AxisZoomButtons, pointerFraction, useAxisZoom } from "./AxisZoom.tsx";

const W = 1000;
const TOP = 8;
/** Höhe der Zeichnung ohne bzw. mit Milchstrasse/Raster (viewBox-Einheiten). */
const H_LOW = 230;
const H_HIGH = 420;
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
  /** Milchstrassenbogen (UC-02), falls eingeschaltet. */
  milkyWay?: MilkyWayArch | null;
  /** Panorama-Raster am Himmel, falls eingeschaltet. */
  grid?: SkyGrid | null;
  /** Planeten (AST-003) zur eingestellten Zeit, falls eingeschaltet. */
  planets?: PlanetView[] | null;
  /** Satellitenbahn, Kometen und Radianten (AST-007), falls eingeschaltet. */
  skyObjects?: SkyObjectsView | null;
  onAim: (azimuthDeg: number) => void;
}

const COMPASS = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"];

export function HorizonPanorama({ mask, obstacles = null, events, bodies, targets, view, milkyWay = null, grid = null, planets = null, skyObjects = null, onAim }: Props) {
  // G2: Azimut vergrössern (Mausrad, Knöpfe, bis 10°), Ziehen verschiebt, Klick ohne Ziehen richtet den Sucher aus.
  const z = useAxisZoom(10 / 360);
  const [hover, setHover] = useState<number | null>(null);
  const norm = (az: number) => ((az % 360) + 360) % 360;
  const inView = (az: number) => {
    const v = toView(z.win, norm(az) / 360);
    return v >= -0.02 && v <= 1.02;
  };
  // Höhenachse aus dem sichtbaren Ausschnitt (vergrössert: nur das Gelände im Fenster).
  const pts = mask.points.filter((p) => p.elevationDeg > -89 && (!z.zoomed || inView(p.azimuthDeg)));
  // Nahe Hindernisse können sehr hoch stehen; die Skala reicht für sie höchstens bis 45°.
  const obstacleMax = obstacles
    ? Math.min(45, Math.max(-90, ...obstacles.buildings.points.map((p) => p.elevationDeg), ...obstacles.vegetation.points.map((p) => p.elevationDeg), ...(obstacles.surface?.points ?? []).map((p) => p.elevationDeg)))
    : -90;
  const maxH = Math.max(
    0,
    obstacleMax,
    ...pts.map((p) => p.elevationBandDeg?.[1] ?? p.elevationDeg),
    ...targets.filter((t) => !z.zoomed || inView(t.azimuthDeg)).map((t) => t.elevationDeg),
  );
  const minH = Math.min(-1, ...pts.map((p) => p.elevationDeg), ...(grid ? [grid.extent.elevationFromDeg] : []));
  const lo = Math.floor(minH) - 1;
  // Mit Milchstrasse oder Raster reicht die Achse über den Bogen (Bandrand) bzw. den Ausschnitt, höchstens 90°.
  const skyTop = Math.max(
    milkyWay ? milkyWay.geometry.apexElevationObservedDeg + milkyWay.bandHalfWidthDeg + 2 : -90,
    grid ? Math.max(grid.extent.elevationToDeg, ...grid.tiles.flatMap((t) => t.outline.map((o) => o[1]))) + 1 : -90,
  );
  const hi = Math.min(90, Math.max(10, Math.ceil(maxH + 8), Math.ceil(skyTop)));
  const H = milkyWay || grid ? H_HIGH : H_LOW;
  const BOTTOM = H - 25;
  const x = (az: number) => toView(z.win, norm(az) / 360) * W;
  /** Ohne Umbruch (für stetig gemachte Flächen; ausserhalb 0…360° schneidet die Zeichnung ab). */
  const xr = (az: number) => toView(z.win, az / 360) * W;
  /** Breite eines Winkels in Zeichnungseinheiten. */
  const dw = (deg: number) => (deg / 360 / z.win.span) * W;
  const poly = (ps: [number, number][]) => ps.map(([a, e]) => `${xr(a).toFixed(1)},${y(e).toFixed(1)}`).join(" ");
  const y = (el: number) => TOP + ((hi - Math.max(lo - 2, Math.min(hi + 2, el))) / (hi - lo)) * (BOTTOM - TOP);
  const edge = (p: { elevationDeg: number }) => (p.elevationDeg > -89 ? p.elevationDeg : lo - 2);

  const n = mask.points.length;
  const closed = n > 0 ? [...mask.points, { ...mask.points[0]!, azimuthDeg: 360 }] : [];
  const terrain = `M${xr(0).toFixed(1)},${BOTTOM} ${closed.map((p) => `L${x(p.azimuthDeg === 360 ? 359.9999 : p.azimuthDeg).toFixed(1)},${y(edge(p)).toFixed(1)}`).join(" ")} L${xr(360).toFixed(1)},${y(edge(closed.at(-1) ?? { elevationDeg: -90 })).toFixed(1)} L${xr(360).toFixed(1)},${BOTTOM} Z`;
  const band = closed.every((p) => p.elevationBandDeg)
    ? `M${closed.map((p) => `${x(p.azimuthDeg === 360 ? 359.9999 : p.azimuthDeg).toFixed(1)},${y(p.elevationBandDeg![1]).toFixed(1)}`).join(" L")} L${[...closed]
        .reverse()
        .map((p) => `${x(p.azimuthDeg === 360 ? 359.9999 : p.azimuthDeg).toFixed(1)},${y(p.elevationBandDeg![0]).toFixed(1)}`)
        .join(" L")} Z`
    : null;
  const gaps = mask.points.filter((p) => p.coverageM < mask.maxDistanceM);

  function azFromPointer(e: React.PointerEvent<SVGSVGElement>): number | null {
    const r = e.currentTarget.getBoundingClientRect();
    if (r.width === 0) return null;
    return Math.min(359.99, Math.max(0, fromView(z.win, pointerFraction(e.currentTarget, e.clientX)) * 360));
  }
  // Teilstriche: ganz alle 45° (Himmelsrichtungen), vergrössert feiner (bis 1°).
  const tick = tickStep(z.win, 360, [45, 15, 10, 5, 2, 1], 10);
  const ticks: number[] = [];
  for (let a = Math.ceil((z.win.from * 360) / tick) * tick; a <= (z.win.from + z.win.span) * 360 + 1e-9; a += tick) ticks.push(a);
  const tickLabel = (a: number) => (a % 45 === 0 ? (COMPASS[(a / 45) % 8] ?? "N") + (z.zoomed ? ` ${a % 360}°` : "") : `${a}°`);

  const hoverEdge = hover === null ? null : maskAt(mask, hover);
  const hoverPoint = hover === null ? null : mask.points[Math.round(hover / mask.stepDeg) % n];

  return (
    <div className="panorama">
      <div className="zoom-bar">
        <span className="muted">Mausrad: Azimut vergrössern · Ziehen: verschieben · Klick: Sucher ausrichten</span>
        <AxisZoomButtons z={z} label={`${Math.round(z.win.from * 360)}°–${Math.round((z.win.from + z.win.span) * 360)}°`} />
      </div>
      <svg
        ref={z.ref}
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        style={{ height: `${H}px` }}
        role="img"
        aria-label="360°-Horizont: Klick richtet den Sucher auf diesen Azimut aus"
        className={z.zoomed ? "zoomed" : undefined}
        onPointerMove={(e) => {
          if (z.panning()) z.movePan(e);
          setHover(azFromPointer(e));
        }}
        onPointerLeave={() => setHover(null)}
        onPointerDown={(e) => {
          if (e.button === 0 || e.button === 2) z.startPan(e);
        }}
        onPointerUp={(e) => {
          const moved = z.endPan(e);
          if (moved || e.button !== 0) return;
          const az = azFromPointer(e);
          if (az !== null) onAim(Math.round(az * 10) / 10);
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        <rect className="pn-sky" x={0} y={0} width={W} height={BOTTOM} />
        {view && (
          <rect
            className="pn-view"
            x={x(view.azimuthDeg - view.horizontalDeg / 2)}
            y={y(view.elevationDeg + view.verticalDeg / 2)}
            width={Math.max(2, dw(view.horizontalDeg))}
            height={Math.max(2, y(view.elevationDeg - view.verticalDeg / 2) - y(view.elevationDeg + view.verticalDeg / 2))}
          />
        )}
        <line className="pn-zero" x1={0} x2={W} y1={y(0)} y2={y(0)} />
        {milkyWay &&
          bandQuads(milkyWay, lo - 2).map((q, i) => <polygon key={`mw${i}`} className="pn-mw-band" points={poly(q)} />)}
        {milkyWay &&
          wrapRuns(milkyWay.equator).map((run, i) => (
            <polyline key={`eq${i}`} className="pn-mw-equator" points={run.map((p) => `${x(p.azimuthDeg).toFixed(1)},${y(p.elevationDeg).toFixed(1)}`).join(" ")} />
          ))}
        {grid?.tiles.map((t) =>
          wrappedPolygons(tileRect(grid, t), 359).map((o, k) => (
            <g key={`t${t.index}-${k}`} className="pn-tile">
              <polygon points={poly(o)}>
                <title>{tileTitle(grid, t)}</title>
              </polygon>
              {k === 0 && (
                <text x={x(t.azimuthDeg)} y={y(t.elevationDeg) + 4} textAnchor="middle">
                  {t.index}
                </text>
              )}
            </g>
          )),
        )}
        {band && <path className="pn-band" d={band} />}
        <path className="pn-terrain" d={terrain} />
        {obstacles &&
          (["surface", "vegetation", "buildings"] as const).map((kind) =>
            obstacleRuns(obstacles[kind]?.points ?? [], obstacles.stepDeg).map((run, i) => {
              const a = run[0]!;
              const b = run[run.length - 1]!;
              const d = `M${x(a.azimuthDeg).toFixed(1)},${BOTTOM} ${run
                .map((p) => `L${x(p.azimuthDeg).toFixed(1)},${y(p.elevationDeg).toFixed(1)}`)
                .join(" ")} L${(x(b.azimuthDeg) + dw(obstacles.stepDeg)).toFixed(1)},${y(b.elevationDeg).toFixed(1)} L${(
                x(b.azimuthDeg) + dw(obstacles.stepDeg)
              ).toFixed(1)},${BOTTOM} Z`;
              return <path key={`${kind}${i}`} className={`pn-obstacle pn-obstacle-${kind}`} d={d} />;
            }),
          )}
        {gaps.map((p) => (
          <rect key={p.azimuthDeg} className="pn-gap" x={x(p.azimuthDeg)} y={BOTTOM - 4} width={Math.max(1, dw(mask.stepDeg))} height={4} />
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
        {planets
          ?.filter((p) => p.elevationApparentDeg > lo && p.elevationApparentDeg < hi)
          .map((p) => (
            <g key={p.body} className={`pn-planet ${p.visibility === "HIDDEN" ? "pn-hidden" : ""}`}>
              <circle cx={x(p.azimuthDeg)} cy={y(p.elevationApparentDeg)} r={3} />
              <text x={x(p.azimuthDeg) + 5} y={y(p.elevationApparentDeg) - 4}>
                {p.name}
              </text>
              <title>
                {p.name}: Azimut {fmt(p.azimuthDeg)}°, Höhe {fmt(p.elevationApparentDeg)}°
                {p.magnitude !== null ? `, ${fmt(p.magnitude)} mag` : ""}
                {p.visibility === "HIDDEN" ? " (hinter dem Gelände)" : ""}
              </title>
            </g>
          ))}
        {skyObjects?.satellite && skyObjects.satellite.points.length > 1 && (
          <g className="pn-satellite">
            <path
              d={skyObjects.satellite.points
                .filter((p) => p.elevationDeg > lo && p.elevationDeg < hi)
                .map((p, i, a) => {
                  const jump = i > 0 && Math.abs(norm(p.azimuthDeg) - norm(a[i - 1]!.azimuthDeg)) > 180;
                  return `${i === 0 || jump ? "M" : "L"}${x(p.azimuthDeg).toFixed(1)},${y(p.elevationDeg).toFixed(1)}`;
                })
                .join(" ")}
            />
            <title>{skyObjects.satellite.name}: Bahn ± 10 min</title>
          </g>
        )}
        {[...(skyObjects?.comets ?? []), ...(skyObjects?.radiants ?? [])]
          .filter((m) => m.elevationDeg > lo && m.elevationDeg < hi)
          .map((m) => (
            <g key={m.label} className={m.tailPositionAngleDeg !== undefined ? "pn-comet" : "pn-radiant"}>
              <path d={`M${x(m.azimuthDeg) - 4},${y(m.elevationDeg)} h8 M${x(m.azimuthDeg)},${y(m.elevationDeg) - 4} v8`} />
              <text x={x(m.azimuthDeg) + 6} y={y(m.elevationDeg) - 4}>
                {m.label}
              </text>
              <title>
                {m.label}: Azimut {fmt(m.azimuthDeg)}°, Höhe {fmt(m.elevationDeg)}° {m.detail}
              </title>
            </g>
          ))}
        {milkyWay && (
          <g className="pn-mw-marks">
            <g className={`pn-mw-center ${milkyWay.center.visible ? "" : "pn-hidden"}`}>
              <circle cx={x(milkyWay.center.azimuthDeg)} cy={y(milkyWay.center.elevationDeg)} r={6} />
              <text x={x(milkyWay.center.azimuthDeg) + 8} y={y(milkyWay.center.elevationDeg) + 4}>
                Zentrum
              </text>
            </g>
            <g className="pn-mw-apex">
              <path
                d={`M${x(milkyWay.geometry.apexAzimuthDeg) - 5},${y(milkyWay.geometry.apexElevationObservedDeg) - 6} l5,6 l5,-6`}
              />
              <text x={x(milkyWay.geometry.apexAzimuthDeg)} y={y(milkyWay.geometry.apexElevationObservedDeg) - 9} textAnchor="middle">
                Scheitel
              </text>
            </g>
            {milkyWay.geometry.feetTerrain.map(
              (f, i) => f && <rect key={i} className="pn-mw-foot" x={x(f.azimuthDeg) - 4} y={y(f.elevationDeg) - 4} width={8} height={8} />,
            )}
          </g>
        )}
        {ticks.map((a) => {
          const tx = xr(a);
          const anchor = tx < 12 ? "start" : tx > W - 12 ? "end" : "middle";
          return (
            <g key={a} className="pn-tick">
              <line x1={tx} x2={tx} y1={BOTTOM} y2={BOTTOM + 4} />
              <text className="pn-compass" x={tx + (anchor === "start" ? 4 : anchor === "end" ? -4 : 0)} y={H - 6} textAnchor={anchor}>
                {tickLabel(a)}
              </text>
            </g>
          );
        })}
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
            {obstacles && ` · ${edgeText("Bewuchs", obstacleAt(obstacles.vegetation.points, obstacles.stepDeg, hover), "Lage unsicher")}`}
            {obstacles?.surface && obstacles.surface.points.length > 0 && ` · ${edgeText("Oberfläche", obstacleAt(obstacles.surface.points, obstacles.stepDeg, hover), "Lage unsicher")}`} · Klick richtet
            den Sucher aus
          </>
        ) : (
          <>
            Gelände bis {fmt(mask.maxDistanceM / 1000, 0)} km, Schritt {fmt(mask.stepDeg, 2)}°
            {band ? ", heller Saum = Refraktionsband" : ""}; Bahnen: durchgezogen vor, gestrichelt hinter dem Gelände; Punkte = volle Stunden
            {!mask.complete && " · rote Marken unten: Höhendaten fehlen vor der Suchdistanz"}
            {obstacles && " · grau: Gebäude, grün: Bewuchs"}
            {milkyWay && " · violett: Milchstrasse (Band ±10°, schematisch), Linie = galaktischer Äquator, Quadrate = Fusspunkte am Gelände"}
            {grid && ` · Rahmen: ${grid.tiles.length} Aufnahmen des Panorama-Rasters (Nummer = Reihenfolge)`}
          </>
        )}
      </p>
    </div>
  );
}
