/**
 * Planeten am Standort (AST-003, P4 Etappe 1): Tabelle zur eingestellten Zeit mit Auf-/Untergang am lokalen Tag
 * und Ereignisliste (Oppositionen, Konjunktionen, Elongationen, Bedeckungen durch den Mond, Merkur- und
 * Venustransite, frei gewählter Winkelabstand). Jede Zeit ist anklickbar und stellt die Zeit der App darauf.
 */
import { Fragment, useEffect, useState } from "react";
import { ExportButtons } from "./ExchangePanel.tsx";
import { planetEventsCalendar, planetEventsTable } from "./exchange.ts";
import {
  BODY_NAMES,
  cancelPlanetEvents,
  describeError,
  isCoreFailure,
  planetEvents,
  planetTable,
  type AnyBody,
  type GroundPoint,
  type PlanetEvent,
  type PlanetEventOptions,
  type PlanetEventReport,
  type PlanetTable,
  type SeparationSpec,
} from "./api.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { eventAboveHorizon, eventLabel, eventValueDeg, fmtAngle, fmtRa, fmtUncertainty } from "./planets.ts";
import { ResultDetails } from "./ResultDetails.tsx";

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const local = (utc: string, withDate = false, seconds = true) =>
  new Date(utc).toLocaleString("de-CH", {
    timeZone: DISPLAY_TIME_ZONE,
    ...(withDate ? { day: "2-digit", month: "2-digit", year: "numeric" } : {}),
    hour: "2-digit",
    minute: "2-digit",
    ...(seconds ? { second: "2-digit" } : {}),
  });

function TimeLink({ utc, onPick, withDate = false, seconds = true }: { utc: string | null; onPick: (u: string) => void; withDate?: boolean; seconds?: boolean }) {
  if (!utc) return <span className="muted">–</span>;
  return (
    <button type="button" className="link" onClick={() => onPick(utc)} title="Zeit der App auf diesen Zeitpunkt setzen">
      {local(utc, withDate, seconds)}
    </button>
  );
}

// ---- Tabelle ----

interface TableProps {
  camera: GroundPoint | null;
  utc: string;
  /** Lokaler Tag `YYYY-MM-DD` für Auf- und Untergang. */
  date: string;
  onPick: (utc: string) => void;
}

export function PlanetTablePanel({ camera, utc, date, onPick }: TableProps) {
  const [table, setTable] = useState<PlanetTable | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const lat = camera?.latitudeDeg;
  const lon = camera?.longitudeDeg;
  const h = camera?.heightAboveGroundM;

  useEffect(() => {
    if (!camera) return;
    let cancelled = false;
    const t = setTimeout(() => {
      setBusy(true);
      planetTable(camera, utc, date, DISPLAY_TIME_ZONE)
        .then((r) => !cancelled && (setTable(r), setError(null)))
        .catch((e: unknown) => !cancelled && setError(describeError(e)))
        .finally(() => !cancelled && setBusy(false));
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lat, lon, h, utc, date]);

  if (!camera) return <p className="muted">Standort setzen.</p>;
  const day = (b: string) => table?.days.find((d) => d.body === b);

  return (
    <div className="planets">
      {busy && <p className="muted">rechnet …</p>}
      {error && <p className="error">{error}</p>}
      {table && (
        <>
          <table className="bodies planet-table">
            <thead>
              <tr>
                <th>Planet</th>
                <th title="Azimut ab Nord über Ost">Azimut</th>
                <th title="Höhe ohne Refraktion">Höhe</th>
                <th title="Rektaszension, Äquinoktium des Datums">RA</th>
                <th title="Deklination, Äquinoktium des Datums">Dek.</th>
                <th title="scheinbare Helligkeit (Mallama & Hilton 2018)">Hell.</th>
                <th title="Entfernung von der Erde">Entf.</th>
                <th title="scheinbarer Äquatordurchmesser">Durchm.</th>
                <th title="Winkel zur Sonne; O = östlich (Abendhimmel), W = westlich (Morgenhimmel)">Elong.</th>
                <th title="beleuchteter Anteil der Scheibe">Phase</th>
                <th>Aufgang</th>
                <th title="oberer Meridiandurchgang, Höhe ohne Refraktion">Kulmination</th>
                <th>Untergang</th>
              </tr>
            </thead>
            <tbody>
              {table.positions.value.map((p) => {
                const d = day(p.body);
                return (
                  <tr key={p.body} className={p.elevationAirlessDeg > 0 ? "" : "muted"}>
                    <td>{BODY_NAMES[p.body]}</td>
                    <td>{fmt(p.azimuthDeg)}°</td>
                    <td>{fmt(p.elevationAirlessDeg)}°</td>
                    <td>{fmtRa(p.raOfDateDeg)}</td>
                    <td>{fmt(p.decOfDateDeg, 2)}°</td>
                    <td title={p.ringTiltDeg !== undefined ? `Ringneigung ${fmt(p.ringTiltDeg)}°` : undefined}>
                      {p.magnitude === null ? "–" : `${fmt(p.magnitude)} mag`}
                    </td>
                    <td title={`Lichtlaufzeit ${fmt(p.lightTimeMin)} min; Sonnenabstand ${fmt(p.heliocentricDistanceAu, 3)} AE`}>
                      {fmt(p.distanceAu, 3)} AE
                    </td>
                    <td>{fmt(p.angularDiameterArcsec)}″</td>
                    <td>
                      {fmt(p.elongationDeg)}° {p.eastOfSun ? "O" : "W"}
                    </td>
                    <td title={`Phasenwinkel ${fmt(p.phaseAngleDeg)}°`}>{Math.round(p.illuminatedFraction * 100)} %</td>
                    <td>
                      <TimeLink utc={d?.rise ?? null} onPick={onPick} seconds={false} />
                    </td>
                    <td>
                      <TimeLink utc={d?.transit ?? null} onPick={onPick} seconds={false} />
                      {d?.transitElevationDeg != null && <span className="muted"> ({fmt(d.transitElevationDeg)}°)</span>}
                    </td>
                    <td>
                      <TimeLink utc={d?.set ?? null} onPick={onPick} seconds={false} />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <ResultDetails result={table.positions} />
          <p className="muted">{table.notes.join(" ")}</p>
        </>
      )}
    </div>
  );
}

// ---- Ereignisse ----

interface EventProps {
  camera: GroundPoint | null;
  /** Name des Standorts (für Dateinamen und Kalender). */
  place?: string | undefined;
  /** Zeit der App (UTC): Startwert für den Beginn der Suche. */
  fromUtc: string;
  onPick: (utc: string) => void;
}

const ALL_BODIES: AnyBody[] = ["sun", "moon", "mercury", "venus", "mars", "jupiter", "saturn", "uranus", "neptune"];
const GROUPS: { key: keyof PlanetEventOptions; label: string; title: string }[] = [
  { key: "sun", label: "Sonne", title: "Oppositionen, Konjunktionen mit der Sonne, grösste Elongationen" },
  { key: "planets", label: "Planet–Planet", title: "Konjunktionen zweier Planeten mit engstem Abstand" },
  { key: "moon", label: "Mond", title: "Konjunktionen mit dem Mond und Bedeckungen am Standort" },
  { key: "transits", label: "Transite", title: "Merkur- und Venusdurchgänge vor der Sonne am Standort" },
];

export function PlanetEventPanel({ camera, place = "Standort", fromUtc, onPick }: EventProps) {
  const [day, setDay] = useState(() => fromUtc.slice(0, 10));
  const appDay = fromUtc.slice(0, 10);
  const [years, setYears] = useState(1);
  const [options, setOptions] = useState<PlanetEventOptions>({ sun: true, planets: true, moon: true, transits: true });
  const [onlyAbove, setOnlyAbove] = useState(false);
  const [sepForm, setSepForm] = useState<{ a: AnyBody; b: AnyBody; angle: string }>({ a: "moon", b: "venus", angle: "5" });
  const [separation, setSeparation] = useState<SeparationSpec | null>(null);
  const [report, setReport] = useState<PlanetEventReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [cancelledNote, setCancelledNote] = useState(false);
  const lat = camera?.latitudeDeg;
  const lon = camera?.longitudeDeg;
  const sepKey = separation ? `${separation.a}-${separation.b}-${separation.angleDeg}` : "";
  const optKey = `${options.sun}${options.planets}${options.moon}${options.transits}`;

  useEffect(() => {
    if (!camera) return;
    let cancelled = false;
    setBusy(true);
    setOpen(null);
    setCancelledNote(false);
    planetEvents(camera, `${day}T00:00:00Z`, years, options, separation)
      .then((r) => !cancelled && (setReport(r), setError(null)))
      .catch((e: unknown) => {
        if (cancelled) return;
        // Abbruch auf Wunsch ist kein Fehler: Hinweis statt roter Meldung, die vorige Liste bleibt.
        if (isCoreFailure(e) && e.code === "E_CANCELLED") setCancelledNote(true);
        else setError(describeError(e));
      })
      .finally(() => !cancelled && setBusy(false));
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lat, lon, day, years, optKey, sepKey]);

  if (!camera) return <p className="muted">Standort setzen.</p>;
  const events = (report?.events ?? []).filter((e) => !onlyAbove || eventAboveHorizon(e));

  const applySeparation = () => {
    const angle = Number(sepForm.angle.replace(",", "."));
    if (sepForm.a === sepForm.b || !Number.isFinite(angle)) {
      setError("Zwei verschiedene Körper und einen Winkel angeben.");
      return;
    }
    setSeparation({ a: sepForm.a, b: sepForm.b, angleDeg: angle });
  };

  const details = (e: PlanetEvent) => (
    <>
      {e.closest && (
        <p>
          Engster Abstand am Standort: {fmtAngle(e.closest.separationDeg)} um <TimeLink utc={e.closest.utc} onPick={onPick} withDate />
        </p>
      )}
      {e.interval && (
        <p>
          Abstand unter der Schwelle von <TimeLink utc={e.interval.start} onPick={onPick} withDate />
          {e.interval.startOpen ? " (vor Beginn des Zeitraums)" : ""} bis <TimeLink utc={e.interval.end} onPick={onPick} withDate />
          {e.interval.endOpen ? " (nach Ende des Zeitraums)" : ""}
          {e.interval.timeUncertaintyS && ` (${fmtUncertainty(e.interval.timeUncertaintyS[0])} / ${fmtUncertainty(e.interval.timeUncertaintyS[1])})`}
        </p>
      )}
      {e.contacts && e.contacts.length > 0 && (
        <table className="bodies eclipse-contacts">
          <thead>
            <tr>
              <th>Kontakt</th>
              <th>Zeit ({DISPLAY_TIME_ZONE})</th>
              <th>Unsicherheit</th>
              <th>Azimut</th>
              <th>Höhe</th>
              <th>Sonne</th>
            </tr>
          </thead>
          <tbody>
            {e.contacts.map((c) => (
              <tr key={c.label}>
                <td>{c.label}</td>
                <td>
                  <TimeLink utc={c.utc} onPick={onPick} />
                </td>
                <td>{fmtUncertainty(c.timeUncertaintyS)}</td>
                <td>{fmt(c.azimuthDeg)}°</td>
                <td className={c.elevationDeg < 0 ? "muted" : ""}>
                  {fmt(c.elevationDeg)}°{c.elevationDeg < 0 ? " (unter dem Horizont)" : ""}
                </td>
                <td>{fmt(c.sunElevationDeg)}°</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p className="muted">
        Zum Zeitpunkt:{" "}
        {e.sights
          .map(
            (s) =>
              `${BODY_NAMES[s.body]} Azimut ${fmt(s.azimuthDeg)}°, Höhe ${fmt(s.elevationDeg)}°${s.magnitude !== undefined ? `, ${fmt(s.magnitude)} mag` : ""}`,
          )
          .join(" · ")}
        {" · "}Sonne {fmt(e.sunElevationDeg)}° · Richtungsunsicherheit {Math.round(e.angleUncertaintyArcsec)}″
      </p>
    </>
  );

  return (
    <div className="planet-events">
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
            {[1, 2, 5, 10].map((y) => (
              <option key={y} value={y}>
                {y} {y === 1 ? "Jahr" : "Jahre"}
              </option>
            ))}
          </select>
        </label>
        {GROUPS.map((g) => (
          <label key={g.key} className="check" title={g.title}>
            <input type="checkbox" checked={options[g.key]} onChange={(e) => setOptions({ ...options, [g.key]: e.target.checked })} /> {g.label}
          </label>
        ))}
        <label className="check" title="nur Ereignisse, bei denen die Planeten (bzw. ein Kontakt) über dem mathematischen Horizont stehen">
          <input type="checkbox" checked={onlyAbove} onChange={(e) => setOnlyAbove(e.target.checked)} /> nur über dem Horizont
        </label>
        {busy && (
          <>
            <span className="muted">rechnet …</span>
            <button type="button" onClick={() => void cancelPlanetEvents()}>
              Abbrechen
            </button>
          </>
        )}
      </div>
      <div className="row">
        <span>Winkelabstand:</span>
        <select value={sepForm.a} onChange={(e) => setSepForm({ ...sepForm, a: e.target.value as AnyBody })}>
          {ALL_BODIES.map((b) => (
            <option key={b} value={b}>
              {BODY_NAMES[b]}
            </option>
          ))}
        </select>
        <select value={sepForm.b} onChange={(e) => setSepForm({ ...sepForm, b: e.target.value as AnyBody })}>
          {ALL_BODIES.map((b) => (
            <option key={b} value={b}>
              {BODY_NAMES[b]}
            </option>
          ))}
        </select>
        <label>
          unter [°]
          <input
            type="text"
            inputMode="decimal"
            style={{ width: "4em" }}
            value={sepForm.angle}
            onChange={(e) => setSepForm({ ...sepForm, angle: e.target.value })}
            onKeyDown={(e) => e.key === "Enter" && applySeparation()}
          />
        </label>
        <button type="button" onClick={applySeparation} title="Zeiträume suchen, in denen der Abstand am Standort unter dem Winkel liegt (0,01° bis 90°)">
          suchen
        </button>
        {separation && (
          <button type="button" onClick={() => setSeparation(null)}>
            Abstand entfernen
          </button>
        )}
      </div>
      {error && <p className="error">{error}</p>}
      {cancelledNote && <p className="muted">Suche abgebrochen; die Liste zeigt den vorigen Stand.</p>}
      {report && events.length === 0 && !busy && <p className="muted">Kein Ereignis im Zeitraum.</p>}
      {events.length > 0 && camera && (
        <div className="row">
          <ExportButtons
            name={`Planetenereignisse ${place}`}
            csv={() => planetEventsTable(events, camera, separation?.angleDeg ?? null)}
            ics={() => planetEventsCalendar(events, place, camera, separation?.angleDeg ?? null, new Date().toISOString().slice(0, 19) + "Z")}
          />
        </div>
      )}
      {events.length > 0 && (
        <table className="bodies planet-event-list">
          <thead>
            <tr>
              <th>Zeit ({DISPLAY_TIME_ZONE})</th>
              <th>Ereignis</th>
              <th title="engster Abstand am Standort; bei Elongation der Winkel zur Sonne; bei Opposition und Konjunktion mit der Sonne der Abstand zur Gegenrichtung bzw. zur Sonne (geozentrisch)">Abstand</th>
              <th title="Unsicherheit der Zeit aus der geprüften Genauigkeit der Ephemeride">Unsicherheit</th>
            </tr>
          </thead>
          <tbody>
            {events.map((e, i) => {
              const hasDetails = !!(e.closest || e.interval || (e.contacts && e.contacts.length > 0)) || e.sights.length > 0;
              return (
                <Fragment key={`${e.kind}-${e.utc}-${e.bodies.join()}`}>
                  <tr className={open === i ? "current" : eventAboveHorizon(e) ? "" : "muted"}>
                    <td>
                      <TimeLink utc={e.utc} onPick={onPick} withDate />
                    </td>
                    <td>
                      {hasDetails ? (
                        <button type="button" className="link" onClick={() => setOpen(open === i ? null : i)}>
                          {open === i ? "▾" : "▸"} {eventLabel(e, separation?.angleDeg ?? null)}
                        </button>
                      ) : (
                        eventLabel(e, separation?.angleDeg ?? null)
                      )}
                    </td>
                    <td>{fmtAngle(eventValueDeg(e))}</td>
                    <td>{fmtUncertainty(e.timeUncertaintyS)}</td>
                  </tr>
                  {open === i && (
                    <tr>
                      <td colSpan={4}>{details(e)}</td>
                    </tr>
                  )}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      )}
      {report && (
        <>
          <p className="muted">{report.notes.join(" ")}</p>
          <p className="muted">Suchauflösung: {report.resolution.join(" ")}</p>
        </>
      )}
    </div>
  );
}
