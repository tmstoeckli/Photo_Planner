/**
 * Interaktive Zeitleiste (AST-002): Helligkeitsbänder der Sonne (Nacht, Dämmerungen, Tag, blaue und
 * goldene Stunde), Höhenkurven von Sonne und Mond über den lokalen Tag, Ereignismarken und der
 * gewählte Zeitpunkt. Klicken oder Ziehen setzt den Zeitpunkt, die Knöpfe springen um Sekunden bis
 * Jahre, die Wiedergabe läuft vor- oder rückwärts.
 *
 * Die Marken von Sonne und Mond am Zeitpunkt stammen aus derselben Szene wie der Sucher (gleicher
 * UTC-Zeitpunkt, gleiche Rechnung); die Kurven sind die Bahnpunkte des Kerns alle 10 min.
 *
 * Seit G2 lässt sich die Zeitachse vergrössern (Mausrad, Knöpfe, bis 30 min) und mit der rechten Maustaste
 * verschieben; Teilstriche und Beschriftung passen sich dem sichtbaren Zeitfenster an.
 */
import { useEffect, useRef, useState } from "react";
import type { BodyView, DayEvents, SunBand } from "./api.ts";
import { localTime } from "./SkyEvents.tsx";
import { fractionOf, PLAY_INTERVAL_MS, SPEEDS, STEPS, utcAtFraction, type Step } from "./timeline.ts";
import { fromView, tickStep, toView } from "./axisZoom.ts";
import { AxisZoomButtons, pointerFraction, useAxisZoom } from "./AxisZoom.tsx";

const W = 1000;
const H = 170;
const TOP = 14;
const BOTTOM = 150;

export const BAND_LABEL: Record<SunBand, string> = {
  night: "Nacht",
  astronomicalTwilight: "Astronomische Dämmerung",
  nauticalTwilight: "Nautische Dämmerung",
  civilTwilight: "Bürgerliche Dämmerung",
  day: "Tag",
  blueHour: "Blaue Stunde",
  goldenHour: "Goldene Stunde",
};

const OVERLAY: SunBand[] = ["blueHour", "goldenHour"];
const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

/** Bänder, in denen ein Zeitpunkt liegt (Hauptband zuerst). */
export function bandsAt(events: DayEvents, utc: string): SunBand[] {
  const t = Date.parse(utc);
  return events.sunBands
    .filter((b) => Date.parse(b.start) <= t && (t < Date.parse(b.end) || (b.endsAfterWindow && t <= Date.parse(b.end))))
    .sort((a, b) => Number(OVERLAY.includes(a.band)) - Number(OVERLAY.includes(b.band)))
    .map((b) => b.band);
}

interface Props {
  events: DayEvents;
  utc: string;
  /** Sonne und Mond aus der Sucherszene am selben Zeitpunkt (oder `null`, solange sie rechnet). */
  bodies: BodyView[] | null;
  onSet: (utc: string) => void;
  onStep: (step: Step, direction: 1 | -1) => void;
}

export function Timeline({ events, utc, bodies, onSet, onStep }: Props) {
  const [play, setPlay] = useState<0 | 1 | -1>(0);
  const [speed, setSpeed] = useState(2);
  const stepRef = useRef(onStep);
  stepRef.current = onStep;

  useEffect(() => {
    if (play === 0) return;
    const st = SPEEDS[speed];
    if (!st) return;
    const id = setInterval(() => stepRef.current(st, play), PLAY_INTERVAL_MS);
    return () => clearInterval(id);
  }, [play, speed]);

  const { from, to } = events;
  const totalMin = (Date.parse(to) - Date.parse(from)) / 60_000;
  const z = useAxisZoom(Math.min(1, 30 / Math.max(30, totalMin)));
  const fx = (f: number) => toView(z.win, f) * W;
  const x = (iso: string) => fx(fractionOf(iso, from, to) ?? (Date.parse(iso) < Date.parse(from) ? 0 : 1));
  const curves = events.timeline;
  const maxEl = Math.max(10, ...curves.flatMap((c) => c.points.map((p) => p.elevationObservedDeg)));
  const hi = Math.ceil(maxEl / 10) * 10;
  const lo = -20;
  const y = (el: number) => TOP + ((hi - Math.max(lo, Math.min(hi, el))) / (hi - lo)) * (BOTTOM - TOP);

  // Teilstriche je nach sichtbarem Fenster: ganzer Tag alle 2 h (Zwischenstrich je Stunde), bis hinunter zu 5 min.
  const stepMin = tickStep(z.win, totalMin, [120, 60, 30, 15, 10, 5]);
  const hours: { x: number; label: string | null }[] = [];
  const minor = stepMin >= 120 ? stepMin / 2 : stepMin;
  for (let t = Date.parse(from); t <= Date.parse(to); t += minor * 60_000) {
    const iso = new Date(t).toISOString();
    const vx = x(iso);
    if (vx < -1 || vx > W + 1) continue;
    const onStep = Math.round((t - Date.parse(from)) / 60_000) % stepMin === 0;
    hours.push({ x: vx, label: onStep ? (stepMin >= 60 ? localTime(iso).slice(0, 2) : localTime(iso).slice(0, 5)) : null });
  }
  const winText = `${localTime(utcAtFraction(z.win.from, from, to)).slice(0, 5)}–${localTime(utcAtFraction(z.win.from + z.win.span, from, to)).slice(0, 5)}`;
  const cursor = fractionOf(utc, from, to);
  const cx = cursor === null ? null : fx(cursor);
  const sun = bodies?.find((b) => b.body === "sun");
  const moon = bodies?.find((b) => b.body === "moon");
  const here = cursor === null ? [] : bandsAt(events, utc);

  function setFromPointer(e: React.PointerEvent<SVGSVGElement>) {
    onSet(utcAtFraction(fromView(z.win, pointerFraction(e.currentTarget, e.clientX)), from, to));
  }

  const markers = [
    ...events.bodies.flatMap((b) => [
      ...b.astronomical.map((c) => ({ utc: c.utc, body: b.body, text: c.rising ? "↑" : "↓" })),
      ...b.transits.map((t) => ({ utc: t.utc, body: b.body, text: "▲" })),
    ]),
  ];

  return (
    <div className="timeline">
      <div className="zoom-bar">
        <span className="muted">Mausrad: Zeitfenster vergrössern · rechte Maustaste ziehen: verschieben</span>
        <AxisZoomButtons z={z} label={winText} />
      </div>
      <svg
        ref={z.ref}
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        role="slider"
        aria-label="Zeitleiste: klicken oder ziehen setzt den Zeitpunkt"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={cursor === null ? undefined : Math.round(cursor * 100)}
        aria-valuetext={localTime(utc, true)}
        onPointerDown={(e) => {
          if (e.button === 2) return z.startPan(e);
          if (e.button !== 0) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          setFromPointer(e);
        }}
        onPointerMove={(e) => {
          if (z.panning()) z.movePan(e);
          else if (e.buttons === 1) setFromPointer(e);
        }}
        onPointerUp={(e) => z.endPan(e)}
        onContextMenu={(e) => e.preventDefault()}
      >
        {events.sunBands
          .filter((b) => !OVERLAY.includes(b.band))
          .map((b) => (
            <rect key={`${b.band}-${b.start}`} className={`tl-${b.band}`} x={x(b.start)} y={0} width={x(b.end) - x(b.start)} height={BOTTOM} />
          ))}
        {events.sunBands
          .filter((b) => OVERLAY.includes(b.band))
          .map((b) => (
            <rect key={`${b.band}-${b.start}`} className={`tl-${b.band}`} x={x(b.start)} y={0} width={x(b.end) - x(b.start)} height={8} />
          ))}
        <line className="tl-horizon" x1={0} x2={W} y1={y(0)} y2={y(0)} />
        {curves.map((c) => (
          <polyline
            key={c.body}
            className={`tl-curve tl-curve-${c.body}`}
            points={c.points.map((p) => `${x(p.utc).toFixed(1)},${y(p.elevationObservedDeg).toFixed(1)}`).join(" ")}
          />
        ))}
        {events.sunElevationCrossings.map((c) => (
          <g key={`${c.levelDeg}-${c.utc}`} className="tl-level">
            <line x1={x(c.utc)} x2={x(c.utc)} y1={y(c.levelDeg) - 6} y2={y(c.levelDeg) + 6} />
            <text x={x(c.utc) + 3} y={y(c.levelDeg) - 3}>
              {fmt(c.levelDeg, 0)}°
            </text>
          </g>
        ))}
        {markers.map((m) => (
          <text key={`${m.body}-${m.utc}-${m.text}`} className={`tl-mark tl-mark-${m.body}`} x={x(m.utc)} y={BOTTOM - 4} textAnchor="middle">
            {m.text}
          </text>
        ))}
        {hours.map((h, i) => (
          <g key={i} className="tl-hour">
            <line x1={h.x} x2={h.x} y1={BOTTOM} y2={BOTTOM + 4} />
            {h.label !== null && (
              <text x={h.x} y={H - 2} textAnchor="middle">
                {h.label}
              </text>
            )}
          </g>
        ))}
        {cx !== null && (
          <g className="tl-cursor">
            <line x1={cx} x2={cx} y1={0} y2={BOTTOM} />
            {sun && <circle className="tl-dot-sun" cx={cx} cy={y(sun.elevationApparentDeg)} r={5} />}
            {moon && <circle className="tl-dot-moon" cx={cx} cy={y(moon.elevationApparentDeg)} r={4} />}
          </g>
        )}
      </svg>
      <div className="tl-controls">
        {STEPS.map((s) => (
          <button key={`-${s.label}`} type="button" title={`${s.label} zurück`} onClick={() => onStep(s, -1)}>
            −{s.label}
          </button>
        ))}
        <span className="tl-play">
          <button type="button" aria-pressed={play === -1} title="Rücklauf" onClick={() => setPlay(play === -1 ? 0 : -1)}>
            ◀◀
          </button>
          <button type="button" title="Anhalten" onClick={() => setPlay(0)} disabled={play === 0}>
            ❚❚
          </button>
          <button type="button" aria-pressed={play === 1} title="Vorlauf" onClick={() => setPlay(play === 1 ? 0 : 1)}>
            ▶▶
          </button>
          <select aria-label="Schritt je Takt" value={speed} onChange={(e) => setSpeed(Number(e.target.value))}>
            {SPEEDS.map((s, i) => (
              <option key={s.label} value={i}>
                {s.label} / Takt
              </option>
            ))}
          </select>
        </span>
        {[...STEPS].reverse().map((s) => (
          <button key={`+${s.label}`} type="button" title={`${s.label} vor`} onClick={() => onStep(s, 1)}>
            +{s.label}
          </button>
        ))}
      </div>
      <p className="tl-readout">
        <strong>{localTime(utc, true)}:{localTime(utc).slice(6)}</strong>
        {here.length > 0 && <> · {here.map((b) => BAND_LABEL[b]).join(" + ")}</>}
        {sun && (
          <>
            {" "}
            · Sonne {fmt(sun.azimuthDeg)}° / {fmt(sun.elevationApparentDeg)}°
          </>
        )}
        {moon && (
          <>
            {" "}
            · Mond {fmt(moon.azimuthDeg)}° / {fmt(moon.elevationApparentDeg)}°
          </>
        )}
        {cursor === null && <span className="muted"> · Zeitpunkt ausserhalb des angezeigten Tages (wird nachgeladen)</span>}
      </p>
    </div>
  );
}
