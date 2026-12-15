/**
 * Ortssuche ohne Netz (GEO-002, P2 Etappe 5): Namen aus den heruntergeladenen Grundkarten-Paketen
 * (Gipfel, Orte, Hütten …) oder eine Koordinate (WGS84 dezimal, Grad/Minuten/Sekunden, LV95, LV03).
 */
import { useEffect, useState } from "react";
import { placeSearch, type PlaceHit, type PlaceSearchResult } from "./places.ts";

interface Props {
  /** Karte auf den Ort setzen. */
  onShow: (p: { latitudeDeg: number; longitudeDeg: number }) => void;
  /** Als Standort oder Ziel übernehmen. */
  onAdd: (kind: "observer" | "target", p: { latitudeDeg: number; longitudeDeg: number }, label: string) => void;
}

const FORMAT_TEXT = {
  WGS84_DECIMAL: "WGS84 dezimal",
  WGS84_DMS: "WGS84 Grad/Min/Sek",
  LV95: "LV95",
  LV03: "LV03",
} as const;

const fmt = (v: number) =>
  v.toLocaleString("de-CH", {
    minimumFractionDigits: 5,
    maximumFractionDigits: 5,
  });

export function PlaceSearch({ onShow, onAdd }: Props) {
  const [query, setQuery] = useState("");
  const [result, setResult] = useState<PlaceSearchResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) {
      setResult(null);
      return;
    }
    let stale = false;
    const t = window.setTimeout(() => {
      placeSearch(q)
        .then((r) => {
          if (!stale) {
            setResult(r);
            setError(null);
          }
        })
        .catch(
          (e: unknown) =>
            !stale && setError(typeof e === "object" && e && "message" in e ? String((e as { message: unknown }).message) : String(e)),
        );
    }, 200);
    return () => {
      stale = true;
      window.clearTimeout(t);
    };
  }, [query]);

  const actions = (p: { latitudeDeg: number; longitudeDeg: number }, label: string) => (
    <span className="actions">
      <button type="button" className="link" onClick={() => onShow(p)}>
        Zeigen
      </button>
      <button type="button" className="link" onClick={() => onAdd("observer", p, label)}>
        + Standort
      </button>
      <button type="button" className="link" onClick={() => onAdd("target", p, label)}>
        + Ziel
      </button>
    </span>
  );

  const hits: PlaceHit[] = result?.places ?? [];
  return (
    <div className="place-search">
      <label>
        Ort, Gipfel oder Koordinate
        <input
          type="search"
          value={query}
          placeholder="z. B. Eiger · 46.5776, 8.0053 · 2'641'480 / 1'158'580"
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              const c = result?.coordinate;
              const first = hits[0];
              if (c) onShow(c);
              else if (first) onShow(first);
            }
          }}
        />
      </label>
      {result?.coordinate && (
        <ul className="hits">
          <li>
            <strong>Koordinate</strong> ({FORMAT_TEXT[result.coordinate.format]}
            ): {fmt(result.coordinate.latitudeDeg)} / {fmt(result.coordinate.longitudeDeg)}
            {result.coordinate.note && <span className="muted"> · {result.coordinate.note}</span>}
            <br />
            {actions(result.coordinate, `Punkt ${fmt(result.coordinate.latitudeDeg)} / ${fmt(result.coordinate.longitudeDeg)}`)}
          </li>
        </ul>
      )}
      {result && !result.coordinate && hits.length > 0 && (
        <ul className="hits">
          {hits.map((h) => (
            <li key={`${h.name}-${h.latitudeDeg}-${h.longitudeDeg}`}>
              <strong>{h.name}</strong>{" "}
              <span className="muted">
                {h.kindLabel}
                {h.elevationM !== null ? ` · ${Math.round(h.elevationM)} m` : ""}
              </span>
              <br />
              {actions(h, h.name)}
            </li>
          ))}
        </ul>
      )}
      {result && !result.coordinate && hits.length === 0 && (
        <p className="muted">
          {result.indexed === 0
            ? "Keine Grundkarte geladen. Ortsnamen findet die Suche nur in heruntergeladenen Gebieten (Panel «Offline-Pakete»); Koordinaten gehen immer."
            : `Nichts gefunden (${result.indexed.toLocaleString("de-CH")} Namen in den geladenen Gebieten).`}
        </p>
      )}
      {error && <p className="warn">{error}</p>}
      <p className="muted">Ohne Netz: Namen aus den Kartenpaketen (© OpenStreetMap), Höhen laut OSM.</p>
    </div>
  );
}
