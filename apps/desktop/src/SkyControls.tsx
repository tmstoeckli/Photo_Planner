/**
 * Sternhimmel im Sucher (AST-005): Einstellungen (Sterne, Grenzhelligkeit, Linien, Grenzen, Namen), Suche nach
 * Sternen und Sternbildern und das gewählte Objekt mit «Sucher ausrichten».
 */
import { useEffect, useState } from "react";
import { describeError, type SkyHit, type SkyOptions, type SkyView, skySearch } from "./api.ts";
import { clampLimitingMagnitude } from "./sky.ts";

interface Props {
  options: SkyOptions;
  onOptions: (o: SkyOptions) => void;
  target: SkyHit | null;
  onTarget: (t: SkyHit | null) => void;
  /** Himmel der aktuellen Szene (null = noch keine Szene). */
  view: SkyView | null;
  /** Sucher auf Azimut/Höhe ausrichten. */
  onAim: (azimuthDeg: number, elevationDeg: number) => void;
}

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

export function SkyControls(p: Props) {
  const o = p.options;
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SkyHit[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [magText, setMagText] = useState(String(o.limitingMagnitude));
  useEffect(() => setMagText(String(o.limitingMagnitude)), [o.limitingMagnitude]);

  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) {
      setHits([]);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      skySearch(q)
        .then((h) => !cancelled && (setHits(h), setError(null)))
        .catch((e: unknown) => !cancelled && setError(describeError(e)));
    }, 200);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [query]);

  const toggle = (key: "stars" | "lines" | "borders" | "labels" | "milkyWay", label: string) => (
    <label className="check">
      <input type="checkbox" checked={o[key]} onChange={(e) => p.onOptions({ ...o, [key]: e.target.checked })} />
      {label}
    </label>
  );
  const t = p.view?.target ?? null;

  return (
    <div className="sky-controls">
      <div className="row">
        {toggle("stars", "Sterne")}
        <label>
          Grenzhelligkeit [mag]
          <input
            type="text"
            inputMode="decimal"
            value={magText}
            style={{ width: "4em" }}
            onChange={(e) => setMagText(e.target.value)}
            onBlur={() => {
              const v = clampLimitingMagnitude(Number(magText.replace(",", ".")));
              setMagText(String(v));
              if (v !== o.limitingMagnitude) p.onOptions({ ...o, limitingMagnitude: v });
            }}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          />
        </label>
        {toggle("lines", "Sternbildlinien")}
        {toggle("borders", "Grenzen")}
        {toggle("labels", "Namen")}
        {toggle("milkyWay", "Milchstrasse")}
      </div>
      {p.view && (
        <p className="muted">
          {p.view.stars.length.toLocaleString("de-CH")} Sterne im Bild bis {fmt(p.view.options.limitingMagnitude)} mag
          {p.view.catalogLoaded
            ? ` · Hipparcos (${p.view.catalogStars.toLocaleString("de-CH")} Sterne, ESA, NC)`
            : " · ohne Sternkatalog (nur IAU-Namen)"}
        </p>
      )}
      {p.view?.milkyWay && (
        <p className="muted">
          Galaktisches Zentrum: Az {fmt(p.view.milkyWay.center.azimuthDeg)}° · Höhe {fmt(p.view.milkyWay.center.elevationDeg)}°
          {p.view.milkyWay.center.elevationDeg < 0
            ? " · unter dem Horizont"
            : p.view.milkyWay.center.visible
              ? ""
              : ` · hinter dem Gelände (Kante ${fmt(p.view.milkyWay.center.terrainElevationDeg)}°)`}{" "}
          <button
            type="button"
            onClick={() => p.onAim(p.view!.milkyWay!.center.azimuthDeg, p.view!.milkyWay!.center.elevationDeg)}
          >
            Sucher ausrichten
          </button>{" "}
          <span className="badge">schematisch</span>
        </p>
      )}
      {p.view?.notes.map((n) => (
        <p key={n} className="notice">
          {n}
        </p>
      ))}
      <div className="row">
        <label>
          Himmelsobjekt suchen
          <input
            type="search"
            placeholder="Sirius, HIP 32349, α Ori, Orion"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            style={{ width: "16em" }}
          />
        </label>
      </div>
      {error && <p className="error">{error}</p>}
      {hits.length > 0 && (
        <ul className="hits">
          {hits.map((h) => (
            <li key={h.id}>
              <button
                type="button"
                onClick={() => {
                  p.onTarget(h);
                  setQuery("");
                  setHits([]);
                }}
              >
                {h.label}
                {h.mag !== null && ` · ${fmt(h.mag, 2)} mag`}
                {h.kind === "STAR" && !h.inCatalog && " · Ort aus IAU-Liste"}
              </button>
            </li>
          ))}
        </ul>
      )}
      {query.trim().length >= 2 && hits.length === 0 && !error && <p className="muted">Nichts gefunden.</p>}
      {p.target && (
        <div className="row">
          <span>
            <strong>{t?.label ?? p.target.label}</strong>
            {t && (
              <>
                {" "}
                · Az {fmt(t.azimuthDeg, 2)}° · Höhe {fmt(t.elevationDeg, 2)}° (ohne Refraktion {fmt(t.elevationAirlessDeg, 2)}°) · α{" "}
                {fmt(t.raOfDateH, 3)} h · δ {fmt(t.decOfDateDeg, 2)}° (Datum) ·{" "}
                {t.elevationDeg < 0
                  ? "unter dem Horizont"
                  : t.visible
                    ? "über der Geländekante"
                    : `hinter dem Gelände (Kante ${fmt(t.terrainElevationDeg, 1)}°)`}
                {t.image && !t.image.inFrame && " · ausserhalb des Bildes"}
              </>
            )}
          </span>
          <button type="button" disabled={!t} onClick={() => t && p.onAim(t.azimuthDeg, t.elevationDeg)}>
            Sucher ausrichten
          </button>
          <button type="button" onClick={() => p.onTarget(null)}>
            Objekt entfernen
          </button>
        </div>
      )}
    </div>
  );
}
