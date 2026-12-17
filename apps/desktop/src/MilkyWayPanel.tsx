/**
 * Milchstrassenbogen (UC-02, P3 Etappe 10) neben dem 360°-Horizont: Bogenlage zum gewählten Zeitpunkt
 * (Scheitel, Neigung, Fusspunkte, Zentrum), Ausschnitt des Panorama-Rasters (Vorschlag aus dem Bogen, von Hand
 * änderbar) mit Zeilen und Aufnahmedauer, Dunkelheitsfenster der Nacht, Verlauf des Bogens und
 * Kameraeinstellungen. Ein Klick auf eine Zeit stellt alle Ansichten auf diesen Zeitpunkt.
 */
import { useEffect, useState } from "react";
import type { ArchExtent, MilkyWayReport, SkyGridReport, SkyQualityReport } from "./api.ts";
import { compass, extentSpanDeg, nightSteps, roundExtent, tiltText } from "./milkyWay.ts";
import { fmtShutter } from "./photoCalc.ts";
import { localTime } from "./SkyEvents.tsx";
import { Windows } from "./SkyQualityPanel.tsx";

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const hm = (utc: string) => localTime(utc).slice(0, 5);

/** Kameraeinstellungen der aktiven Kombination für das Raster. */
export interface MilkyWayCamera {
  label: string;
  focalMm: number;
  apertureF: number;
  iso: number;
  shutterS: number;
  gapS: number;
  /** NPF bei δ = 0° (strengste Stelle), `null` ohne Pixelabstand. */
  npfS: number | null;
  rule500S: number;
  exceedsNpf: boolean | null;
}

interface Props {
  report: MilkyWayReport | null;
  quality: SkyQualityReport | null;
  showBand: boolean;
  showGrid: boolean;
  onShow: (band: boolean, grid: boolean) => void;
  /** Ausschnitt in Gebrauch und ob es der Vorschlag ist. */
  extent: ArchExtent | null;
  isProposal: boolean;
  onExtent: (e: ArchExtent | null) => void;
  overlap: number;
  onOverlap: (v: number) => void;
  grid: SkyGridReport | null;
  gridError: string | null;
  camera: MilkyWayCamera | null;
  onPick: (utc: string) => void;
}

function ExtentEditor({ extent, isProposal, onExtent }: { extent: ArchExtent; isProposal: boolean; onExtent: (e: ArchExtent | null) => void }) {
  const [draft, setDraft] = useState(roundExtent(extent));
  useEffect(() => setDraft(roundExtent(extent)), [extent]);
  const field = (key: keyof ArchExtent, label: string, min: number, max: number) => (
    <>
      <label htmlFor={`mw-${key}`}>{label}</label>
      <input
        id={`mw-${key}`}
        type="number"
        step={1}
        min={min}
        max={max}
        value={draft[key]}
        onChange={(e) => setDraft({ ...draft, [key]: Number(e.target.value) })}
        onBlur={() => {
          const v = draft[key];
          if (Number.isFinite(v) && v >= min && v <= max && draft.elevationToDeg > draft.elevationFromDeg) onExtent(draft);
          else setDraft(roundExtent(extent));
        }}
      />
    </>
  );
  return (
    <>
      <div className="mw-extent">
        {field("azimuthFromDeg", "Azimut von [°]", 0, 360)}
        {field("azimuthToDeg", "bis [°]", 0, 360)}
        {field("elevationFromDeg", "Höhe von [°]", -30, 90)}
        {field("elevationToDeg", "bis [°]", -30, 90)}
      </div>
      <p className="muted">
        {isProposal ? "Vorschlag aus dem Bogen (folgt der Zeit)." : "Eigener Ausschnitt."} Breite {fmt(extentSpanDeg(extent), 1)}° im Uhrzeigersinn.{" "}
        {!isProposal && (
          <button type="button" className="link" onClick={() => onExtent(null)}>
            Vorschlag übernehmen
          </button>
        )}
      </p>
    </>
  );
}

export function MilkyWayPanel(p: Props) {
  const a = p.report?.arch;
  const g = a?.geometry;
  const dark = p.quality?.night.dark ?? [];
  const steps = p.report ? nightSteps(p.report.timeline, dark, 30) : [];
  const grid = p.grid?.grid;
  return (
    <div className="mw-panel">
      <div>
        <h3>Ebenen</h3>
        <label className="check">
          <input type="checkbox" checked={p.showBand} onChange={(e) => p.onShow(e.target.checked, p.showGrid)} /> Milchstrasse (Band, Zentrum, Bogen)
        </label>
        <label className="check">
          <input type="checkbox" checked={p.showGrid} onChange={(e) => p.onShow(p.showBand, e.target.checked)} /> Panorama-Raster
        </label>
        {a && g ? (
          <>
            <h3>Bogen um {hm(a.utc)}</h3>
            <ul className="windows">
              <li>
                Scheitel Az {fmt(g.apexAzimuthDeg)}° ({compass(g.apexAzimuthDeg)}), Höhe {fmt(g.apexElevationObservedDeg)}°
              </li>
              <li>
                Neigung {fmt(g.tiltDeg)}° gegen den Horizont ({tiltText(g.tiltDeg)})
              </li>
              <li>
                Fusspunkte am Horizont: Az {fmt(g.feetHorizon[0].azimuthDeg)}° (Seite Zentrum) und {fmt(g.feetHorizon[1].azimuthDeg)}°
              </li>
              <li>
                am Gelände:{" "}
                {g.feetTerrain.some((f) => f)
                  ? g.feetTerrain.map((f, i) => (f ? `${i > 0 ? " und " : ""}Az ${fmt(f.azimuthDeg)}° / ${fmt(f.elevationDeg)}°` : `${i > 0 ? " und " : ""}–`)).join("")
                  : "keine Angabe (keine Geländekante oder Bogen hinter dem Gelände)"}
              </li>
              <li className={a.center.visible ? "" : "error"}>
                Zentrum Az {fmt(a.center.azimuthDeg)}° ({compass(a.center.azimuthDeg)}), Höhe {fmt(a.center.elevationDeg)}°
                {a.center.terrainDeg !== null && ` · Gelände ${fmt(a.center.terrainDeg)}°`} ·{" "}
                {a.center.visible ? "sichtbar" : a.center.elevationDeg < 0 ? "unter dem Horizont" : "hinter dem Gelände"}
              </li>
            </ul>
          </>
        ) : (
          <p className="muted">Bogen wird gerechnet …</p>
        )}
      </div>

      <div>
        <h3>Panorama-Raster</h3>
        {p.extent && <ExtentEditor extent={p.extent} isProposal={p.isProposal} onExtent={p.onExtent} />}
        <label>
          Überlappung [%]{" "}
          <input
            type="number"
            min={5}
            max={80}
            step={5}
            value={Math.round(p.overlap * 100)}
            onChange={(e) => {
              const v = Number(e.target.value) / 100;
              if (Number.isFinite(v) && v >= 0.05 && v <= 0.8) p.onOverlap(v);
            }}
          />
        </label>
        {p.gridError && <p className="error">{p.gridError}</p>}
        {grid && (
          <>
            <p>
              <strong>{grid.tiles.length} Aufnahmen</strong> in {grid.rows.length} {grid.rows.length === 1 ? "Zeile" : "Zeilen"} · Bild{" "}
              {fmt(grid.frameDeg[0])}° × {fmt(grid.frameDeg[1])}° · Zeilenschritt {fmt(grid.verticalStepDeg)}° ({fmt(grid.verticalOverlap * 100, 0)} %
              Überlappung)
              {p.grid && ` · Aufnahmedauer ${fmtShutter(p.grid.shootingS)} ohne Schwenken`}
            </p>
            <table>
              <thead>
                <tr>
                  <th>Zeile</th>
                  <th>Höhe</th>
                  <th>Spalten</th>
                  <th>Schritt</th>
                  <th>Überlappung</th>
                </tr>
              </thead>
              <tbody>
                {[...grid.rows].reverse().map((r) => (
                  <tr key={r.row}>
                    <td>{r.row}</td>
                    <td>{fmt(r.elevationDeg)}°</td>
                    <td>{r.columns}</td>
                    <td>{r.columns > 1 ? `${fmt(r.stepDeg)}°` : "–"}</td>
                    <td>{r.columns > 1 ? `${fmt(r.overlap * 100, 0)} %` : "–"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="muted">
              Reihenfolge: Zeile für Zeile von unten nach oben, in jeder Zeile im Uhrzeigersinn. Überlappung an der schmalsten Stelle des Bildes
              (geneigte Bilder sind unten schmaler).
            </p>
            {grid.notes.map((n) => (
              <p key={n} className="notice">
                {n}
              </p>
            ))}
          </>
        )}
      </div>

      <div>
        <h3>Dunkelheit und Kamera</h3>
        {p.quality ? (
          <ul className="windows">
            <li>
              Astronomische Nacht: <Windows list={p.quality.night.dark} onPick={p.onPick} empty="wird nicht dunkel" />
            </li>
            <li>
              Zentrum über {fmt(p.quality.night.gcMinElevationDeg, 0)}°, ohne Mond:{" "}
              <Windows list={p.quality.night.galacticCenterMoonless} onPick={p.onPick} empty="keines" />
            </li>
            <li>Mond {fmt(p.quality.moonIlluminatedFraction * 100, 0)} % beleuchtet</li>
          </ul>
        ) : (
          <p className="muted">Himmelsqualität wird gerechnet …</p>
        )}
        {p.camera && (
          <ul className="windows">
            <li>
              {p.camera.label}: {fmt(p.camera.focalMm, 0)} mm · f/{fmt(p.camera.apertureF, 1)} · ISO {p.camera.iso} · {fmtShutter(p.camera.shutterS)}
            </li>
            <li className={p.camera.exceedsNpf ? "error" : ""}>
              Längste Zeit für punktförmige Sterne: NPF {p.camera.npfS !== null ? fmtShutter(p.camera.npfS) : "– (Pixelabstand fehlt)"} · 500er-Regel{" "}
              {fmtShutter(p.camera.rule500S)} (Himmelsäquator, strengste Stelle)
              {p.camera.exceedsNpf && " – eingestellte Zeit ist länger"}
            </li>
            <li className="muted">Werte aus dem Fotorechner (Einstellungen dort ändern).</li>
          </ul>
        )}
        {steps.length > 0 && (
          <>
            <h3>Verlauf in der Nacht</h3>
            <table>
              <thead>
                <tr>
                  <th>Zeit</th>
                  <th>Scheitel</th>
                  <th>Neigung</th>
                  <th>Zentrum</th>
                </tr>
              </thead>
              <tbody>
                {steps.map((st) => (
                  <tr key={st.utc}>
                    <td>
                      <button type="button" className="link" onClick={() => p.onPick(st.utc)}>
                        {hm(st.utc)}
                      </button>
                    </td>
                    <td>
                      {fmt(st.apexAzimuthDeg, 0)}° / {fmt(st.apexElevationDeg, 0)}°
                    </td>
                    <td>{fmt(st.tiltDeg, 0)}°</td>
                    <td className={st.centerVisible ? "" : "muted"}>
                      {fmt(st.centerAzimuthDeg, 0)}° / {fmt(st.centerElevationDeg, 0)}°{st.centerVisible ? "" : " (verdeckt)"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </>
        )}
      </div>
    </div>
  );
}
