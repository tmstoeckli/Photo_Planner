/**
 * Plugins (SEC-002, P5 Etappe 3, ADR-0039): installieren, ein- und ausschalten, Rechte freigeben, entfernen und ausprobieren.
 * Ein Plugin läuft in einer Sandbox ohne Dateien, Projekte und Netz; Netz gibt es nur zu Hosts, die Sie hier ausdrücklich
 * freigeben. Plugins laufen nur auf Knopfdruck.
 * Seit P5 Etappe 6: Karten-Plugins (Objekte auf der Karte) und Rechner-Plugins (Eingabemaske, Planungswerte nur mit Freigabe).
 */
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import {
  friendlyError,
  pluginCatalogSearch,
  pluginCalculate,
  pluginGrantNetwork,
  pluginGrantPlanning,
  pluginInstall,
  pluginList,
  pluginMapFeatures,
  pluginRemove,
  pluginSetEnabled,
  pluginWeatherForecast,
  type PluginCalcResult,
  type PluginCatalogObject,
  type PluginInfo,
  type PluginMapBounds,
  type PluginPlanningContext,
  type PluginProvided,
  type PluginWeatherSeries,
} from "./api.ts";
import { useLayout } from "./layout.tsx";
import type { PluginMapOverlay } from "./MapView.tsx";
import { decText, kindLabel, permissionText, raText, toggleHost, unixUtc, valueText } from "./plugins.ts";

export interface PluginsPanelProps {
  /** Standort für Wetter-Plugins (Breite, Länge) oder `null`. */
  location: { latitudeDeg: number; longitudeDeg: number; label: string } | null;
  /** Sichtbarer Kartenausschnitt für Karten-Plugins oder `null`. */
  bounds: PluginMapBounds | null;
  /** Was die Karte aus Plugins gerade zeigt. */
  mapOverlays: PluginMapOverlay[];
  /** Setzt oder entfernt (`null`) die Objekte eines Plugins auf der Karte. */
  onMapOverlay: (pluginId: string, overlay: PluginMapOverlay | null) => void;
  /** Planungswerte, die ein Rechner mit Freigabe bekommt (`null` ohne Standort). */
  planning: PluginPlanningContext | null;
}

function MapTry({ id, bounds, shown, onOverlay }: { id: string; bounds: PluginMapBounds | null; shown: PluginMapOverlay | null; onOverlay: (o: PluginMapOverlay | null) => void }) {
  const { confirm } = useLayout();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = async () => {
    if (!bounds) return;
    setBusy(true);
    setError(null);
    try {
      const r = await pluginMapFeatures(id, bounds);
      onOverlay({ pluginId: r.pluginId, pluginName: `${r.pluginName} ${r.pluginVersion}`, features: r.value });
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  };
  const ask = async () => {
    const ok = await confirm({
      title: "Objekte vom Plugin holen?",
      ok: "Holen",
      body: (
        <p>
          Der sichtbare Kartenausschnitt (
          <code>
            {bounds?.southDeg.toFixed(2)}–{bounds?.northDeg.toFixed(2)} N, {bounds?.westDeg.toFixed(2)}–{bounds?.eastDeg.toFixed(2)} O
          </code>
          ) geht an das Plugin und, wenn es Netz freigegeben hat, an dessen Hosts.
        </p>
      ),
    });
    if (ok) await run();
  };
  return (
    <div className="plugin-try">
      <button type="button" disabled={busy || !bounds} onClick={() => void ask()}>
        Objekte für den Kartenausschnitt holen
      </button>
      {shown && (
        <button type="button" onClick={() => onOverlay(null)}>
          Von der Karte entfernen
        </button>
      )}
      <span className="muted">{bounds ? " Ausschnitt höchstens 20° × 20°." : " (zuerst die Karte anzeigen)"}</span>
      {error && <p className="notice error">{error}</p>}
      {shown && (
        <>
          <p className="muted">
            {shown.features.length} Objekte von «{shown.pluginName}» auf der Karte (türkis). Das Plugin liefert die Angaben; geprüft sind nur Form und Wertebereich.
          </p>
          <ul>
            {shown.features.slice(0, 20).map((f) => (
              <li key={f.id}>
                {f.name} <span className="muted">· {f.kind}{f.note ? ` · ${f.note}` : ""}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

function CalcTry({ info, planning }: { info: PluginInfo; planning: PluginPlanningContext | null }) {
  const inputs = info.manifest?.calculator?.inputs ?? [];
  const [values, setValues] = useState<Record<string, string>>(() => Object.fromEntries(inputs.map((i) => [i.key, String(i.default)])));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<PluginProvided<PluginCalcResult> | null>(null);
  const run = async () => {
    const numbers: Record<string, number> = {};
    for (const i of inputs) {
      const v = Number((values[i.key] ?? "").replace(",", "."));
      if (!Number.isFinite(v) || v < i.min || v > i.max) {
        setError(`«${i.label}»: eine Zahl von ${i.min} bis ${i.max} eingeben`);
        return;
      }
      numbers[i.key] = v;
    }
    setBusy(true);
    setError(null);
    try {
      setResult(await pluginCalculate(info.id, numbers, planning));
    } catch (e) {
      setResult(null);
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  };
  const sends = !!info.manifest?.permissions.planning && !!info.state.grantedPlanning && !!planning;
  return (
    <div className="plugin-try">
      {inputs.map((i) => (
        <label key={i.key} className="inline">
          {i.label}
          {i.unit ? ` [${i.unit}]` : ""}{" "}
          <input
            type="text"
            inputMode="decimal"
            value={values[i.key] ?? ""}
            style={{ width: "6em" }}
            onChange={(e) => setValues((cur) => ({ ...cur, [i.key]: e.target.value }))}
            title={`${i.min} bis ${i.max}`}
          />{" "}
        </label>
      ))}
      <button type="button" disabled={busy} onClick={() => void run()}>
        Berechnen
      </button>
      <span className="muted">
        {" "}
        {sends
          ? "Dabei gehen Standort, Kamerahöhe, Zeit und Ziel der Planung an das Plugin."
          : "Das Plugin bekommt keine Planungswerte."}
      </span>
      {error && <p className="notice error">{error}</p>}
      {result && (
        <>
          <p className="muted">
            Quelle: «{result.pluginName}» {result.pluginVersion}. Geprüft sind nur Form und Wertebereich; die Rechnung selbst ist die des Plugins.
            {result.value.planningUsed ? " Planungswerte wurden übergeben." : " Es wurden keine Planungswerte übergeben."}
          </p>
          <table className="compare">
            <thead>
              <tr>
                <th>Ergebnis</th>
                <th>Wert</th>
              </tr>
            </thead>
            <tbody>
              {result.value.outputs.map((o) => (
                <tr key={o.key}>
                  <td>
                    {o.label}
                    {o.note && <span className="muted"> · {o.note}</span>}
                  </td>
                  <td className="num">{valueText(o.value, o.unit, 3)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </div>
  );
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

export function PluginsPanel({ location, bounds, mapOverlays, onMapOverlay, planning }: PluginsPanelProps) {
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
    if (ok) {
      onMapOverlay(p.id, null);
      await act(() => pluginRemove(p.id), "Plugin entfernt.");
    }
  };

  return (
    <div className="plugins">
      <p className="muted">
        Plugins erweitern die App um Katalog-, Wetter-, Karten- und Rechner-Quellen. Jedes Plugin läuft abgeschottet: ohne Zugriff auf Ihre Projekte und Dateien, mit begrenzter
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
                {p.manifest.permissions.planning && (
                  <fieldset className="plugin-grants">
                    <legend>Planungswerte freigeben</legend>
                    <label className="inline">
                      <input
                        type="checkbox"
                        checked={!!p.state.grantedPlanning}
                        onChange={(e) => void act(() => pluginGrantPlanning(p.id, e.target.checked))}
                      />{" "}
                      Standort, Kamerahöhe, Zeit und Ziel der Planung an das Plugin geben
                    </label>
                  </fieldset>
                )}
                <label className="inline">
                  <input
                    type="checkbox"
                    checked={p.state.enabled}
                    onChange={(e) => {
                      if (!e.target.checked) onMapOverlay(p.id, null);
                      void act(() => pluginSetEnabled(p.id, e.target.checked));
                    }}
                  /> eingeschaltet
                </label>
                {p.state.enabled && p.manifest.kind === "catalog" && <CatalogTry id={p.id} />}
                {p.state.enabled && p.manifest.kind === "weather" && <WeatherTry id={p.id} location={location} />}
                {p.state.enabled && p.manifest.kind === "map" && (
                  <MapTry
                    id={p.id}
                    bounds={bounds}
                    shown={mapOverlays.find((o) => o.pluginId === p.id) ?? null}
                    onOverlay={(o) => onMapOverlay(p.id, o)}
                  />
                )}
                {p.state.enabled && p.manifest.kind === "calculator" && <CalcTry info={p} planning={planning} />}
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
