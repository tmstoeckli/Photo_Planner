/**
 * Tagesereignisse von Sonne und Mond (AST-001): Auf-/Untergang am mathematischen Horizont,
 * Kulmination, Kontakte der Scheibe am Geländehorizont, Mondphase und Entfernung.
 * Ein Klick auf eine Zeit stellt Sucher und Karte auf diesen Zeitpunkt.
 */
import type { DayEvents, HorizonCrossing } from "./api.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

export function localTime(utc: string, withDate = false): string {
  return new Intl.DateTimeFormat("de-CH", {
    timeZone: DISPLAY_TIME_ZONE,
    ...(withDate ? { day: "2-digit", month: "2-digit", year: "numeric" } : {}),
    hour: "2-digit",
    minute: "2-digit",
    second: withDate ? undefined : "2-digit",
  }).format(new Date(utc));
}

const BODY = { sun: "Sonne", moon: "Mond" } as const;
const PHASE = { newMoon: "Neumond", firstQuarter: "Erstes Viertel", fullMoon: "Vollmond", lastQuarter: "Letztes Viertel" } as const;

function contactLabel(c: HorizonCrossing): string {
  if (c.rising) return { upper: "Oberrand erscheint", center: "Mitte erscheint", lower: "Scheibe ganz frei" }[c.limb];
  return { lower: "Unterrand berührt", center: "Mitte verdeckt", upper: "Scheibe verschwunden" }[c.limb];
}

function phaseName(fraction: number, waxing: boolean): string {
  if (fraction < 0.02) return "Neumond";
  if (fraction > 0.98) return "Vollmond";
  if (Math.abs(fraction - 0.5) < 0.04) return waxing ? "Erstes Viertel" : "Letztes Viertel";
  if (fraction < 0.5) return waxing ? "zunehmende Sichel" : "abnehmende Sichel";
  return waxing ? "zunehmender Mond" : "abnehmender Mond";
}

export function SkyEvents({ events, onPick }: { events: DayEvents; onPick: (utc: string) => void }) {
  const ill = events.moonIllumination;
  const Time = ({ utc }: { utc: string }) => (
    <button type="button" className="link" title="Sucher auf diesen Zeitpunkt stellen" onClick={() => onPick(utc)}>
      {localTime(utc)}
    </button>
  );
  return (
    <div className="sky-events">
      {events.bodies.map((b) => (
        <div key={b.body}>
          <h3>{BODY[b.body]}</h3>
          <p>
            {b.astronomical.length === 0 && <span className="muted">kein Auf-/Untergang an diesem Tag · </span>}
            {b.astronomical.map((c) => (
              <span key={c.utc}>
                {c.rising ? "Aufgang" : "Untergang"} <Time utc={c.utc} /> ({fmt(c.azimuthDeg)}°) ·{" "}
              </span>
            ))}
            {b.transits.map((t) => (
              <span key={t.utc}>
                Kulmination <Time utc={t.utc} /> ({fmt(t.elevationAirlessDeg)}° hoch)
              </span>
            ))}
          </p>
          {b.terrainContacts.length > 0 ? (
            <table className="compare">
              <thead>
                <tr>
                  <th>Am Gelände</th>
                  <th>Zeit</th>
                  <th>Azimut</th>
                  <th>Horizont</th>
                </tr>
              </thead>
              <tbody>
                {b.terrainContacts.map((c) => (
                  <tr key={`${c.utc}-${c.limb}`} className={c.limb === "center" ? "muted" : ""}>
                    <td>{contactLabel(c)}</td>
                    <td>
                      <Time utc={c.utc} />
                    </td>
                    <td>{fmt(c.azimuthDeg, 2)}°</td>
                    <td>{fmt(c.horizonElevationDeg, 2)}°</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <p className="muted">An diesem Tag kein Durchgang durch den Geländehorizont.</p>
          )}
        </div>
      ))}
      <h3>Mond zum gewählten Zeitpunkt</h3>
      <p>
        {phaseName(ill.illuminatedFraction, ill.waxing)} · {fmt(ill.illuminatedFraction * 100)} % beleuchtet · Phasenwinkel{" "}
        {fmt(ill.phaseAngleDeg)}° · Entfernung {Math.round(ill.distanceKm).toLocaleString("de-CH")} km · Durchmesser{" "}
        {fmt(ill.angularDiameterDeg * 60, 2)}′
      </p>
      <p className="muted">
        Nächste Phasen:{" "}
        {events.nextPhases.map((p) => `${PHASE[p.phase]} ${localTime(p.utc, true)}`).join(" · ")}
        <br />
        {events.nextDistanceExtremes
          .map((e) => `${e.kind === "perigee" ? "Perigäum" : "Apogäum"} ${localTime(e.utc, true)} (${Math.round(e.distanceKm).toLocaleString("de-CH")} km)`)
          .join(" · ")}
      </p>
      {!events.horizonComplete && (
        <p className="notice">
          Der Geländehorizont ist nicht in allen Richtungen bis zur Suchdistanz durch Höhendaten gedeckt. Kontakte in diesen
          Richtungen können fehlen; es wird kein Gelände angenommen.
        </p>
      )}
      <p className="muted">
        Zeiten in {DISPLAY_TIME_ZONE}. Auf-/Untergang: Oberrand am mathematischen Horizont, Refraktion 34′ (Almanach). Gelände:
        Höhenmodell mit k = 0,13, Himmelskörper mit Standardatmosphäre (10 °C, 1010 hPa). Abweichung gegen JPL Horizons &lt; 1 s
        (T-06); Wetter und anomale Refraktion können Kontakte um Minuten verschieben.
      </p>
    </div>
  );
}
