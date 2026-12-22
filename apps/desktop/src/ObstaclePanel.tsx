/**
 * Hindernis-Ebenen Gebäude und Bewuchs (TER-004, P3 Etappe 5): Schalter, Abdeckung und Aussage zur freien Sicht.
 * Ohne Daten wird nie eine freie Sicht behauptet; die Aussage kommt aus dem Kern.
 */
import type { Coverage, ObstacleOptions, ObstacleSceneView } from "./api.ts";
import { COVERAGE_TEXT } from "./obstacles.ts";

interface Props {
  options: ObstacleOptions;
  onOptions: (o: ObstacleOptions) => void;
  view: ObstacleSceneView | null;
}

const cls = (c: Coverage) => (c === "COMPLETE" ? "ok" : "warn");

export function ObstaclePanel({ options, onOptions, view }: Props) {
  return (
    <div className="obstacle-panel">
      <div className="obstacle-layers">
        <strong>Hindernisse</strong>
        <label>
          <input type="checkbox" checked={options.buildings} onChange={(e) => onOptions({ ...options, buildings: e.target.checked })} />{" "}
          Gebäude (OSM, 2 km)
        </label>
        <label>
          <input
            type="checkbox"
            checked={options.vegetation}
            onChange={(e) => onOptions({ ...options, vegetation: e.target.checked })}
          />{" "}
          Bewuchs (ETH 2020, 1 km)
        </label>
        <label>
          <input type="checkbox" checked={options.surface} onChange={(e) => onOptions({ ...options, surface: e.target.checked })} />{" "}
          Oberfläche (swisstopo, 1,5 km)
        </label>
        {view && (
          <span>
            Gebäude: <span className={cls(view.buildingsCoverage)}>{COVERAGE_TEXT[view.buildingsCoverage]}</span> · Bewuchs:{" "}
            <span className={cls(view.vegetationCoverage)}>{COVERAGE_TEXT[view.vegetationCoverage]}</span>
            {options.surface && (
              <>
                {" "}
                · Oberfläche:{" "}
                <span className={cls(view.surfaceCoverage ?? "NONE")}>{COVERAGE_TEXT[view.surfaceCoverage ?? "NONE"]}</span>
              </>
            )}
          </span>
        )}
      </div>
      {view && (
        <>
          <p className={view.buildingsCoverage === "COMPLETE" && view.vegetationCoverage === "COMPLETE" ? "muted" : "notice"}>
            {view.statement}
          </p>
          <p className="muted">
            {options.buildings && view.buildingsNote}
            {options.buildings && view.buildingsCoverage === "NONE" && " Gebäude stammen aus der Grundkarte (Offline-Pakete, bis Zoom 14)."}
            {options.vegetation && ` ${view.vegetationNote}`}
            {options.vegetation &&
              view.vegetationCoverage === "NONE" &&
              " Vegetationshöhe unter «Offline-Pakete» für ein Gebiet bis 0,5° × 0,5° laden."}
            {options.surface && view.surfaceNote && ` ${view.surfaceNote}`}
            {options.surface &&
              (view.surfaceCoverage ?? "NONE") === "NONE" &&
              " Oberfläche swissSURFACE3D unter «Offline-Pakete» laden (nur Schweiz, braucht swissALTI3D)."}
          </p>
        </>
      )}
    </div>
  );
}
