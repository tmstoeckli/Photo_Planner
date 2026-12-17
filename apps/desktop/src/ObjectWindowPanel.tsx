/**
 * Sichtbarkeitsfenster eines Himmelsobjekts (AST-006, UC-03): Objektbahn als Höhenkurve über die Nacht, Fenster
 * (Nacht, über der Mindesthöhe, ohne störenden Mond), Kulmination, bester Zeitpunkt und Mondabstand.
 * Ein Klick auf eine Zeit stellt Sucher, Karte und Zeitleiste auf diesen Zeitpunkt.
 */
import { useEffect, useState } from "react";
import type { ObjectWindow } from "./api.ts";
import { localTime } from "./SkyEvents.tsx";
import { Windows } from "./SkyQualityPanel.tsx";
import { clampMinElevation } from "./sky.ts";

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const hm = (utc: string) => localTime(utc).slice(0, 5);

interface Props {
  window: ObjectWindow | null;
  busy: boolean;
  minElevationDeg: number;
  onMinElevation: (deg: number) => void;
  onPick: (utc: string) => void;
}

const W = 640;
const H = 140;

/** Höhenkurve: x = Zeit, y = Höhe −10° … 90°; Nacht dunkel hinterlegt, Mindesthöhe gestrichelt, Mondstörung orange. */
function Curve({ w, onPick }: { w: ObjectWindow; onPick: (utc: string) => void }) {
  const t0 = Date.parse(w.from);
  const span = Date.parse(w.to) - t0;
  const x = (utc: string) => ((Date.parse(utc) - t0) / span) * W;
  const y = (el: number) => H - ((Math.max(-10, Math.min(90, el)) + 10) / 100) * H;
  const line = w.track.map((p, i) => `${i === 0 ? "M" : "L"} ${x(p.utc).toFixed(1)},${y(p.elevationDeg).toFixed(1)}`).join(" ");
  const moon = w.track.filter((p) => p.moonDisturbs && p.dark);
  const hours = w.track.filter((p) => new Date(p.utc).getUTCMinutes() === 0 && localTime(p.utc).slice(3, 5) === "00");
  return (
    <svg className="object-curve" viewBox={`0 0 ${W} ${H + 14}`} role="img" aria-label="Höhe des Objekts über die Nacht">
      {w.dark.map((d) => (
        <rect key={d.start} x={x(d.start)} y={0} width={Math.max(1, x(d.end) - x(d.start))} height={H} className="oc-night" />
      ))}
      {moon.map((p) => (
        <rect key={p.utc} x={x(p.utc)} y={H - 4} width={(w.stepS * 1000 * W) / span} height={4} className="oc-moon" />
      ))}
      <line x1={0} x2={W} y1={y(0)} y2={y(0)} className="oc-horizon" />
      <line x1={0} x2={W} y1={y(w.minElevationDeg)} y2={y(w.minElevationDeg)} className="oc-min" />
      <path d={line} className="oc-track" />
      <line x1={x(w.utc)} x2={x(w.utc)} y1={0} y2={H} className="oc-now" />
      {hours
        .filter((_, i) => i % 2 === 0)
        .map((p) => (
          <text key={p.utc} x={x(p.utc)} y={H + 12} textAnchor="middle" className="oc-hour">
            {hm(p.utc).slice(0, 2)}
          </text>
        ))}
      <rect
        x={0}
        y={0}
        width={W}
        height={H}
        className="oc-hit"
        onClick={(e) => {
          const r = (e.currentTarget as SVGRectElement).getBoundingClientRect();
          const frac = (e.clientX - r.left) / r.width;
          const step = w.stepS * 1000;
          onPick(new Date(Math.round((t0 + frac * span) / step) * step).toISOString().replace(".000Z", "Z"));
        }}
      >
        <title>Klicken: Zeit auf diesen Punkt stellen</title>
      </rect>
    </svg>
  );
}

export function ObjectWindowPanel({ window: w, busy, minElevationDeg, onMinElevation, onPick }: Props) {
  const [text, setText] = useState(String(minElevationDeg));
  useEffect(() => setText(String(minElevationDeg)), [minElevationDeg]);
  return (
    <div className="object-window">
      <div className="row">
        <strong>Sichtbarkeitsfenster</strong>
        {w && <span className="muted">Nacht vom {localTime(w.from, true).slice(0, 10)}</span>}
        <label>
          Mindesthöhe [°]
          <input
            type="text"
            inputMode="decimal"
            value={text}
            style={{ width: "3.5em" }}
            onChange={(e) => setText(e.target.value)}
            onBlur={() => {
              const v = clampMinElevation(Number(text.replace(",", ".")));
              setText(String(v));
              if (v !== minElevationDeg) onMinElevation(v);
            }}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          />
        </label>
        {busy && <span className="muted">rechne …</span>}
      </div>
      {w && (
        <>
          <Curve w={w} onPick={onPick} />
          <ul className="windows">
            <li>
              Astronomische Nacht: <Windows list={w.dark} onPick={onPick} empty="wird nicht dunkel" />
            </li>
            <li>
              Über {fmt(w.minElevationDeg, 0)}° bei Nacht: <Windows list={w.visible} onPick={onPick} empty="nicht sichtbar" />
            </li>
            <li>
              … und ohne störenden Mond: <Windows list={w.visibleMoonless} onPick={onPick} empty="keines" />
            </li>
            <li>
              Kulmination:{" "}
              <button type="button" className="link" onClick={() => onPick(w.culmination.utc)}>
                {hm(w.culmination.utc)}
              </button>{" "}
              · Az {fmt(w.culmination.azimuthDeg)}° · Höhe {fmt(w.culmination.elevationDeg)}°
              {w.bestInNight && w.bestInNight.utc !== w.culmination.utc && (
                <>
                  {" "}
                  · höchster Stand bei Nacht{" "}
                  <button type="button" className="link" onClick={() => onPick(w.bestInNight!.utc)}>
                    {hm(w.bestInNight.utc)}
                  </button>{" "}
                  ({fmt(w.bestInNight.elevationDeg)}°)
                </>
              )}
            </li>
            <li>
              Mond um {hm(w.utc)}: {fmt(w.moonSeparationDeg, 0)}° vom Objekt, {fmt(w.moonIlluminatedFraction * 100, 0)} % beleuchtet
              {w.minMoonSeparationInWindowDeg !== null && ` · kleinster Abstand im Fenster ${fmt(w.minMoonSeparationInWindowDeg, 0)}°`}
            </li>
          </ul>
          {w.notes.map((t) => (
            <p key={t} className="notice">
              {t}
            </p>
          ))}
        </>
      )}
    </div>
  );
}
