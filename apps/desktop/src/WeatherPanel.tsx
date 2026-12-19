/**
 * Wetter (MET-001, MET-004, MET-002, MET-003, P4 Etappe 6 und 7, ADR-0034, ADR-0035): Prognose mehrerer Modelle am Standort zur Zeit der App, mit
 * Anbieter, Modelllauf, Gültigkeit und Lizenzstatus, Modellvergleich, Prognosehorizont, Nebelobergrenze (Schätzung)
 * und Tagesverlauf. Die Prognose liegt als Paket im Speicher und steht damit auch offline zur Verfügung.
 */
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import {
  describeError,
  weatherCatalog,
  weatherImport,
  weatherReport,
  weatherUpdate,
  type WeatherCatalog,
  type WeatherReport,
  type WeatherUpdate,
} from "./api.ts";
import { useLayout } from "./layout.tsx";
import { OutlookSection } from "./OutlookSection.tsx";
import { PluginWeather } from "./PluginWeather.tsx";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { AGREEMENT_TEXT, fogRangeText, forecastStateLine, REGIME_TITLE, resolutionText, weatherValue } from "./weather.ts";

const local = (utc: string, withDate = false) =>
  new Date(utc).toLocaleString("de-CH", {
    timeZone: DISPLAY_TIME_ZONE,
    ...(withDate ? { day: "2-digit", month: "2-digit", year: "numeric" } : {}),
    hour: "2-digit",
    minute: "2-digit",
  });
const localDate = (utc: string) => new Date(utc).toLocaleDateString("sv-SE", { timeZone: DISPLAY_TIME_ZONE });

interface Props {
  /** Standort; `null` ohne Standort. */
  location: { latitudeDeg: number; longitudeDeg: number } | null;
  /** Zeit der App (UTC). */
  utc: string;
  /** Höhe der Kamera über Grund [m]. */
  cameraHeightM: number;
  /** Blickrichtung des Suchers [°], wenn bekannt. */
  viewAzimuthDeg: number | null;
  onPick: (utc: string) => void;
}

export function WeatherPanel({ location, utc, cameraHeightM, viewAzimuthDeg, onPick }: Props) {
  const { confirm } = useLayout();
  const [catalog, setCatalog] = useState<WeatherCatalog | null>(null);
  const [report, setReport] = useState<WeatherReport | null>(null);
  const [parameter, setParameter] = useState("cloudCover");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Zähler: nach einer Übernahme die Auswertung neu holen.
  const [version, setVersion] = useState(0);

  const refreshCatalog = useCallback(async () => {
    try {
      setCatalog(await weatherCatalog());
    } catch (e) {
      setError(describeError(e));
    }
  }, []);
  useEffect(() => {
    void refreshCatalog();
  }, [refreshCatalog, version]);

  const lat = location?.latitudeDeg ?? null;
  const lon = location?.longitudeDeg ?? null;
  useEffect(() => {
    if (lat === null || lon === null) {
      setReport(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      weatherReport({ latitudeDeg: lat, longitudeDeg: lon, utc, date: localDate(utc), timeZone: DISPLAY_TIME_ZONE, parameter })
        .then((r) => {
          if (!cancelled) {
            setReport(r);
            setError(null);
          }
        })
        .catch((e) => {
          if (!cancelled) setError(describeError(e));
        });
    }, 200);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [lat, lon, utc, parameter, version]);

  const run = async (f: () => Promise<WeatherUpdate>) => {
    setBusy(true);
    setMessage(null);
    setError(null);
    try {
      setMessage((await f()).message);
      setVersion((v) => v + 1);
    } catch (e) {
      setError(describeError(e));
    } finally {
      setBusy(false);
    }
  };

  const load = async () => {
    if (lat === null || lon === null) return;
    const ok = await confirm({
      title: "Wetterprognose laden (online)?",
      ok: "Laden",
      body: (
        <>
          <p>
            Lädt die Prognose der Modelle ICON-CH1, ICON-CH2, ECMWF IFS und GFS von <code>api.open-meteo.com</code> (5 Abrufe, zusammen rund
            280 KB).
          </p>
          <p>
            <strong>Übertragen wird Ihr Standort</strong>, auf 0,01° (rund 1 km) gerundet:{" "}
            <code>
              {lat.toFixed(2)} N {lon.toFixed(2)} O
            </code>
            . Open-Meteo ist kostenlos für nichtkommerzielle Nutzung (Daten CC BY 4.0). Die bisherige Prognose für diesen Ort wird ersetzt.
          </p>
        </>
      ),
    });
    if (ok) await run(() => weatherUpdate(lat, lon));
  };

  const importFile = async () => {
    const path = await open({ multiple: false, filters: [{ name: "Wetterantwort (JSON)", extensions: ["json"] }] });
    if (typeof path === "string") await run(() => weatherImport(path));
  };

  const f = report?.forecast ?? null;
  const labels = report?.models.map((m) => m.label) ?? [];
  const groundM = report?.modelElevationM ?? null;
  const fogWithData = report?.fog.find((x) => x.status === "FOG") ?? null;

  return (
    <div className="weather">
      <p>
        <button type="button" disabled={busy || lat === null} onClick={() => void load()} title="Von Open-Meteo laden (online, nach Bestätigung)">
          Prognose laden <span className="badge online">online</span> …
        </button>{" "}
        <button type="button" disabled={busy} onClick={() => void importFile()}>
          Datei …
        </button>{" "}
        {f ? (
          <span className={f.state === "CURRENT" ? "" : `data-${f.state.toLowerCase()}`}>
            <strong>{f.label}</strong> · Stand {local(f.dataDate, true)} · {forecastStateLine(f)}
            {f.expiresAt ? ` · abgelaufen ab ${local(f.expiresAt, true)}` : ""}
          </span>
        ) : (
          <span className="muted">Keine Prognose für diesen Standort gespeichert.</span>
        )}
      </p>
      {message && <p className="ok">{message}</p>}
      {error && <p className="error">{error}</p>}
      {lat === null && <p className="muted">Zuerst einen Standort wählen.</p>}
      {report && !report.available && <p className="warn">{report.message}</p>}
      <PluginWeather location={location} utc={utc} />

      {report?.available && report.regime && (
        <>
          <p className={report.regime.kind === "BEYOND" || report.regime.kind === "BEFORE" ? "warn" : "muted"} data-regime={report.regime.kind}>
            <strong>{REGIME_TITLE[report.regime.kind]}:</strong> {report.regime.text}
          </p>
          {report.notes.slice(0, report.forecast && report.forecast.state !== "CURRENT" ? 1 : 0).map((n) => (
            <p key={n} className="warn">
              {n}
            </p>
          ))}

          {location && (
            <OutlookSection
              location={location}
              utc={utc}
              cameraHeightM={cameraHeightM}
              viewAzimuthDeg={viewAzimuthDeg}
              version={version}
              onPick={onPick}
            />
          )}

          <h3>Modelle</h3>
          <table className="bodies" aria-label="Modelle">
            <thead>
              <tr>
                <th>Modell</th>
                <th>Anbieter</th>
                <th title="Lizenz der Modelldaten; Stand der Prüfung im Daten- und Lizenzregister">Lizenz</th>
                <th>Modelllauf</th>
                <th>Zeitschritt</th>
                <th title="Letzte Stunde, für die das Modell Werte hat">Horizont bis</th>
                <th>Zum Zeitpunkt</th>
              </tr>
            </thead>
            <tbody>
              {report.models.map((m) => (
                <tr key={m.id}>
                  <td>{m.label}</td>
                  <td>{m.provider}</td>
                  <td title={m.licenceStatus}>{m.licence}</td>
                  <td>{m.runInit ? `${local(m.runInit, true)}` : "unbekannt"}</td>
                  <td>{resolutionText(m)}</td>
                  <td>{m.horizonEnd ? local(m.horizonEnd, true) : "–"}</td>
                  <td>{m.covers ? "Werte" : <span className="muted">ausserhalb</span>}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted">
            Lizenzstatus: Modelldaten laut Anbieter, Zugang über Open-Meteo (CC BY 4.0); die Nutzung ist im Daten- und Lizenzregister
            bestätigt (nichtkommerziell, 2026-12-18).
          </p>

          <h3>Modellvergleich · {local(utc, true)}</h3>
          <table className="bodies" aria-label="Modellvergleich">
            <thead>
              <tr>
                <th>Wert</th>
                {labels.map((l) => (
                  <th key={l}>{l}</th>
                ))}
                <th title="Grösster minus kleinster Wert">Streuung</th>
                <th>Übereinstimmung</th>
              </tr>
            </thead>
            <tbody>
              {report.parameters.map((p) => (
                <tr key={p.key} className={p.agreement === "DIFFER" ? "data-stale" : ""}>
                  <td>
                    {p.label} <span className="muted">[{p.unit}]</span>
                  </td>
                  {p.values.map((v, i) => (
                    <td key={labels[i]} className="num">
                      {weatherValue(v, p.decimals)}
                    </td>
                  ))}
                  <td className="num">{weatherValue(p.spread, p.decimals)}</td>
                  <td>{AGREEMENT_TEXT[p.agreement]}</td>
                </tr>
              ))}
            </tbody>
          </table>

          <h3>Nebelobergrenze (Schätzung)</h3>
          <ul className="notes">
            {report.fog.map((x) => (
              <li key={x.modelId}>
                {x.note}
                {x.status === "FOG" && (
                  <>
                    {" "}
                    <strong>{fogRangeText(x.lowerM, x.upperM, groundM)}</strong>
                  </>
                )}
              </li>
            ))}
          </ul>
          {fogWithData && (
            <table className="bodies" aria-label="Temperatur bis zur Nebelobergrenze">
              <caption>Temperatur bis zur Nebelobergrenze ({fogWithData.label})</caption>
              <thead>
                <tr>
                  <th>Höhe</th>
                  <th>Fläche</th>
                  <th>Temperatur</th>
                  <th>Feuchte</th>
                </tr>
              </thead>
              <tbody>
                {fogWithData.profile.map((pt) => (
                  <tr key={pt.label}>
                    <td className="num">{weatherValue(pt.heightM, 0)} m</td>
                    <td>{pt.label}</td>
                    <td className="num">{weatherValue(pt.temperatureC, 1)} °C</td>
                    <td className="num">{pt.humidityPct === null ? "–" : `${weatherValue(pt.humidityPct, 0)} %`}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted">
            Die Obergrenze ist eine Spanne: Sie reicht mindestens bis zur obersten Druckfläche mit Feuchte ≥ 90 % und höchstens bis zur nächsten. Nur
            ECMWF und GFS liefern Druckflächen; ICON-CH liefert dazu keine Angabe.
          </p>

          <h3>
            Tagesverlauf ·{" "}
            <select value={parameter} onChange={(e) => setParameter(e.target.value)} aria-label="Wert für den Tagesverlauf">
              {report.parameters.map((p) => (
                <option key={p.key} value={p.key}>
                  {p.label}
                </option>
              ))}
            </select>{" "}
            · {localDate(utc).split("-").reverse().join(".")}
          </h3>
          {report.day && (
            <table className="bodies" aria-label="Tagesverlauf">
              <thead>
                <tr>
                  <th>Zeit</th>
                  {labels.map((l) => (
                    <th key={l}>{l}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {report.day.hours.map((h) => (
                  <tr key={h.utc}>
                    <td>
                      <button type="button" className="link" onClick={() => onPick(h.utc)} title="Zeit der App auf diese Stunde setzen">
                        {local(h.utc)}
                      </button>
                    </td>
                    {h.values.map((v, i) => (
                      <td key={labels[i]} className="num">
                        {weatherValue(v, report.day?.decimals ?? 0)}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted">{report.day?.unit ? `Einheit: ${report.day.unit}. ` : ""}«–»: das Modell liefert hier keinen Wert (ausserhalb seines Horizonts oder nicht Teil des Modells).</p>
          <ul className="notes">
            {report.notes.slice(report.forecast && report.forecast.state !== "CURRENT" ? 1 : 0).map((n) => (
              <li key={n}>{n}</li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
