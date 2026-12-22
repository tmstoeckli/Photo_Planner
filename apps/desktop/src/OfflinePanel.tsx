/**
 * Offline-Pakete (OFF-001/002): Grundkarte online/offline wählen, Gebiet herunterladen (mit
 * Speicherprognose und ausdrücklicher Bestätigung), Pakete prüfen, löschen, Quote und Bereinigung.
 * Online-Schritte sind mit «online» gekennzeichnet; alles andere arbeitet nur mit lokalen Dateien.
 */
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { lightPollutionImport, skyImport } from "./api.ts";
import { FoldToggle, useFold, useLayout } from "./layout.tsx";
import { friendlyError as errText } from "./api.ts";
import {
  actionText,
  bboxAround,
  bboxFromText,
  bboxProblem,
  bboxToText,
  type BBoxText,
  formatBytes,
  offlineCancel,
  offlineCleanup,
  offlineDelete,
  swissDeleteAll,
  offlineDownload,
  offlinePlan,
  offlineProgress,
  offlineSetQuota,
  offlineStatus,
  offlineVerify,
  type BasemapMode,
  type BBox,
  type DownloadPlan,
  type DownloadProgress,
  type OfflineStatus,
  type RunReport,
  type VerifyReport,
} from "./offline.ts";

interface Props {
  mode: BasemapMode;
  onModeChange: (m: BasemapMode) => void;
  /** Sichtbarer Kartenausschnitt (falls Karte offen). */
  mapBounds: BBox | null;
  /** Aktiver Standort (Vorschlag für das Gebiet). */
  center: { latitudeDeg: number; longitudeDeg: number } | null;
  /** Nach jeder Änderung am Paketbestand (Karte/Höhenmodell neu laden). */
  onChanged: (s: OfflineStatus) => void;
  /** Vorgabe aus «Daten › Aktualisieren» (Grundkarte gleiches Gebiet, gleicher Zoom); `nonce` löst sie aus. */
  preset?: { bbox: BBox; regionName: string; maxZoom: number; nonce: number } | null;
}

const date = (iso: string) => iso.slice(0, 10).split("-").reverse().join(".");
const KIND_TEXT: Record<string, string> = {
  dem: "Höhenmodell",
  basemap: "Grundkarte",
  glyphs: "Schriften",
  stars: "Sternkatalog",
  lightpollution: "Lichtverschmutzung",
  canopy: "Vegetationshöhe",
  swissdem: "Höhenmodell swissALTI3D",
  surface: "Oberfläche swissSURFACE3D (Höhe über Grund)",
};

const isSwiss = (id: string) => id.startsWith("swissalti3d.");
const isSurface = (id: string) => id.startsWith("swisssurface.");

export function OfflinePanel(p: Props) {
  const { confirm } = useLayout();
  const [status, setStatus] = useState<OfflineStatus | null>(null);
  // Felder als Text: sonst würde «46.» beim Tippen sofort zu «46» und Punkt/Komma gingen verloren.
  const [bboxText, setBboxText] = useState<BBoxText>(() => bboxToText(bboxAround(p.center?.latitudeDeg ?? 46.62, p.center?.longitudeDeg ?? 7.95)));
  const bbox = bboxFromText(bboxText);
  const setBbox = (b: BBox) => setBboxText(bboxToText(b));
  const [regionName, setRegionName] = useState("Mein Gebiet");
  const [dem, setDem] = useState(true);
  const [basemap, setBasemap] = useState(true);
  const [maxZoom, setMaxZoom] = useState(14);
  const [stars, setStars] = useState(false);
  const [canopy, setCanopy] = useState(false);
  const [swissDem, setSwissDem] = useState(false);
  const [swissSurface, setSwissSurface] = useState(false);
  const [starImport, setStarImport] = useState<string | null>(null);
  const [lightImport, setLightImport] = useState<string | null>(null);
  const [plan, setPlan] = useState<DownloadPlan | null>(null);
  const [planning, setPlanning] = useState(false);
  const [progress, setProgress] = useState<DownloadProgress | null>(null);
  const [report, setReport] = useState<RunReport | null>(null);
  const [verify, setVerify] = useState<Record<string, VerifyReport | "läuft">>({});
  const [error, setError] = useState<string | null>(null);
  const [quotaGb, setQuotaGb] = useState("");

  const refresh = async () => {
    const s = await offlineStatus();
    setStatus(s);
    setQuotaGb(String(s.usage.quotaBytes / 1e9));
    p.onChanged(s);
    return s;
  };

  useEffect(() => {
    void refresh().catch((e: unknown) => setError(errText(e)));
    // Nur beim Öffnen.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Vorgabe übernehmen: nur Grundkarte, gleiches Gebiet und Zoom (ersetzt das Paket gleicher ID).
  const presetNonce = p.preset?.nonce;
  useEffect(() => {
    if (!p.preset) return;
    setBbox(p.preset.bbox);
    setRegionName(p.preset.regionName);
    setMaxZoom(p.preset.maxZoom);
    setDem(false);
    setBasemap(true);
    setStars(false);
    setCanopy(false);
    setPlan(null);
    document.getElementById("offline-panel")?.scrollIntoView({ behavior: "smooth", block: "start" });
    // Nur bei einer neuen Vorgabe.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [presetNonce]);

  const running = progress?.running ?? false;
  useEffect(() => {
    if (!running) return;
    const t = window.setInterval(() => void offlineProgress().then(setProgress), 400);
    return () => window.clearInterval(t);
  }, [running]);

  const problem = bboxProblem(bbox);

  const makePlan = async () => {
    setError(null);
    setReport(null);
    setPlan(null);
    setPlanning(true);
    try {
      setPlan(await offlinePlan({ bbox, regionName: regionName.trim() || "Gebiet", dem, basemap, maxZoom, stars, canopy, swissDem, swissSurface: swissDem && swissSurface }));
    } catch (e) {
      setError(errText(e));
    } finally {
      setPlanning(false);
    }
  };

  const download = async () => {
    if (!plan) return;
    const ok = await confirm({
      title: "Jetzt herunterladen?",
      ok: `${formatBytes(plan.downloadBytes)} herunterladen`,
      body: (
        <>
          <p>
            {formatBytes(plan.downloadBytes)} werden geladen von: {plan.hosts.join(", ")}.
          </p>
          <p>
            Die Anbieter sehen dabei deine IP-Adresse und das gewählte Gebiet. Danach funktionieren Karte, Höhenmodell und Suche in
            diesem Gebiet ohne Netz.
          </p>
        </>
      ),
    });
    if (!ok) return;
    setError(null);
    setProgress({ running: true, doneBytes: 0, totalBytes: plan.downloadBytes, phase: "Start" });
    try {
      const r = await offlineDownload();
      setReport(r);
      setPlan(null);
    } catch (e) {
      setError(errText(e));
    } finally {
      setProgress((cur) => (cur ? { ...cur, running: false } : null));
      await refresh().catch(() => undefined);
    }
  };

  const remove = async (id: string, label: string) => {
    const ok = await confirm({
      title: `Paket «${label}» löschen?`,
      ok: "Löschen",
      danger: true,
      body: (
        <p>
          Die Dateien werden entfernt; Projekte bleiben unverändert. Für dieses Gebiet sind die Daten danach erst nach einem neuen
          Download wieder offline verfügbar.
        </p>
      ),
    });
    if (!ok) return;
    setError(null);
    try {
      const s = await offlineDelete(id);
      setStatus(s);
      p.onChanged(s);
    } catch (e) {
      setError(errText(e));
    }
  };

  const swissPkgs = status?.packages.filter((x) => isSwiss(x.id)) ?? [];
  const surfacePkgs = status?.packages.filter((x) => isSurface(x.id)) ?? [];
  const removeSwiss = async (surface = false) => {
    const n = surface ? surfacePkgs.length : swissPkgs.length;
    const ok = await confirm({
      title: surface ? "Oberfläche swissSURFACE3D löschen?" : "swissALTI3D löschen?",
      ok: "Löschen",
      danger: true,
      body: (
        <p>
          Alle {n} Kacheln werden entfernt; Projekte bleiben unverändert.{" "}
          {surface
            ? "Gebäude und Bäume aus swisstopo fehlen danach in der Sichtprüfung, bis du die Kacheln wieder lädst."
            : "Das Gelände fällt danach auf Copernicus (30 m) zurück, bis du die Kacheln wieder lädst."}
        </p>
      ),
    });
    if (!ok) return;
    setError(null);
    try {
      const s = await swissDeleteAll(surface);
      setStatus(s);
      p.onChanged(s);
    } catch (e) {
      setError(errText(e));
    }
  };

  const check = async (id: string) => {
    setVerify((v) => ({ ...v, [id]: "läuft" }));
    try {
      const r = await offlineVerify(id);
      setVerify((v) => ({ ...v, [id]: r }));
    } catch (e) {
      setVerify((v) => ({ ...v, [id]: { id, ok: false, problems: [errText(e)] } }));
    }
  };

  const num = (v: string) => (v.trim() === "" ? NaN : Number(v.replace(",", ".")));
  const field = (key: keyof BBox, label: string) => (
    <label>
      {label}
      <input
        type="text"
        inputMode="decimal"
        value={bboxText[key]}
        onChange={(e) => setBboxText((t) => ({ ...t, [key]: e.target.value }))}
        style={{ width: "6em" }}
      />
    </label>
  );

  const u = status?.usage;
  return (
    <section className="panel offline" id="offline-panel" {...useFold("offline")}>
      <h2>
        <FoldToggle id="offline" label="Offline-Pakete" />
        Offline-Pakete
      </h2>

      <fieldset className="row">
        <legend>Grundkarte</legend>
        <label className="check">
          <input type="radio" checked={p.mode === "online"} onChange={() => p.onModeChange("online")} />
          Online (OpenFreeMap) <span className="badge online">online</span>
        </label>
        <label className="check">
          <input type="radio" checked={p.mode === "offline"} onChange={() => p.onModeChange("offline")} />
          Offline aus Paketen {status && status.basemapBounds.length === 0 && <span className="muted">(noch keine Grundkarte geladen)</span>}
        </label>
      </fieldset>

      {u && (
        <p>
          Belegt {formatBytes(u.packagesBytes)} von {formatBytes(u.quotaBytes)}
          {u.workBytes > 0 && <> · dazu {formatBytes(u.workBytes)} unvollständige Downloads</>}{" "}
          <button type="button" disabled={running || u.workBytes === 0} onClick={() => void offlineCleanup().then(() => refresh())}>
            Bereinigen
          </button>{" "}
          <label>
            Quote (GB)
            <input type="text" inputMode="decimal" value={quotaGb} onChange={(e) => setQuotaGb(e.target.value)} style={{ width: "4em" }} />
          </label>
          <button
            type="button"
            onClick={() =>
              void offlineSetQuota(Math.round(num(quotaGb) * 1e9))
                .then(() => refresh())
                .catch((e: unknown) => setError(errText(e)))
            }
          >
            Setzen
          </button>
        </p>
      )}

      {status && status.packages.length > 0 ? (
        <table className="packages">
          <thead>
            <tr>
              <th>Paket</th>
              <th>Art</th>
              <th>Gebiet</th>
              <th>Stand</th>
              <th>Grösse</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {swissPkgs.length > 0 && (
              <tr key="swiss-group">
                <td>swissALTI3D 2 m, {swissPkgs.length} Kacheln</td>
                <td>Höhenmodell swissALTI3D</td>
                <td>{swissPkgs.length === 1 ? (swissPkgs[0]?.region.name ?? "") : "mehrere Kacheln"}</td>
                <td>{date(swissPkgs.map((x) => x.dataDate).sort().slice(-1)[0] ?? "")}</td>
                <td>{formatBytes(swissPkgs.reduce((a, x) => a + x.sizeBytes, 0))}</td>
                <td>
                  <button type="button" disabled={running} onClick={() => void removeSwiss()}>
                    Alle löschen
                  </button>
                </td>
              </tr>
            )}
            {surfacePkgs.length > 0 && (
              <tr key="surface-group">
                <td>swissSURFACE3D (Höhe über Grund), {surfacePkgs.length} Kacheln</td>
                <td>Oberfläche swissSURFACE3D</td>
                <td>{surfacePkgs.length === 1 ? (surfacePkgs[0]?.region.name ?? "") : "mehrere Kacheln"}</td>
                <td>{date(surfacePkgs.map((x) => x.dataDate).sort().slice(-1)[0] ?? "")}</td>
                <td>{formatBytes(surfacePkgs.reduce((a, x) => a + x.sizeBytes, 0))}</td>
                <td>
                  <button type="button" disabled={running} onClick={() => void removeSwiss(true)}>
                    Alle löschen
                  </button>
                </td>
              </tr>
            )}
            {status.packages.filter((x) => !isSwiss(x.id) && !isSurface(x.id)).map((pkg) => {
              const v = verify[pkg.id];
              return (
                <tr key={pkg.id}>
                  <td title={pkg.id}>{pkg.label}</td>
                  <td>{pkg.layers.map((l) => KIND_TEXT[l] ?? l).join(", ")}</td>
                  <td>{pkg.region.name}</td>
                  <td>{date(pkg.dataDate)}</td>
                  <td>{formatBytes(pkg.sizeBytes)}</td>
                  <td>
                    <button type="button" disabled={running || v === "läuft"} onClick={() => void check(pkg.id)}>
                      Prüfen
                    </button>{" "}
                    <button type="button" disabled={running} onClick={() => void remove(pkg.id, pkg.label)}>
                      Löschen
                    </button>
                    {v && v !== "läuft" && (
                      <span className={v.ok ? "ok" : "warn"}> {v.ok ? "✓ Prüfsummen stimmen" : `✗ ${v.problems.join("; ")}`}</span>
                    )}
                    {v === "läuft" && <span className="muted"> prüft …</span>}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      ) : (
        <p className="muted">Noch keine Pakete. Lade unten ein Gebiet für die Arbeit ohne Netz.</p>
      )}
      {status && status.broken.length > 0 && <p className="warn">Unlesbare Pakete: {status.broken.join("; ")}</p>}

      <h3>Sternkatalog</h3>
      <p className="muted">
        Hipparcos-Hauptkatalog der ESA (118 217 Sterne, Lizenz CC BY-NC 3.0 IGO – nur nicht kommerziell). Ohne Katalog zeigt der
        Sucher nur die rund 450 benannten Sterne der IAU-Liste. Laden: unten «Sternkatalog» ankreuzen; oder eine bereits vorhandene
        Datei <code>hip_main.dat</code> (CDS I/239) importieren.
      </p>
      <button
        type="button"
        disabled={running || starImport === "läuft"}
        onClick={() =>
          void (async () => {
            const file = await open({ multiple: false, filters: [{ name: "Hipparcos hip_main.dat", extensions: ["dat"] }] });
            if (typeof file !== "string") return;
            setStarImport("läuft");
            setError(null);
            try {
              const r = await skyImport(file);
              setStarImport(`${r.stars.toLocaleString("de-CH")} Sterne übernommen (Paket ${formatBytes(r.sizeBytes)}).`);
              await refresh();
            } catch (e) {
              setStarImport(null);
              setError(errText(e));
            }
          })()
        }
      >
        hip_main.dat importieren …
      </button>{" "}
      {starImport && <span className={starImport === "läuft" ? "muted" : "ok"}>{starImport === "läuft" ? "wandelt um …" : starImport}</span>}

      <h3>Lichtverschmutzung (Falchi-Atlas)</h3>
      <p className="muted">
        «New World Atlas of Artificial Night Sky Brightness» (Falchi et al. 2016, GFZ; Lizenz CC BY-NC 4.0 – nur nicht kommerziell).
        Die GFZ gibt die GeoTIFF-Datei (2,9 GB) nach einer Anfrage frei; sie wird nicht mit der App geladen. Importiert wird nur das
        Gebiet unten (Felder Nord/Süd/West/Ost, höchstens etwa 10° × 10°); die grosse Datei bleibt, wo sie ist.
      </p>
      <button
        type="button"
        disabled={running || !!problem || lightImport === "läuft"}
        onClick={() =>
          void (async () => {
            const file = await open({ multiple: false, filters: [{ name: "Falchi-Atlas (GeoTIFF)", extensions: ["tif", "tiff"] }] });
            if (typeof file !== "string") return;
            setLightImport("läuft");
            setError(null);
            try {
              const r = await lightPollutionImport(file, bbox, regionName.trim() || "Gebiet");
              setLightImport(
                `${(r.rows * r.cols).toLocaleString("de-CH")} Zellen übernommen (Paket ${formatBytes(r.sizeBytes)}; ` +
                  `${r.minMcdM2.toLocaleString("de-CH", { maximumFractionDigits: 3 })} … ${r.maxMcdM2.toLocaleString("de-CH", { maximumFractionDigits: 2 })} mcd/m²).`,
              );
              await refresh();
            } catch (e) {
              setLightImport(null);
              setError(errText(e));
            }
          })()
        }
      >
        Gebiet aus Atlas importieren …
      </button>{" "}
      {lightImport && <span className={lightImport === "läuft" ? "muted" : "ok"}>{lightImport === "läuft" ? "liest Ausschnitt …" : lightImport}</span>}

      <h3>Gebiet herunterladen</h3>
      <div className="row">
        <label>
          Name
          <input type="text" value={regionName} onChange={(e) => setRegionName(e.target.value)} />
        </label>
        {field("minLatitudeDeg", "Süd °")}
        {field("maxLatitudeDeg", "Nord °")}
        {field("minLongitudeDeg", "West °")}
        {field("maxLongitudeDeg", "Ost °")}
      </div>
      <div className="row">
        <button type="button" disabled={!p.mapBounds} onClick={() => p.mapBounds && setBbox(p.mapBounds)}>
          Kartenausschnitt übernehmen
        </button>
        <button type="button" disabled={!p.center} onClick={() => p.center && setBbox(bboxAround(p.center.latitudeDeg, p.center.longitudeDeg))}>
          30 × 30 km um den Standort
        </button>
      </div>
      <div className="row">
        <label className="check">
          <input type="checkbox" checked={dem} onChange={(e) => setDem(e.target.checked)} />
          Höhenmodell (Copernicus GLO-30, ganze 1°-Kacheln)
        </label>
        <label className="check">
          <input type="checkbox" checked={basemap} onChange={(e) => setBasemap(e.target.checked)} />
          Grundkarte (OpenStreetMap über Protomaps)
        </label>
        <label>
          bis Zoom
          <select value={maxZoom} onChange={(e) => setMaxZoom(Number(e.target.value))} disabled={!basemap}>
            {[12, 13, 14, 15].map((z) => (
              <option key={z} value={z}>
                {z}
              </option>
            ))}
          </select>
        </label>
        <label className="check">
          <input type="checkbox" checked={stars} onChange={(e) => setStars(e.target.checked)} />
          Sternkatalog (Hipparcos, ESA; 53 MB laden, 4.7 MB Paket; nur nicht kommerziell)
        </label>
        <label className="check">
          <input type="checkbox" checked={canopy} onChange={(e) => setCanopy(e.target.checked)} />
          Vegetationshöhe (ETH Global Canopy Height 2020, 10 m; Gebiet höchstens 0,5° × 0,5°)
        </label>
        <label className="check">
          <input type="checkbox" checked={swissDem} onChange={(e) => setSwissDem(e.target.checked)} />
          Höhenmodell swissALTI3D (swisstopo, 2 m, nur Schweiz; rund 1,2 MB je km², höchstens 1500 Kacheln; © swisstopo)
        </label>
        <label className="check">
          <input
            type="checkbox"
            checked={swissDem && swissSurface}
            disabled={!swissDem}
            onChange={(e) => setSwissSurface(e.target.checked)}
          />
          Oberfläche swissSURFACE3D (swisstopo, Gebäude und Bäume als Höhe über Grund; rund 15 MB Download je km², danach rund 0,3 MB;
          braucht swissALTI3D; höchstens 600 Kacheln; © swisstopo)
        </label>
        {swissDem && swissSurface && (
          <button
            type="button"
            onClick={() => {
              setBbox(bboxAround(p.center?.latitudeDeg ?? 46.62, p.center?.longitudeDeg ?? 7.95, 10));
              setPlan(null);
            }}
          >
            Gebiet auf 10 km um den Standort setzen
          </button>
        )}
      </div>
      {problem && <p className="warn">{problem}</p>}
      <p className="muted">
        Die Prognose fragt nur Kopfdaten ab (Grössen, Verzeichnis der Grundkarte) bei
        {dem && " copernicus-dem-30m.s3.amazonaws.com"}
        {basemap && " build-metadata.protomaps.dev, build.protomaps.com"}
        {stars && " vizier.cfa.harvard.edu"}
        {canopy && " libdrive.ethz.ch"}
        {(swissDem || swissSurface) && " data.geo.admin.ch"}. Heruntergeladen wird erst nach deiner Bestätigung.
      </p>
      <button type="button" disabled={!!problem || planning || running || (!dem && !basemap && !stars && !canopy && !swissDem)} onClick={() => void makePlan()}>
        {planning ? "Prognose läuft …" : "Prognose abrufen"} <span className="badge online">online</span>
      </button>

      {plan && (
        <div className="plan">
          <table>
            <thead>
              <tr>
                <th>Inhalt</th>
                <th>Aktion</th>
                <th>Download</th>
              </tr>
            </thead>
            <tbody>
              {plan.items.map((i) => (
                <tr key={i.id}>
                  <td>{i.label}</td>
                  <td>{actionText(i.action)}</td>
                  <td>{i.downloadBytes > 0 ? formatBytes(i.downloadBytes) : "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p>
            Zu laden: <strong>{formatBytes(plan.downloadBytes)}</strong> · zusätzlich belegt: {formatBytes(plan.additionalDiskBytes)} · danach{" "}
            {formatBytes(plan.usedBytes + plan.additionalDiskBytes)} von {formatBytes(plan.quotaBytes)}
            {plan.build && <> · Grundkarte Stand {plan.build.slice(6, 8)}.{plan.build.slice(4, 6)}.{plan.build.slice(0, 4)}</>}
          </p>
          <p className="muted">Server: {plan.hosts.join(", ")}</p>
          {!plan.fitsQuota && <p className="warn">Passt nicht in die Quote. Quote erhöhen oder Pakete löschen.</p>}
          <button type="button" disabled={running || !plan.fitsQuota || plan.downloadBytes === 0} onClick={() => void download()}>
            Herunterladen … <span className="badge online">online</span>
          </button>
        </div>
      )}

      {running && progress && (
        <div className="row">
          <progress max={Math.max(1, progress.totalBytes)} value={progress.doneBytes} />
          <span>
            {progress.phase} · {formatBytes(progress.doneBytes)} von {formatBytes(progress.totalBytes)}
          </span>
          <button type="button" onClick={() => void offlineCancel()}>
            Abbrechen
          </button>
        </div>
      )}

      {report && (
        <p className={report.error ? "warn" : "ok"}>
          {report.installed.length > 0 && <>Übernommen: {report.installed.length} Paket(e). </>}
          {report.error
            ? report.error[0] === "E_CANCELLED"
              ? "Abgebrochen. Bereits übernommene Pakete bleiben; der Rest wird beim nächsten Download fortgesetzt."
              : `Fehler (${report.error[0]}): ${report.error[1]}. Vorhandene Pakete sind unverändert; ein neuer Versuch setzt fort.`
            : "Fertig."}
        </p>
      )}
      {error && <p className="warn">{error}</p>}
    </section>
  );
}
