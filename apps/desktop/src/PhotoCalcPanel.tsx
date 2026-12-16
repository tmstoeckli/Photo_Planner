/**
 * Fotorechner (CAL-001…005, P3 Etappe 1): Schärfentiefe/Fokus, Belichtung/ND, Astro, Panorama,
 * Zeitraffer/Speicher und Vergleich der Kombinationen. Alle Rechner lesen dieselbe Kombination
 * (Rig, Zubehör, Aufnahmeprofil), Standort, Ausrichtung und Zeit; gerechnet wird im Kern (`pp-calc`).
 */
import { useEffect, useState, type ReactNode } from "react";
import { PhotoCalcSettings } from "@photoplanner/contracts";
import { FoldToggle, useFold } from "./layout.tsx";
import { NumField } from "./CameraPanel.tsx";
import type { Result } from "./api.ts";
import {
  fmtDistance,
  fmtNum as n,
  fmtShutter,
  parseShutter,
  sectionValue,
  shutterText,
  type ComboReport,
  type DepthOfField,
  type FocusStack,
  type PhotoCalcReport,
  type Section,
} from "./photoCalc.ts";

type S = PhotoCalcSettings;

/** Unterabschnitt mit eigenem Einklappen. */
function Sub({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section className="calc-sub" {...useFold(id)}>
      <h2>
        <FoldToggle id={id} label={title} />
        {title}
      </h2>
      {children}
    </section>
  );
}

function Unavailable<T>({ s }: { s: Section<T> | null }) {
  return s && s.status === "UNAVAILABLE" ? <p className="error">Nicht berechenbar: {s.reason}</p> : null;
}

function Notes({ notes }: { notes: string[] | undefined }) {
  return (
    <>
      {(notes ?? []).map((t) => (
        <p key={t} className="notice">
          {t}
        </p>
      ))}
    </>
  );
}

/** Zeit als Eingabetext: «1/125» oder Sekunden. */
const shutterInput = (v: number) => (v < 0.3 ? `1/${Math.round(1 / v)}` : n(v, 3));

function ShutterField({ label, value, onCommit }: { label: string; value: number; onCommit: (v: number) => void }) {
  const [text, setText] = useState(shutterInput(value));
  useEffect(() => setText(shutterInput(value)), [value]);
  const v = parseShutter(text);
  const commit = () => (v !== null ? onCommit(v) : setText(shutterInput(value)));
  return (
    <label title="z. B. 1/125, 8 oder 2,5 (Sekunden)">
      {label}
      <input
        value={text}
        aria-invalid={v === null}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()}
      />
    </label>
  );
}

// ---------- Darstellung der Tiefe (log. Skala 0,1 m … 10 km) ----------

const LOG_MIN = -1;
const LOG_MAX = 4;
const x = (m: number | null, w: number) =>
  m === null ? w : Math.min(w, Math.max(0, ((Math.log10(Math.max(m, 0.1)) - LOG_MIN) / (LOG_MAX - LOG_MIN)) * (w - 30)));

function DepthBar({ dof, stack }: { dof: DepthOfField; stack: FocusStack | null }) {
  const w = 600;
  const ticks = [0.1, 1, 10, 100, 1000, 10000];
  return (
    <svg className="depth-bar" viewBox={`0 0 ${w} 58`} role="img" aria-label="Schärfebereich auf logarithmischer Distanzskala">
      <line x1={0} x2={w} y1={30} y2={30} className="axis" />
      {ticks.map((t) => (
        <g key={t}>
          <line x1={x(t, w)} x2={x(t, w)} y1={26} y2={34} className="axis" />
          <text x={x(t, w)} y={52} textAnchor="middle">
            {fmtDistance(t)}
          </text>
        </g>
      ))}
      <text x={w - 4} y={52} textAnchor="end">
        ∞
      </text>
      {stack?.positions.map((p, i) => (
        <rect key={i} x={x(p.nearM, w)} y={6 + (i % 2) * 5} width={Math.max(1, x(p.farM, w) - x(p.nearM, w))} height={4} className="stack" />
      ))}
      <rect x={x(dof.nearM, w)} y={20} width={Math.max(2, x(dof.farM, w) - x(dof.nearM, w))} height={20} className="sharp" />
      {dof.focusM !== null && <line x1={x(dof.focusM, w)} x2={x(dof.focusM, w)} y1={16} y2={44} className="focus" />}
      <line x1={x(dof.hyperfocalM, w)} x2={x(dof.hyperfocalM, w)} y1={16} y2={44} className="hyper" />
    </svg>
  );
}

// ---------- Vergleich ----------

function CompareTable({ combos, activeId }: { combos: ComboReport[]; activeId: string }) {
  const row = (label: string, cell: (c: ComboReport) => string) => (
    <tr key={label}>
      <th>{label}</th>
      {combos.map((c) => (
        <td key={c.rigId}>{cell(c)}</td>
      ))}
    </tr>
  );
  const v = sectionValue;
  return (
    <table className="calc-compare">
      <thead>
        <tr>
          <th />
          {combos.map((c, i) => (
            <th key={c.rigId} className={c.rigId === activeId ? "current" : undefined} title={c.label}>
              {i + 1}. {c.label}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {row("Brennweite (KB-äquiv.)", (c) => `${n(c.optics.focalMm, 1)} mm (${n(c.optics.focalEqMm, 1)} mm)`)}
        {row("Bildwinkel", (c) => `${n(c.optics.fieldOfView.horizontalDeg, 2)}° × ${n(c.optics.fieldOfView.verticalDeg, 2)}°`)}
        {row("Pixelabstand", (c) =>
          c.optics.pixelPitchUm === null
            ? "fehlt"
            : `${n(c.optics.pixelPitchUm, 2)} µm${c.optics.pixelPitchSource === "ASSUMED" ? " (Annahme 24 MP)" : ""}`,
        )}
        {row("Hyperfokaldistanz", (c) => (v(c.dof) ? fmtDistance(v(c.dof)!.hyperfocalM) : "–"))}
        {row("Schärfe von–bis", (c) => (v(c.dof) ? `${fmtDistance(v(c.dof)!.nearM)} – ${fmtDistance(v(c.dof)!.farM)}` : "–"))}
        {row("NPF (Vorgabe)", (c) => (v(c.astro)?.npfS != null ? fmtShutter(v(c.astro)!.npfS!) : "fehlt"))}
        {row("500er-Regel", (c) => (v(c.astro) ? fmtShutter(v(c.astro)!.rule500S) : "–"))}
        {row("Sternspur bei Zeit", (c) => (v(c.astro)?.trailPxAtShutter != null ? `${n(v(c.astro)!.trailPxAtShutter!, 1)} px` : "–"))}
        {row("Zeit mit Filtern", (c) => (v(c.exposure) ? shutterText(v(c.exposure)!.shutter) : "–"))}
        {row("Panorama", (c) => (v(c.panorama) ? `${v(c.panorama)!.columns} × ${v(c.panorama)!.rows} = ${v(c.panorama)!.frames}` : "–"))}
        {row("Zeitraffer", (c) => (v(c.timelapse) ? `${v(c.timelapse)!.frames} Bilder, ${fmtShutter(v(c.timelapse)!.shootingS)}` : "unmöglich"))}
        {row("Datei je Bild", (c) => (v(c.storage) ? `${n(v(c.storage)!.fileMb, 1)} MB${v(c.storage)!.estimated ? " (geschätzt)" : ""}` : "fehlt"))}
      </tbody>
    </table>
  );
}

// ---------- Panel ----------

export function PhotoCalcPanel({
  settings,
  onChange,
  result,
  error,
  activeRigId,
  contextText,
}: {
  settings: S;
  onChange: (s: S) => void;
  result: Result<PhotoCalcReport> | null;
  error: string | null;
  activeRigId: string;
  /** Was die Rechner aus Standort/Ausrichtung/Zeit lesen (Anzeige). */
  contextText: string;
}) {
  const [invalid, setInvalid] = useState<string | null>(null);
  /** Änderung übernehmen, wenn der Vertrag sie erlaubt. */
  const patch = <K extends keyof S>(key: K, value: Partial<S[K]>, drop: string[] = []) => {
    const part = { ...(settings[key] as object), ...value } as Record<string, unknown>;
    for (const d of drop) delete part[d];
    const r = PhotoCalcSettings.safeParse({ ...settings, [key]: part });
    if (r.success) {
      setInvalid(null);
      onChange(r.data);
    } else setInvalid(r.error.issues.map((i) => `${i.path.join(".")}: ${i.message}`).join("; "));
  };
  const opt = (v: number | null) => (v === null ? undefined : v);

  const c = result?.value.combos.find((x) => x.rigId === activeRigId) ?? result?.value.combos[0] ?? null;
  const dof = sectionValue(c?.dof);
  const stack = sectionValue(c?.stack);
  const exp = sectionValue(c?.exposure);
  const astro = sectionValue(c?.astro);
  const pano = sectionValue(c?.panorama);
  const tl = sectionValue(c?.timelapse);
  const st = sectionValue(c?.storage);
  const { shot, dof: d, exposure: e, astro: a, panorama: p, timelapse: t } = settings;

  return (
    <section className="panel wide calc" {...useFold("calc")}>
      <h2>
        <FoldToggle id="calc" label="Fotorechner" />
        Fotorechner
      </h2>
      <p className="muted">
        {c ? `Kombination: ${c.label}. ` : ""}
        {contextText}
      </p>
      {error && <p className="error">{error}</p>}
      {invalid && <p className="error">Eingabe nicht übernommen – {invalid}</p>}
      <Notes notes={c?.notes} />
      {c?.load.map((l) => (
        <p key={l.label} className={l.ok ? "muted" : "error"}>
          Traglast {l.label}: {n(l.payloadKg, 2)} kg von {n(l.maxLoadKg, 2)} kg {l.ok ? "– in Ordnung" : "– überschritten"}
          {l.missingWeights.length > 0 ? ` (ohne Gewicht: ${l.missingWeights.join(", ")}; Last ist eine Untergrenze)` : ""}
        </p>
      ))}

      <div className="calc-grid">
        <Sub id="calc-shot" title="Aufnahme">
          <div className="row">
            <NumField label="ISO" value={shot.iso} onCommit={(v) => v !== null && patch("shot", { iso: v })} />
            <ShutterField label="Zeit [s]" value={shot.shutterS} onCommit={(v) => patch("shot", { shutterS: v })} />
            <NumField label="Blende f/" value={shot.apertureF} onCommit={(v) => v !== null && patch("shot", { apertureF: v })} />
          </div>
          <div className="row">
            <NumField
              label="Weissabgleich [K]"
              value={shot.whiteBalanceK ?? null}
              allowEmpty
              placeholder="auto"
              onCommit={(v) => (v === null ? patch("shot", {}, ["whiteBalanceK"]) : patch("shot", { whiteBalanceK: Math.round(v) }))}
            />
            <label>
              Format
              <select value={shot.fileFormat} onChange={(ev) => patch("shot", { fileFormat: ev.target.value as S["shot"]["fileFormat"] })}>
                <option value="RAW">RAW</option>
                <option value="JPEG">JPEG</option>
                <option value="RAW_JPEG">RAW + JPEG</option>
              </select>
            </label>
          </div>
          {c && (
            <p className="muted">
              Brennweite {n(c.optics.focalMm, 1)} mm (KB-äquivalent {n(c.optics.focalEqMm, 1)} mm, Faktor {n(c.optics.formatFactor, 2)}) ·
              Bildwinkel {n(c.optics.fieldOfView.horizontalDeg, 2)}° × {n(c.optics.fieldOfView.verticalDeg, 2)}°
              {c.optics.megapixels !== null ? ` · ${n(c.optics.megapixels, 1)} MP, Pixelabstand ${n(c.optics.pixelPitchUm ?? 0, 2)} µm${c.optics.pixelPitchSource === "ASSUMED" ? " (angenommen)" : ""}` : " · Pixelzahl unbekannt"}
            </p>
          )}
        </Sub>

        <Sub id="calc-dof" title="Schärfentiefe und Fokus">
          <div className="row">
            <NumField
              label="Zerstreuungskreis = Diagonale ÷"
              value={d.cocDivisor}
              onCommit={(v) => v !== null && patch("dof", { cocDivisor: v })}
            />
            <NumField
              label="oder fest [mm]"
              value={d.cocMm ?? null}
              allowEmpty
              placeholder="Formel"
              onCommit={(v) => (v === null ? patch("dof", {}, ["cocMm"]) : patch("dof", { cocMm: v }))}
            />
            <label>
              Fokus
              <select value={d.focus} onChange={(ev) => patch("dof", { focus: ev.target.value as S["dof"]["focus"] })}>
                <option value="CAMERA">wie Kamera (Feld «Fokus»)</option>
                <option value="HYPERFOCAL">Hyperfokaldistanz</option>
              </select>
            </label>
          </div>
          <Unavailable s={c?.dof ?? null} />
          {dof && (
            <>
              <p>
                Hyperfokaldistanz <strong>{fmtDistance(dof.hyperfocalM)}</strong> · Fokus {fmtDistance(dof.focusM)} · scharf von{" "}
                <strong>{fmtDistance(dof.nearM)}</strong> bis <strong>{fmtDistance(dof.farM)}</strong>
                {dof.depthM !== null ? ` (Tiefe ${fmtDistance(dof.depthM)}` : " (Tiefe ∞"}
                {dof.inFrontM !== null ? `; davor ${fmtDistance(dof.inFrontM)}, dahinter ${fmtDistance(dof.behindM)})` : ")"}
              </p>
              <p className="muted">
                Zerstreuungskreis {n(dof.cocMm * 1000, 1)} µm · Airy-Scheibe {n(dof.airyDiskUm, 1)} µm
                {dof.magnification > 0 ? ` · Massstab 1:${n(1 / dof.magnification, 1)}` : ""}
              </p>
              <DepthBar dof={dof} stack={stack} />
              <Notes notes={dof.notes} />
            </>
          )}
          <div className="row">
            <NumField
              label="Stacking von [m]"
              value={d.stackNearM ?? null}
              allowEmpty
              placeholder="aus"
              onCommit={(v) => (v === null ? patch("dof", {}, ["stackNearM", "stackFarM"]) : patch("dof", { stackNearM: v }))}
            />
            <NumField
              label="bis [m]"
              value={d.stackFarM ?? null}
              allowEmpty
              placeholder="∞"
              onCommit={(v) => (v === null ? patch("dof", {}, ["stackFarM"]) : patch("dof", { stackFarM: v }))}
            />
            <NumField
              label="Überlappung [%]"
              value={Math.round(d.stackOverlap * 100)}
              allowZero
              onCommit={(v) => v !== null && patch("dof", { stackOverlap: v / 100 })}
            />
          </div>
          <Unavailable s={c?.stack ?? null} />
          {stack && (
            <table className="calc-table">
              <thead>
                <tr>
                  <th>#</th>
                  <th>Fokus</th>
                  <th>scharf von</th>
                  <th>bis</th>
                </tr>
              </thead>
              <tbody>
                {stack.positions.map((s, i) => (
                  <tr key={i}>
                    <td>{i + 1}</td>
                    <td>{fmtDistance(s.focusM)}</td>
                    <td>{fmtDistance(s.nearM)}</td>
                    <td>{fmtDistance(s.farM)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Sub>

        <Sub id="calc-exposure" title="Belichtung, ND und HDR">
          <div className="row">
            <NumField
              label="Filter ohne Profil [Stufen]"
              value={e.extraFilterStops}
              allowZero
              onCommit={(v) => v !== null && patch("exposure", { extraFilterStops: v })}
            />
            <NumField
              label="Gleichwertig: ISO"
              value={e.equivalentIso ?? null}
              allowEmpty
              placeholder="–"
              onCommit={(v) => (v === null ? patch("exposure", {}, ["equivalentIso"]) : patch("exposure", { equivalentIso: v }))}
            />
            <NumField
              label="Blende f/"
              value={e.equivalentApertureF ?? null}
              allowEmpty
              placeholder="–"
              onCommit={(v) =>
                v === null ? patch("exposure", {}, ["equivalentApertureF"]) : patch("exposure", { equivalentApertureF: v })
              }
            />
          </div>
          <Unavailable s={c?.exposure ?? null} />
          {exp && (
            <>
              <p>
                Lichtwert EV₁₀₀ {n(exp.ev100, 2)} · ohne Filter {shutterText(exp.base)}
                {exp.filters.length > 0 && (
                  <>
                    {" "}
                    · Filter:{" "}
                    {exp.filters.map((f) => `${f.label} (${n(f.stops, 2)}${f.counted ? "" : ", zählt nicht"})`).join(" + ")} = {n(exp.filterStops, 2)} Stufen
                    (Faktor {n(exp.filterFactor, 1)})
                  </>
                )}
              </p>
              <p>
                Belichtungszeit: <strong>{shutterText(exp.shutter)}</strong>
                {exp.equivalent && (
                  <>
                    {" "}
                    · gleichwertig bei ISO {exp.equivalent.iso}, f/{n(exp.equivalent.apertureF, 1)}: <strong>{shutterText(exp.equivalent.shutter)}</strong>
                  </>
                )}
              </p>
            </>
          )}
          <div className="row">
            <NumField label="HDR: Aufnahmen" value={e.hdrFrames} onCommit={(v) => v !== null && patch("exposure", { hdrFrames: Math.round(v) })} />
            <NumField label="Abstand [EV]" value={e.hdrStepEv} onCommit={(v) => v !== null && patch("exposure", { hdrStepEv: v })} />
            <NumField
              label="Dynamik Szene [EV]"
              value={e.sceneDynamicRangeEv ?? null}
              allowEmpty
              placeholder="–"
              onCommit={(v) =>
                v === null ? patch("exposure", {}, ["sceneDynamicRangeEv"]) : patch("exposure", { sceneDynamicRangeEv: v })
              }
            />
          </div>
          {exp && (
            <>
              <p>
                HDR-Reihe: {exp.hdr.frames.map((f) => shutterText(f)).join(" · ")}
                {exp.hdr.coveredDynamicRangeEv !== null ? ` · deckt ${n(exp.hdr.coveredDynamicRangeEv, 1)} EV ab` : ""}
                {exp.hdr.recommendedFrames !== null ? ` · empfohlen: ${exp.hdr.recommendedFrames} Aufnahmen` : ""}
              </p>
              <Notes notes={exp.notes} />
            </>
          )}
        </Sub>

        <Sub id="calc-astro" title="Astrobelichtung">
          <div className="row">
            <NumField
              label="Toleranz k (1 = punktförmig)"
              value={a.npfTolerance}
              onCommit={(v) => v !== null && patch("astro", { npfTolerance: v })}
            />
            <label>
              Deklination
              <select
                value={a.declination.mode}
                onChange={(ev) =>
                  patch("astro", { declination: ev.target.value === "MANUAL" ? { mode: "MANUAL", deg: astro?.declinationDeg ?? 0 } : { mode: "POINTING" } })
                }
              >
                <option value="POINTING">aus Sucher-Ausrichtung</option>
                <option value="MANUAL">fest</option>
              </select>
            </label>
            {a.declination.mode === "MANUAL" && (
              <label>
                δ [°]
                <input
                  inputMode="decimal"
                  defaultValue={String(a.declination.deg)}
                  key={a.declination.deg}
                  onBlur={(ev) => {
                    const v = Number(ev.target.value.replace(",", "."));
                    if (Number.isFinite(v)) patch("astro", { declination: { mode: "MANUAL", deg: v } });
                  }}
                />
              </label>
            )}
            <NumField
              label="Pixelabstand [µm] (falls Profil ohne)"
              value={a.pixelPitchUm ?? null}
              allowEmpty
              placeholder="Profil, sonst 24 MP"
              onCommit={(v) => (v === null ? patch("astro", {}, ["pixelPitchUm"]) : patch("astro", { pixelPitchUm: v }))}
            />
          </div>
          <Unavailable s={c?.astro ?? null} />
          {astro && (
            <>
              <p>
                NPF-Regel (Vorgabe): <strong>{astro.npfS !== null ? fmtShutter(astro.npfS) : "nicht berechenbar"}</strong>
                {astro.npfSimpleS !== null ? ` · NPF vereinfacht ${fmtShutter(astro.npfSimpleS)}` : ""} · 500er-Regel{" "}
                {fmtShutter(astro.rule500S)}
              </p>
              <p className="muted">
                δ = {n(astro.declinationDeg, 1)}° (
                {{ POINTING: "aus der Sucher-Ausrichtung", MANUAL: "fest", ASSUMED: "angenommen" }[astro.declinationSource]}) · eingestellte
                Zeit {fmtShutter(astro.shutterS)}
                {astro.trailPxAtShutter !== null ? ` → Sternspur ${n(astro.trailPxAtShutter, 1)} px` : ""}
              </p>
              {astro.tracker && (
                <p>
                  Startracker «{astro.tracker.label}»:{" "}
                  {astro.tracker.maxS !== null
                    ? `bis ${fmtShutter(astro.tracker.maxS)} (periodischer Fehler ${n(astro.tracker.driftArcsecS ?? 0, 3)}″/s)`
                    : "längste Zeit unbekannt"}
                </p>
              )}
              {astro.fieldRotation && (
                <p>
                  Bildfeldrotation {n(astro.fieldRotation.degPerMin, 3)}°/min · je Aufnahme {n(astro.fieldRotation.perExposureDeg, 3)}°
                  {astro.fieldRotation.cornerPx !== null ? ` (Ecke ${n(astro.fieldRotation.cornerPx, 1)} px)` : ""} · über die Sequenz{" "}
                  {n(astro.fieldRotation.sequenceDeg, 2)}°
                </p>
              )}
            </>
          )}
          <div className="row">
            <NumField
              label="Sequenz: Aufnahmen"
              value={a.sequenceFrames}
              onCommit={(v) => v !== null && patch("astro", { sequenceFrames: Math.round(v) })}
            />
            <NumField
              label="Pause [s]"
              value={a.sequenceGapS}
              allowZero
              onCommit={(v) => v !== null && patch("astro", { sequenceGapS: v })}
            />
          </div>
          {astro && (
            <>
              <p>
                Sequenz {astro.sequence.frames} × {fmtShutter(astro.sequence.exposureS)}: Dauer {fmtShutter(astro.sequence.totalS)}, Belichtung
                gesamt {fmtShutter(astro.sequence.integrationS)}
                {astro.sequence.endUtc ? ` · Ende ${new Date(astro.sequence.endUtc).toLocaleString("de-CH")}` : ""} · Himmel dreht sich{" "}
                {n(astro.sequence.rotationDeg, 2)}°, Sternspur {n(astro.sequence.trailArcDeg, 2)}° lang
              </p>
              <Notes notes={astro.notes} />
            </>
          )}
        </Sub>

        <Sub id="calc-pano" title="Panorama">
          <div className="row">
            <NumField label="Breite [°]" value={p.horizontalDeg} onCommit={(v) => v !== null && patch("panorama", { horizontalDeg: v })} />
            <NumField label="Höhe [°]" value={p.verticalDeg} onCommit={(v) => v !== null && patch("panorama", { verticalDeg: v })} />
            <NumField
              label="Überlappung [%]"
              value={Math.round(p.overlap * 100)}
              onCommit={(v) => v !== null && patch("panorama", { overlap: v / 100 })}
            />
          </div>
          <Unavailable s={c?.panorama ?? null} />
          {pano && (
            <>
              <p>
                <strong>
                  {pano.columns} × {pano.rows} = {pano.frames} Aufnahmen
                </strong>
                {pano.framesWithHdr !== pano.frames ? ` (mit HDR-Reihe ${pano.framesWithHdr})` : ""} · Schritt {n(pano.stepDeg[0], 1)}° /{" "}
                {n(pano.stepDeg[1], 1)}° · Überlappung {n(pano.actualOverlap[0] * 100, 0)} % / {n(pano.actualOverlap[1] * 100, 0)} %
                {pano.fullCircle ? " · Ring 360°" : ""}
              </p>
              {pano.resultPx && (
                <p className="muted">
                  Ergebnis etwa {n(pano.resultPx[0], 0)} × {n(pano.resultPx[1], 0)} px ({n((pano.resultPx[0] * pano.resultPx[1]) / 1e6, 0)} MP,
                  zylindrisch)
                </p>
              )}
              <Notes notes={pano.notes} />
            </>
          )}
        </Sub>

        <Sub id="calc-timelapse" title="Zeitraffer und Speicher">
          <div className="row">
            <ShutterField label="Intervall [s]" value={t.intervalS} onCommit={(v) => patch("timelapse", { intervalS: v })} />
            <NumField label="Videodauer [s]" value={t.clipS} onCommit={(v) => v !== null && patch("timelapse", { clipS: v })} />
            <NumField label="Bilder/s" value={t.fps} onCommit={(v) => v !== null && patch("timelapse", { fps: v })} />
            <NumField label="Karte [GB]" value={settings.storage.cardGb} onCommit={(v) => v !== null && patch("storage", { cardGb: v })} />
          </div>
          <Unavailable s={c?.timelapse ?? null} />
          {tl && (
            <>
              <p>
                <strong>{tl.frames} Bilder</strong> für {n(tl.clipS, 1)} s Video · Aufnahmedauer <strong>{fmtShutter(tl.shootingS)}</strong>
                {tl.endUtc ? ` (Ende ${new Date(tl.endUtc).toLocaleString("de-CH")})` : ""} · Zeitraffung {n(tl.speedup, 0)}×
              </p>
              <Notes notes={tl.notes} />
            </>
          )}
          <Unavailable s={c?.storage ?? null} />
          {st && (
            <>
              <p>
                Datei je Aufnahme {n(st.fileMb, 1)} MB{st.estimated ? " (geschätzt)" : ""} · Karte {n(st.cardGb, 1)} GB fasst{" "}
                {st.framesOnCard.toLocaleString("de-CH")} Aufnahmen
              </p>
              <ul className="muted">
                {st.needs.map((x) => (
                  <li key={x.label} className={x.fits ? undefined : "error"}>
                    {x.label}: {x.frames} Aufnahmen = {n(x.gb, 2)} GB{x.fits ? "" : " – passt nicht"}
                  </li>
                ))}
              </ul>
              <Notes notes={st.notes} />
            </>
          )}
        </Sub>
      </div>

      {result && result.value.combos.length > 1 && (
        <Sub id="calc-compare" title="Vergleich der Kombinationen">
          <CompareTable combos={result.value.combos} activeId={activeRigId} />
        </Sub>
      )}
      {result && <p className="muted small">Methode: {result.method.description}</p>}
    </section>
  );
}
