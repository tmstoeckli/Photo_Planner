/**
 * Finsternisse am Standort (VIS-004, P3 Etappe 7): Sonnen- und Mondfinsternisse der nächsten Jahre, selbst
 * gerechnet. Jede Zeit ist anklickbar und stellt die Zeit der App darauf; der Sucher zeigt dann Mondscheibe
 * vor der Sonne bzw. den Erdschatten auf dem Mond.
 */
import { Fragment, useEffect, useState } from "react";
import {
  describeError,
  eclipses,
  type EclipseContact,
  type EclipseReport,
  type GroundPoint,
  type LunarEclipse,
  type SolarEclipse,
} from "./api.ts";
import { eclipseRows, type EclipseRow } from "./eclipses.ts";
import { ExportButtons } from "./ExchangePanel.tsx";
import { eclipsesCalendar, eclipsesTable } from "./exchange.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";

interface Props {
  camera: GroundPoint | null;
  /** Name des Standorts (für Dateinamen und Kalender). */
  place?: string | undefined;
  /** Zeit der App (UTC): Startwert für den Beginn der Suche. */
  fromUtc: string;
  onPick: (utc: string) => void;
}

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const local = (utc: string, withDate = false) =>
  new Date(utc).toLocaleString("de-CH", {
    timeZone: DISPLAY_TIME_ZONE,
    ...(withDate ? { day: "2-digit", month: "2-digit", year: "numeric" } : {}),
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });

const VIS_TEXT = { FULL: "ganz sichtbar", PARTLY_VISIBLE: "teilweise sichtbar", NOT_VISIBLE: "nicht sichtbar" } as const;

/** Ergebnis wie in der Liste gefiltert. */
function shownReport(r: EclipseReport, onlyVisible: boolean): EclipseReport {
  if (!onlyVisible) return r;
  return { ...r, solar: r.solar.filter((e) => e.visibility !== "NOT_VISIBLE"), lunar: r.lunar.filter((e) => e.visibility !== "NOT_VISIBLE") };
}

export function EclipsePanel({ camera, place = "Standort", fromUtc, onPick }: Props) {
  const [years, setYears] = useState(10);
  const [onlyVisible, setOnlyVisible] = useState(true);
  const [report, setReport] = useState<EclipseReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  // Eigener Beginn der Suche: ein Klick auf eine Zeit stellt die App-Zeit um, die Liste bleibt.
  const [day, setDay] = useState(() => fromUtc.slice(0, 10));
  const appDay = fromUtc.slice(0, 10);
  const lat = camera?.latitudeDeg;
  const lon = camera?.longitudeDeg;

  useEffect(() => {
    if (!camera) return;
    let cancelled = false;
    setBusy(true);
    eclipses(camera, `${day}T00:00:00Z`, years)
      .then((r) => !cancelled && (setReport(r), setError(null)))
      .catch((e: unknown) => !cancelled && setError(describeError(e)))
      .finally(() => !cancelled && setBusy(false));
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lat, lon, day, years]);

  if (!camera) return <p className="muted">Standort setzen.</p>;
  const rows = report ? eclipseRows(report).filter((r) => !onlyVisible || r.visibility !== "NOT_VISIBLE") : [];

  const contact = (name: string, c: EclipseContact | null, title: string) =>
    c && (
      <tr key={name}>
        <td title={title}>{name}</td>
        <td>
          <button type="button" className="link" onClick={() => onPick(c.utc)}>
            {local(c.utc)}
          </button>
        </td>
        <td>{fmt(c.azimuthDeg)}°</td>
        <td className={c.elevationObservedDeg < 0 ? "muted" : ""}>
          {fmt(c.elevationObservedDeg)}°{c.elevationObservedDeg < 0 ? " (unter dem Horizont)" : ""}
        </td>
      </tr>
    );

  const details = (r: EclipseRow) => {
    if (r.body === "sun") {
      const e = r.eclipse as SolarEclipse;
      return [
        contact("C1", e.c1, "erster Kontakt: Mond berührt die Sonne"),
        contact("C2", e.c2, e.kind === "TOTAL" ? "Beginn der Totalität" : "Beginn der Ringförmigkeit"),
        contact("Max.", e.max, "grösste Bedeckung"),
        contact("C3", e.c3, e.kind === "TOTAL" ? "Ende der Totalität" : "Ende der Ringförmigkeit"),
        contact("C4", e.c4, "letzter Kontakt"),
      ];
    }
    const e = r.eclipse as LunarEclipse;
    return [
      contact("P1", e.p1, "Eintritt in den Halbschatten"),
      contact("U1", e.u1, "Eintritt in den Kernschatten"),
      contact("U2", e.u2, "Beginn der Totalität"),
      contact("Max.", e.max, "grösste Finsternis"),
      contact("U3", e.u3, "Ende der Totalität"),
      contact("U4", e.u4, "Austritt aus dem Kernschatten"),
      contact("P4", e.p4, "Austritt aus dem Halbschatten"),
    ];
  };

  return (
    <div className="eclipses">
      <div className="row">
        <label>
          ab
          <input type="date" value={day} onChange={(e) => /^\d{4}-\d{2}-\d{2}$/.test(e.target.value) && setDay(e.target.value)} />
        </label>
        {day !== appDay && (
          <button type="button" onClick={() => setDay(appDay)} title="Beginn auf den Tag der eingestellten Zeit setzen">
            ab Tag der App-Zeit
          </button>
        )}
        <label>
          Zeitraum
          <select value={years} onChange={(e) => setYears(Number(e.target.value))}>
            {[1, 5, 10, 20, 30].map((y) => (
              <option key={y} value={y}>
                {y} {y === 1 ? "Jahr" : "Jahre"}
              </option>
            ))}
          </select>
        </label>
        <label className="check">
          <input type="checkbox" checked={onlyVisible} onChange={(e) => setOnlyVisible(e.target.checked)} /> nur sichtbare
        </label>
        {busy && <span className="muted">rechnet …</span>}
      </div>
      {error && <p className="error">{error}</p>}
      {report && rows.length === 0 && <p className="muted">Keine {onlyVisible ? "sichtbare " : ""}Finsternis im Zeitraum.</p>}
      {rows.length > 0 && report && camera && (
        <div className="row">
          <ExportButtons
            name={`Finsternisse ${place}`}
            csv={() => eclipsesTable(shownReport(report, onlyVisible), camera)}
            ics={() => eclipsesCalendar(shownReport(report, onlyVisible), place, camera, new Date().toISOString().slice(0, 19) + "Z")}
          />
        </div>
      )}
      {rows.length > 0 && (
        <table className="bodies eclipse-list">
          <thead>
            <tr>
              <th>Datum (Maximum)</th>
              <th>Finsternis</th>
              <th>Grösse</th>
              <th>Sichtbarkeit</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <Fragment key={r.key}>
                <tr className={open === r.key ? "current" : ""}>
                  <td>
                    <button type="button" className="link" onClick={() => onPick(r.maxUtc)} title="Zeit der App auf das Maximum setzen">
                      {local(r.maxUtc, true)}
                    </button>
                  </td>
                  <td>
                    <button type="button" className="link" onClick={() => setOpen(open === r.key ? null : r.key)}>
                      {open === r.key ? "▾" : "▸"} {r.label}
                    </button>
                  </td>
                  <td>{r.size}</td>
                  <td className={r.visibility === "NOT_VISIBLE" ? "muted" : r.visibility === "FULL" ? "ok" : ""}>{VIS_TEXT[r.visibility]}</td>
                </tr>
                {open === r.key && (
                  <tr>
                    <td colSpan={4}>
                      <table className="bodies eclipse-contacts">
                        <thead>
                          <tr>
                            <th>Kontakt</th>
                            <th>Zeit ({DISPLAY_TIME_ZONE})</th>
                            <th>Azimut</th>
                            <th>Höhe {r.body === "sun" ? "Sonne" : "Mond"}</th>
                          </tr>
                        </thead>
                        <tbody>{details(r)}</tbody>
                      </table>
                      {r.note && <p className="muted">{r.note}</p>}
                    </td>
                  </tr>
                )}
              </Fragment>
            ))}
          </tbody>
        </table>
      )}
      {report && (
        <p className="muted">
          {report.notes.join(" ")} Ohne Ziel richtet sich der Sucher auf den Mond; ein Klick auf eine Zeit zeigt die Finsternis dort.
          Sonnenfinsternisse nie ohne geeigneten Filter beobachten.
        </p>
      )}
    </div>
  );
}
