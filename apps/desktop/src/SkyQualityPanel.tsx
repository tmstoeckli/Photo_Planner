/**
 * Himmelsqualität (AST-008) und Milchstrasse (AST-004): Einzelkriterien zum gewählten Zeitpunkt mit Bewertung,
 * Gesamtbewertung als Schätzung und die Fenster der Nacht (astronomische Nacht, galaktisches Zentrum, ohne Mond).
 * Ein Klick auf eine Zeit stellt Sucher, Karte und Zeitleiste auf diesen Zeitpunkt.
 */
import type { SkyQualityReport, TimeInterval } from "./api.ts";
import { localTime } from "./SkyEvents.tsx";
import { RATING_TEXT } from "./sky.ts";

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const hm = (utc: string) => localTime(utc).slice(0, 5);

interface Props {
  report: SkyQualityReport;
  onPick: (utc: string) => void;
}

export function Windows({ list, onPick, empty }: { list: TimeInterval[]; onPick: (utc: string) => void; empty: string }) {
  if (list.length === 0) return <span className="muted">{empty}</span>;
  return (
    <>
      {list.map((w, i) => (
        <span key={w.start}>
          {i > 0 && ", "}
          <button type="button" className="link" onClick={() => onPick(w.start)}>
            {hm(w.start)}
          </button>
          –
          <button type="button" className="link" onClick={() => onPick(w.end)}>
            {hm(w.end)}
          </button>
        </span>
      ))}
    </>
  );
}

export function SkyQualityPanel({ report: r, onPick }: Props) {
  const [overallText, overallClass] = RATING_TEXT[r.overall];
  const n = r.night;
  const lp = r.lightPollution;
  return (
    <div className="sky-quality">
      <p>
        Gesamt um {hm(r.utc)}: <strong className={overallClass}>{overallText}</strong>{" "}
        <span className="badge">Schätzung</span>
        {!lp && <span className="muted"> (ohne Lichtverschmutzung)</span>}
      </p>
      <table>
        <thead>
          <tr>
            <th>Kriterium</th>
            <th>Bewertung</th>
            <th>Wert</th>
          </tr>
        </thead>
        <tbody>
          {r.criteria.map((c) => {
            const [text, cls] = RATING_TEXT[c.rating];
            return (
              <tr key={c.id}>
                <td>{c.label}</td>
                <td className={cls}>{text}</td>
                <td>
                  {c.summary} {c.estimate && <span className="badge">Schätzung</span>}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {lp && (
        <p className="muted">
          Falchi-Atlas: künstlich {fmt(lp.artificialMcdM2, 3)} mcd/m² (natürlich 0,171) · Zenit {fmt(lp.zenithSqm, 2)} mag/″² ·
          Bortle ≈ {lp.bortleEstimate} · Quelle: {lp.sourceLabel}
        </p>
      )}
      <h3>Nacht vom {localTime(n.from, true).slice(0, 10)}</h3>
      <ul className="windows">
        <li>
          Astronomische Nacht (Sonne unter −18°): <Windows list={n.dark} onPick={onPick} empty="wird nicht dunkel" />
        </li>
        <li>
          Galaktisches Zentrum über {fmt(n.gcMinElevationDeg, 0)}° bei Nacht:{" "}
          <Windows list={n.galacticCenter} onPick={onPick} empty="nicht sichtbar" />
        </li>
        <li>
          … und ohne störenden Mond: <Windows list={n.galacticCenterMoonless} onPick={onPick} empty="keines" />
        </li>
        <li>
          Höchststand des Zentrums bei Nacht:{" "}
          {n.galacticCenterPeak ? (
            <>
              <button type="button" className="link" onClick={() => onPick(n.galacticCenterPeak!.utc)}>
                {hm(n.galacticCenterPeak.utc)}
              </button>{" "}
              · Az {fmt(n.galacticCenterPeak.azimuthDeg)}° · Höhe {fmt(n.galacticCenterPeak.elevationDeg)}°
              {n.galacticCenterPeak.elevationDeg < 0 && " (die ganze Nacht unter dem Horizont)"}
            </>
          ) : (
            <span className="muted">keine astronomische Nacht</span>
          )}
        </li>
      </ul>
      {r.notes.map((t) => (
        <p key={t} className="notice">
          {t}
        </p>
      ))}
    </div>
  );
}
