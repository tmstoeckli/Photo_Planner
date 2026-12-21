/** Ortssuche ohne Netz (GEO-002): Aufruf und Typen. */
import { invoke } from "@tauri-apps/api/core";

export type PlaceKind = "PEAK" | "LOCALITY" | "HUT" | "PASS" | "VIEWPOINT" | "GLACIER" | "WATER" | "STATION" | "ATTRACTION";

export interface PlaceHit {
  name: string;
  kind: PlaceKind;
  kindLabel: string;
  latitudeDeg: number;
  longitudeDeg: number;
  elevationM: number | null;
  packageId: string;
}

export interface ParsedCoordinate {
  latitudeDeg: number;
  longitudeDeg: number;
  format: "WGS84_DECIMAL" | "WGS84_DMS" | "LV95" | "LV03";
  note: string | null;
}

export interface PlaceSearchResult {
  coordinate: ParsedCoordinate | null;
  places: PlaceHit[];
  indexed: number;
  problems: string[];
}

export const placeSearch = (query: string) => invoke<PlaceSearchResult>("place_search", { query });

/** Ort mit Lage (GEO-002). */
export interface PlacePoint {
  name: string;
  latitudeDeg: number;
  longitudeDeg: number;
  elevationM: number | null;
}

/** Gemerkter Ort mit Notiz. */
export interface SavedPlace extends PlacePoint {
  id: string;
  note: string;
}

export const listSavedPlaces = () => invoke<SavedPlace[]>("list_saved_places");
export const savePlace = (place: SavedPlace) => invoke<SavedPlace>("save_place", { place });
export const deletePlace = (id: string) => invoke<void>("delete_place", { id });
export const listRecentPlaces = () => invoke<PlacePoint[]>("list_recent_places");
export const rememberPlace = (place: PlacePoint) => invoke<void>("remember_place", { place });
export const clearRecentPlaces = () => invoke<void>("clear_recent_places");

/** Neuer gemerkter Ort aus einem Punkt; der Name wird auf die erlaubte Länge gekürzt. */
export const asSavedPlace = (p: PlacePoint): SavedPlace => ({
  id: crypto.randomUUID(),
  name: p.name.trim().slice(0, 120) || "Ort ohne Namen",
  latitudeDeg: p.latitudeDeg,
  longitudeDeg: p.longitudeDeg,
  elevationM: p.elevationM,
  note: "",
});

/** Derselbe Ort (Lage auf etwa einen Meter gleich)? */
export const samePlace = (a: PlacePoint, b: PlacePoint) =>
  Math.abs(a.latitudeDeg - b.latitudeDeg) < 1e-5 && Math.abs(a.longitudeDeg - b.longitudeDeg) < 1e-5;

/** Filter der gemerkten Orte nach Name und Notiz. */
export const filterPlaces = (places: SavedPlace[], query: string) => {
  const q = query.trim().toLocaleLowerCase("de-CH");
  return q ? places.filter((p) => `${p.name} ${p.note}`.toLocaleLowerCase("de-CH").includes(q)) : places;
};
