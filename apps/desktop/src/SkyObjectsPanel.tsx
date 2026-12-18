/**
 * Satelliten, Kometen, Meteorströme und besondere Mondkonstellationen (AST-007, P4 Etappe 5): Bestand der
 * Bahnelemente mit Alter, Laden (online nach Bestätigung) und Import, Überflüge mit Transiten, Kometentabelle,
 * Meteorströme eines Jahres und Mondkonstellationen. Jede Zeit ist anklickbar und stellt die Zeit der App darauf.
 */
import { open } from "@tauri-apps/plugin-dialog";
import { Fragment, useCallback, useEffect, useState } from "react";
import {
  cometsImport,
  cometsUpdate,
  cometTable,
  describeError,
  meteorShowers,
  moonSpecialsSearch,
  orbitCatalog,
  satellitePasses,
  satellitesImport,
  satellitesUpdate,
  type CometReport,
  type GroundPoint,
  type MoonSpecialOptions,
  type MoonSpecialReport,
  type OrbitCatalog,
  type OrbitUpdate,
  type PassPoint,
  type PassReport,
  type ShowerTable,
} from "./api.ts";
import { useLayout } from "./layout.tsx";
import { fmtRa } from "./planets.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import {
  AGE_TEXT,
  ageText,
  moonSpecialLabel,
  moonSpecialObservable,
  parseMagnitude,
  passVisible,
  transitText,
  type SkyObjectOptions,
} from "./skyobjects.ts";

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const local = (utc: string, withDate = false, seconds = true) =>
  new Date(utc).toLocaleString("de-CH", {
    timeZone: DISPLAY_TIME_ZONE,
    ...(withDate ? { day: "2-digit", month: "2-digit", year: "numeric" } : {}),
    hour: "2-digit",
    minute: "2-digit",
    ...(seconds ? { second: "2-digit" } : {}),
  });
/** Lokales Datum `YYYY-MM-DD` einer UTC-Zeit. */
const localDate = (utc: string) => new Date(utc).toLocaleDateString("sv-SE", { timeZone: DISPLAY_TIME_ZONE });

function TimeLink({ utc, onPick, withDate = false, seconds = true }: { utc: string | null | undefined; onPick: (u: string) => void; withDate?: boolean; seconds?: boolean }) {
  if (!utc) return <span className="muted">–</span>;
  return (
    <button type="button" className="link" onClick={() => onPick(utc)} title="Zeit der App auf diesen Zeitpunkt setzen">
      {local(utc, withDate, seconds)}
    </button>
  );
}

interface CatalogProps {
  catalog: OrbitCatalog | null;
  refresh: () => Promise<void>;
}

/** Bahnelemente laden (online) oder importieren; Meldung nach der Übernahme. */
function useOrbitActions({ refresh }: Pick<CatalogProps, "refresh">) {
  const { confirm } = useLayout();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const run = async (f: () => Promise<OrbitUpdate>) => {
    setBusy(true);
    setMessage(null);
    setError(null);
    try {
      const u = await f();
      setMessage(u.message + (u.skipped.length > 0 ? ` Übersprungen: ${u.skipped.slice(0, 3).join("; ")}` : ""));
      await refresh();
    } catch (e) {
      setError(describeError(e));
    } finally {
      setBusy(false);
    }
  };
  const updateSatellites = async () => {
    const ok = await confirm({
      title: "Bahnelemente der Satelliten laden (online)?",
      ok: "Laden",
      body: (
        <p>
          Lädt die Gruppen «stations» (Raumstationen) und «visual» (hellste Satelliten) von <code>celestrak.org</code>, zusammen rund
          30 KB. Übertragen wird kein Standort. CelesTrak bittet, dieselben Daten höchstens alle 2 Stunden abzurufen (Kontingent: 12
          Abrufe pro Tag). Der bisherige Bestand wird ersetzt.
        </p>
      ),
    });
    if (ok) await run(satellitesUpdate);
  };
  const updateComets = async () => {
    const ok = await confirm({
      title: "Bahnelemente der Kometen laden (online)?",
      ok: "Laden",
      body: (
        <p>
          Lädt «CometEls.txt» (rund 170 KB, alle Kometen) vom Minor Planet Center <code>www.minorplanetcenter.net</code>. Übertragen wird
          kein Standort. Der bisherige Bestand wird ersetzt.
        </p>
      ),
    });
    if (ok) await run(cometsUpdate);
  };
  const importSatellites = async () => {
    const path = await open({ multiple: false, filters: [{ name: "Bahnelemente (TLE)", extensions: ["tle", "txt", "3le"] }] });
    if (typeof path === "string") await run(() => satellitesImport(path));
  };
  const importComets = async () => {
    const path = await open({ multiple: false, filters: [{ name: "Kometenelemente (MPC)", extensions: ["txt"] }] });
    if (typeof path === "string") await run(() => cometsImport(path));
  };
  return { busy, message, error, updateSatellites, updateComets, importSatellites, importComets };
}

/** Bestand der Bahnelemente (für Satelliten- und Kometenabschnitt). */
export function useOrbitCatalog() {
  const [catalog, setCatalog] = useState<OrbitCatalog | null>(null);
  const [error, setError] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    try {
      setCatalog(await orbitCatalog());
      setError(null);
    } catch (e) {
      setError(describeError(e));
    }
  }, []);
  useEffect(() => {
    void refresh();
  }, [refresh]);
  return { catalog, error, refresh };
}

// ---- Satelliten ----

interface SatProps extends CatalogProps {
  camera: GroundPoint | null;
  /** Zeit der App (UTC): Startdatum der Suche. */
  utc: string;
  options: SkyObjectOptions;
  onOptions: (o: SkyObjectOptions) => void;
  onPick: (utc: string) => void;
}

const pointText = (p: PassPoint) => `Az ${fmt(p.azimuthDeg, 0)}°, H ${fmt(p.elevationDeg, 0)}°`;

export function SatellitePanel({ camera, utc, options, onOptions, onPick, catalog, refresh }: SatProps) {
  const actions = useOrbitActions({ refresh });
  const [date, setDate] = useState(() => localDate(utc));
  const [days, setDays] = useState(3);
  const [minEl, setMinEl] = useState(10);
  const [transits, setTransits] = useState(true);
  const [onlyVisible, setOnlyVisible] = useState(false);
  const [filter, setFilter] = useState("");
  const [magText, setMagText] = useState<Record<string, string>>({});
  const [report, setReport] = useState<PassReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const sats = catalog?.satellites ?? [];
  const selected = options.satellites.filter((id) => sats.some((s) => s.noradId === id));

  const search = async () => {
    if (!camera) return;
    setBusy(true);
    setError(null);
    try {
      setReport(
        await satellitePasses({
          camera,
          date,
          timeZone: DISPLAY_TIME_ZONE,
          days,
          noradIds: selected,
          minElevationDeg: minEl,
          transits,
          standardMagnitudes: options.standardMagnitudes,
        }),
      );
    } catch (e) {
      setError(describeError(e));
    } finally {
      setBusy(false);
    }
  };

  const toggle = (id: number) => {
    const has = options.satellites.includes(id);
    if (!has && options.satellites.length >= 20) return setError("Höchstens 20 Satelliten auswählen.");
    onOptions({ ...options, satellites: has ? options.satellites.filter((x) => x !== id) : [...options.satellites, id] });
  };

  const setMag = (id: number, text: string) => {
    setMagText((m) => ({ ...m, [id]: text }));
    const v = parseMagnitude(text);
    if (v === "invalid") return;
    const next = { ...options.standardMagnitudes };
    if (v === null) delete next[String(id)];
    else next[String(id)] = v;
    onOptions({ ...options, standardMagnitudes: next });
  };

  const shown = (report?.passes ?? []).filter((p) => !onlyVisible || passVisible(p) || p.transits.length > 0);
  const q = filter.trim().toLowerCase();
  // Kleine Bestände (z. B. «stations») stehen vollständig in der Liste; bei grossen (z. B. «visual») nur Gewählte und Treffer der Suche.
  const SHOW_ALL_UP_TO = 30;
  const list = sats.filter(
    (s) =>
      options.satellites.includes(s.noradId) ||
      (q === "" ? sats.length <= SHOW_ALL_UP_TO : s.name.toLowerCase().includes(q) || String(s.noradId) === q),
  );

  return (
    <div className="skyobjects">
      <p>
        {catalog?.satellitePackage ?? "Keine Bahnelemente geladen."}{" "}
        <button type="button" disabled={actions.busy} onClick={() => void actions.updateSatellites()} title="Von CelesTrak laden (online, nach Bestätigung)">
          Laden <span className="badge online">online</span> …
        </button>{" "}
        <button type="button" disabled={actions.busy} onClick={() => void actions.importSatellites()}>
          TLE-Datei …
        </button>
      </p>
      {actions.message && <p className="ok">{actions.message}</p>}
      {actions.error && <p className="error">{actions.error}</p>}
      {sats.length > 0 && (
        <>
          <table className="bodies">
            <thead>
              <tr>
                <th>Satellit</th>
                <th title="Alter der Bahnelemente (Epoche bis jetzt); veraltet ab 3 Tagen, abgelaufen ab 14 Tagen">Alter</th>
                <th title="Helligkeit in 1000 km Entfernung, halb beleuchtet (z. B. von Heavens-Above); leer = keine Helligkeit">Standardhell.</th>
                <th title="Bahn ± 10 min im Sucher">Sucher</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {list.map((s) => (
                <tr key={s.noradId} className={s.state === "CURRENT" ? "" : `data-${s.state.toLowerCase()}`}>
                  <td>
                    <label>
                      <input type="checkbox" checked={options.satellites.includes(s.noradId)} onChange={() => toggle(s.noradId)} /> {s.name}{" "}
                      <span className="muted">({s.noradId})</span>
                    </label>
                  </td>
                  <td title={`Epoche ${local(s.epoch, true)}`}>
                    {ageText(s.ageDays)} {s.state !== "CURRENT" && <strong>{AGE_TEXT[s.state]}</strong>}
                  </td>
                  <td>
                    <input
                      className="num"
                      aria-label={`Standardhelligkeit ${s.name}`}
                      value={magText[s.noradId] ?? (options.standardMagnitudes[String(s.noradId)] !== undefined ? fmt(options.standardMagnitudes[String(s.noradId)]!) : "")}
                      onChange={(e) => setMag(s.noradId, e.target.value)}
                      placeholder="mag"
                    />
                  </td>
                  <td>
                    <input
                      type="radio"
                      name="sat-track"
                      aria-label={`Bahn von ${s.name} im Sucher`}
                      checked={options.trackSatellite === s.noradId}
                      onChange={() => onOptions({ ...options, trackSatellite: s.noradId })}
                    />
                  </td>
                  <td />
                </tr>
              ))}
            </tbody>
          </table>
          <p>
            <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Satellit suchen (Name oder NORAD)" aria-label="Satellit suchen" />{" "}
            <span className="muted">{sats.length} im Bestand{sats.length > SHOW_ALL_UP_TO && q === "" ? " – Name oder NORAD-Nummer eingeben, um weitere anzuzeigen" : ""}</span>{" "}
            {options.trackSatellite !== null && (
              <button type="button" onClick={() => onOptions({ ...options, trackSatellite: null })}>
                Keine Bahn im Sucher
              </button>
            )}
          </p>
          <p>
            Ab <input type="date" value={date} onChange={(e) => setDate(e.target.value)} aria-label="Startdatum" />{" "}
            <button type="button" className="link" onClick={() => setDate(localDate(utc))}>
              (Datum der App)
            </button>{" "}
            für{" "}
            <select value={days} onChange={(e) => setDays(Number(e.target.value))} aria-label="Tage">
              {[1, 2, 3, 5, 7, 10].map((d) => (
                <option key={d} value={d}>
                  {d} {d === 1 ? "Tag" : "Tage"}
                </option>
              ))}
            </select>
            , Mindesthöhe{" "}
            <select value={minEl} onChange={(e) => setMinEl(Number(e.target.value))} aria-label="Mindesthöhe">
              {[0, 10, 20, 30, 45].map((d) => (
                <option key={d} value={d}>
                  {d}°
                </option>
              ))}
            </select>{" "}
            <label>
              <input type="checkbox" checked={transits} onChange={(e) => setTransits(e.target.checked)} /> Transite vor Sonne und Mond
            </label>{" "}
            <button type="button" disabled={!camera || busy || selected.length === 0} onClick={() => void search()}>
              Überflüge suchen
            </button>{" "}
            {busy && <span className="muted">rechnet …</span>}
          </p>
        </>
      )}
      {error && <p className="error">{error}</p>}
      {report && (
        <>
          {report.notes.map((n) => (
            <p key={n} className="warn">
              {n}
            </p>
          ))}
          <p>
            <label>
              <input type="checkbox" checked={onlyVisible} onChange={(e) => setOnlyVisible(e.target.checked)} /> nur sichtbare Überflüge und
              Transite
            </label>{" "}
            <span className="muted">{shown.length} Überflüge</span>
          </p>
          <table className="bodies">
            <thead>
              <tr>
                <th>Satellit</th>
                <th>Aufgang</th>
                <th>Höchster Punkt</th>
                <th>Untergang</th>
                <th title="im Sonnenlicht bei dunklem Himmel (Sonne unter −6°)">Sichtbar</th>
                <th>Transite</th>
              </tr>
            </thead>
            <tbody>
              {shown.map((p) => (
                <tr key={`${p.noradId}-${p.culmination.utc}`} className={passVisible(p) ? "" : "muted"}>
                  <td>{p.name}</td>
                  <td>
                    <TimeLink utc={p.rise.utc} onPick={onPick} withDate />
                    {p.startOpen ? " (vor Beginn)" : ""} <span className="muted">Az {fmt(p.rise.azimuthDeg, 0)}°</span>
                  </td>
                  <td>
                    <TimeLink utc={p.culmination.utc} onPick={onPick} /> <span className="muted">{pointText(p.culmination)}</span>
                    <div className="muted">{fmt(p.culmination.rangeKm, 0)} km</div>
                  </td>
                  <td>
                    <TimeLink utc={p.set.utc} onPick={onPick} />
                    {p.endOpen ? " (nach Ende)" : ""} <span className="muted">Az {fmt(p.set.azimuthDeg, 0)}°</span>
                  </td>
                  <td>
                    {p.visible.length === 0
                      ? "–"
                      : p.visible.map((v) => (
                          <div key={v.start.utc}>
                            <TimeLink utc={v.start.utc} onPick={onPick} /> – <TimeLink utc={v.end.utc} onPick={onPick} />
                            {v.brightestMagnitude !== undefined && <span> · bis {fmt(v.brightestMagnitude)} mag</span>}
                          </div>
                        ))}
                  </td>
                  <td>
                    {p.transits.map((t) => (
                      <div key={t.utc}>
                        <TimeLink utc={t.utc} onPick={onPick} /> {transitText(t)}
                        <span className="muted"> ({t.body === "sun" ? "Sonne" : "Mond"} H {fmt(t.bodyElevationDeg, 0)}°)</span>
                      </div>
                    ))}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted">{report.resolution.join(" ")}</p>
        </>
      )}
    </div>
  );
}

// ---- Kometen ----

interface CometProps extends CatalogProps {
  camera: GroundPoint | null;
  utc: string;
  options: SkyObjectOptions;
  onOptions: (o: SkyObjectOptions) => void;
}

export function CometPanel({ camera, utc, options, onOptions, catalog, refresh }: CometProps) {
  const actions = useOrbitActions({ refresh });
  const [maxMag, setMaxMag] = useState(12);
  const [report, setReport] = useState<CometReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const lat = camera?.latitudeDeg;
  const lon = camera?.longitudeDeg;
  const count = catalog?.cometCount ?? 0;
  const selKey = options.comets.join("|");

  useEffect(() => {
    if (!camera || count === 0) return;
    let cancelled = false;
    const t = setTimeout(() => {
      setBusy(true);
      cometTable(camera, utc, maxMag, options.comets)
        .then((r) => !cancelled && (setReport(r), setError(null)))
        .catch((e: unknown) => !cancelled && setError(describeError(e)))
        .finally(() => !cancelled && setBusy(false));
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lat, lon, utc, maxMag, count, selKey, catalog?.cometDataDate]);

  const toggle = (d: string) => {
    const has = options.comets.includes(d);
    if (!has && options.comets.length >= 10) return setError("Höchstens 10 Kometen im Sucher.");
    onOptions({ ...options, comets: has ? options.comets.filter((x) => x !== d) : [...options.comets, d] });
  };

  return (
    <div className="skyobjects">
      <p>
        {catalog?.cometPackage ?? "Keine Kometenelemente geladen."}
        {catalog?.cometDataDate && <span className="muted"> · Epoche {local(catalog.cometDataDate, true, false).slice(0, 10)}</span>}{" "}
        <button type="button" disabled={actions.busy} onClick={() => void actions.updateComets()} title="Vom MPC laden (online, nach Bestätigung)">
          Laden <span className="badge online">online</span> …
        </button>{" "}
        <button type="button" disabled={actions.busy} onClick={() => void actions.importComets()}>
          Datei …
        </button>
      </p>
      {actions.message && <p className="ok">{actions.message}</p>}
      {actions.error && <p className="error">{actions.error}</p>}
      {count > 0 && (
        <p>
          Heller als{" "}
          <select value={maxMag} onChange={(e) => setMaxMag(Number(e.target.value))} aria-label="Helligkeitsgrenze">
            {[6, 8, 10, 12, 14, 16].map((m) => (
              <option key={m} value={m}>
                {m} mag
              </option>
            ))}
          </select>{" "}
          {busy && <span className="muted">rechnet …</span>}
        </p>
      )}
      {error && <p className="error">{error}</p>}
      {report && count > 0 && (
        <>
          <table className="bodies">
            <thead>
              <tr>
                <th title="im Sucher zeigen">Sucher</th>
                <th>Komet</th>
                <th>Azimut</th>
                <th title="Höhe ohne Refraktion">Höhe</th>
                <th title="Rektaszension, Äquinoktium des Datums">RA</th>
                <th>Dek.</th>
                <th title="Gesamthelligkeit nach H, G des MPC (unsicher, oft ±1–2 mag)">Hell.</th>
                <th title="Entfernung von der Erde">Δ</th>
                <th title="Entfernung von der Sonne">r</th>
                <th title="Winkel zur Sonne">Elong.</th>
                <th title="Positionswinkel des Schweifs (von der Sonne weg), von Nord über Ost">Schweif</th>
                <th title="Abstand zur Epoche der Bahnelemente">Epoche</th>
              </tr>
            </thead>
            <tbody>
              {report.comets.map((c) => (
                <tr key={c.designation} className={c.elevationAirlessDeg > 0 ? "" : "muted"}>
                  <td>
                    <input type="checkbox" checked={options.comets.includes(c.designation)} onChange={() => toggle(c.designation)} aria-label={`${c.designation} im Sucher`} />
                  </td>
                  <td>{c.designation}</td>
                  <td>{fmt(c.azimuthDeg)}°</td>
                  <td>{fmt(c.elevationAirlessDeg)}°</td>
                  <td>{fmtRa(c.raOfDateDeg)}</td>
                  <td>{fmt(c.decOfDateDeg, 2)}°</td>
                  <td>{c.magnitude === undefined ? "–" : `${fmt(c.magnitude)} mag`}</td>
                  <td>{fmt(c.distanceAu, 3)} AE</td>
                  <td>{fmt(c.sunDistanceAu, 3)} AE</td>
                  <td>{fmt(c.elongationDeg)}°</td>
                  <td>{fmt(c.tailPositionAngleDeg, 0)}°</td>
                  <td className={c.daysFromEpoch !== undefined && Math.abs(c.daysFromEpoch) > 365 ? "warn" : ""}>
                    {c.daysFromEpoch === undefined ? "–" : `${c.daysFromEpoch >= 0 ? "+" : "−"}${fmt(Math.abs(c.daysFromEpoch), 0)} d`}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted">
            {report.comets.length} von {report.total} Kometen. {report.notes.join(" ")}
          </p>
        </>
      )}
    </div>
  );
}

// ---- Meteorströme ----

interface MeteorProps {
  camera: GroundPoint | null;
  utc: string;
  options: SkyObjectOptions;
  onOptions: (o: SkyObjectOptions) => void;
  onPick: (utc: string) => void;
}

export function MeteorPanel({ camera, utc, options, onOptions, onPick }: MeteorProps) {
  const [year, setYear] = useState(() => Number(localDate(utc).slice(0, 4)));
  const [table, setTable] = useState<ShowerTable | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const lat = camera?.latitudeDeg;
  const lon = camera?.longitudeDeg;

  useEffect(() => {
    if (!camera) return;
    let cancelled = false;
    setBusy(true);
    meteorShowers(camera, year, DISPLAY_TIME_ZONE)
      .then((r) => !cancelled && (setTable(r), setError(null)))
      .catch((e: unknown) => !cancelled && setError(describeError(e)))
      .finally(() => !cancelled && setBusy(false));
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lat, lon, year]);

  if (!camera) return <p className="muted">Standort setzen.</p>;
  return (
    <div className="skyobjects">
      <p>
        Jahr{" "}
        <input className="num" type="number" value={year} min={1900} max={2100} onChange={(e) => setYear(Number(e.target.value))} aria-label="Jahr" />{" "}
        <label>
          <input type="checkbox" checked={options.radiants} onChange={(e) => onOptions({ ...options, radiants: e.target.checked })} /> aktive Radianten im
          Sucher und Horizont
        </label>{" "}
        {busy && <span className="muted">rechnet …</span>}
      </p>
      {error && <p className="error">{error}</p>}
      {table && (
        <>
          <table className="bodies">
            <thead>
              <tr>
                <th>Strom</th>
                <th>Aktiv</th>
                <th title="Maximum nach Sonnenlänge (IMO), etwa ±1 Tag">Maximum</th>
                <th title="Zenithal Hourly Rate laut IMO">ZHR</th>
                <th title="Eintrittsgeschwindigkeit">v</th>
                <th title="Radiant beim Maximum: Azimut, Höhe">Radiant</th>
                <th title="beste Stunde in der Nacht des Maximums: höchste Rate bei dunklem Himmel (Sonne unter −12°)">Beste Stunde</th>
                <th title="Mond in der besten Stunde: Höhe und beleuchteter Anteil">Mond</th>
              </tr>
            </thead>
            <tbody>
              {table.reports.map((r) => {
                const b = r.best ?? r.atPeak;
                return (
                  <tr key={`${r.code}-${r.cycle.peak}`}>
                    <td>
                      {r.name} <span className="muted">({r.code})</span>
                    </td>
                    <td>
                      {local(r.cycle.begin, true, false).slice(0, 6)} – {local(r.cycle.end, true, false).slice(0, 6)}
                    </td>
                    <td>
                      <TimeLink utc={r.cycle.peak} onPick={onPick} withDate seconds={false} />
                    </td>
                    <td>{r.zhrText}</td>
                    <td>{fmt(r.velocityKmS, 0)} km/s</td>
                    <td>
                      Az {fmt(r.atPeak.radiantAzimuthDeg, 0)}°, H {fmt(r.atPeak.radiantElevationDeg, 0)}°
                    </td>
                    <td>
                      {r.best ? (
                        <>
                          <TimeLink utc={b.utc} onPick={onPick} withDate seconds={false} /> · H {fmt(b.radiantElevationDeg, 0)}°
                          {b.hourlyRate !== undefined && ` · ≈ ${fmt(b.hourlyRate, 0)}/h`}
                        </>
                      ) : (
                        <span className="muted">Radiant nicht bei dunklem Himmel über dem Horizont</span>
                      )}
                    </td>
                    <td className={b.moonElevationDeg > 0 && b.moonIlluminatedFraction > 0.5 ? "warn" : ""}>
                      {b.moonElevationDeg > 0 ? `H ${fmt(b.moonElevationDeg, 0)}°, ${Math.round(b.moonIlluminatedFraction * 100)} %` : "unter dem Horizont"}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <p className="muted">
            Quelle: {table.source}. {table.notes.join(" ")}
          </p>
        </>
      )}
    </div>
  );
}

// ---- Mondkonstellationen ----

interface MoonProps {
  camera: GroundPoint | null;
  utc: string;
  onPick: (utc: string) => void;
}

export function MoonSpecialPanel({ camera, utc, onPick }: MoonProps) {
  const [from, setFrom] = useState(() => `${localDate(utc).slice(0, 4)}-01-01`);
  const [to, setTo] = useState(() => `${localDate(utc).slice(0, 4)}-12-31`);
  const [options, setOptions] = useState<MoonSpecialOptions>({ distance: true, blueMoon: true, crescent: true, stars: true });
  const [onlyObservable, setOnlyObservable] = useState(false);
  const [report, setReport] = useState<MoonSpecialReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<number | null>(null);

  const search = async () => {
    if (!camera) return;
    setBusy(true);
    setError(null);
    setOpen(null);
    try {
      setReport(await moonSpecialsSearch(camera, from, to, DISPLAY_TIME_ZONE, options));
    } catch (e) {
      setError(describeError(e));
    } finally {
      setBusy(false);
    }
  };

  if (!camera) return <p className="muted">Standort setzen.</p>;
  const events = (report?.events ?? []).filter((m) => !onlyObservable || moonSpecialObservable(m));
  const groups: { key: keyof MoonSpecialOptions; label: string }[] = [
    { key: "distance", label: "Super-/Minimond" },
    { key: "blueMoon", label: "Blue Moon" },
    { key: "crescent", label: "junge/alte Sichel" },
    { key: "stars", label: "Plejaden, Regulus, Spica, Antares" },
  ];
  return (
    <div className="skyobjects">
      <p>
        Von <input type="date" value={from} onChange={(e) => setFrom(e.target.value)} aria-label="von" /> bis{" "}
        <input type="date" value={to} onChange={(e) => setTo(e.target.value)} aria-label="bis" />{" "}
        {groups.map((g) => (
          <label key={g.key}>
            <input type="checkbox" checked={options[g.key]} onChange={(e) => setOptions({ ...options, [g.key]: e.target.checked })} /> {g.label}{" "}
          </label>
        ))}
        <button type="button" disabled={busy} onClick={() => void search()}>
          Suchen
        </button>{" "}
        {busy && <span className="muted">rechnet … (bis etwa 10 s pro Jahr)</span>}
      </p>
      {error && <p className="error">{error}</p>}
      {report && (
        <>
          <p>
            <label>
              <input type="checkbox" checked={onlyObservable} onChange={(e) => setOnlyObservable(e.target.checked)} /> nur am Standort zu sehen (Mond
              über dem Horizont, Sonne unter dem Horizont)
            </label>{" "}
            <span className="muted">{events.length} Ereignisse</span>
          </p>
          <table className="bodies">
            <thead>
              <tr>
                <th>Zeit ({DISPLAY_TIME_ZONE})</th>
                <th>Ereignis</th>
                <th>Mond</th>
                <th>Sonne</th>
              </tr>
            </thead>
            <tbody>
              {events.map((m, i) => (
                <Fragment key={`${m.kind}-${m.utc}`}>
                  <tr className={moonSpecialObservable(m) ? "" : "muted"}>
                    <td>
                      <TimeLink utc={m.utc} onPick={onPick} withDate />
                    </td>
                    <td>
                      {moonSpecialLabel(m)}{" "}
                      {(m.disappearance || m.reappearance || m.reference) && (
                        <button type="button" className="link" onClick={() => setOpen(open === i ? null : i)}>
                          {open === i ? "weniger" : "Details"}
                        </button>
                      )}
                    </td>
                    <td>
                      Az {fmt(m.moonAzimuthDeg, 0)}°, H {fmt(m.moonElevationDeg, 0)}°, {Math.round(m.illuminatedFraction * 100)} %
                    </td>
                    <td>H {fmt(m.sunElevationDeg, 0)}°</td>
                  </tr>
                  {open === i && (
                    <tr>
                      <td />
                      <td colSpan={3}>
                        {m.disappearance && (
                          <div>
                            Verschwinden <TimeLink utc={m.disappearance} onPick={onPick} />
                          </div>
                        )}
                        {m.reappearance && (
                          <div>
                            Wiedererscheinen <TimeLink utc={m.reappearance} onPick={onPick} />
                          </div>
                        )}
                        {m.reference && (
                          <div>
                            Bezug (Neumond bzw. erster Vollmond) <TimeLink utc={m.reference} onPick={onPick} withDate />
                          </div>
                        )}
                        <div className="muted">
                          Entfernung {Math.round(m.distanceKm).toLocaleString("de-CH")} km, Elongation {fmt(m.elongationDeg)}°
                        </div>
                      </td>
                    </tr>
                  )}
                </Fragment>
              ))}
            </tbody>
          </table>
          <p className="muted">{report.notes.join(" ")}</p>
        </>
      )}
    </div>
  );
}
