/**
 * Plugin-Katalogsuche in der Himmelssuche (SEC-002, P5 Etappe 4): Treffer eingeschalteter Katalog-Plugins als Ziele.
 * Gesucht wird nur auf Knopfdruck, bei Plugins mit Netzfreigabe nach Bestätigung (SEC-001: der Suchtext kann an die freigegebenen Hosts gehen).
 */
import { useEffect, useState } from "react";
import { friendlyError, pluginCatalogSearch, pluginList, type PluginInfo, type SkyHit } from "./api.ts";
import { useLayout } from "./layout.tsx";
import { pluginSkyHit } from "./plugins.ts";

interface Props {
  query: string;
  onPick: (hit: SkyHit) => void;
}

interface Found {
  hit: SkyHit;
  plugin: string;
}

export function PluginSearch({ query, onPick }: Props) {
  const { confirm } = useLayout();
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  const [found, setFound] = useState<Found[] | null>(null);
  const [errors, setErrors] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const active = query.trim().length >= 2;

  useEffect(() => {
    if (!active) return;
    let live = true;
    pluginList()
      .then((l) => live && setPlugins(l.filter((p) => p.manifest?.kind === "catalog" && p.state.enabled && !p.problem)))
      .catch(() => live && setPlugins([]));
    return () => {
      live = false;
    };
  }, [active]);

  useEffect(() => {
    setFound(null);
    setErrors([]);
  }, [query]);

  const q = query.trim();
  if (plugins.length === 0 || q.length < 2) return null;
  const online = plugins.filter((p) => p.state.grantedNetwork.length > 0);

  const run = async () => {
    if (online.length > 0) {
      const ok = await confirm({
        title: "In Plugins suchen?",
        ok: "Suchen",
        body: (
          <>
            <p>
              Der Suchtext «{q}» geht an die Plugins {plugins.map((p) => p.manifest?.name).join(", ")}. Folgende haben Netzfreigaben und können ihn an diese Hosts
              senden:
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
    const all: Found[] = [];
    const errs: string[] = [];
    for (const p of plugins) {
      try {
        const r = await pluginCatalogSearch(p.id, q, 20);
        for (const o of r.value) {
          const hit = pluginSkyHit(o, r.pluginName);
          if (hit) all.push({ hit, plugin: `${r.pluginName} ${r.pluginVersion}` });
        }
      } catch (e) {
        errs.push(`${p.manifest?.name ?? p.id}: ${friendlyError(e)}`);
      }
    }
    setFound(all);
    setErrors(errs);
    setBusy(false);
  };

  return (
    <div className="plugin-search">
      <button type="button" disabled={busy} onClick={() => void run()} title="Fragt die eingeschalteten Katalog-Plugins (nur auf Knopfdruck)">
        In Plugins suchen ({plugins.length}) …
      </button>
      {errors.map((e) => (
        <p key={e} className="error">
          {e}
        </p>
      ))}
      {found && found.length === 0 && errors.length === 0 && <p className="muted">Die Plugins haben nichts gefunden.</p>}
      {found && found.length > 0 && (
        <ul className="hits" aria-label="Plugin-Treffer">
          {found.map((f) => (
            <li key={f.hit.id}>
              <button type="button" onClick={() => onPick(f.hit)}>
                {f.hit.label}
                {f.hit.mag !== null && ` · ${f.hit.mag.toLocaleString("de-CH", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} mag`}
                <span className="muted"> · von {f.plugin}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
