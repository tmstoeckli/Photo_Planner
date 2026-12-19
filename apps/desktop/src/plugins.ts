/**
 * Plugins (SEC-002, ADR-0039): Anzeigehilfen. Geprüft wird im Kern; hier nur Texte und Formate.
 */
import type { PluginInfo, PluginManifest } from "./api.ts";

export const kindLabel = (kind: PluginManifest["kind"]) => (kind === "catalog" ? "Katalog" : "Wetter");

/** Kurzer Satz zu den angefragten und freigegebenen Rechten eines Plugins. */
export function permissionText(info: PluginInfo): string {
  const asked = info.manifest?.permissions.network ?? [];
  if (asked.length === 0) return "Fragt keine Rechte an: kein Netz, keine Dateien, kein Zugriff auf Projekte.";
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
