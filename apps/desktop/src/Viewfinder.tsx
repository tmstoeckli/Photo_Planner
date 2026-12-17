/**
 * Einfacher 2D-Sucher (VIS-001, ADR-0009). Zeichnet nur, was der Kern berechnet hat:
 * Bildfeld, Geländehorizont, Sonne/Mond massstabsgetreu (vom Gelände verdeckt), ihre Bahnen ± 3 h
 * (Punkte alle 10 min, Beschriftung je Stunde) und das Ziel. Seit P3 Etappe 2 zusätzlich den Sternhimmel
 * (AST-005): Sterne nach Helligkeit und Farbe, Sternbildlinien, Grenzen, Namen und ein gesuchtes Objekt.
 */
import type { ImagePoint, Scene, StarView } from "./api.ts";
import { starColor, starRadius } from "./sky.ts";

const WIDTH = 720;

export function Viewfinder({ scene }: { scene: Scene }) {
  const frame = scene.fieldOfView.frame;
  const height = (WIDTH * frame.heightMm) / frame.widthMm;
  const toX = (u: number) => ((u + 1) / 2) * WIDTH;
  const toY = (v: number) => ((1 - v) / 2) * height;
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
  const poly = (l: ImagePoint[]) => l.map((p, i) => `${i === 0 ? "M" : "L"} ${toX(p.u).toFixed(1)},${toY(p.v).toFixed(1)}`).join(" ");
  // Namen: benannte Sterne bis 2,5 mag, höchstens 12 (hellste zuerst).
  const named: StarView[] = sky?.options.labels ? sky.stars.filter((st) => st.name && st.mag <= 2.5).slice(0, 12) : [];

  return (
    <svg
      className="viewfinder"
      viewBox={`0 0 ${WIDTH} ${height}`}
      role="img"
      aria-label="Virtueller Sucher: Bildfeld mit Geländehorizont, Sonne, Mond, Sternen und Ziel"
    >
      <defs>
        <clipPath id="frame">
          <rect x={0} y={0} width={WIDTH} height={height} />
        </clipPath>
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
              className={b.body === "sun" ? "vf-sun" : "vf-moon"}
            />
          ) : null,
        )}
        {terrain && <path d={terrain} className="vf-terrain" />}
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
        {sky?.target?.image && (
          <g className="vf-sky-target" transform={`translate(${toX(sky.target.image.u)},${toY(sky.target.image.v)})`}>
            <circle r={9} />
            <text x={12} y={-10}>
              {sky.target.label}
            </text>
          </g>
        )}
        {/* Drittellinien */}
        {[1, 2].map((i) => (
          <g key={i} className="vf-grid">
            <line x1={(WIDTH * i) / 3} y1={0} x2={(WIDTH * i) / 3} y2={height} />
            <line x1={0} y1={(height * i) / 3} x2={WIDTH} y2={(height * i) / 3} />
          </g>
        ))}
      </g>
      <rect x={0.5} y={0.5} width={WIDTH - 1} height={height - 1} className="vf-border" />
    </svg>
  );
}
