/**
 * Einfacher 2D-Sucher (VIS-001, ADR-0009). Zeichnet nur, was der Kern berechnet hat:
 * Bildfeld, Geländehorizont, Sonne/Mond massstabsgetreu (vom Gelände verdeckt), ihre Bahnen ± 3 h
 * (Punkte alle 10 min, Beschriftung je Stunde) und das Ziel. Seit P3 Etappe 2 zusätzlich den Sternhimmel
 * (AST-005): Sterne nach Helligkeit und Farbe, Sternbildlinien, Grenzen, Namen und ein gesuchtes Objekt.
 * Seit P3 Etappe 4 Deep-Sky-Objekte (AST-006): Umriss als Ellipse oder Zeichen je Typ, Objektbahn des Ziels.
 * Seit P3 Etappe 5 Gebäude und Bewuchs (TER-004) als Silhouetten vor dem Gelände.
 * Seit P3 Etappe 7 (VIS-004) Sternspuren, der Erdschatten auf dem Mond bei Mondfinsternissen und eine dunkle
 * Mondscheibe vor der Sonne. Die Darstellung ändert keine berechneten Lagen.
 * Seit P3 Etappe 8 (VIS-007) wählbare Hilfslinien (Drittel, Goldener Schnitt, Diagonalen, Mitte) und die Waage
 * (mathematischer Horizont); der Export rendert genau dieses SVG.
 * Seit P3 Etappe 9 (VIS-002) rechnet der Kern alle Lagen mit der Verzeichnung des Objektivprofils, wenn sie
 * eingeschaltet ist; der Horizont der Waage ist dann eine Kurve.
 */
import type { ImagePoint, Scene, StarView } from "./api.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { obstacleRuns } from "./obstacles.ts";
import { deepSkyClass, starColor, starRadius } from "./sky.ts";
import { DEFAULT_GUIDES, type GuideOptions, guideLines, imageX, imageY } from "./composition.ts";

/** Breite des Suchers in SVG-Einheiten (Export skaliert davon). */
export const VIEWFINDER_WIDTH = 720;
const WIDTH = VIEWFINDER_WIDTH;
/** Id des Sucher-SVG (für den Export). */
export const VIEWFINDER_ID = "viewfinder-svg";

export function Viewfinder({ scene, guides = DEFAULT_GUIDES }: { scene: Scene; guides?: GuideOptions }) {
  const frame = scene.fieldOfView.frame;
  const height = (WIDTH * frame.heightMm) / frame.widthMm;
  const toX = (u: number) => imageX(u, WIDTH);
  const toY = (v: number) => imageY(v, height);
  const pxPerMm = WIDTH / frame.widthMm;

  // Horizont als gefüllte Fläche bis zum unteren Rand (Punkte ausserhalb dürfen über den Rand ragen).
  const pts = scene.horizon.map((p) => `${toX(p.image.u).toFixed(1)},${toY(p.image.v).toFixed(1)}`);
  const first = scene.horizon[0];
  const last = scene.horizon[scene.horizon.length - 1];
  const terrain =
    first && last
      ? `M ${toX(first.image.u).toFixed(1)},${height * 4} L ${pts.join(" L ")} L ${toX(last.image.u).toFixed(1)},${height * 4} Z`
      : "";

  const sky = scene.sky;
  // Finsternisse (VIS-004): nur Darstellung aus den berechneten Lagen.
  const moon = scene.bodies.find((b) => b.body === "moon");
  const sun = scene.bodies.find((b) => b.body === "sun");
  const solarEclipse =
    !!moon?.image &&
    !!sun?.image &&
    Math.hypot(moon.image.xMm - sun.image.xMm, moon.image.yMm - sun.image.yMm) < moon.radiusMm + sun.radiusMm;
  const shadow = scene.lunarShadow;
  const poly = (l: ImagePoint[]) => l.map((p, i) => `${i === 0 ? "M" : "L"} ${toX(p.u).toFixed(1)},${toY(p.v).toFixed(1)}`).join(" ");
  // Namen: benannte Sterne bis 2,5 mag, höchstens 12 (hellste zuerst).
  const named: StarView[] = sky?.options.labels ? sky.stars.filter((st) => st.name && st.mag <= 2.5).slice(0, 12) : [];
  // Umriss nur, wenn er grösser als 6 px ist; sonst ein Zeichen je Typ.
  const outlineSize = (l: ImagePoint[]) => {
    const xs = l.map((p) => toX(p.u));
    const ys = l.map((p) => toY(p.v));
    return Math.max(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys));
  };
  // Beschriftung: Messier-Objekte und benannte Objekte, höchstens 30 (hellste zuerst).
  const dsoLabels = sky?.options.labels ? (sky.deepSky ?? []).filter((d) => d.messier || d.name).slice(0, 30) : [];
  const target = sky?.target ?? null;
  const path = target?.path.filter((p) => p.image && Math.abs(p.image.u) < 4 && Math.abs(p.image.v) < 4) ?? [];

  return (
    <svg
      id={VIEWFINDER_ID}
      xmlns="http://www.w3.org/2000/svg"
      className="viewfinder"
      viewBox={`0 0 ${WIDTH} ${height}`}
      role="img"
      aria-label="Virtueller Sucher: Bildfeld mit Geländehorizont, Sonne, Mond, Sternen und Ziel"
    >
      <defs>
        <clipPath id="frame">
          <rect x={0} y={0} width={WIDTH} height={height} />
        </clipPath>
        {moon?.image && (
          <clipPath id="moon-disc">
            <circle cx={toX(moon.image.u)} cy={toY(moon.image.v)} r={Math.max(moon.radiusMm * pxPerMm, 1.5)} />
          </clipPath>
        )}
      </defs>
      <rect x={0} y={0} width={WIDTH} height={height} className="vf-sky" />
      <g clipPath="url(#frame)">
        {sky?.milkyWay && (
          <g className="vf-milkyway">
            {sky.milkyWay.band.map((q, i) => (
              <path key={`mw${i}`} d={`${poly(q)} Z`} className="vf-mw-band" />
            ))}
            {sky.milkyWay.equator.map((l, i) => (
              <path key={`me${i}`} d={poly(l)} className="vf-mw-equator" />
            ))}
          </g>
        )}
        {sky && (
          <g className="vf-starsky">
            {sky.borders.map((l, i) => (
              <path key={`b${i}`} d={poly(l)} className="vf-con-border" />
            ))}
            {sky.lines.map((l, i) => (
              <path key={`l${i}`} d={poly(l)} className="vf-con-line" />
            ))}
            {sky.stars
              .filter((st) => (st.trail?.length ?? 0) > 1)
              .map((st) => (
                <polyline
                  key={`t${st.hip}-${st.name ?? ""}`}
                  points={st.trail!.map((p) => `${toX(p.u).toFixed(1)},${toY(p.v).toFixed(1)}`).join(" ")}
                  stroke={starColor(st.bv)}
                  strokeWidth={Math.max(0.6, starRadius(st.mag) * 0.9)}
                  className="vf-star-trail"
                />
              ))}
            {sky.stars.map((st) => (
              <circle
                key={`${st.hip}-${st.name ?? ""}`}
                cx={toX(st.image.u)}
                cy={toY(st.image.v)}
                r={starRadius(st.mag)}
                fill={starColor(st.bv)}
                className="vf-star"
              >
                <title>
                  {st.name ? `${st.name} · ` : ""}
                  {st.hip > 0 ? `HIP ${st.hip} · ` : ""}
                  {st.mag.toFixed(2)} mag · Az {st.azimuthDeg.toFixed(2)}° · Höhe {st.elevationDeg.toFixed(2)}°
                  {st.trailEndDeg ? ` · Spur endet bei Az ${st.trailEndDeg[0].toFixed(2)}° · Höhe ${st.trailEndDeg[1].toFixed(2)}°` : ""}
                </title>
              </circle>
            ))}
            {named.map((st) => (
              <text key={`n${st.hip}`} x={toX(st.image.u) + 6} y={toY(st.image.v) - 4} className="vf-star-name">
                {st.name}
              </text>
            ))}
            {sky.labels.map((l) => (
              <text key={l.id} x={toX(l.image.u)} y={toY(l.image.v)} className={`vf-con-name rank${l.rank}`} textAnchor="middle">
                {l.name}
              </text>
            ))}
          </g>
        )}
        {sky && (sky.deepSky ?? []).length > 0 && (
          <g className="vf-deepsky">
            {(sky.deepSky ?? []).map((d) => {
              const cls = `vf-dso vf-dso-${deepSkyClass(d.kind)}`;
              const title = (
                <title>
                  {d.designation}
                  {d.name ? ` · ${d.name}` : ""}
                  {d.mag !== null ? ` · ${d.mag.toFixed(1)} mag` : ""}
                  {d.majorArcmin !== null ? ` · ${d.majorArcmin.toFixed(1)}′` : ""}
                </title>
              );
              return d.outline.length > 2 && outlineSize(d.outline) > 6 ? (
                <path key={d.id} d={`${poly(d.outline)} Z`} className={cls}>
                  {title}
                </path>
              ) : (
                <rect key={d.id} x={toX(d.image.u) - 3} y={toY(d.image.v) - 3} width={6} height={6} className={cls}>
                  {title}
                </rect>
              );
            })}
            {dsoLabels.map((d) => (
              <text key={`t${d.id}`} x={toX(d.image.u) + 6} y={toY(d.image.v) + 12} className="vf-dso-name">
                {d.designation}
              </text>
            ))}
          </g>
        )}
        {path.length > 1 && (
          <g className="vf-object-path">
            <path
              d={path
                .map((p, i) => {
                  const gap = i > 0 && Date.parse(p.utc) - Date.parse(path[i - 1]!.utc) > 600_000;
                  return `${i === 0 || gap ? "M" : "L"} ${toX(p.image!.u).toFixed(1)},${toY(p.image!.v).toFixed(1)}`;
                })
                .join(" ")}
            />
            {path
              .filter((p) => new Date(p.utc).getUTCMinutes() === 0 && p.elevationDeg > -2)
              .map((p) => (
                <g key={p.utc}>
                  <circle cx={toX(p.image!.u)} cy={toY(p.image!.v)} r={2.5} />
                  <text x={toX(p.image!.u) + 5} y={toY(p.image!.v) - 5}>
                    {new Date(p.utc).toLocaleTimeString("de-CH", { timeZone: DISPLAY_TIME_ZONE, hour: "2-digit", minute: "2-digit" })}
                  </text>
                </g>
              ))}
          </g>
        )}
        {scene.tracks.map((t) => {
          // Nur Punkte nahe dem Bildfeld; bei Lücken (hinter der Kamera) neu ansetzen.
          const near = t.points.filter((p) => Math.abs(p.image.u) < 4 && Math.abs(p.image.v) < 4);
          if (near.length < 2) return null;
          const d = near
            .map((p, i) => {
              const gap = i > 0 && p.offsetMin - near[i - 1]!.offsetMin > 10;
              return `${i === 0 || gap ? "M" : "L"} ${toX(p.image.u).toFixed(1)},${toY(p.image.v).toFixed(1)}`;
            })
            .join(" ");
          return (
            <g key={t.body} className={t.body === "sun" ? "vf-track vf-track-sun" : "vf-track vf-track-moon"}>
              <path d={d} />
              {near
                .filter((p) => p.offsetMin !== 0 && p.offsetMin % 60 === 0)
                .map((p) => (
                  <g key={p.offsetMin}>
                    <circle cx={toX(p.image.u)} cy={toY(p.image.v)} r={2.5} />
                    <text x={toX(p.image.u) + 5} y={toY(p.image.v) - 5}>
                      {p.offsetMin > 0 ? "+" : "−"}
                      {Math.abs(p.offsetMin / 60)} h
                    </text>
                  </g>
                ))}
            </g>
          );
        })}
        {scene.bodies.map((b) =>
          b.image ? (
            <circle
              key={b.body}
              cx={toX(b.image.u)}
              cy={toY(b.image.v)}
              r={Math.max(b.radiusMm * pxPerMm, 1.5)}
              className={b.body === "sun" ? "vf-sun" : solarEclipse ? "vf-moon vf-moon-eclipse" : "vf-moon"}
            />
          ) : null,
        )}
        {shadow?.image && moon?.image && (
          <g className="vf-lunar-shadow" clipPath="url(#moon-disc)">
            <circle cx={toX(shadow.image.u)} cy={toY(shadow.image.v)} r={shadow.penumbraRadiusMm * pxPerMm} className="vf-penumbra" />
            <circle cx={toX(shadow.image.u)} cy={toY(shadow.image.v)} r={shadow.umbraRadiusMm * pxPerMm} className="vf-umbra" />
          </g>
        )}
        {terrain && <path d={terrain} className="vf-terrain" />}
        {scene.obstacles &&
          (["vegetation", "buildings"] as const).map((kind) =>
            obstacleRuns(scene.obstacles![kind], scene.obstacles!.stepDeg).map((run, i) => {
              const a = run[0]!;
              const b = run[run.length - 1]!;
              const d = `M ${toX(a.image.u).toFixed(1)},${height * 4} ${run
                .map((p) => `L ${toX(p.image.u).toFixed(1)},${toY(p.image.v).toFixed(1)}`)
                .join(" ")} L ${toX(b.image.u).toFixed(1)},${height * 4} Z`;
              return (
                <path key={`${kind}${i}`} d={d} className={`vf-obstacle vf-obstacle-${kind}`}>
                  <title>{kind === "buildings" ? "Gebäude" : "Bewuchs"}</title>
                </path>
              );
            }),
          )}
        {scene.target?.image && (
          <g className="vf-target" transform={`translate(${toX(scene.target.image.u)},${toY(scene.target.image.v)})`}>
            <line x1={-10} y1={0} x2={10} y2={0} />
            <line x1={0} y1={-10} x2={0} y2={10} />
          </g>
        )}
        {sky?.milkyWay?.center.image && sky.milkyWay.center.visible && (
          <g className="vf-gc" transform={`translate(${toX(sky.milkyWay.center.image.u)},${toY(sky.milkyWay.center.image.v)})`}>
            <path d="M -7 0 L 7 0 M 0 -7 L 0 7" />
            <circle r={4} />
            <text x={9} y={14}>
              Galaktisches Zentrum
            </text>
          </g>
        )}
        {target?.deepSky && target.deepSky.outline.length > 2 && (
          <path d={`${poly(target.deepSky.outline)} Z`} className="vf-dso-target" />
        )}
        {sky?.target?.image && (
          <g className="vf-sky-target" transform={`translate(${toX(sky.target.image.u)},${toY(sky.target.image.v)})`}>
            <circle r={9} />
            <text x={12} y={-10}>
              {sky.target.label}
            </text>
          </g>
        )}
        {/* Hilfslinien (VIS-007) */}
        <g className="vf-grid">
          {guideLines(guides).map((l, i) => (
            <line key={i} x1={toX(l.a[0])} y1={toY(l.a[1])} x2={toX(l.b[0])} y2={toY(l.b[1])} className={`vf-guide-${l.kind}`} />
          ))}
        </g>
        {guides.level && scene.levelLine && (
          <g className="vf-level">
            {/* Waage wie in der Kamera: Linie durch die Bildmitte, parallel zum Horizont (kippt mit Roll). */}
            <line className="vf-level-center" {...levelEnds(scene.levelLine, toX, toY, WIDTH, height / 2)}>
              <title>Waage: parallel zum Horizont durch die Bildmitte</title>
            </line>
            <text x={WIDTH - 8} y={height / 2 - 6} textAnchor="end" className="vf-level-label">
              Roll {fmtDeg(scene.pointing.rollDeg)}° · Neigung {fmtDeg(scene.pointing.elevationDeg)}°
            </text>
            {/* Mathematischer Horizont (Höhe 0°), wenn er im Bild liegt; mit Verzeichnung gebogen (VIS-002). */}
            {scene.levelHorizon ? (
              <path className="vf-level-horizon" d={poly(scene.levelHorizon)}>
                <title>Mathematischer Horizont (Höhe 0°)</title>
              </path>
            ) : (
              <line className="vf-level-horizon" {...levelEnds(scene.levelLine, toX, toY, WIDTH)}>
                <title>Mathematischer Horizont (Höhe 0°)</title>
              </line>
            )}
          </g>
        )}
      </g>
      <rect x={0.5} y={0.5} width={WIDTH - 1} height={height - 1} className="vf-border" />
    </svg>
  );
}

const fmtDeg = (v: number) => v.toLocaleString("de-CH", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/**
 * Gerade über die ganze Bildbreite mit der Richtung des mathematischen Horizonts: durch dessen Punkte oder,
 * mit `centerY`, parallel dazu durch die Bildmitte.
 */
function levelEnds(
  l: [ImagePoint, ImagePoint],
  toX: (u: number) => number,
  toY: (v: number) => number,
  width: number,
  centerY?: number,
) {
  const [a, b] = l;
  let [x1, y1] = [toX(a.u), toY(a.v)];
  const [x2, y2] = [toX(b.u), toY(b.v)];
  if (Math.abs(x2 - x1) < 1e-9) return { x1, y1: -10, x2: x1, y2: 10_000 };
  const k = (y2 - y1) / (x2 - x1);
  if (centerY !== undefined) [x1, y1] = [width / 2, centerY];
  return { x1: -10, y1: y1 + k * (-10 - x1), x2: width + 10, y2: y1 + k * (width + 10 - x1) };
}
