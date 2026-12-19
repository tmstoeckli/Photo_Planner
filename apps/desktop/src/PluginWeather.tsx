/**
 * Plugin-Prognosen im Wetterbereich (SEC-002, P5 Etappe 4): Werte eingeschalteter Wetter-Plugins zur Zeit der App, neben dem
 * Modellvergleich. Nur auf Knopfdruck, bei Netzfreigabe nach Bestätigung (SEC-001: der Standort geht an die freigegebenen Hosts).
 * Keine Zwischenrechnung: letzter Punkt bis zur Zeit, ausserhalb der Gültigkeit «–» (MET-004). Der Modellvergleich bleibt unberührt.
 */
import { useEffect, useState } from "react";
import { friendlyError, pluginList, pluginWeatherForecast, type PluginInfo, type PluginProvided, type PluginWeatherSeries } from "./api.ts";
import { useLayout } from "./layout.tsx";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { pluginPointAt, unixUtc, valueText } from "./plugins.ts";

interface Props {
  location: { latitudeDeg: number; longitudeDeg: number } | null;
  utc: string;
}

export function PluginWeather({ location, utc }: Props) {
  const { confirm } = useLayout();
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  const [results, setResults] = useState<PluginProvided<PluginWeatherSeries>[]>([]);
  const [errors, setErrors] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const lat = location?.latitudeDeg ?? null;
  const lon = location?.longitudeDeg ?? null;

  useEffect(() => {
    let live = true;
    pluginList()
      .then((l) => live && setPlugins(l.filter((p) => p.manifest?.kind === "weather" && p.state.enabled && !p.problem)))
      .catch(() => live && setPlugins([]));
    return () => {
      live = false;
    };
  }, [lat, lon]);

  useEffect(() => {
    setResults([]);
    setErrors([]);
  }, [lat, lon]);

  if (plugins.length === 0) return null;
  const online = plugins.filter((p) => p.state.grantedNetwork.length > 0);

  const run = async () => {
    if (lat === null || lon === null) return;
    if (online.length > 0) {
      const ok = await confirm({
        title: "Plugin-Prognosen abrufen?",
        ok: "Abrufen",
        body: (
          <>
            <p>
              <strong>Ihr Standort</strong> (<code>{lat.toFixed(2)} N {lon.toFixed(2)} O</code>) kann an folgende Hosts gehen:
            </p>
            <ul>
              {online.map((p) => (
                <li key={p.id}>
                  {p.manifest?.name}: <code>{p.state.grantedNetwork.join(", ")}</code>
                </li>
              ))}
            </ul>
          </>
        ),
      });
      if (!ok) return;
    }
    setBusy(true);
    const got: PluginProvided<PluginWeatherSeries>[] = [];
    const errs: string[] = [];
    for (const p of plugins) {
      try {
        got.push(await pluginWeatherForecast(p.id, lat, lon));
      } catch (e) {
        errs.push(`${p.manifest?.name ?? p.id}: ${friendlyError(e)}`);
      }
    }
    setResults(got);
    setErrors(errs);
    setBusy(false);
  };

  const t = new Date(utc).getTime();
  const local = new Date(utc).toLocaleString("de-CH", { timeZone: DISPLAY_TIME_ZONE, day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" });

  return (
    <div className="plugin-weather">
      <h3>Plugin-Prognosen · {local}</h3>
      <p>
        <button type="button" disabled={busy || lat === null} onClick={() => void run()}>
          Plugin-Prognosen abrufen ({plugins.length}) …
        </button>{" "}
        <span className="muted">Getrennt vom Modellvergleich oben; Werte der Plugins sind nicht mit den Modellen verrechnet.</span>
      </p>
      {errors.map((e) => (
        <p key={e} className="error">
          {e}
        </p>
      ))}
      {results.length > 0 && (
        <table className="bodies" aria-label="Plugin-Prognosen">
          <thead>
            <tr>
              <th>Plugin</th>
              <th>Modell</th>
              <th>Gültig bis</th>
              <th>Punkt</th>
              <th>Temperatur</th>
              <th>Bewölkung</th>
              <th>Niederschlag</th>
              <th>Wind</th>
            </tr>
          </thead>
          <tbody>
            {results.map((r) => {
              const p = pluginPointAt(r.value, t);
              return (
                <tr key={r.pluginId}>
                  <td>
                    {r.pluginName} {r.pluginVersion}
                  </td>
                  <td>{r.value.model}</td>
                  <td>{unixUtc(r.value.validToUnix)}</td>
                  <td>{p ? unixUtc(p.timeUnix) : <span className="muted">ausserhalb</span>}</td>
                  <td className="num">{valueText(p?.temperatureC, "°C")}</td>
                  <td className="num">{valueText(p?.cloudCoverPct, "%", 0)}</td>
                  <td className="num">{valueText(p?.precipitationMm, "mm")}</td>
                  <td className="num">{valueText(p?.windSpeedMs, "m/s")}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </div>
  );
}
