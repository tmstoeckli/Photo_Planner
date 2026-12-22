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
 * Seit der Gestaltungs-Etappe G1 lässt sich der Sucher wie die Karte vergrössern und verschieben (`zoom`): Lagen und
 * echte Grössen (Sonne, Mond, Erdschatten) folgen dem Massstab, Schrift, Zeichen und Linien behalten ihre Grösse.
 * Der Export nutzt immer die ganze Zeichnung (ohne Zoom).
 * Seit G2: Vorschau beim Ausrichten mit der Maus (`preview`, verschiebt und dreht den Inhalt, bis der Kern die neue
 * Szene geliefert hat) und der Beschnittrahmen (`crop`); beides gehört nicht in den Export (Klasse `no-export`).
 */
import type { ImagePoint, Scene, StarView } from "./api.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { obstacleRuns } from "./obstacles.ts";
import { deepSkyClass, starColor, starRadius } from "./sky.ts";
import { planetDotRadius } from "./planets.ts";
import { DEFAULT_GUIDES, type GuideOptions, guideLines, imageX, imageY } from "./composition.ts";
import { NO_ZOOM, zx, zy, type Zoom } from "./zoom.ts";
import type { Crop } from "./crop.ts";

/** Breite des Suchers in SVG-Einheiten (Export skaliert davon). */
export const VIEWFINDER_WIDTH = 720;
const WIDTH = VIEWFINDER_WIDTH;
/** Id des Sucher-SVG (für den Export). */
export const VIEWFINDER_ID = "viewfinder-svg";

/** Höhe des Suchers in SVG-Einheiten (Breite VIEWFINDER_WIDTH, Seitenverhältnis des Bildfelds). */
export const viewfinderHeight = (scene: Scene) => (WIDTH * scene.fieldOfView.frame.heightMm) / scene.fieldOfView.frame.widthMm;

export interface ViewfinderProps {
  scene: Scene;
  guides?: GuideOptions;
  /** Vergrösserung (nur Darstellung); ohne Angabe die ganze Zeichnung. */
  zoom?: Zoom;
  /** Id des SVG; Vorgabe VIEWFINDER_ID (Export). */
  id?: string | null;
  svgRef?: React.Ref<SVGSVGElement>;
  bind?: React.SVGProps<SVGSVGElement>;
  className?: string | undefined;
  /** Vorschau beim Ziehen: Verschiebung (Zeichnungseinheiten) und Drehung [°] um die Bildmitte. */
  preview?: { dx: number; dy: number; rotateDeg: number } | null;
  /** Beschnittrahmen (Anteile des Bildfelds); `editing` zeigt die Griffe. */
  crop?: { crop: Crop; editing: boolean } | null;
  /** Umgebung (G2): Rahmen der gewählten Brennweite, mittig, Anteil von Breite und Höhe der Zeichnung. */
  cameraFrame?: { w: number; h: number; label: string } | null;
  /** Eigenes Foto als Hintergrund (VIS-005): Himmel und Geländefläche werden durchsichtig, die Lagen bleiben. */
  photo?: { href: string; opacity: number } | null;
}

export function Viewfinder({
  scene,
  guides = DEFAULT_GUIDES,
  zoom = NO_ZOOM,
  id = VIEWFINDER_ID,
  svgRef,
  bind,
  className,
  preview = null,
  crop = null,
  cameraFrame = null,
  photo = null,
}: ViewfinderProps) {
  const frame = scene.fieldOfView.frame;
  const height = viewfinderHeight(scene);
  const toX = (u: number) => zx(zoom, imageX(u, WIDTH));
  const toY = (v: number) => zy(zoom, imageY(v, height));
  const pxPerMm = (WIDTH / frame.widthMm) * zoom.s;
  const bottom = zy(zoom, height * 4);

  // Horizont als gefüllte Fläche bis zum unteren Rand (Punkte ausserhalb dürfen über den Rand ragen).
  const pts = scene.horizon.map((p) => `${toX(p.image.u).toFixed(1)},${toY(p.image.v).toFixed(1)}`);
  const first = scene.horizon[0];
  const last = scene.horizon[scene.horizon.length - 1];
  const terrain =
    first && last
      ? `M ${toX(first.image.u).toFixed(1)},${bottom} L ${pts.join(" L ")} L ${toX(last.image.u).toFixed(1)},${bottom} Z`
      : "";

  // Flächen, die den Himmel verdecken: Gelände und Hindernisse. Sie werden gezeichnet und dienen zugleich als Ausschnitt
  // für die blasse Zweitzeichnung verfolgter Körper (Satellit, Komet, Radiant), die dahinter stehen.
  const covers: { key: string; d: string; className: string; title?: string }[] = [];
  if (terrain) covers.push({ key: "terrain", d: terrain, className: "vf-terrain" });
  if (scene.obstacles)
    for (const kind of ["surface", "vegetation", "buildings"] as const)
      obstacleRuns(scene.obstacles[kind] ?? [], scene.obstacles.stepDeg).forEach((run, i) => {
        const a = run[0]!;
        const b = run[run.length - 1]!;
        const d = `M ${toX(a.image.u).toFixed(1)},${bottom} ${run
          .map((p) => `L ${toX(p.image.u).toFixed(1)},${toY(p.image.v).toFixed(1)}`)
          .join(" ")} L ${toX(b.image.u).toFixed(1)},${bottom} Z`;
        covers.push({ key: `${kind}${i}`, d, className: `vf-obstacle vf-obstacle-${kind}`, title: kind === "buildings" ? "Gebäude" : kind === "surface" ? "Oberfläche (swisstopo)" : "Bewuchs" });
      });
  const coverId = `${id ?? "vf"}-covered`;
  const satellite = scene.skyObjects?.satellite;
  const satelliteNow = satellite?.points.find((p) => p.offsetS === 0 && Math.abs(p.image.u) < 1.5 && Math.abs(p.image.v) < 1.5);
  const satelliteMark =
    satellite && satelliteNow ? (
      <g>
        <circle cx={toX(satelliteNow.image.u)} cy={toY(satelliteNow.image.v)} r={9} className="vf-satellite-now" />
        <text x={toX(satelliteNow.image.u) + 13} y={toY(satelliteNow.image.v) + 4} className="vf-object-label">
          {satellite.name}
          {satelliteNow.magnitude !== undefined ? ` ${satelliteNow.magnitude.toLocaleString("de-CH", { maximumFractionDigits: 1, minimumFractionDigits: 1 })} mag` : ""}
          {satelliteNow.sunlit ? "" : " (im Erdschatten)"}
        </text>
      </g>
    ) : null;
  const cometMarks = [...(scene.skyObjects?.comets ?? []), ...(scene.skyObjects?.radiants ?? [])].map((m) =>
    m.image && Math.abs(m.image.u) < 1.5 && Math.abs(m.image.v) < 1.5 ? (
      <g key={m.label} className={m.tailPositionAngleDeg !== undefined ? "vf-comet" : "vf-radiant"}>
        <path d={`M ${toX(m.image.u) - 9},${toY(m.image.v)} h 18 M ${toX(m.image.u)},${toY(m.image.v) - 9} v 18`} />
        <circle cx={toX(m.image.u)} cy={toY(m.image.v)} r={9} />
        <text x={toX(m.image.u) + 13} y={toY(m.image.v) - 6} className="vf-object-label">
          {m.label} {m.detail}
        </text>
        <title>
          {m.label}: Azimut {m.azimuthDeg.toLocaleString("de-CH", { maximumFractionDigits: 1 })}°, Höhe{" "}
          {m.elevationDeg.toLocaleString("de-CH", { maximumFractionDigits: 1 })}°
          {m.tailPositionAngleDeg !== undefined ? `, Schweif Richtung PA ${Math.round(m.tailPositionAngleDeg)}°` : ""}
        </title>
      </g>
    ) : null,
  );

  const satelliteLayer = (() => {
    const t = scene.skyObjects?.satellite;
    if (!t) return null;
    const near = t.points.filter((p) => Math.abs(p.image.u) < 4 && Math.abs(p.image.v) < 4);
    // Auch der Punkt zur eingestellten Zeit allein zählt: Bei langer Brennweite liegen die Nachbarn weit ausserhalb.
    if (near.length === 0) return null;
    const d = near
      .map((p, i) => {
        const gap = i > 0 && p.offsetS - near[i - 1]!.offsetS > 15;
        return `${i === 0 || gap ? "M" : "L"} ${toX(p.image.u).toFixed(1)},${toY(p.image.v).toFixed(1)}`;
      })
      .join(" ");
    const now = near.find((p) => p.offsetS === 0);
    return (
      <g className="vf-track vf-track-satellite">
        <path d={d} />
        {near
          .filter((p) => p.offsetS !== 0 && p.offsetS % 60 === 0)
          .map((p) => (
            <g key={p.offsetS} className={p.sunlit ? "" : "vf-shadow"}>
              <circle cx={toX(p.image.u)} cy={toY(p.image.v)} r={2} />
              <text x={toX(p.image.u) + 4} y={toY(p.image.v) - 4}>
                {p.offsetS > 0 ? "+" : "−"}
                {Math.abs(p.offsetS / 60)} min
              </text>
            </g>
          ))}
        {satelliteMark}
        <title>
          {t.name}: Bahn ± 10 min, Punkte jede Minute; Bahnelemente {t.elementAgeDays.toLocaleString("de-CH", { maximumFractionDigits: 1 })} Tage alt
        </title>
      </g>
    );
  })();
  const showCovered = covers.length > 0 && (!!satelliteLayer || cometMarks.some(Boolean));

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
  // Echte Umrisse, grösster zuerst (innen liegende Stufen werden darüber gezeichnet); solche unter 6 px entfallen.
  const realContours = (c: ImagePoint[][] | undefined) =>
    (c ?? [])
      .filter((l) => l.length > 2 && outlineSize(l) > 6)
      .sort((a, b) => outlineSize(b) - outlineSize(a));
  // Beschriftung: Messier-Objekte und benannte Objekte, höchstens 30 (hellste zuerst).
  const dsoLabels = sky?.options.labels ? (sky.deepSky ?? []).filter((d) => d.messier || d.name).slice(0, 30) : [];
  const target = sky?.target ?? null;
  const path = target?.path.filter((p) => p.image && Math.abs(p.image.u) < 4 && Math.abs(p.image.v) < 4) ?? [];

  return (
    <svg
      id={id ?? undefined}
      ref={svgRef}
      xmlns="http://www.w3.org/2000/svg"
      className={[className ? `viewfinder ${className}` : "viewfinder", photo ? "on-photo" : ""].filter(Boolean).join(" ")}
      {...bind}
      viewBox={`0 0 ${WIDTH} ${height}`}
      role="img"
      aria-label="Virtueller Sucher: Bildfeld mit Geländehorizont, Sonne, Mond, Sternen und Ziel"
    >
      <defs>
        {showCovered && (
          <clipPath id={coverId}>
            {covers.map((cv) => (
              <path key={cv.key} d={cv.d} />
            ))}
          </clipPath>
        )}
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
      {photo && (
        <image href={photo.href} x={0} y={0} width={WIDTH} height={height} preserveAspectRatio="none" opacity={photo.opacity} className="vf-photo" />
      )}
      <g clipPath="url(#frame)">
        <g
          transform={
            preview
              ? `translate(${(preview.dx * zoom.s).toFixed(2)} ${(preview.dy * zoom.s).toFixed(2)}) rotate(${preview.rotateDeg.toFixed(3)} ${zx(zoom, WIDTH / 2).toFixed(2)} ${zy(zoom, height / 2).toFixed(2)})`
              : undefined
          }
        >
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
              const real = realContours(d.contours);
              if (real.length > 0) {
                return (
                  <g key={d.id} className={`${cls} vf-dso-real`}>
                    {real.map((c, i) => (
                      <path key={i} d={`${poly(c)} Z`} className={`vf-dso-level vf-dso-level-${Math.min(i, 2)}`}>
                        {i === 0 ? title : null}
                      </path>
                    ))}
                  </g>
                );
              }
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
        {scene.planets?.track &&
          (() => {
            const t = scene.planets.track;
            const near = t.points.filter((p) => Math.abs(p.image.u) < 4 && Math.abs(p.image.v) < 4);
            if (near.length < 2) return null;
            const d = near
              .map((p, i) => {
                const gap = i > 0 && p.offsetMin - near[i - 1]!.offsetMin > 10;
                return `${i === 0 || gap ? "M" : "L"} ${toX(p.image.u).toFixed(1)},${toY(p.image.v).toFixed(1)}`;
              })
              .join(" ");
            return (
              <g className="vf-track vf-track-planet">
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
          })()}
        {satelliteLayer}
        {cometMarks}
        {scene.planets?.planets.map((p) =>
          p.image && Math.abs(p.image.u) < 1.5 && Math.abs(p.image.v) < 1.5 ? (
            <g key={p.body} className="vf-planet">
              {p.radiusMm * pxPerMm > 1.5 ? (
                <circle cx={toX(p.image.u)} cy={toY(p.image.v)} r={p.radiusMm * pxPerMm} className="vf-planet-disc" />
              ) : (
                <circle cx={toX(p.image.u)} cy={toY(p.image.v)} r={planetDotRadius(p.magnitude)} />
              )}
              <text x={toX(p.image.u) + Math.max(p.radiusMm * pxPerMm, planetDotRadius(p.magnitude)) + 4} y={toY(p.image.v) - 4}>
                {p.name}
              </text>
              <title>
                {p.name}
                {p.magnitude !== null ? ` ${p.magnitude.toLocaleString("de-CH", { maximumFractionDigits: 1, minimumFractionDigits: 1 })} mag` : ""},
                Durchmesser {p.angularDiameterArcsec.toLocaleString("de-CH", { maximumFractionDigits: 1, minimumFractionDigits: 1 })}″
              </title>
            </g>
          ) : null,
        )}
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
        {covers.map((cv) => (
          <path key={cv.key} d={cv.d} className={cv.className}>
            {cv.title && <title>{cv.title}</title>}
          </path>
        ))}
        {/* Verfolgte Körper hinter Gelände oder Hindernissen: blass über der verdeckenden Fläche (nur dort sichtbar). */}
        {showCovered && (
          <g clipPath={`url(#${coverId})`} className="vf-covered no-export">
            {satelliteLayer}
            {cometMarks}
          </g>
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
        {target?.deepSky && realContours(target.deepSky.contours).length > 0 ? (
          <g className="vf-dso-target-real">
            {realContours(target.deepSky.contours).map((c, i) => (
              <path key={i} d={`${poly(c)} Z`} className={`vf-dso-target vf-dso-level-${Math.min(i, 2)}`} />
            ))}
          </g>
        ) : (
          target?.deepSky &&
          target.deepSky.outline.length > 2 && <path d={`${poly(target.deepSky.outline)} Z`} className="vf-dso-target" />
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
            <line className="vf-level-center" {...levelEnds(scene.levelLine, toX, toY, WIDTH, [zx(zoom, WIDTH / 2), zy(zoom, height / 2)])}>
              <title>Waage: parallel zum Horizont durch die Bildmitte</title>
            </line>
            <text x={WIDTH - 8} y={levelY(scene.levelLine, toX, toY, [zx(zoom, WIDTH / 2), zy(zoom, height / 2)], WIDTH - 8) - 6} textAnchor="end" className="vf-level-label">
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
      </g>
      {cameraFrame && <CameraFrame frame={cameraFrame} zoom={zoom} width={WIDTH} height={height} />}
      {crop && <CropOverlay crop={crop.crop} editing={crop.editing} zoom={zoom} width={WIDTH} height={height} />}
      <rect x={0.5} y={0.5} width={WIDTH - 1} height={height - 1} className="vf-border" />
    </svg>
  );
}

const fmtDeg = (v: number) => v.toLocaleString("de-CH", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/**
 * Gerade über die ganze Bildbreite mit der Richtung des mathematischen Horizonts: durch dessen Punkte oder,
 * mit `center` (Bildmitte am Bildschirm), parallel dazu durch die Bildmitte.
 */
function levelEnds(
  l: [ImagePoint, ImagePoint],
  toX: (u: number) => number,
  toY: (v: number) => number,
  width: number,
  center?: [number, number],
) {
  const [a, b] = l;
  let [x1, y1] = [toX(a.u), toY(a.v)];
  const [x2, y2] = [toX(b.u), toY(b.v)];
  if (Math.abs(x2 - x1) < 1e-9) return { x1: center ? center[0] : x1, y1: -10, x2: center ? center[0] : x1, y2: 10_000 };
  const k = (y2 - y1) / (x2 - x1);
  if (center !== undefined) [x1, y1] = center;
  return { x1: -10, y1: y1 + k * (-10 - x1), x2: width + 10, y2: y1 + k * (width + 10 - x1) };
}

/** Höhe der Linie durch die Bildmitte parallel zum Horizont an der Stelle x (für die Beschriftung). */
function levelY(l: [ImagePoint, ImagePoint], toX: (u: number) => number, toY: (v: number) => number, center: [number, number], x: number): number {
  const [a, b] = l;
  const dx = toX(b.u) - toX(a.u);
  if (Math.abs(dx) < 1e-9) return center[1];
  return center[1] + ((toY(b.v) - toY(a.v)) / dx) * (x - center[0]);
}

/** Beschnittrahmen: Fläche ausserhalb abgedunkelt, Rahmen, im Bearbeiten-Modus vier Eckgriffe (data-handle). */
/** Rahmen der gewählten Brennweite in der Umgebung (G2), mit abgedunkelter Umgebung. */
function CameraFrame({ frame, zoom, width, height }: { frame: { w: number; h: number; label: string }; zoom: Zoom; width: number; height: number }) {
  const x0 = zx(zoom, (width * (1 - frame.w)) / 2);
  const x1 = zx(zoom, (width * (1 + frame.w)) / 2);
  const y0 = zy(zoom, (height * (1 - frame.h)) / 2);
  const y1 = zy(zoom, (height * (1 + frame.h)) / 2);
  const W = zx(zoom, width);
  const H = zy(zoom, height);
  const X = zx(zoom, 0);
  const Y = zy(zoom, 0);
  return (
    <g className="vf-camera-frame">
      <path className="vf-camera-shade" fillRule="evenodd" d={`M${X},${Y} H${W} V${H} H${X} Z M${x0},${y0} V${y1} H${x1} V${y0} Z`} />
      <rect className="vf-camera-rect" x={x0} y={y0} width={Math.max(1, x1 - x0)} height={Math.max(1, y1 - y0)} />
      <text className="vf-camera-label" x={x0} y={Math.max(12, y0 - 5)}>
        {frame.label}
      </text>
    </g>
  );
}

function CropOverlay({ crop, editing, zoom, width, height }: { crop: Crop; editing: boolean; zoom: Zoom; width: number; height: number }) {
  const x1 = zx(zoom, crop.x * width);
  const y1 = zy(zoom, crop.y * height);
  const x2 = zx(zoom, (crop.x + crop.w) * width);
  const y2 = zy(zoom, (crop.y + crop.h) * height);
  const outer = `M 0,0 H ${width} V ${height} H 0 Z`;
  const inner = `M ${x1.toFixed(1)},${y1.toFixed(1)} V ${y2.toFixed(1)} H ${x2.toFixed(1)} V ${y1.toFixed(1)} Z`;
  const handles: ["nw" | "ne" | "sw" | "se", number, number][] = [
    ["nw", x1, y1],
    ["ne", x2, y1],
    ["sw", x1, y2],
    ["se", x2, y2],
  ];
  return (
    <g className="vf-crop no-export">
      <path d={`${outer} ${inner}`} fillRule="evenodd" className="vf-crop-shade" />
      <rect x={x1} y={y1} width={Math.max(0, x2 - x1)} height={Math.max(0, y2 - y1)} className={editing ? "vf-crop-frame editing" : "vf-crop-frame"} data-handle={editing ? "move" : undefined} />
      {editing &&
        handles.map(([h, x, y]) => <rect key={h} x={x - 6} y={y - 6} width={12} height={12} className={`vf-crop-handle ${h}`} data-handle={h} />)}
    </g>
  );
}
