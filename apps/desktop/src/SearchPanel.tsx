/**
 * Rückwärtssuche UC-01 (SRCH-001/002/003): Formular, Fortschritt, Ranking mit Score-Aufschlüsselung,
 * verworfene Kandidaten und Begründung bei null Treffern. Gerechnet wird im Kern.
 */
import { FoldToggle, useFold } from "./layout.tsx";
import { Fragment, useEffect, useState } from "react";
import type { Result, SearchCandidate, SearchReport } from "./api.ts";
import { COMPOSITIONS, DEFAULT_WEIGHTS, SUN_RANGES, type CompositionId, type SearchForm, type SunRangeId } from "./search.ts";
import { utcToLocalSeconds } from "./timeline.ts";
import { ExportButtons } from "./ExchangePanel.tsx";
import { searchCalendar, searchTable } from "./exchange.ts";
import { AiWish } from "./AiWish.tsx";
import { CandidateCalendar, CandidateCompare } from "./SearchViews.tsx";
import { keepPicked, MAX_COMPARE, togglePicked } from "./searchViews.ts";

const fmt = (v: number, d = 2) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const local = (utc: string) => {
  const s = utcToLocalSeconds(utc);
  return `${s.slice(8, 10)}.${s.slice(5, 7)}.${s.slice(0, 4)} ${s.slice(11, 16)}`;
};
const hhmm = (utc: string) => utcToLocalSeconds(utc).slice(11, 16);
const VIS = { VISIBLE: "ganz frei", PARTLY_HIDDEN: "Rand am Gelände", HIDDEN: "verdeckt" } as const;
const WEIGHT_LABEL = {
  composition: "Komposition",
  sight: "Sicht",
  astronomy: "Astronomie",
  accessibility: "Erreichbarkeit",
  weather: "Wetter",
} as const;

interface Props {
  form: SearchForm;
  onChange: (f: SearchForm) => void;
  targets: { id: string; label: string }[];
  /** Standorte des Projekts (Ausgangspunkt der Erreichbarkeit). */
  observers: { id: string; label: string }[];
  observerLabel: string | null;
  drawing: "area" | "exclusion" | null;
  onDraw: (mode: "area" | "exclusion" | null) => void;
  /** Der angezeigte Auftrag wartet oder rechnet. */
  running: boolean;
  /** Fortschritt des angezeigten Auftrags (Anteil am ganzen Auftrag). */
  progress: { fraction: number; phase: string } | null;
  /** Hinweis zum Stand, z. B. «Zwischenstand nach 4 von 121 Monaten». */
  status: string | null;
  result: Result<SearchReport> | null;
  error: string | null;
  selectedRank: number | null;
  onStart: () => void;
  onPause: () => void;
  onCancel: () => void;
  /** Erinnerung an einen Treffer (SRCH-004), Vorlauf in Minuten. */
  onRemind: (c: SearchCandidate, leadMinutes: number) => void;
  onSelect: (c: SearchCandidate) => void;
  onApply: (c: SearchCandidate) => void;
}

function NumberField(props: { label: string; value: number | null; onChange: (v: number | null) => void; step?: number; min?: number; max?: number; optional?: boolean }) {
  const [text, setText] = useState(props.value === null ? "" : String(props.value));
  useEffect(() => setText(props.value === null ? "" : String(props.value)), [props.value]);
  return (
    <label>
      {props.label}
      <input
        inputMode="decimal"
        value={text}
        placeholder={props.optional ? "–" : undefined}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          const t = text.trim().replace(",", ".").replace("−", "-");
          if (t === "" && props.optional) return props.onChange(null);
          const v = Number(t);
          if (Number.isFinite(v) && (props.min === undefined || v >= props.min) && (props.max === undefined || v <= props.max)) props.onChange(v);
          else setText(props.value === null ? "" : String(props.value));
        }}
      />
    </label>
  );
}

/** Vorlauf der Erinnerung [min] mit Anzeigetext. */
export const LEADS: [number, string][] = [
  [4320, "3 Tage vorher"],
  [1440, "1 Tag vorher"],
  [120, "2 Stunden vorher"],
  [30, "30 Minuten vorher"],
];

export function SearchPanel(p: Props) {
  const f = p.form;
  const [lead, setLead] = useState(1440);
  const set = (patch: Partial<SearchForm>) => p.onChange({ ...f, ...patch });
  const r = p.result?.value;
  const [open, setOpen] = useState<number | null>(null);
  const [view, setView] = useState<"list" | "calendar" | "compare">("list");
  const [pickedRanks, setPicked] = useState<number[]>([]);
  const picked = keepPicked(pickedRanks, r?.candidates ?? []);

  return (
    <section className="panel search" {...useFold("search")}>
      <h2>
        <FoldToggle id="search" label="Rückwärtssuche" />
        Rückwärtssuche (UC-01)
      </h2>
      <div className="search-form">
        <AiWish form={f} onChange={p.onChange} targets={p.targets} />
        <fieldset>
          <legend>Was wird gesucht?</legend>
          <div className="row" role="radiogroup" aria-label="Suchmodus">
            <label className="radio">
              <input type="radio" checked={f.mode === "DATES"} onChange={() => set({ mode: "DATES" })} />
              Termine am aktiven Standort
            </label>
            <label className="radio">
              <input type="radio" checked={f.mode === "LOCATIONS"} onChange={() => set({ mode: "LOCATIONS" })} />
              Standorte im Suchgebiet
            </label>
          </div>
          <div className="row">
            <label>
              Körper
              <select value={f.body} onChange={(e) => set({ body: e.target.value as "moon" | "sun", ...(e.target.value === "sun" ? { minIlluminationPct: null } : {}) })}>
                <option value="moon">Mond</option>
                <option value="sun">Sonne</option>
              </select>
            </label>
            <label>
              Ziel
              <select value={f.targetId ?? ""} onChange={(e) => set({ targetId: e.target.value || null })}>
                <option value="">– wählen –</option>
                {p.targets.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.label}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {f.mode === "DATES" ? (
            <p className="muted">Standort: {p.observerLabel ?? "keiner – links einen Standort anlegen"}</p>
          ) : (
            <>
              <div className="row">
                <button type="button" className={p.drawing === "area" ? "active" : ""} onClick={() => p.onDraw(p.drawing === "area" ? null : "area")}>
                  {p.drawing === "area" ? "Zeichnen beenden" : f.area.length ? "Suchgebiet weiter zeichnen" : "Suchgebiet zeichnen"}
                </button>
                <button type="button" onClick={() => set({ area: [] })} disabled={!f.area.length}>
                  Gebiet löschen
                </button>
              </div>
              <div className="row">
                <button
                  type="button"
                  className={p.drawing === "exclusion" ? "active" : ""}
                  onClick={() => {
                    if (p.drawing === "exclusion") return p.onDraw(null);
                    set({ exclusions: [...f.exclusions.filter((z) => z.length >= 3), []] });
                    p.onDraw("exclusion");
                  }}
                >
                  {p.drawing === "exclusion" ? "Zone fertig" : "+ Ausschlusszone"}
                </button>
                <button type="button" onClick={() => set({ exclusions: [] })} disabled={!f.exclusions.length}>
                  Zonen löschen
                </button>
              </div>
              <p className="muted">
                Suchgebiet {f.area.length} Ecken, {f.exclusions.filter((z) => z.length >= 3).length} Ausschlusszone(n).{" "}
                {p.drawing ? "Kartenklicks setzen Ecken." : ""}
              </p>
              <NumberField label="Kamerahöhe über Grund [m]" value={f.cameraHeightM} min={0} max={500} onChange={(v) => v !== null && set({ cameraHeightM: v })} />
            </>
          )}
          <div className="row">
            <label>
              Von (Tag)
              <input type="date" value={f.startDate} onChange={(e) => set({ startDate: e.target.value })} />
            </label>
            <label>
              Bis (Tag, einschliesslich)
              <input type="date" value={f.endDate} onChange={(e) => set({ endDate: e.target.value })} />
            </label>
          </div>
        </fieldset>

        <fieldset>
          <legend>Lage zum Ziel</legend>
          <select
            aria-label="Kompositionsziel"
            value={f.composition}
            onChange={(e) => {
              const id = e.target.value as CompositionId;
              set({ composition: id, ...(id !== "CUSTOM" ? { horizontal: COMPOSITIONS[id].horizontal, vertical: COMPOSITIONS[id].vertical } : {}) });
            }}
          >
            {(Object.keys(COMPOSITIONS) as CompositionId[]).map((k) => (
              <option key={k} value={k}>
                {COMPOSITIONS[k].label}
              </option>
            ))}
          </select>
          {f.composition === "CUSTOM" && (
            <div className="row">
              <NumberField label="rechts [D]" value={f.horizontal} min={-5} max={5} onChange={(v) => v !== null && set({ horizontal: v })} />
              <NumberField label="oben [D]" value={f.vertical} min={-5} max={5} onChange={(v) => v !== null && set({ vertical: v })} />
            </div>
          )}
          <NumberField label="Toleranz [Scheibendurchmesser]" value={f.tolerance} min={0.05} max={10} onChange={(v) => v !== null && set({ tolerance: v })} />
          <p className="muted">D = Durchmesser von Mond/Sonne (≈ 0,5°). «Sitzt auf dem Ziel» = Mitte 0,5 D über dem Gipfel.</p>
        </fieldset>

        <fieldset>
          <legend>Bedingungen</legend>
          {f.body === "moon" && (
            <NumberField label="Mondbeleuchtung mindestens [%]" value={f.minIlluminationPct} optional min={0} max={100} onChange={(v) => set({ minIlluminationPct: v })} />
          )}
          <label>
            Sonnenhöhe
            <select value={f.sunRange} onChange={(e) => set({ sunRange: e.target.value as SunRangeId })}>
              {(Object.keys(SUN_RANGES) as SunRangeId[]).map((k) => (
                <option key={k} value={k}>
                  {SUN_RANGES[k].label}
                </option>
              ))}
            </select>
          </label>
          {f.sunRange === "CUSTOM" && (
            <div className="row">
              <NumberField label="min [°]" value={f.sunMin} min={-90} max={90} onChange={(v) => v !== null && set({ sunMin: v })} />
              <NumberField label="max [°]" value={f.sunMax} min={-90} max={90} onChange={(v) => v !== null && set({ sunMax: v })} />
            </div>
          )}
          <div className="row">
            <NumberField label="Distanz min [km]" value={f.distanceMinKm} optional min={0} max={200} onChange={(v) => set({ distanceMinKm: v })} />
            <NumberField label="max [km]" value={f.distanceMaxKm} optional min={0} max={200} onChange={(v) => set({ distanceMaxKm: v })} />
          </div>
          <label className="check">
            <input type="checkbox" checked={f.clearInBand} onChange={(e) => set({ clearInBand: e.target.checked })} />
            Sichtlinie im ganzen Refraktionsband frei
          </label>
          <label className="check">
            <input type="checkbox" checked={f.fitInFrame} onChange={(e) => set({ fitInFrame: e.target.checked })} />
            Scheibe und Ziel im Bildfeld der gewählten Kamera
          </label>
          <p className="muted">Sichtlinie zum Ziel und «Körper nicht hinter dem Gelände» werden immer geprüft.</p>
        </fieldset>

        <fieldset>
          <legend>Erreichbarkeit zu Fuss</legend>
          <label className="check">
            <input type="checkbox" checked={f.accessOn} onChange={(e) => set({ accessOn: e.target.checked })} />
            Nur Orte, die ich zu Fuss in der Zeit erreiche
          </label>
          {f.accessOn && (
            <>
              <label>
                Ausgangspunkt
                <select value={f.accessStartId ?? ""} onChange={(e) => set({ accessStartId: e.target.value || null })}>
                  <option value="">aktiver Standort{p.observerLabel ? ` (${p.observerLabel})` : ""}</option>
                  {p.observers.map((o) => (
                    <option key={o.id} value={o.id}>
                      {o.label}
                    </option>
                  ))}
                </select>
              </label>
              <NumberField label="Gehzeit höchstens [min]" value={f.accessMaxMinutes} min={5} max={600} onChange={(v) => v !== null && set({ accessMaxMinutes: Math.round(v) })} />
              <p className="muted">
                Gehzeit nach Tobler auf den Wegen der geladenen Offline-Karte (ohne Autobahnen, Bahnen, Seilbahnen); im freien Gelände 4 km/h. Pausen, Gepäck,
                Schnee und Wegzustand sind nicht berücksichtigt. Das Kartenpaket des Gebiets muss geladen sein.
              </p>
            </>
          )}
        </fieldset>

        <fieldset>
          <legend>Gewichtung</legend>
          {(Object.keys(WEIGHT_LABEL) as (keyof typeof WEIGHT_LABEL)[]).map((k) => {
            const noData = k === "weather" || (k === "accessibility" && !f.accessOn);
            return (
              <label key={k} className="weight">
                <span>
                  {WEIGHT_LABEL[k]}{" "}
                  {noData && <em className="muted">({k === "accessibility" ? "ohne Erreichbarkeit unter «Bedingungen» wirkungslos" : "keine Daten, wirkt nicht"})</em>}
                </span>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={f.weights[k]}
                  disabled={noData}
                  onChange={(e) => set({ weights: { ...f.weights, [k]: Number(e.target.value) } })}
                />
                <span>{fmt(f.weights[k])}</span>
              </label>
            );
          })}
          <div className="row">
            <button type="button" className="link" onClick={() => set({ weights: { ...DEFAULT_WEIGHTS } })}>
              Standardgewichte
            </button>
            <NumberField label="Höchstens Treffer" value={f.maxResults} min={1} max={200} onChange={(v) => v !== null && set({ maxResults: Math.round(v) })} />
          </div>
        </fieldset>
      </div>

      <div className="row">
        {p.running ? (
          <>
            <progress max={1} value={p.progress?.fraction ?? 0} />
            <span className="muted">
              {p.progress?.phase ?? "Start"} · {fmt(100 * (p.progress?.fraction ?? 0), 0)} %
            </span>
            <button type="button" onClick={p.onPause} title="Anhalten; der angefangene Monat wird verworfen, gespeicherte Monate bleiben">
              Anhalten
            </button>
            <button type="button" className="danger" onClick={p.onCancel} title="Endgültig abbrechen; das Zwischenergebnis bleibt">
              Abbrechen
            </button>
          </>
        ) : (
          <button type="button" onClick={p.onStart} title="Neuen Suchauftrag anlegen; er rechnet im Hintergrund Monat für Monat">
            Suche starten
          </button>
        )}
      </div>
      {p.error && <p className="error">{p.error}</p>}
      {p.status && <p className="muted">{p.status}</p>}

      {r && (
        <>
          <p className="muted">
            {r.candidates.length} Treffer · {r.stats.evaluated} geprüft von {r.stats.rawCandidates} Rohkandidaten · {fmt(r.stats.durationMs / 1000, 1)} s ·
            Zielhöhe {fmt(r.targetHeightM, 0)} m
          </p>
          {r.explanation.length > 0 && (
            <div className="notice">
              {r.candidates.length === 0 && <strong>Keine Treffer. </strong>}
              {r.explanation.map((e) => (
                <p key={e}>{e}</p>
              ))}
            </div>
          )}
          {r.candidates.length > 0 && (
            <div className="row">
              <label>
                Erinnerung{" "}
                <select value={lead} onChange={(e) => setLead(Number(e.target.value))}>
                  {LEADS.map(([m, t]) => (
                    <option key={m} value={m}>
                      {t}
                    </option>
                  ))}
                </select>
              </label>
              <ExportButtons
                name={`Suchtreffer ${p.observerLabel ?? ""}`.trim()}
                csv={() => searchTable(r)}
                ics={() => searchCalendar(r, "Suche", new Date().toISOString().slice(0, 19) + "Z")}
              />
            </div>
          )}
          {r.candidates.length > 0 && (
            <div className="row" role="group" aria-label="Ansicht der Treffer">
              {(
                [
                  ["list", "Liste"],
                  ["calendar", "Kalender"],
                  ["compare", `Vergleich (${picked.length})`],
                ] as const
              ).map(([id, label]) => (
                <button key={id} type="button" aria-pressed={view === id} className={view === id ? "current" : ""} onClick={() => setView(id)}>
                  {label}
                </button>
              ))}
            </div>
          )}
          {r.candidates.length > 0 && view === "calendar" && <CandidateCalendar candidates={r.candidates} selectedRank={p.selectedRank} onSelect={p.onSelect} />}
          {r.candidates.length > 0 && view === "compare" && (
            <CandidateCompare
              candidates={r.candidates.filter((c) => picked.includes(c.rank))}
              criteria={r.criteria}
              mode={r.mode}
              body={r.body}
              onRemove={(rank) => setPicked(picked.filter((x) => x !== rank))}
            />
          )}
          {r.candidates.length > 0 && view === "list" && (
            <table className="compare search-results">
              <thead>
                <tr>
                  <th>Rang</th>
                  <th>Score</th>
                  <th>Zeitpunkt (lokal)</th>
                  <th>Fenster</th>
                  {r.mode === "LOCATIONS" && <th>Standort</th>}
                  <th>Distanz</th>
                  {r.candidates.some((c) => c.walkingMinutes !== undefined) && <th>Gehzeit</th>}
                  <th>Abw. [D]</th>
                  <th>{r.body === "moon" ? "Mond" : "Sonne"}</th>
                  <th>Sonne</th>
                  <th>Sicht</th>
                  <th>Vergleich</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {r.candidates.map((c) => (
                  <Fragment key={c.rank}>
                    <tr className={c.rank === p.selectedRank ? "current" : ""} onClick={() => p.onSelect(c)}>
                      <td>{c.rank}</td>
                      <td>
                        <button type="button" className="link" aria-expanded={open === c.rank} onClick={() => setOpen(open === c.rank ? null : c.rank)}>
                          {fmt(c.score, 3)}
                        </button>
                      </td>
                      <td>{local(c.utc)}</td>
                      <td>
                        {hhmm(c.windowUtc[0])}–{hhmm(c.windowUtc[1])}
                      </td>
                      {r.mode === "LOCATIONS" && (
                        <td>
                          {fmt(c.observer.latitudeDeg, 4)}, {fmt(c.observer.longitudeDeg, 4)} · {fmt(c.groundM, 0)} m
                        </td>
                      )}
                      <td>{fmt(c.distanceM / 1000, 1)} km</td>
                      {r.candidates.some((x) => x.walkingMinutes !== undefined) && (
                        <td>{c.walkingMinutes !== undefined ? `${fmt(c.walkingMinutes, 0)} min` : "–"}</td>
                      )}
                      <td>{fmt(c.errorDiameters)}</td>
                      <td>
                        {c.illumination !== null ? `${fmt(100 * c.illumination, 0)} % · ` : ""}
                        {VIS[c.bodyVisibility]}
                      </td>
                      <td>{fmt(c.sunElevationDeg, 1)}°</td>
                      <td>{c.sight.clearInBand ? "frei (Band)" : "frei (nur Modell)"}</td>
                      <td onClick={(e) => e.stopPropagation()}>
                        <input
                          type="checkbox"
                          aria-label={`Rang ${c.rank} vergleichen`}
                          checked={picked.includes(c.rank)}
                          disabled={!picked.includes(c.rank) && picked.length >= MAX_COMPARE}
                          onChange={() => setPicked(togglePicked(picked, c.rank))}
                        />
                      </td>
                      <td>
                        <button type="button" onClick={() => p.onApply(c)}>
                          Übernehmen
                        </button>{" "}
                        <button type="button" onClick={() => p.onRemind(c, lead)} title="Erinnerung in der App und im Kalender">
                          Erinnern
                        </button>
                      </td>
                    </tr>
                    {open === c.rank && (
                      <tr className="details">
                        <td colSpan={r.mode === "LOCATIONS" ? 12 : 11}>
                          <ul>
                            {c.scores.map((s) => {
                              const k = r.criteria.find((x) => x.id === s.id);
                              return (
                                <li key={s.id}>
                                  {k?.label}: {fmt(s.score, 3)} × Gewicht {fmt(k?.effectiveWeight ?? 0, 3)} = {fmt(s.contribution, 3)} – {s.detail}
                                </li>
                              );
                            })}
                          </ul>
                          <p className="muted">
                            Lage: {fmt(c.offsetDiameters[0])} D rechts, {fmt(c.offsetDiameters[1])} D oben · Ziel Az {fmt(c.targetAzimuthDeg)}° / {fmt(c.targetElevationDeg)}° ·
                            Geländekante {fmt(c.terrainEdgeDeg)}° · Freiheit Sichtlinie {fmt(c.sight.minClearanceM, 0)} m
                            {c.fitsInFrame !== null ? ` · im Bildfeld: ${c.fitsInFrame ? "ja" : "nein"}` : ""}
                          </p>
                        </td>
                      </tr>
                    )}
                  </Fragment>
                ))}
              </tbody>
            </table>
          )}
          {r.rejections.length > 0 && (
            <details>
              <summary>Verworfene Kandidaten ({r.rejections.reduce((a, x) => a + x.count, 0)})</summary>
              <ul>
                {r.rejections.map((x) => (
                  <li key={x.code}>
                    {x.label}: {x.count}× {x.detail && `(${x.detail})`}
                  </li>
                ))}
              </ul>
            </details>
          )}
          <details>
            <summary>Bewertung und Methode</summary>
            <ul>
              {r.criteria.map((k) => (
                <li key={k.id}>
                  {k.label}: Gewicht {fmt(k.weight)} → wirksam {fmt(k.effectiveWeight, 3)}
                  {!k.available && " (nicht verfügbar)"} – {k.explanation}
                </li>
              ))}
            </ul>
            <p className="muted">Score = Σ wirksames Gewicht × Einzel-Score; gleiche Eingaben ergeben dasselbe Ranking.</p>
            {p.result?.warnings.map((w) => (
              <p key={w.code} className="muted">
                {w.code}: {w.message}
              </p>
            ))}
          </details>
        </>
      )}
    </section>
  );
}
