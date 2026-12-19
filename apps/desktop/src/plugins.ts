/**
 * Plugins (SEC-002, ADR-0039): Anzeigehilfen. Geprüft wird im Kern; hier nur Texte und Formate.
 */
import type { PluginCatalogObject, PluginInfo, PluginManifest, PluginWeatherSeries, SkyHit } from "./api.ts";

const KIND_LABEL: Record<PluginManifest["kind"], string> = { catalog: "Katalog", weather: "Wetter", map: "Karte", calculator: "Rechner" };

export const kindLabel = (kind: PluginManifest["kind"]) => KIND_LABEL[kind];

/** Kurzer Satz zu den angefragten und freigegebenen Rechten eines Plugins. */
export function permissionText(info: PluginInfo): string {
  const asked = info.manifest?.permissions.network ?? [];
  if (info.manifest?.permissions.planning)
    return (
      (info.state.grantedPlanning
        ? "Darf Planungswerte lesen (Standort, Kamerahöhe, Zeit, Ziel der Planung)"
        : "Möchte Planungswerte lesen (Standort, Kamerahöhe, Zeit, Ziel der Planung); freigegeben ist nichts") +
      (asked.length > 0 ? `; ${networkText(info, asked)}` : "; kein Netz, keine Dateien, kein Zugriff auf Projekte.")
    );
  if (asked.length === 0) return "Fragt keine Rechte an: kein Netz, keine Dateien, kein Zugriff auf Projekte.";
  return networkText(info, asked);
}

function networkText(info: PluginInfo, asked: string[]): string {
  const granted = info.state.grantedNetwork.filter((h) => asked.includes(h));
  if (granted.length === 0) return `Möchte Verbindungen zu ${asked.join(", ")} aufbauen. Freigegeben ist nichts.`;
  if (granted.length === asked.length) return `Darf Verbindungen zu ${granted.join(", ")} aufbauen.`;
  return `Darf Verbindungen zu ${granted.join(", ")} aufbauen (nicht freigegeben: ${asked.filter((h) => !granted.includes(h)).join(", ")}).`;
}

/** Neue Freigabeliste, wenn `host` ein- oder ausgeschaltet wird (Reihenfolge wie angefragt, nur angefragte Hosts). */
export function toggleHost(asked: string[], granted: string[], host: string, on: boolean): string[] {
  const set = new Set(granted.filter((h) => asked.includes(h)));
  if (on && asked.includes(host)) set.add(host);
  else set.delete(host);
  return asked.filter((h) => set.has(h));
}

/** Zeit [s seit 1970] als UTC-Text `2026-12-19 14:00 UTC`. */
export function unixUtc(unix: number): string {
  const d = new Date(unix * 1000);
  if (Number.isNaN(d.getTime())) return "–";
  return `${d.toISOString().slice(0, 16).replace("T", " ")} UTC`;
}

/** Rektaszension [°] als `00 h 42 m 44 s`. */
export function raText(deg: number): string {
  const total = Math.round(((((deg % 360) + 360) % 360) / 15) * 3600);
  const h = Math.floor(total / 3600) % 24;
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return `${String(h).padStart(2, "0")} h ${String(m).padStart(2, "0")} m ${String(s).padStart(2, "0")} s`;
}

/** Deklination [°] als `+41° 16′`. */
export function decText(deg: number): string {
  const sign = deg < 0 ? "−" : "+";
  const a = Math.abs(deg);
  let d = Math.floor(a);
  let m = Math.round((a - d) * 60);
  if (m === 60) {
    d += 1;
    m = 0;
  }
  return `${sign}${d}° ${String(m).padStart(2, "0")}′`;
}

/** Wert mit Einheit; fehlende Werte als «–» (nie erfunden). */
export function valueText(v: number | null | undefined, unit: string, digits = 1): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "–";
  return `${v.toLocaleString("de-CH", { minimumFractionDigits: digits, maximumFractionDigits: digits })} ${unit}`;
}

/** Name eines Plugin-Ziels in der Kennung und Anzeige (höchstens 120 Zeichen samt Zusatz). */
const TARGET_NAME_MAX = 90;

/**
 * Kennung eines Himmelsziels aus einem Katalog-Plugin: `PLG <ra°>;<dec°>;<mag oder ->;<Name>`.
 * Ort und Name stehen in der Kennung, das Ziel bleibt also ohne das Plugin auflösbar (Projekt, Ereignisfenster).
 * `null`, wenn die Werte im Kern nicht angenommen würden (Bereiche wie dort geprüft).
 */
export function pluginTargetId(o: PluginCatalogObject, pluginName: string): string | null {
  const name = `${o.name.trim().slice(0, TARGET_NAME_MAX)} (Plugin ${pluginName.trim().slice(0, 20)})`;
  const mag = o.vmag === null || o.vmag === undefined ? "-" : String(o.vmag);
  const valid =
    Number.isFinite(o.raDeg) &&
    o.raDeg >= 0 &&
    o.raDeg < 360 &&
    Number.isFinite(o.decDeg) &&
    Math.abs(o.decDeg) <= 90 &&
    (mag === "-" || (Number(mag) >= -30 && Number(mag) <= 40)) &&
    o.name.trim().length > 0;
  return valid ? `PLG ${o.raDeg};${o.decDeg};${mag};${name}` : null;
}

/** Suchtreffer für ein Plugin-Objekt (wie die Treffer der Himmelssuche). */
export function pluginSkyHit(o: PluginCatalogObject, pluginName: string): SkyHit | null {
  const id = pluginTargetId(o, pluginName);
  if (id === null) return null;
  return {
    kind: "STAR",
    id,
    label: id.split(";").slice(3).join(";"),
    mag: o.vmag ?? null,
    constellation: null,
    inCatalog: true,
  };
}

/**
 * Wert einer Plugin-Prognose zur Zeit `utcMs`: der letzte Punkt bis dahin, ohne Zwischenrechnung. Ausserhalb von
 * Prognosebeginn und Gültigkeitsende (MET-004) oder ohne Punkt: `null`.
 */
export function pluginPointAt(series: PluginWeatherSeries, utcMs: number): PluginWeatherSeries["points"][number] | null {
  const t = utcMs / 1000;
  if (t < series.issuedUnix || t > series.validToUnix) return null;
  let found: PluginWeatherSeries["points"][number] | null = null;
  for (const p of series.points) {
    if (p.timeUnix <= t) found = p;
    else break;
  }
  return found;
}
