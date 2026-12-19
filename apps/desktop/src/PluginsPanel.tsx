/**
 * Plugins (SEC-002, P5 Etappe 3, ADR-0039): installieren, ein- und ausschalten, Rechte freigeben, entfernen und ausprobieren.
 * Ein Plugin läuft in einer Sandbox ohne Dateien, Projekte und Netz; Netz gibt es nur zu Hosts, die Sie hier ausdrücklich
 * freigeben. Plugins laufen nur auf Knopfdruck.
 */
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import {
  friendlyError,
  pluginCatalogSearch,
  pluginGrantNetwork,
  pluginInstall,
  pluginList,
  pluginRemove,
  pluginSetEnabled,
  pluginWeatherForecast,
  type PluginCatalogObject,
  type PluginInfo,
  type PluginProvided,
  type PluginWeatherSeries,
} from "./api.ts";
import { useLayout } from "./layout.tsx";
import { decText, kindLabel, permissionText, raText, toggleHost, unixUtc, valueText } from "./plugins.ts";

export interface PluginsPanelProps {
  /** Standort für Wetter-Plugins (Breite, Länge) oder `null`. */
  location: { latitudeDeg: number; longitudeDeg: number; label: string } | null;
}

function CatalogTry({ id }: { id: string }) {
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<PluginProvided<PluginCatalogObject[]> | null>(null);
  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      setResult(await pluginCatalogSearch(id, query));
    } catch (e) {
      setResult(null);
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="plugin-try">
      <label>
        Katalogsuche
        <input type="search" value={query} placeholder="Name im Katalog des Plugins" onChange={(e) => setQuery(e.target.value)} />
      </label>
      <button type="button" disabled={busy || !query.trim()} onClick={() => void run()}>
        Suchen
      </button>
      {error && <p className="notice error">{error}</p>}
      {result && (
        <>
          <p className="muted">
            {result.value.length} Treffer von «{result.pluginName}» {result.pluginVersion}. Das Plugin liefert die Angaben; geprüft sind nur Form und
            Wertebereich.
          </p>
          {result.value.length > 0 && (
            <table className="compare">
              <thead>
                <tr>
                  <th>Name</th>
                  <th>Art</th>
                  <th>Rektaszension</th>
                  <th>Deklination</th>
                  <th>Helligkeit</th>
                  <th>Grösse</th>
                </tr>
              </thead>
              <tbody>
                {result.value.map((o) => (
                  <tr key={o.id}>
                    <td title={o.note ?? undefined}>{o.name}</td>
                    <td>{o.kind}</td>
                    <td>{raText(o.raDeg)}</td>
                    <td>{decText(o.decDeg)}</td>
                    <td>{valueText(o.vmag, "mag")}</td>
                    <td>{valueText(o.sizeArcmin, "′")}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          {result.log.length > 0 && <p className="muted">Protokoll des Plugins: {result.log.join(" · ")}</p>}
        </>
      )}
    </div>
  );
}

function WeatherTry({ id, location }: { id: string; location: PluginsPanelProps["location"] }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<PluginProvided<PluginWeatherSeries> | null>(null);
  const run = async () => {
    if (!location) return;
    setBusy(true);
    setError(null);
    try {
      setResult(await pluginWeatherForecast(id, location.latitudeDeg, location.longitudeDeg));
    } catch (e) {
      setResult(null);
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="plugin-try">
      <button type="button" disabled={busy || !location} onClick={() => void run()}>
        Prognose abrufen
      </button>
      <span className="muted">
        {location
          ? ` für ${location.label}; die Koordinate geht nur an die freigegebenen Hosts des Plugins`
          : " (zuerst einen Standort setzen)"}
      </span>
      {error && <p className="notice error">{error}</p>}
      {result && (
        <>
          <p className="muted">
            Quelle: «{result.pluginName}» {result.pluginVersion}, Modell {result.value.model}. Prognose vom {unixUtc(result.value.issuedUnix)}, gültig bis{" "}
            {unixUtc(result.value.validToUnix)}; Werte ausserhalb gibt es nicht. Geprüft sind nur Form und Wertebereich.
          </p>
          <table className="compare">
            <thead>
              <tr>
                <th>Zeit</th>
                <th>Temperatur</th>
                <th>Bewölkung</th>
                <th>Niederschlag</th>
                <th>Wind</th>
              </tr>
            </thead>
            <tbody>
              {result.value.points.map((p) => (
                <tr key={p.timeUnix}>
                  <td>{unixUtc(p.timeUnix)}</td>
                  <td>{valueText(p.temperatureC, "°C")}</td>
                  <td>{valueText(p.cloudCoverPct, "%", 0)}</td>
                  <td>{valueText(p.precipitationMm, "mm")}</td>
                  <td>{valueText(p.windSpeedMs, "m/s")}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {result.log.length > 0 && <p className="muted">Protokoll des Plugins: {result.log.join(" · ")}</p>}
        </>
      )}
    </div>
  );
}

export function PluginsPanel({ location }: PluginsPanelProps) {
  const layout = useLayout();
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const reload = useCallback(async () => {
    try {
      setPlugins(await pluginList());
    } catch (e) {
      setError(friendlyError(e));
    }
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);

  const act = async (what: () => Promise<unknown>, done?: string) => {
    setError(null);
    setNote(null);
    try {
      await what();
      if (done) setNote(done);
    } catch (e) {
      setError(friendlyError(e));
    }
    await reload();
  };

  const install = async () => {
    const dir = await open({ directory: true, title: "Plugin-Ordner wählen (mit plugin.json und der .wasm-Datei)" });
    if (typeof dir !== "string") return;
    await act(async () => {
      const m = await pluginInstall(dir);
      setNote(`«${m.name}» ${m.version} ist installiert, aber ausgeschaltet und ohne Freigaben.`);
    });
  };

  const remove = async (p: PluginInfo) => {
    const ok = await layout.confirm({
      title: "Plugin entfernen?",
      ok: "Entfernen",
      danger: true,
      body: <p>«{p.manifest?.name ?? p.id}» und seine Freigaben werden gelöscht. Projekte bleiben unberührt.</p>,
    });
    if (ok) await act(() => pluginRemove(p.id), "Plugin entfernt.");
  };

  return (
    <div className="plugins">
      <p className="muted">
        Plugins erweitern die App um Katalog- und Wetterquellen. Jedes Plugin läuft abgeschottet: ohne Zugriff auf Ihre Projekte und Dateien, mit begrenzter
        Rechenzeit und begrenztem Speicher. Ein Plugin, das abstürzt oder Unsinn liefert, wird abgewiesen und verändert nichts. Netzzugriff gibt es nur zu
        Hosts, die Sie freigeben; dabei können Suchtext oder Koordinaten dorthin gehen. Plugins laufen nur, wenn Sie sie hier anstossen. Installieren Sie nur
        Plugins aus Quellen, denen Sie trauen.
      </p>
      <button type="button" onClick={() => void install()}>
        Plugin installieren …
      </button>
      {error && <p className="notice error">{error}</p>}
      {note && <p className="notice">{note}</p>}
      {plugins.length === 0 && <p className="muted">Noch keine Plugins installiert.</p>}
      <ul className="plugin-list">
        {plugins.map((p) => (
          <li key={p.id} className="plugin-item">
            <h3>
              {p.manifest ? `${p.manifest.name} ${p.manifest.version}` : p.id}
              {p.manifest && <span className="muted"> · {kindLabel(p.manifest.kind)}</span>}
            </h3>
            {p.problem && <p className="notice error">Dieses Plugin ist nicht nutzbar: {p.problem}</p>}
            {p.manifest && (
              <>
                {p.manifest.description && <p>{p.manifest.description}</p>}
                <p className="muted">
                  {[p.manifest.author && `von ${p.manifest.author}`, p.manifest.licence && `Lizenz ${p.manifest.licence}`, `Kennung ${p.manifest.id}`]
                    .filter(Boolean)
                    .join(" · ")}
                </p>
                <p>{permissionText(p)}</p>
                {p.manifest.permissions.network.length > 0 && (
                  <fieldset className="plugin-grants">
                    <legend>Netzzugriff freigeben</legend>
                    {p.manifest.permissions.network.map((h) => (
                      <label key={h} className="inline">
                        <input
                          type="checkbox"
                          checked={p.state.grantedNetwork.includes(h)}
                          onChange={(e) =>
                            void act(() =>
                              pluginGrantNetwork(p.id, toggleHost(p.manifest?.permissions.network ?? [], p.state.grantedNetwork, h, e.target.checked)),
                            )
                          }
                        />{" "}
                        {h}
                      </label>
                    ))}
                  </fieldset>
                )}
                <label className="inline">
                  <input type="checkbox" checked={p.state.enabled} onChange={(e) => void act(() => pluginSetEnabled(p.id, e.target.checked))} /> eingeschaltet
                </label>
                {p.state.enabled && p.manifest.kind === "catalog" && <CatalogTry id={p.id} />}
                {p.state.enabled && p.manifest.kind === "weather" && <WeatherTry id={p.id} location={location} />}
              </>
            )}
            <div>
              <button type="button" className="danger" onClick={() => void remove(p)}>
                Entfernen
              </button>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
