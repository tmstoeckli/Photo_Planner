/**
 * Astrowetter und fotografische Chancen (MET-002, MET-003, P4 Etappe 7, ADR-0035).
 *
 * Chancen sind Stufen mit Begründung (keine statistischen Wahrscheinlichkeiten). Seeing wird nie geschätzt:
 * «keine Angabe». Höhenwind (Jetstream), Bodenwind und Transparenz stehen getrennt als Hinweise.
 */
import { useEffect, useState } from "react";
import { describeError, weatherOutlook, type WeatherOutlook } from "./api.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { airText, chanceText, moonPercent, rangeText, ratingText, RELIABILITY_TEXT, REGIME_TITLE } from "./weather.ts";

const hhmm = (t: number) =>
  new Date(t * 1000).toLocaleTimeString("de-CH", { timeZone: DISPLAY_TIME_ZONE, hour: "2-digit", minute: "2-digit" });
const iso = (t: number) => new Date(t * 1000).toISOString().replace(/\.\d+Z$/, "Z");
const localDate = (utc: string) => new Date(utc).toLocaleDateString("sv-SE", { timeZone: DISPLAY_TIME_ZONE });

interface Props {
  location: { latitudeDeg: number; longitudeDeg: number };
  utc: string;
  /** Höhe der Kamera über Grund [m]. */
  cameraHeightM: number;
  /** Blickrichtung des Suchers [°] (für Gegenlicht), wenn bekannt. */
  viewAzimuthDeg: number | null;
  /** Ändert sich, wenn eine neue Prognose übernommen wurde. */
  version: number;
  onPick: (utc: string) => void;
}

export function OutlookSection({ location, utc, cameraHeightM, viewAzimuthDeg, version, onPick }: Props) {
  const [outlook, setOutlook] = useState<WeatherOutlook | null>(null);
  const [error, setError] = useState<string | null>(null);
  const date = localDate(utc);
  const lat = location.latitudeDeg;
  const lon = location.longitudeDeg;
  // Blickrichtung auf ganze Grad runden: nicht bei jeder Bewegung neu rechnen.
  const view = viewAzimuthDeg === null ? null : Math.round(viewAzimuthDeg);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      weatherOutlook({
        latitudeDeg: lat,
        longitudeDeg: lon,
        date,
        timeZone: DISPLAY_TIME_ZONE,
        utc,
        heightAboveGroundM: cameraHeightM,
        viewAzimuthDeg: view,
      })
        .then((r) => {
          if (!cancelled) {
            setOutlook(r);
            setError(null);
          }
        })
        .catch((e) => {
          if (!cancelled) setError(describeError(e));
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [lat, lon, date, utc, cameraHeightM, view, version]);

  if (error) return <p className="error">{error}</p>;
  if (!outlook) return null;
  if (!outlook.available) return <p className="warn">{outlook.message}</p>;
  const events = outlook.events ?? [];
  const night = outlook.night ?? [];
  const best = outlook.bestHour === null || outlook.bestHour === undefined ? undefined : night[outlook.bestHour];
  const labels = events[0]?.chances[0]?.models.map((m) => m.label) ?? [];

  return (
    <div className="outlook" data-testid="outlook">
      <h3>Fotografische Chancen · {date.split("-").reverse().join(".")}</h3>
      <p className="muted">
        Chance = regelbasierte Stufe (gering, mittel, hoch) mit Begründung aus den Wetterwerten der Modelle, <strong>keine statistische Wahrscheinlichkeit</strong>.
        Die Zuverlässigkeit zeigt, ob die Modelle einig sind.
        {view === null ? " Ohne Blickrichtung wird Gegenlicht nur nach den Wolken bewertet." : ` Blickrichtung des Suchers: ${view}°.`}
      </p>
      {events.map((e) => (
        <table key={e.event} className="bodies" aria-label={`Chancen ${e.label}`}>
          <caption>
            <button type="button" className="link" onClick={() => onPick(iso(e.t))} title="Zeit der App auf diesen Zeitpunkt setzen">
              {e.label} {hhmm(e.t)}
            </button>{" "}
            · Sonne {e.sunElevationDeg.toFixed(1)}° hoch, Azimut {e.sunAzimuthDeg.toFixed(0)}° · {REGIME_TITLE[e.regime.kind]}
          </caption>
          <thead>
            <tr>
              <th>Chance</th>
              <th>Stufe</th>
              <th>Zuverlässigkeit</th>
              <th>Begründung je Modell</th>
            </tr>
          </thead>
          <tbody>
            {e.chances.map((c) => (
              <tr key={c.kind} data-level={c.level ?? "NONE"}>
                <td>{c.label}</td>
                <td>
                  <strong>{chanceText(c.level)}</strong>
                </td>
                <td>{RELIABILITY_TEXT[c.reliability]}</td>
                <td>
                  <details>
                    <summary>{c.summary}</summary>
                    <ul className="notes">
                      {c.models.map((m) => (
                        <li key={m.modelId}>
                          <strong>{m.label}</strong>: {chanceText(m.level)}. {m.reason}
                        </li>
                      ))}
                    </ul>
                  </details>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ))}

      <h3>Astrowetter · Nacht auf {date.split("-").reverse().join(".")}</h3>
      <p>
        <strong>Seeing: {outlook.seeing}.</strong> <span className="muted">Dafür gibt es keine Datenquelle; es wird nicht geschätzt.</span>
      </p>
      {night.length === 0 ? (
        <p className="muted">Keine Nachtstunden (Sonne unter −12°) zwischen Sonnenuntergang und Sonnenaufgang.</p>
      ) : (
        <>
          <p className="muted">
            Getrennte Werte, je Modell als Spanne: Wolken, Wind am Boden, Höhenwind 250 hPa (nur ECMWF und GFS) und Transparenz. Die «Hinweise»
            sind Faustregeln aus Prognosewerten, keine Messwerte.
            {best ? ` Wolkenärmste dunkle Stunde: ${hhmm(best.t)} (Indikator, kein Messwert).` : " Keine dunkle Stunde (Sonne unter −18°) mit Wolkenwerten."}
          </p>
          <table className="bodies" aria-label="Astrowetter">
            <thead>
              <tr>
                <th>Zeit</th>
                <th title="Sonne unter −18°: astronomisch dunkel">Dunkel</th>
                <th>Wolken [%]</th>
                <th>Wind Boden [km/h]</th>
                <th title="Wind in 250 hPa (rund 10 km): Hinweis auf Luftunruhe, kein Seeing">Höhenwind [km/h]</th>
                <th title="Aus hohen Wolken und Feuchte in 700 hPa (wenn das Modell sie liefert)">Transparenz</th>
                <th>Mond</th>
              </tr>
            </thead>
            <tbody>
              {night.map((h, i) => (
                <tr key={h.t} className={i === outlook.bestHour ? "best" : ""}>
                  <td>
                    <button type="button" className="link" onClick={() => onPick(iso(h.t))} title="Zeit der App auf diese Stunde setzen">
                      {hhmm(h.t)}
                    </button>
                  </td>
                  <td>{h.dark ? "ja" : <span className="muted">Dämmerung</span>}</td>
                  <td className="num">
                    {rangeText(h.cloud.min, h.cloud.max)} <span className="muted">({RELIABILITY_TEXT[h.cloudReliability]})</span>
                  </td>
                  <td className="num">
                    {rangeText(h.wind.min, h.wind.max, 1)} <span className="muted">({ratingText(h.windRating)})</span>
                  </td>
                  <td className="num">
                    {rangeText(h.jetWind.min, h.jetWind.max)} <span className="muted">(Luftunruhe: {airText(h.airUnrestHint)})</span>
                  </td>
                  <td>{ratingText(h.transparency)}</td>
                  <td className="num">
                    {h.moonElevationDeg > 0 ? `${h.moonElevationDeg.toFixed(0)}° hoch, ${moonPercent(h.moonIllumination)}` : <span className="muted">unter Horizont</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted">Reihenfolge der Modelle bei den Spannen: {labels.join(", ")}; «–»: kein Modell liefert einen Wert.</p>
        </>
      )}
      <ul className="notes">
        {outlook.notes.map((n) => (
          <li key={n}>{n}</li>
        ))}
      </ul>
    </div>
  );
}
