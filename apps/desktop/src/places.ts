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
