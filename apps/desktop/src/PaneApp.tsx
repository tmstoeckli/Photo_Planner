/**
 * Gelöstes Fenster (G3): zeigt eine Ansicht mit den Daten aus dem Hauptfenster und meldet Bedienungen zurück.
 * Rechnet nichts selbst.
 */
import type { PhotoOverlay } from "@photoplanner/contracts";
import type { OnlineLayerId } from "./onlineLayers.ts";
import { useEffect, useState } from "react";
import { HorizonPanorama } from "./HorizonPanorama.tsx";
import { listenHere, sendAction, sendReady, trackGeometry } from "./paneHost.ts";
import { PANE_TITLE, type PaneKind } from "./paneWindows.ts";
import { MapArea, type MapAreaState } from "./MapArea.tsx";
import type { MapPoint } from "./MapView.tsx";
import type { BBox } from "./offline.ts";
import type { LayerId, MapViewState } from "./project.ts";
import type { Alignment } from "./photoCalibration.ts";
import { PhotoCalibrationPanel } from "./PhotoCalibrationPanel.tsx";
import { Profile } from "./Profile.tsx";
import type { Shape } from "./shapes.ts";
import { Terrain3DPanel, type Scene3DInput } from "./Terrain3DPanel.tsx";
import { Timeline } from "./Timeline.tsx";
import { WeatherPanel } from "./WeatherPanel.tsx";
import type { Step } from "./timeline.ts";
import { ViewfinderPane, type ViewfinderState } from "./ViewfinderPane.tsx";
import type { Crop } from "./crop.ts";
import type { GroundPoint, ObstacleOptions, LineOfSight, RefractionModel } from "./api.ts";

type HorizonProps = React.ComponentProps<typeof HorizonPanorama>;
type TimelineProps = React.ComponentProps<typeof Timeline>;
type PhotoProps = React.ComponentProps<typeof PhotoCalibrationPanel>;
type WeatherProps = React.ComponentProps<typeof WeatherPanel>;

/** Daten je Ansicht (Hauptfenster → Fenster); `null` = noch nichts zu zeigen. */
export interface PaneStates {
  viewfinder: ViewfinderState;
  los: { title: string; summary: string | null; visible: boolean; los: LineOfSight | null };
  horizon: Omit<HorizonProps, "onAim"> | null;
  timeline: Omit<TimelineProps, "onSet" | "onStep"> | null;
  /** 3D-Szene: das Gelände holt das Fenster selbst vom Kern, Sonne, Mond und Blick kommen aus dem Hauptfenster. */
  scene: {
    camera: GroundPoint | null;
    refraction: RefractionModel;
    scene: Scene3DInput | null;
    hasDem: boolean;
    texture: { available: boolean; consent: boolean };
    obstacles: ObstacleOptions;
    lines: Shape[];
  };
  photo: Omit<PhotoProps, "onSave" | "onApply">;
  weather: Omit<WeatherProps, "onPick">;
  map: MapAreaState;
}

/** Bedienungen (Fenster → Hauptfenster). */
export type PaneAction =
  | { type: "move"; dAz: number; dEl: number }
  | { type: "roll"; d: number }
  | { type: "crop"; crop: Crop | null }
  | { type: "cropEditing"; on: boolean }
  | { type: "wideFocal"; f: number | null }
  | { type: "aim"; az: number }
  | { type: "setUtc"; utc: string }
  | { type: "step"; step: Step; dir: 1 | -1 }
  | { type: "photoOverlay"; overlay: PhotoOverlay | null }
  | { type: "photoApply"; alignment: Alignment }
  | { type: "textureConsent" }
  | { type: "mapConsent" }
  | { type: "mapOnlineLayer"; id: OnlineLayerId; on: boolean }
  | { type: "mapBounds"; bounds: BBox }
  | { type: "mapLayers"; layers: Record<LayerId, boolean> }
  | { type: "mapView"; view: MapViewState }
  | { type: "mapPick"; point: MapPoint }
  | { type: "mapMove"; kind: "observer" | "target" | "shape" | "aim"; id: string; point: MapPoint };

export function PaneApp({ kind }: { kind: PaneKind }) {
  const [state, setState] = useState<unknown>(undefined);
  useEffect(() => {
    document.title = `${PANE_TITLE[kind]} – PhotoPlanner Pro`;
    let off = () => {};
    let offGeo = () => {};
    void listenHere<unknown>("pane-state", setState).then((u) => {
      off = u;
      sendReady(kind);
    });
    void trackGeometry(kind).then((u) => (offGeo = u));
    return () => {
      off();
      offGeo();
    };
  }, [kind]);
  const act = (a: PaneAction) => sendAction(kind, a);

  if (state === undefined) return <p className="muted pane-wait">Warte auf das Hauptfenster …</p>;
  return (
    <div className={`pane-window pane-${kind}`}>
      {kind === "viewfinder" && (
        <div className="viewer vf-viewer">
          <ViewfinderPane
            state={state as ViewfinderState}
            actions={{
              move: (dAz, dEl) => act({ type: "move", dAz, dEl }),
              roll: (d) => act({ type: "roll", d }),
              setCrop: (crop) => act({ type: "crop", crop }),
              setCropEditing: (on) => act({ type: "cropEditing", on }),
              setWideFocal: (f) => act({ type: "wideFocal", f }),
            }}
          />
        </div>
      )}
      {kind === "los" && <LosPane state={state as PaneStates["los"]} />}
      {kind === "map" && (
        <MapArea
          state={state as PaneStates["map"]}
          actions={{
            onConsent: () => act({ type: "mapConsent" }),
            onOnlineLayer: (id, on) => act({ type: "mapOnlineLayer", id, on }),
            onBounds: (bounds) => act({ type: "mapBounds", bounds }),
            onLayersChange: (layers) => act({ type: "mapLayers", layers }),
            onViewChange: (view) => act({ type: "mapView", view }),
            onPick: (point) => act({ type: "mapPick", point }),
            onMove: (k, id, point) => act({ type: "mapMove", kind: k, id, point }),
          }}
        />
      )}
      {kind === "scene" && <Terrain3DPanel {...(state as PaneStates["scene"])} onTextureConsent={() => act({ type: "textureConsent" })} />}
      {kind === "photo" && (
        <PhotoCalibrationPanel {...(state as PaneStates["photo"])} onSave={(overlay) => act({ type: "photoOverlay", overlay })} onApply={(alignment) => act({ type: "photoApply", alignment })} />
      )}
      {kind === "weather" && <WeatherPanel {...(state as PaneStates["weather"])} onPick={(utc) => act({ type: "setUtc", utc })} />}
      {kind === "horizon" &&
        (state ? (
          <HorizonPanorama {...(state as NonNullable<PaneStates["horizon"]>)} onAim={(az) => act({ type: "aim", az })} />
        ) : (
          <p className="muted">Standort und Höhenkachel setzen.</p>
        ))}
      {kind === "timeline" &&
        (state ? (
          <Timeline
            {...(state as NonNullable<PaneStates["timeline"]>)}
            onSet={(utc) => act({ type: "setUtc", utc })}
            onStep={(step, dir) => act({ type: "step", step, dir })}
          />
        ) : (
          <p className="muted">Standort und Höhenkachel setzen.</p>
        ))}
    </div>
  );
}

/** Sichtlinie: Kurzbefund und Profil. */
export function LosPane({
  state,
  headBind,
  headExtra,
}: {
  state: PaneStates["los"];
  headBind?: React.HTMLAttributes<HTMLDivElement>;
  headExtra?: React.ReactNode;
}) {
  return (
    <div className="viewer los-viewer">
      <div className="viewer-head" {...headBind}>
        <strong>{state.title}</strong>
        {headExtra}
      </div>
      {state.los ? (
        <>
          {state.summary && <p className={state.visible ? "ok" : "error"}>{state.summary}</p>}
          <Profile los={state.los} fill />
        </>
      ) : (
        <p className="muted">Standort und Ziel setzen; für das Gelände eine Höhenkachel importieren.</p>
      )}
    </div>
  );
}
