/**
 * Planeten (AST-003, P4 Etappe 1): reine Hilfsfunktionen für Tabelle, Ereignisliste und Sucher. Gerechnet wird im
 * Kern; hier nur Beschriftung, Auswahl und Darstellungsgrössen.
 */
import { BODY_NAMES, PLANETS, type AnyBody, type PlanetBody, type PlanetEvent, type PlanetEventKind } from "./api.ts";

const KIND_TEXT: Record<PlanetEventKind, string> = {
  OPPOSITION: "Opposition",
  SOLAR_CONJUNCTION: "Konjunktion mit der Sonne",
  INFERIOR_CONJUNCTION: "untere Konjunktion",
  SUPERIOR_CONJUNCTION: "obere Konjunktion",
  GREATEST_ELONGATION_EAST: "grösste östliche Elongation (Abend)",
  GREATEST_ELONGATION_WEST: "grösste westliche Elongation (Morgen)",
  PLANET_CONJUNCTION: "Konjunktion",
  MOON_CONJUNCTION: "Konjunktion mit dem Mond",
  OCCULTATION: "Bedeckung durch den Mond",
  TRANSIT: "Durchgang vor der Sonne",
  SEPARATION: "Winkelabstand",
};

export const bodyName = (b: AnyBody) => BODY_NAMES[b];

/**
 * Kurztext eines Ereignisses, z. B. «Mars: Opposition» oder «Venus – Jupiter: Konjunktion». `thresholdDeg` ist die
 * Schwelle eines frei definierten Winkelabstands (das Ereignis selbst trägt nur den engsten Abstand).
 */
export function eventLabel(e: PlanetEvent, thresholdDeg: number | null = null): string {
  const planets = e.bodies.filter((b) => b !== "sun" && b !== "moon");
  switch (e.kind) {
    case "PLANET_CONJUNCTION":
      return `${e.bodies.map(bodyName).join(" – ")}: Konjunktion`;
    case "SEPARATION":
      return `${e.bodies.map(bodyName).join(" – ")}: Abstand unter ${thresholdDeg === null ? "der Schwelle" : fmtAngle(thresholdDeg)}`;
    default:
      return `${(planets.length ? planets : e.bodies).map(bodyName).join(" – ")}: ${KIND_TEXT[e.kind]}`;
  }
}

/**
 * Kennwert für die Liste: engster Abstand am Standort, wo es ihn gibt; sonst der Kennwert des Ereignisses
 * (Elongation, Abstand zur Sonne bzw. zur Gegenrichtung der Sonne).
 */
export function eventValueDeg(e: PlanetEvent): number {
  return e.closest ? e.closest.separationDeg : Math.abs(e.valueDeg);
}

/** Gruppe für die Filter der Ereignisliste. */
export type EventGroup = "sun" | "planets" | "moon" | "transits" | "separation";

export function eventGroup(e: PlanetEvent): EventGroup {
  switch (e.kind) {
    case "PLANET_CONJUNCTION":
      return "planets";
    case "MOON_CONJUNCTION":
    case "OCCULTATION":
      return "moon";
    case "TRANSIT":
      return "transits";
    case "SEPARATION":
      return "separation";
    default:
      return "sun";
  }
}

/** Winkel lesbar: unter 1° in Bogenminuten, unter 1′ in Bogensekunden. */
export function fmtAngle(deg: number): string {
  const a = Math.abs(deg);
  if (a >= 1) return `${a.toLocaleString("de-CH", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}°`;
  if (a * 60 >= 1) return `${(a * 60).toLocaleString("de-CH", { minimumFractionDigits: 1, maximumFractionDigits: 1 })}′`;
  return `${Math.round(a * 3600)}″`;
}

/** Zeitunsicherheit lesbar: «± 12 s», «± 4 min», «± 1,2 h». */
export function fmtUncertainty(seconds: number | undefined | null): string {
  if (seconds === undefined || seconds === null || !Number.isFinite(seconds)) return "";
  if (seconds < 90) return `± ${Math.max(1, Math.round(seconds))} s`;
  if (seconds < 5400) return `± ${Math.round(seconds / 60)} min`;
  return `± ${(seconds / 3600).toLocaleString("de-CH", { maximumFractionDigits: 1 })} h`;
}

/** Steht beim Ereignis mindestens ein Kontakt bzw. der Zeitpunkt über dem Horizont (alle beteiligten Körper ausser der Sonne)? */
export function eventAboveHorizon(e: PlanetEvent): boolean {
  if (e.contacts && e.contacts.length > 0) return e.contacts.some((c) => c.elevationDeg > 0);
  const sights = e.sights.filter((s) => s.body !== "sun");
  return sights.length > 0 && sights.every((s) => s.elevationDeg > 0);
}

/** Radius eines Planetenpunkts im Sucher [px] nach der Helligkeit (wie die Sterne, aber etwas grösser). */
export function planetDotRadius(mag: number | null): number {
  if (mag === null || !Number.isFinite(mag)) return 2;
  return Math.min(6, Math.max(1.5, 4.2 - 0.45 * mag));
}

/** Rektaszension in Stunden und Minuten. */
export function fmtRa(deg: number): string {
  const h = (((deg / 15) % 24) + 24) % 24;
  let hh = Math.floor(h);
  let mm = Math.round((h - hh) * 600) / 10;
  if (mm >= 60) {
    mm = 0;
    hh = (hh + 1) % 24;
  }
  return `${hh} h ${mm.toLocaleString("de-CH", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} min`;
}

/** Planeten im Sucher und im Horizont (lokal gespeichert). */
export interface PlanetOptions {
  show: boolean;
  /** Planet, dessen Bahn ± 3 h im Sucher gezeigt wird. */
  track: PlanetBody | null;
}

export const DEFAULT_PLANET_OPTIONS: PlanetOptions = { show: true, track: null };

/** Gespeicherte Einstellungen lesen; Unbekanntes fällt auf die Vorgabe zurück. */
export function parsePlanetOptions(text: string | null): PlanetOptions {
  try {
    const o = JSON.parse(text ?? "{}") as Partial<PlanetOptions>;
    return {
      show: typeof o.show === "boolean" ? o.show : DEFAULT_PLANET_OPTIONS.show,
      track: typeof o.track === "string" && (PLANETS as string[]).includes(o.track) ? o.track : null,
    };
  } catch {
    return DEFAULT_PLANET_OPTIONS;
  }
}
