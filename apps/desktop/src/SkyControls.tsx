/**
 * Sternhimmel im Sucher (AST-005): Einstellungen (Sterne, Grenzhelligkeit, Linien, Grenzen, Namen), Suche nach
 * Sternen und Sternbildern und das gewählte Objekt mit «Sucher ausrichten».
 * Seit P3 Etappe 4 Deep-Sky (AST-006, UC-03): Ebene mit eigener Grenzhelligkeit, Suche nach M/NGC/IC und Namen,
 * Typ, Grösse, Bildausschnitt aus dem Kameraprofil und Sichtbarkeitsfenster des gewählten Objekts.
 */
import { useEffect, useState } from "react";
import { describeError, type ObjectWindow, type SkyHit, type SkyOptions, type SkyView, skySearch } from "./api.ts";
import { ObjectWindowPanel } from "./ObjectWindowPanel.tsx";
import { PluginSearch } from "./PluginSearch.tsx";
import { clampDeepSkyMagnitude, clampLimitingMagnitude, clampTrailMinutes, formatSize, framingText } from "./sky.ts";

interface Props {
  options: SkyOptions;
  onOptions: (o: SkyOptions) => void;
  target: SkyHit | null;
  onTarget: (t: SkyHit | null) => void;
  /** Himmel der aktuellen Szene (null = noch keine Szene). */
  view: SkyView | null;
  /** Sucher auf Azimut/Höhe ausrichten. */
  onAim: (azimuthDeg: number, elevationDeg: number) => void;
  /** Sichtbarkeitsfenster des gewählten Objekts (null = noch nicht gerechnet). */
  objectWindow: ObjectWindow | null;
  windowBusy: boolean;
  minElevationDeg: number;
  onMinElevation: (deg: number) => void;
  /** Zeit auf einen Zeitpunkt stellen. */
  onPick: (utc: string) => void;
  /** Bezeichnung des Kameraprofils (für den Bildausschnitt). */
  rigLabel: string;
  /** Sternspuren aus dem Astro-Rechner (null = kein Ergebnis). */
  astroTrail: { minutes: number; text: string } | null;
}

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

export function SkyControls(p: Props) {
  const o = p.options;
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SkyHit[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [magText, setMagText] = useState(String(o.limitingMagnitude));
  useEffect(() => setMagText(String(o.limitingMagnitude)), [o.limitingMagnitude]);
  const [dsoText, setDsoText] = useState(String(o.deepSkyMagnitude));
  useEffect(() => setDsoText(String(o.deepSkyMagnitude)), [o.deepSkyMagnitude]);
  const [trailText, setTrailText] = useState(String(o.trailMinutes ?? 0));
  useEffect(() => setTrailText(String(o.trailMinutes ?? 0)), [o.trailMinutes]);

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

  const toggle = (key: "stars" | "lines" | "borders" | "labels" | "milkyWay" | "deepSky", label: string) => (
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
        {toggle("deepSky", "Deep-Sky")}
        <label>
          bis [mag]
          <input
            type="text"
            inputMode="decimal"
            value={dsoText}
            style={{ width: "4em" }}
            disabled={!o.deepSky}
            onChange={(e) => setDsoText(e.target.value)}
            onBlur={() => {
              const v = clampDeepSkyMagnitude(Number(dsoText.replace(",", ".")));
              setDsoText(String(v));
              if (v !== o.deepSkyMagnitude) p.onOptions({ ...o, deepSkyMagnitude: v });
            }}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          />
        </label>
        <label title="Sternspuren für eine Belichtung ab der eingestellten Zeit; 0 = aus. Mit Startracker gibt es keine Spuren.">
          Sternspuren [min]
          <input
            type="text"
            inputMode="numeric"
            value={trailText}
            style={{ width: "4em" }}
            disabled={!o.stars}
            onChange={(e) => setTrailText(e.target.value)}
            onBlur={() => {
              const v = clampTrailMinutes(Number(trailText.replace(",", ".")));
              setTrailText(String(v));
              if (v !== (o.trailMinutes ?? 0)) p.onOptions({ ...o, trailMinutes: v });
            }}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          />
        </label>
        {p.astroTrail && (
          <button
            type="button"
            disabled={!o.stars || p.astroTrail.minutes === (o.trailMinutes ?? 0)}
            title={p.astroTrail.text}
            onClick={() => p.onOptions({ ...o, trailMinutes: p.astroTrail!.minutes })}
          >
            aus Astro-Rechner ({p.astroTrail.minutes} min)
          </button>
        )}
      </div>
      {p.view && (o.trailMinutes ?? 0) > 0 && (
        <p className="muted">
          Sternspuren für {o.trailMinutes} min ab der eingestellten Zeit (Drehung um den Himmelspol, Refraktion je Punkt),
          für die bis zu {(1500).toLocaleString("de-CH")} hellsten Sterne im Bild.
        </p>
      )}
      {p.view && (
        <p className="muted">
          {p.view.stars.length.toLocaleString("de-CH")} Sterne im Bild bis {fmt(p.view.options.limitingMagnitude)} mag
          {p.view.catalogLoaded
            ? ` · Hipparcos (${p.view.catalogStars.toLocaleString("de-CH")} Sterne, ESA, NC)`
            : " · ohne Sternkatalog (nur IAU-Namen)"}
          {p.view.options.deepSky &&
            ` · ${(p.view.deepSky ?? []).length.toLocaleString("de-CH")} Deep-Sky-Objekte bis ${fmt(p.view.options.deepSkyMagnitude)} mag (OpenNGC, CC BY-SA)`}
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
            placeholder="M 31, NGC 7000, Orionnebel, Sirius, α Ori"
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
                {h.kind === "DEEP_SKY" && ` · ${h.objectType ?? ""} · ${formatSize(h.majorArcmin, h.minorArcmin)}`}
              </button>
            </li>
          ))}
        </ul>
      )}
      {query.trim().length >= 2 && hits.length === 0 && !error && <p className="muted">Nichts gefunden.</p>}
      <PluginSearch
        query={query}
        onPick={(h) => {
          p.onTarget(h);
          setQuery("");
          setHits([]);
        }}
      />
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
      {t?.deepSky && (
        <p>
          {t.deepSky.kindDe} im Sternbild {t.deepSky.object.constellation} ·{" "}
          {formatSize(t.deepSky.object.majorArcmin, t.deepSky.object.minorArcmin)}
          {t.deepSky.object.positionAngleDeg !== null && ` · Positionswinkel ${fmt(t.deepSky.object.positionAngleDeg, 0)}°`}
          {t.deepSky.object.vmag !== null
            ? ` · V ${fmt(t.deepSky.object.vmag, 1)} mag`
            : t.deepSky.object.bmag !== null && ` · B ${fmt(t.deepSky.object.bmag, 1)} mag`}
          {t.deepSky.object.surfaceBrightness !== null && ` · Flächenhelligkeit ${fmt(t.deepSky.object.surfaceBrightness, 1)} mag/″²`}
          {t.deepSky.object.aliases.length > 0 && ` · auch ${t.deepSky.object.aliases.join(", ")}`}
          {t.deepSky.object.commonNames.length > 0 && ` · ${t.deepSky.object.commonNames.join(", ")}`}
          <br />
          <strong>Bildausschnitt</strong> ({p.rigLabel}, Bildfeld{" "}
          {t.deepSky.framing
            ? `${fmt(t.deepSky.framing.frameWidthDeg, 2)}° × ${fmt(t.deepSky.framing.frameHeightDeg, 2)}°): ${framingText(t.deepSky.framing)}; grosse Achse ${fmt(t.deepSky.framing.orientationDeg, 0)}° gegen die Bildwaagrechte`
            : "): ohne Grössenangabe kein Umriss"}
        </p>
      )}
      {p.target && (
        <ObjectWindowPanel
          window={p.objectWindow}
          busy={p.windowBusy}
          minElevationDeg={p.minElevationDeg}
          onMinElevation={p.onMinElevation}
          onPick={p.onPick}
        />
      )}
    </div>
  );
}
