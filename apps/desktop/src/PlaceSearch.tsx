/**
 * Ortssuche ohne Netz (GEO-002, P2 Etappe 5): Namen aus den heruntergeladenen Grundkarten-Paketen
 * (Gipfel, Orte, Hütten …) oder eine Koordinate (WGS84 dezimal, Grad/Minuten/Sekunden, LV95, LV03).
 * Dazu gemerkte Orte mit Notiz und die zuletzt verwendeten Orte (nur lokal gespeichert).
 */
import { useCallback, useEffect, useState } from "react";
import {
  asSavedPlace,
  clearRecentPlaces,
  deletePlace,
  filterPlaces,
  listRecentPlaces,
  listSavedPlaces,
  placeSearch,
  rememberPlace,
  samePlace,
  savePlace,
  type PlaceHit,
  type PlacePoint,
  type PlaceSearchResult,
  type SavedPlace,
} from "./places.ts";
import { friendlyError } from "./api.ts";
import { useLayout } from "./layout.tsx";

interface Props {
  /** Karte auf den Ort setzen. */
  onShow: (p: { latitudeDeg: number; longitudeDeg: number }) => void;
  /** Als Standort oder Ziel übernehmen. */
  onAdd: (kind: "observer" | "target", p: { latitudeDeg: number; longitudeDeg: number }, label: string) => void;
  /** Ändert sich, wenn ausserhalb ein Ort gemerkt wurde. */
  version: number;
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

export function PlaceSearch({ onShow, onAdd, version }: Props) {
  const { confirm } = useLayout();
  const [query, setQuery] = useState("");
  const [result, setResult] = useState<PlaceSearchResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState<SavedPlace[]>([]);
  const [recent, setRecent] = useState<PlacePoint[]>([]);
  const [filter, setFilter] = useState("");
  const [editing, setEditing] = useState<SavedPlace | null>(null);

  const reload = useCallback(async () => {
    try {
      setSaved(await listSavedPlaces());
      setRecent(await listRecentPlaces());
    } catch (e) {
      setError(friendlyError(e));
    }
  }, []);
  useEffect(() => void reload(), [reload, version]);

  /** Ändern und Listen neu holen. */
  const change = async (action: () => Promise<unknown>) => {
    try {
      await action();
      setError(null);
    } catch (e) {
      setError(friendlyError(e));
    }
    await reload();
  };

  const remove = async (p: SavedPlace) => {
    const ok = await confirm({ title: "Gemerkten Ort löschen?", ok: "Löschen", danger: true, body: <p>«{p.name}» mit Notiz wird gelöscht.</p> });
    if (ok) await change(() => deletePlace(p.id));
  };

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
            !stale && setError(friendlyError(e)),
        );
    }, 200);
    return () => {
      stale = true;
      window.clearTimeout(t);
    };
  }, [query]);

  const show = (p: PlacePoint) => {
    onShow(p);
    void change(() => rememberPlace(p));
  };
  const add = (kind: "observer" | "target", p: PlacePoint) => {
    onAdd(kind, p, p.name);
    void change(() => rememberPlace(p));
  };
  const actions = (p: PlacePoint, keep = true) => (
    <span className="actions">
      <button type="button" className="link" onClick={() => show(p)}>
        Zeigen
      </button>
      <button type="button" className="link" onClick={() => add("observer", p)}>
        + Standort
      </button>
      <button type="button" className="link" onClick={() => add("target", p)}>
        + Ziel
      </button>
      {keep &&
        (saved.some((s) => samePlace(s, p)) ? (
          <span className="muted">★ gemerkt</span>
        ) : (
          <button type="button" className="link" onClick={() => void change(() => savePlace(asSavedPlace(p)))}>
            ☆ Merken
          </button>
        ))}
    </span>
  );

  const hits: PlaceHit[] = result?.places ?? [];
  const coordinate: PlacePoint | null = result?.coordinate
    ? {
        name: `Punkt ${fmt(result.coordinate.latitudeDeg)} / ${fmt(result.coordinate.longitudeDeg)}`,
        latitudeDeg: result.coordinate.latitudeDeg,
        longitudeDeg: result.coordinate.longitudeDeg,
        elevationM: null,
      }
    : null;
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
              const first = coordinate ?? hits[0];
              if (first) show(first);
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
            {coordinate && actions(coordinate)}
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
              {actions(h)}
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
      <details>
        <summary>Gemerkte Orte ({saved.length})</summary>
        {saved.length === 0 && <p className="muted">Mit «☆ Merken» bei einem Suchtreffer, Standort oder Ziel.</p>}
        {saved.length > 5 && (
          <input type="search" aria-label="Gemerkte Orte filtern" placeholder="Filtern nach Name oder Notiz" value={filter} onChange={(e) => setFilter(e.target.value)} />
        )}
        <ul className="hits">
          {filterPlaces(saved, filter).map((p) =>
            editing?.id === p.id ? (
              <li key={p.id}>
                <label>
                  Name
                  <input type="text" maxLength={120} value={editing.name} onChange={(e) => setEditing({ ...editing, name: e.target.value })} />
                </label>
                <label>
                  Notiz
                  <textarea rows={3} maxLength={2000} value={editing.note} onChange={(e) => setEditing({ ...editing, note: e.target.value })} />
                </label>
                <span className="actions">
                  <button
                    type="button"
                    className="link"
                    disabled={!editing.name.trim()}
                    onClick={() => void change(() => savePlace(editing)).then(() => setEditing(null))}
                  >
                    Speichern
                  </button>
                  <button type="button" className="link" onClick={() => setEditing(null)}>
                    Abbrechen
                  </button>
                </span>
              </li>
            ) : (
              <li key={p.id}>
                <strong>{p.name}</strong>{" "}
                <span className="muted">
                  {fmt(p.latitudeDeg)} / {fmt(p.longitudeDeg)}
                </span>
                {p.note && <div className="note">{p.note}</div>}
                <br />
                {actions(p, false)}
                <span className="actions">
                  <button type="button" className="link" onClick={() => setEditing(p)}>
                    Bearbeiten
                  </button>
                  <button type="button" className="link danger" onClick={() => void remove(p)}>
                    Löschen
                  </button>
                </span>
              </li>
            ),
          )}
        </ul>
      </details>
      <details>
        <summary>Zuletzt verwendet ({recent.length})</summary>
        <ul className="hits">
          {recent.map((p) => (
            <li key={`${p.name}-${p.latitudeDeg}-${p.longitudeDeg}`}>
              <strong>{p.name}</strong>
              <br />
              {actions(p)}
            </li>
          ))}
        </ul>
        {recent.length > 0 && (
          <button type="button" className="link danger" onClick={() => void change(clearRecentPlaces)}>
            Verlauf löschen
          </button>
        )}
      </details>
      <p className="muted">Ohne Netz: Namen aus den Kartenpaketen (© OpenStreetMap), Höhen laut OSM.</p>
    </div>
  );
}
