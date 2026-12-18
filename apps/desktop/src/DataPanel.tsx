/**
 * Daten und Dienste (OFF-003, EXT-001, P4 Etappe 4, ADR-0032): Datenübersicht mit Alter und Gültigkeit,
 * Aktualisierung, Regeln, Online-Dienste mit Freigabe, Tageskontingent und Schlüsselablage, Aktualisierungsprotokoll.
 * Online-Schritte sind mit «online» gekennzeichnet und brauchen eine Bestätigung.
 */
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import {
  credentialDelete,
  credentialSet,
  dataInventory,
  dataLog,
  dataSetRules,
  leapSecondsImport,
  leapSecondsUpdate,
  satellitesUpdate,
  cometsUpdate,
  providerSet,
  providersStatus,
  type DataInventory,
  type DataLogEntry,
  type DataSet,
  type DataState,
  type ProviderSettings,
  type ProviderView,
} from "./api.ts";
import { FoldToggle, useFold, useLayout } from "./layout.tsx";
import { formatBytes, type BBox, type PackageManifest } from "./offline.ts";

const errText = (e: unknown) => (typeof e === "object" && e && "message" in e ? String((e as { message: unknown }).message) : String(e));
const dmy = (iso: string) => iso.slice(0, 10).split("-").reverse().join(".");

export const STATE_TEXT: Record<DataState, string> = {
  CURRENT: "aktuell",
  EXPIRING: "läuft bald ab",
  EXPIRED: "abgelaufen",
  STALE: "veraltet",
  UNLIMITED: "unbegrenzt",
};

const CATEGORY_TEXT: Record<DataSet["category"], string> = {
  PACKAGE: "Paket",
  DEM_IMPORT: "Import",
  BUILTIN: "eingebaut",
};

const ACTION_TEXT: Record<DataLogEntry["action"], string> = {
  INSTALL: "übernommen",
  REPLACE: "ersetzt",
  DELETE: "gelöscht",
  IMPORT: "importiert",
  BLOCKED: "gesperrt",
  CHECKED: "geprüft",
};

const PROVIDER_STATE_TEXT: Record<ProviderView["state"], string> = {
  OK: "frei",
  WARN: "Warnung: Kontingent fast erreicht",
  EXHAUSTED: "Kontingent erschöpft",
  DISABLED: "ausgeschaltet",
};

/** Alter in Worten. */
export function ageText(days: number | null): string {
  if (days === null) return "–";
  if (days < 1) return "heute";
  if (days === 1) return "1 Tag";
  if (days < 60) return `${days} Tage`;
  if (days < 730) return `${Math.floor(days / 30.44)} Monate`;
  return `${Math.floor(days / 365.25)} Jahre`;
}

/** Datensätze, die Aufmerksamkeit brauchen (abgelaufen, veraltet, läuft bald ab). */
export function dataAttention(list: DataSet[]): { expired: number; stale: number; expiring: number } {
  return {
    expired: list.filter((d) => d.state === "EXPIRED").length,
    stale: list.filter((d) => d.state === "STALE").length,
    expiring: list.filter((d) => d.state === "EXPIRING").length,
  };
}

/** Kurztext für den Hinweis oben in der App; `null`, wenn alles aktuell ist. */
export function attentionText(list: DataSet[]): string | null {
  const a = dataAttention(list);
  const parts = [
    a.expired ? `${a.expired} abgelaufen` : "",
    a.stale ? `${a.stale} veraltet` : "",
    a.expiring ? `${a.expiring} läuft bald ab` : "",
  ].filter(Boolean);
  return parts.length ? `Daten: ${parts.join(", ")}` : null;
}

/** Kontingent aus dem Eingabefeld: leer = ohne Grenze. */
export function parseQuota(text: string): number | null | "invalid" {
  const t = text.trim();
  if (t === "") return null;
  if (!/^\d+$/.test(t)) return "invalid";
  const n = Number(t);
  return n >= 1 && n <= 1_000_000 ? n : "invalid";
}

/** Einstellungen eines Dienstes aus den Eingabefeldern (so an `provider_set` geschickt). */
export function providerSettingsFrom(enabled: boolean, quotaText: string, warnPctText: string): ProviderSettings {
  const q = parseQuota(quotaText);
  if (q === "invalid") throw new Error("Kontingent: ganze Zahl ab 1 oder leer (ohne Grenze).");
  const w = Number(warnPctText);
  if (!(w > 0 && w <= 100)) throw new Error("Warnschwelle: 1–100 %.");
  return { enabled, dailyQuota: q, warnAtFraction: w / 100 };
}

/** Text für Kontingent und Zählung eines Dienstes. */
export function usageText(p: ProviderView): string {
  if (!p.counted) return "nicht gezählt (Abruf durch die Karte)";
  const q = p.settings.dailyQuota;
  const n = p.usedToday;
  return q === null ? `${n} ${n === 1 ? "Abruf" : "Abrufe"} heute (ohne Grenze)` : `${n} von ${q} Abrufen heute`;
}

export interface BasemapUpdate {
  bbox: BBox;
  regionName: string;
  maxZoom: number;
}

interface Props {
  /** Installierte Pakete (für das Neuladen der Grundkarte). */
  packages: PackageManifest[];
  /** Download-Manager mit dem Gebiet und Zoom einer Grundkarte füllen. */
  onUpdateBasemap: (u: BasemapUpdate) => void;
  /** Nach Änderungen (Hinweis oben neu bewerten). */
  onChanged: (inv: DataInventory) => void;
}

export function DataPanel(p: Props) {
  const { confirm } = useLayout();
  const [inv, setInv] = useState<DataInventory | null>(null);
  const [log, setLog] = useState<DataLogEntry[]>([]);
  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [staleText, setStaleText] = useState("");

  const refresh = async () => {
    const [i, l, pr] = await Promise.all([dataInventory(), dataLog(100), providersStatus()]);
    setInv(i);
    setStaleText(String(i.rules.basemapStaleDays));
    setLog(l);
    setProviders(pr);
    p.onChanged(i);
  };

  useEffect(() => {
    void refresh().catch((e: unknown) => setError(errText(e)));
    // Bei jeder Änderung am Paketbestand neu bewerten.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [p.packages]);

  const run = async (f: () => Promise<string | null>) => {
    setError(null);
    setMessage(null);
    setBusy(true);
    try {
      setMessage(await f());
      await refresh();
    } catch (e) {
      setError(errText(e));
      await refresh().catch(() => undefined);
    } finally {
      setBusy(false);
    }
  };

  const updateLeap = async () => {
    const ok = await confirm({
      title: "Schaltsekunden aktualisieren (online)?",
      ok: "Laden",
      body: (
        <p>
          Lädt «Leap_Second.dat» (rund 1,4 KB) vom IERS-Server <code>hpiers.obspm.fr</code>. Übertragen wird kein Standort.
          Übernommen wird die Datei nur, wenn sie zur eingebauten Tabelle passt und länger gilt.
        </p>
      ),
    });
    if (ok) await run(async () => (await leapSecondsUpdate()).message);
  };

  const updateOrbits = async (kind: "SATELLITES" | "COMETS") => {
    const sat = kind === "SATELLITES";
    const ok = await confirm({
      title: sat ? "Bahnelemente der Satelliten laden (online)?" : "Bahnelemente der Kometen laden (online)?",
      ok: "Laden",
      body: sat ? (
        <p>
          Lädt die Gruppen «stations» und «visual» von <code>celestrak.org</code> (rund 30 KB). Übertragen wird kein Standort.
        </p>
      ) : (
        <p>
          Lädt «CometEls.txt» (rund 170 KB) vom Minor Planet Center <code>www.minorplanetcenter.net</code>. Übertragen wird kein Standort.
        </p>
      ),
    });
    if (ok) await run(async () => (await (sat ? satellitesUpdate() : cometsUpdate())).message);
  };

  const importLeap = async () => {
    const path = await open({ multiple: false, filters: [{ name: "IERS Leap_Second.dat", extensions: ["dat", "txt"] }] });
    if (typeof path === "string") await run(async () => (await leapSecondsImport(path)).message);
  };

  const updateBasemap = (d: DataSet) => {
    const m = p.packages.find((x) => x.id === d.id);
    if (!m) return setError("Paket nicht gefunden.");
    p.onUpdateBasemap({ bbox: m.region.bbox, regionName: m.region.name, maxZoom: m.maxZoom ?? 14 });
    setMessage("Gebiet und Zoom sind im Abschnitt «Offline-Pakete» eingetragen: dort «Prognose abrufen» und «Herunterladen».");
  };

  const saveRules = () =>
    run(async () => {
      const n = Number(staleText);
      if (!Number.isInteger(n) || n < 1 || n > 3650) throw new Error("Grundkarte veraltet nach 1–3650 Tagen.");
      const i = await dataSetRules({ ...(inv?.rules ?? { expiringDays: 30 }), basemapStaleDays: n });
      setInv(i);
      return "Regel gespeichert.";
    });

  const attention = inv ? attentionText(inv.datasets) : null;

  return (
    <>
      <section className="panel data-sets" {...useFold("dataSets")}>
        <h2>
          <FoldToggle id="dataSets" label="Daten" />
          Daten {attention && <span className="warn-text">· {attention.replace("Daten: ", "")}</span>}
        </h2>
        {inv && (
          <>
            <table className="data-list">
              <thead>
                <tr>
                  <th>Datensatz</th>
                  <th>Stand</th>
                  <th>Alter</th>
                  <th>Zustand</th>
                  <th>Ersatz</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {inv.datasets.map((d) => (
                  <tr key={d.id} className={`data-${d.state.toLowerCase()}`}>
                    <td>
                      {d.label}
                      <div className="muted">
                        {CATEGORY_TEXT[d.category]} · Register {d.registerId}
                        {d.sizeBytes !== null ? ` · ${formatBytes(d.sizeBytes)}` : ""}
                      </div>
                    </td>
                    <td>
                      {d.version}
                      {d.validUntil && <div className="muted">gültig bis {dmy(d.validUntil)}</div>}
                    </td>
                    <td>{ageText(d.ageDays)}</td>
                    <td>
                      <strong>{STATE_TEXT[d.state]}</strong>
                      <div className="muted">{d.reason}</div>
                    </td>
                    <td className="muted">{d.fallback}</td>
                    <td className="actions">
                      {d.update === "LEAP_SECONDS" && (
                        <>
                          <button type="button" disabled={busy} title="Von der IERS laden (online, nach Bestätigung)" onClick={() => void updateLeap()}>
                            Aktualisieren <span className="badge online">online</span> …
                          </button>
                          <button type="button" disabled={busy} onClick={() => void importLeap()}>
                            Datei …
                          </button>
                        </>
                      )}
                      {d.update === "WEATHER" && (
                        <span className="muted" title="Unter Himmel › Wetter: der Standort wird nur nach Bestätigung übertragen">
                          Aktualisieren unter Wetter
                        </span>
                      )}
                      {(d.update === "SATELLITES" || d.update === "COMETS") && (
                        <button type="button" disabled={busy} title="Online laden, nach Bestätigung; Import aus Datei unter Himmel" onClick={() => void updateOrbits(d.update as "SATELLITES" | "COMETS")}>
                          Aktualisieren <span className="badge online">online</span> …
                        </button>
                      )}
                      {d.update === "BASEMAP" && (
                        <button type="button" disabled={busy} title="Gebiet und Zoom in den Download-Manager übernehmen" onClick={() => updateBasemap(d)}>
                          Aktualisieren …
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="muted">
              Grundkarte gilt nach{" "}
              <input className="num" value={staleText} onChange={(e) => setStaleText(e.target.value)} aria-label="Tage bis veraltet" /> Tagen als
              veraltet.{" "}
              <button type="button" disabled={busy} onClick={() => void saveRules()}>
                Übernehmen
              </button>{" "}
              Pakete mit Ablaufdatum gelten {inv.rules.expiringDays} Tage vorher als «läuft bald ab». Stand der Bewertung {dmy(inv.nowUtc)}.
            </p>
          </>
        )}
        {message && <p className="ok">{message}</p>}
        {error && <p className="error">{error}</p>}
      </section>

      <section className="panel providers" {...useFold("providers")}>
        <h2>
          <FoldToggle id="providers" label="Online-Dienste" />
          Online-Dienste
        </h2>
        <p className="muted">
          Jeder Abruf der App geht an einen dieser Dienste; andere Server werden abgewiesen. Gezählt wird je UTC-Tag. Ist ein Dienst
          ausgeschaltet oder sein Kontingent erschöpft, nennt die App den Ersatz. Schlüssel liegen nur in der
          Windows-Anmeldeinformationsverwaltung (Eintrag «PhotoPlannerPro/…»), nie im Projekt oder Export.
        </p>
        <table className="provider-list">
          <thead>
            <tr>
              <th>Dienst</th>
              <th>Heute</th>
              <th>Freigabe und Kontingent</th>
              <th>Schlüssel</th>
            </tr>
          </thead>
          <tbody>
            {providers.map((pr) => (
              <ProviderRow key={pr.id} p={pr} busy={busy} run={run} setProviders={setProviders} />
            ))}
          </tbody>
        </table>
      </section>

      <section className="panel data-log" {...useFold("dataLog")}>
        <h2>
          <FoldToggle id="dataLog" label="Aktualisierungsprotokoll" />
          Aktualisierungsprotokoll {log.length > 0 && <span className="muted">· {log.length}</span>}
        </h2>
        {log.length === 0 ? (
          <p className="muted">Noch keine Einträge (geschrieben ab P4 Etappe 4).</p>
        ) : (
          <table className="log-list">
            <tbody>
              {log.map((e, i) => (
                <tr key={`${e.utc}-${i}`} className={e.action === "BLOCKED" ? "warn-text" : undefined}>
                  <td>
                    {dmy(e.utc)} {e.utc.slice(11, 16)} UTC
                  </td>
                  <td>{ACTION_TEXT[e.action]}</td>
                  <td>{e.label || e.id}</td>
                  <td className="muted">{e.detail}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
    </>
  );
}

function ProviderRow({
  p,
  busy,
  run,
  setProviders,
}: {
  p: ProviderView;
  busy: boolean;
  run: (f: () => Promise<string | null>) => Promise<void>;
  setProviders: (l: ProviderView[]) => void;
}) {
  const [enabled, setEnabled] = useState(p.settings.enabled);
  const [quota, setQuota] = useState(p.settings.dailyQuota === null ? "" : String(p.settings.dailyQuota));
  const [warnPct, setWarnPct] = useState(String(Math.round(p.settings.warnAtFraction * 100)));
  const [secret, setSecret] = useState("");

  useEffect(() => {
    setEnabled(p.settings.enabled);
    setQuota(p.settings.dailyQuota === null ? "" : String(p.settings.dailyQuota));
    setWarnPct(String(Math.round(p.settings.warnAtFraction * 100)));
  }, [p.settings.enabled, p.settings.dailyQuota, p.settings.warnAtFraction]);

  const save = () =>
    run(async () => {
      setProviders(await providerSet(p.id, providerSettingsFrom(enabled, quota, warnPct)));
      return `${p.label}: gespeichert.`;
    });

  return (
    <tr className={`provider-${p.state.toLowerCase()}`}>
      <td>
        <strong>{p.label}</strong>
        <div className="muted">
          {p.purpose} · {p.hosts.join(", ")} · {p.cost} · Standort: {p.location}
        </div>
        {(p.state === "EXHAUSTED" || p.state === "DISABLED") && <div className="warn-text">Ersatz: {p.fallback}</div>}
      </td>
      <td>
        {usageText(p)}
        <div className={p.state === "OK" ? "muted" : "warn-text"}>{PROVIDER_STATE_TEXT[p.state]}</div>
      </td>
      <td className="actions">
        <label>
          <input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} /> freigegeben
        </label>
        {p.counted && (
          <>
            {" "}
            <label>
              Kontingent/Tag <input className="num" value={quota} placeholder="ohne" onChange={(e) => setQuota(e.target.value)} />
            </label>{" "}
            <label>
              Warnung ab <input className="num" value={warnPct} onChange={(e) => setWarnPct(e.target.value)} /> %
            </label>
          </>
        )}{" "}
        <button type="button" disabled={busy} onClick={() => void save()}>
          Übernehmen
        </button>
      </td>
      <td className="actions">
        {p.keyError ? (
          <span className="error">{p.keyError}</span>
        ) : p.keyStored ? (
          <>
            hinterlegt <span className="muted">({p.keyReference})</span>{" "}
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  setProviders(await credentialDelete(p.id));
                  return `${p.label}: Schlüssel gelöscht.`;
                })
              }
            >
              Löschen
            </button>
          </>
        ) : (
          <>
            <input
              type="password"
              autoComplete="off"
              value={secret}
              placeholder={p.needsKey ? "API-Schlüssel" : "nicht nötig"}
              onChange={(e) => setSecret(e.target.value)}
              aria-label={`Schlüssel für ${p.label}`}
            />{" "}
            <button
              type="button"
              disabled={busy || secret.trim() === ""}
              onClick={() =>
                void run(async () => {
                  setProviders(await credentialSet(p.id, secret));
                  setSecret("");
                  return `${p.label}: Schlüssel in der Windows-Anmeldeinformationsverwaltung gespeichert.`;
                })
              }
            >
              Speichern
            </button>
            {!p.needsKey && <div className="muted">Dieser Dienst braucht keinen Schlüssel; ein hinterlegter wird nicht verwendet.</div>}
          </>
        )}
      </td>
    </tr>
  );
}
