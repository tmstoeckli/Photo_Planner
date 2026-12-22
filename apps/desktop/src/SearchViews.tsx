/** Kalender- und Vergleichsansicht der Suchtreffer (SRCH-003). */
import type { SearchCandidate, SearchCriterion, SearchMode } from "./api.ts";
import { bestIndexes, calendarMonths, MAX_COMPARE } from "./searchViews.ts";
import { utcToLocalSeconds } from "./timeline.ts";

const fmt = (v: number, d = 2) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
const WEEKDAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
const hhmm = (utc: string) => utcToLocalSeconds(utc).slice(11, 16);
const localDate = (utc: string) => {
  const s = utcToLocalSeconds(utc);
  return `${s.slice(8, 10)}.${s.slice(5, 7)}.${s.slice(0, 4)} ${s.slice(11, 16)}`;
};
const VIS = { VISIBLE: "ganz frei", PARTLY_HIDDEN: "Rand am Gelände", HIDDEN: "verdeckt" } as const;

/** Monatsraster mit den Treffern; ein Klick wählt den Treffer wie in der Liste. */
export function CandidateCalendar(props: { candidates: SearchCandidate[]; selectedRank: number | null; onSelect: (c: SearchCandidate) => void }) {
  const months = calendarMonths(props.candidates);
  const top = Math.max(...props.candidates.map((c) => c.score), 0);
  return (
    <div className="search-calendar">
      {months.map((m) => (
        <table key={m.key} className="cal-month">
          <caption>
            {MONTHS[m.month - 1]} {m.year}
          </caption>
          <thead>
            <tr>
              {WEEKDAYS.map((d) => (
                <th key={d}>{d}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {m.weeks.map((week, i) => (
              <tr key={i}>
                {week.map((d, j) => (
                  <td key={j} className={d?.candidates.length ? "has-hits" : ""}>
                    {d && (
                      <>
                        <span className="cal-day">{d.day}</span>
                        {d.candidates.map((c) => (
                          <button
                            key={c.rank}
                            type="button"
                            className={`cal-hit${c.rank === props.selectedRank ? " current" : ""}`}
                            style={{ opacity: top > 0 ? 0.45 + 0.55 * (c.score / top) : 1 }}
                            title={`Rang ${c.rank} · Score ${fmt(c.score, 3)} · ${localDate(c.utc)} (Fenster ${hhmm(c.windowUtc[0])}–${hhmm(c.windowUtc[1])})`}
                            onClick={() => props.onSelect(c)}
                          >
                            <strong>{c.rank}</strong> {hhmm(c.utc)}
                          </button>
                        ))}
                      </>
                    )}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      ))}
    </div>
  );
}

/** Ausgewählte Treffer nebeneinander; der beste Wert je Zeile ist fett. */
export function CandidateCompare(props: {
  candidates: SearchCandidate[];
  criteria: SearchCriterion[];
  mode: SearchMode;
  body: "moon" | "sun";
  onRemove: (rank: number) => void;
}) {
  const cs = props.candidates;
  if (cs.length < 2) return <p className="muted">In der Liste 2 bis {MAX_COMPARE} Treffer unter «Vergleich» ankreuzen.</p>;
  const row = (label: string, cells: string[], best: number[] = []) => (
    <tr key={label}>
      <th scope="row">{label}</th>
      {cells.map((t, i) => (
        <td key={cs[i]!.rank}>{best.includes(i) ? <strong>{t}</strong> : t}</td>
      ))}
    </tr>
  );
  const num = (get: (c: SearchCandidate) => number) => cs.map(get);
  return (
    <table className="compare search-compare">
      <thead>
        <tr>
          <th />
          {cs.map((c) => (
            <th key={c.rank}>
              Rang {c.rank}{" "}
              <button type="button" className="link" onClick={() => props.onRemove(c.rank)} aria-label={`Rang ${c.rank} aus dem Vergleich nehmen`}>
                ×
              </button>
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {row("Score", cs.map((c) => fmt(c.score, 3)), bestIndexes(num((c) => c.score), true))}
        {row("Zeitpunkt (lokal)", cs.map((c) => localDate(c.utc)))}
        {row("Fenster", cs.map((c) => `${hhmm(c.windowUtc[0])}–${hhmm(c.windowUtc[1])}`))}
        {props.mode === "LOCATIONS" && row("Standort", cs.map((c) => `${fmt(c.observer.latitudeDeg, 4)}, ${fmt(c.observer.longitudeDeg, 4)} · ${fmt(c.groundM, 0)} m`))}
        {row("Distanz", cs.map((c) => `${fmt(c.distanceM / 1000, 1)} km`))}
        {cs.some((c) => c.walkingMinutes !== undefined) &&
          row("Gehzeit", cs.map((c) => (c.walkingMinutes !== undefined ? `${fmt(c.walkingMinutes, 0)} min` : "–")), bestIndexes(num((c) => c.walkingMinutes ?? Number.NaN), false))}
        {row("Abweichung [D]", cs.map((c) => fmt(c.errorDiameters)), bestIndexes(num((c) => c.errorDiameters), false))}
        {row(props.body === "moon" ? "Mond" : "Sonne", cs.map((c) => `${c.illumination !== null ? `${fmt(100 * c.illumination, 0)} % · ` : ""}${VIS[c.bodyVisibility]}`))}
        {row("Sonnenhöhe", cs.map((c) => `${fmt(c.sunElevationDeg, 1)}°`))}
        {row("Sicht", cs.map((c) => (c.sight.clearInBand ? "frei (Band)" : "frei (nur Modell)")))}
        {props.criteria
          .filter((k) => k.available)
          .map((k) => {
            const values = cs.map((c) => c.scores.find((s) => s.id === k.id)?.score ?? 0);
            return row(`${k.label} (Einzel-Score)`, values.map((v) => fmt(v, 3)), bestIndexes(values, true));
          })}
      </tbody>
    </table>
  );
}
