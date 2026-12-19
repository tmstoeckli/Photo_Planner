/**
 * 3D-Szene (VIS-003, P5 Etappe 2, ADR-0038): Relief des Höhenmodells um den Standort, Sonne und Mond samt Licht,
 * Dämmerung und Himmelsfarbe, mit Blick wie im Sucher, frei beweglicher Kamera oder aus der Vogelperspektive.
 * Gelände, Sonne und Mond kommen mit derselben Richtungsrechnung aus dem Kern wie der 2D-Sucher; Präzisions- und
 * Fotomodus unterscheiden sich nur im Aussehen (Material, Licht, Dunst), nie in den Koordinaten.
 */
import {
  AmbientLight,
  BackSide,
  BufferAttribute,
  BufferGeometry,
  Color,
  DirectionalLight,
  Euler,
  Fog,
  Mesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  PerspectiveCamera,
  Scene as ThreeScene,
  SphereGeometry,
  WebGLRenderer,
} from "three";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { friendlyError, terrainMesh, type GroundPoint, type RefractionModel, type Scene } from "./api.ts";
import { centerHeight, direction, fanIndices, lighting, meshIndices, threePositions, viewText, type TerrainMesh } from "./terrain3d.ts";

type View = "finder" | "free" | "bird";
type Look = "photo" | "precision";

const SKY_RADIUS_M = 150_000;
const BODY_DISTANCE_M = 120_000;

interface Rig {
  renderer: WebGLRenderer;
  scene: ThreeScene;
  camera: PerspectiveCamera;
  terrain: Mesh;
  dome: Mesh;
  sun: Mesh;
  moon: Mesh;
  marker: Mesh;
  sunLight: DirectionalLight;
  moonLight: DirectionalLight;
  ambient: AmbientLight;
  fog: Fog;
  photoMaterial: MeshLambertMaterial;
  precisionMaterial: MeshBasicMaterial;
}

const toThree = (v: [number, number, number]): [number, number, number] => [v[0], v[1], -v[2]];

/** Vertexfarben aus der Neigung: flach grün, mittel braun, steil Fels. */
function slopeColors(geometry: BufferGeometry): Float32Array {
  const normals = geometry.getAttribute("normal");
  const out = new Float32Array(normals.count * 3);
  const flat = new Color("#5f7a4a");
  const mid = new Color("#8a7a5e");
  const rock = new Color("#8c8c8c");
  const c = new Color();
  for (let i = 0; i < normals.count; i++) {
    const up = Math.min(1, Math.max(0, normals.getY(i)));
    if (up > 0.85) c.copy(flat).lerp(mid, (0.97 - Math.min(up, 0.97)) / 0.12);
    else c.copy(mid).lerp(rock, Math.min(1, (0.85 - up) / 0.35));
    out.set([c.r, c.g, c.b], 3 * i);
  }
  return out;
}

function buildGeometry(mesh: TerrainMesh): BufferGeometry {
  const positions = threePositions(mesh);
  for (let i = 0; i < positions.length; i++) if (!Number.isFinite(positions[i])) positions[i] = 0;
  // Mitte unter der Kamera als zusätzliche Ecke, damit im Gitter kein Loch bleibt.
  const count = positions.length / 3;
  const withCenter = new Float32Array(positions.length + 3);
  withCenter.set(positions);
  withCenter[positions.length + 1] = centerHeight(mesh);
  const g = new BufferGeometry();
  g.setAttribute("position", new BufferAttribute(withCenter, 3));
  const grid = meshIndices(mesh);
  const fan = fanIndices(mesh, count);
  const all = new Uint32Array(grid.length + fan.length);
  all.set(grid);
  all.set(fan, grid.length);
  g.setIndex(new BufferAttribute(all, 1));
  g.computeVertexNormals();
  g.setAttribute("color", new BufferAttribute(slopeColors(g), 3));
  return g;
}

function createRig(canvas: HTMLCanvasElement): Rig {
  const renderer = new WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
  const scene = new ThreeScene();
  const camera = new PerspectiveCamera(40, 16 / 9, 10, 300_000);
  const photoMaterial = new MeshLambertMaterial({ vertexColors: true });
  const precisionMaterial = new MeshBasicMaterial({ color: "#262626", fog: false });
  const terrain = new Mesh(new BufferGeometry(), photoMaterial);
  const dome = new Mesh(
    new SphereGeometry(SKY_RADIUS_M, 32, 16),
    new MeshBasicMaterial({ vertexColors: true, side: BackSide, depthWrite: false, depthTest: false, fog: false }),
  );
  dome.renderOrder = -1;
  const sun = new Mesh(new SphereGeometry(1, 24, 12), new MeshBasicMaterial({ color: "#fff4c2", fog: false }));
  const moon = new Mesh(new SphereGeometry(1, 24, 12), new MeshBasicMaterial({ color: "#e6e6ea", fog: false }));
  const marker = new Mesh(new SphereGeometry(1, 16, 8), new MeshBasicMaterial({ color: "#d11", fog: false }));
  marker.visible = false;
  const sunLight = new DirectionalLight("#ffffff", 1);
  const moonLight = new DirectionalLight("#9db4ff", 0);
  const ambient = new AmbientLight("#ffffff", 0.5);
  const fog = new Fog("#aaaaaa", 20_000, 110_000);
  scene.add(dome, terrain, sun, moon, marker, sunLight, moonLight, ambient);
  scene.fog = fog;
  return { renderer, scene, camera, terrain, dome, sun, moon, marker, sunLight, moonLight, ambient, fog, photoMaterial, precisionMaterial };
}

/** Färbt die Himmelskuppel von Zenit (oben) zum Horizont. */
function paintDome(dome: Mesh, top: string, horizon: string) {
  const g = dome.geometry as SphereGeometry;
  const pos = g.getAttribute("position");
  const colors = new Float32Array(pos.count * 3);
  const a = new Color(top);
  const b = new Color(horizon);
  const c = new Color();
  for (let i = 0; i < pos.count; i++) {
    const t = Math.min(1, Math.max(0, pos.getY(i) / SKY_RADIUS_M));
    c.copy(b).lerp(a, Math.sqrt(t));
    colors.set([c.r, c.g, c.b], 3 * i);
  }
  g.setAttribute("color", new BufferAttribute(colors, 3));
}

/** Was die 3D-Szene von der Sucher-Szene braucht (klein genug, um es einem gelösten Fenster zu schicken). */
export type Scene3DInput = Pick<Scene, "bodies" | "pointing" | "fieldOfView">;

export interface Terrain3DProps {
  camera: GroundPoint | null;
  refraction: RefractionModel;
  scene: Scene3DInput | null;
  hasDem: boolean;
}

export function Terrain3DPanel({ camera, refraction, scene, hasDem }: Terrain3DProps) {
  // Die Zeichenfläche entsteht erst, wenn Standort und Höhenmodell da sind; der Aufbau muss darauf warten.
  const [canvasEl, setCanvasEl] = useState<HTMLCanvasElement | null>(null);
  const rigRef = useRef<Rig | null>(null);
  const frame = useRef(0);
  const [view, setView] = useState<View>("finder");
  const [look, setLook] = useState<Look>("photo");
  const [radiusKm, setRadiusKm] = useState(20);
  const [fine, setFine] = useState(false);
  const [mesh, setMesh] = useState<TerrainMesh | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [noGl, setNoGl] = useState(false);
  const orbit = useRef({ free: { yaw: 0, pitch: 5, fov: 60 }, bird: { yaw: 180, pitch: 35, dist: 6000 } });
  const [, bump] = useState(0);

  const cameraKey = camera ? `${camera.latitudeDeg},${camera.longitudeDeg},${camera.heightAboveGroundM}` : "";
  const refractionKey = JSON.stringify(refraction);

  const draw = useCallback(() => {
    if (frame.current) return;
    frame.current = requestAnimationFrame(() => {
      frame.current = 0;
      const rig = rigRef.current;
      if (rig) rig.renderer.render(rig.scene, rig.camera);
    });
  }, []);

  // Einrichten und Aufräumen.
  useEffect(() => {
    const canvas = canvasEl;
    if (!canvas) return;
    let rig: Rig;
    try {
      rig = createRig(canvas);
    } catch {
      setNoGl(true);
      return;
    }
    rigRef.current = rig;
    const resize = () => {
      const { clientWidth: w, clientHeight: h } = canvas;
      if (w === 0 || h === 0) return;
      rig.renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
      rig.renderer.setSize(w, h, false);
      rig.camera.aspect = w / h;
      rig.camera.updateProjectionMatrix();
      draw();
    };
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);
    resize();
    return () => {
      ro.disconnect();
      cancelAnimationFrame(frame.current);
      frame.current = 0;
      rig.terrain.geometry.dispose();
      rig.dome.geometry.dispose();
      rig.renderer.dispose();
      rigRef.current = null;
    };
  }, [draw, canvasEl]);

  // Gelände holen.
  useEffect(() => {
    if (!camera || !hasDem) {
      setMesh(null);
      return;
    }
    let live = true;
    setBusy(true);
    setError(null);
    terrainMesh({
      camera,
      radiusM: radiusKm * 1000,
      rings: fine ? 140 : 96,
      azimuthSteps: fine ? 1080 : 576,
      refraction,
    })
      .then((m) => live && setMesh(m))
      .catch((e: unknown) => {
        if (!live) return;
        setMesh(null);
        setError(friendlyError(e));
      })
      .finally(() => live && setBusy(false));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cameraKey, radiusKm, fine, refractionKey, hasDem]);

  // Gitter in die Szene.
  useEffect(() => {
    const rig = rigRef.current;
    if (!rig) return;
    rig.terrain.geometry.dispose();
    rig.terrain.geometry = mesh ? buildGeometry(mesh) : new BufferGeometry();
    draw();
  }, [mesh, draw, noGl, canvasEl]);

  const sun = scene?.bodies.find((b) => b.body === "sun");
  const moon = scene?.bodies.find((b) => b.body === "moon");
  const light = useMemo(
    () => (sun ? lighting(sun.elevationApparentDeg, moon?.elevationApparentDeg ?? null) : null),
    [sun, moon],
  );

  // Licht, Himmel, Sonne und Mond.
  useEffect(() => {
    const rig = rigRef.current;
    if (!rig) return;
    const precision = look === "precision";
    rig.terrain.material = precision ? rig.precisionMaterial : rig.photoMaterial;
    const l = light ?? lighting(30, null);
    paintDome(rig.dome, precision ? "#f2f4f7" : l.skyTop, precision ? "#f2f4f7" : l.skyHorizon);
    rig.fog.color = new Color(l.skyHorizon);
    rig.scene.fog = precision ? null : rig.fog;
    rig.ambient.intensity = precision ? 0 : l.ambient;
    rig.sunLight.visible = !precision;
    rig.moonLight.visible = !precision;
    const place = (mesh: Mesh, az: number, el: number, diameterDeg: number) => {
      const [x, y, z] = toThree(direction(az, el).map((v) => v * BODY_DISTANCE_M) as [number, number, number]);
      mesh.position.set(x, y, z);
      mesh.scale.setScalar(BODY_DISTANCE_M * Math.tan((diameterDeg / 2) * (Math.PI / 180)));
    };
    rig.sun.visible = !!sun;
    rig.moon.visible = !!moon;
    if (sun) {
      place(rig.sun, sun.azimuthDeg, sun.elevationApparentDeg, sun.angularDiameterDeg);
      rig.sunLight.position.copy(rig.sun.position).normalize();
      rig.sunLight.intensity = l.sunIntensity;
      rig.sunLight.color = new Color(l.sunColor);
    }
    if (moon) {
      place(rig.moon, moon.azimuthDeg, moon.elevationApparentDeg, moon.angularDiameterDeg);
      rig.moonLight.position.copy(rig.moon.position).normalize();
      rig.moonLight.intensity = l.moonIntensity;
    }
    draw();
  }, [light, sun, moon, look, draw, noGl, canvasEl]);

  // Kamera.
  const placeCamera = useCallback(() => {
    const rig = rigRef.current;
    if (!rig) return;
    const cam = rig.camera;
    rig.marker.visible = view === "bird";
    if (view === "finder" && scene) {
      cam.position.set(0, 0, 0);
      cam.rotation.order = "YXZ";
      cam.rotation.copy(
        new Euler(
          (scene.pointing.elevationDeg * Math.PI) / 180,
          (-scene.pointing.azimuthDeg * Math.PI) / 180,
          (-scene.pointing.rollDeg * Math.PI) / 180,
          "YXZ",
        ),
      );
      cam.fov = scene.fieldOfView.verticalDeg;
    } else if (view === "free") {
      const o = orbit.current.free;
      cam.position.set(0, 0, 0);
      cam.rotation.copy(new Euler((o.pitch * Math.PI) / 180, (-o.yaw * Math.PI) / 180, 0, "YXZ"));
      cam.fov = o.fov;
    } else {
      const o = orbit.current.bird;
      const yaw = (o.yaw * Math.PI) / 180;
      const pitch = (o.pitch * Math.PI) / 180;
      cam.position.set(o.dist * Math.sin(yaw) * Math.cos(pitch), o.dist * Math.sin(pitch), -o.dist * Math.cos(yaw) * Math.cos(pitch));
      cam.lookAt(0, 0, 0);
      cam.fov = 45;
      rig.marker.scale.setScalar(Math.max(8, o.dist * 0.012));
    }
    cam.updateProjectionMatrix();
    draw();
  }, [view, scene, draw]);

  useEffect(() => {
    placeCamera();
  }, [placeCamera, noGl, canvasEl]);

  // Bedienung mit der Maus.
  const drag = useRef<{ x: number; y: number } | null>(null);
  const onDown = (e: React.PointerEvent) => {
    if (view === "finder") return;
    drag.current = { x: e.clientX, y: e.clientY };
    (e.target as Element).setPointerCapture?.(e.pointerId);
  };
  const onMove = (e: React.PointerEvent) => {
    if (!drag.current || view === "finder") return;
    const dx = e.clientX - drag.current.x;
    const dy = e.clientY - drag.current.y;
    drag.current = { x: e.clientX, y: e.clientY };
    if (view === "free") {
      const o = orbit.current.free;
      const k = o.fov / 600;
      o.yaw = (o.yaw - dx * k + 360) % 360;
      o.pitch = Math.max(-89, Math.min(89, o.pitch + dy * k));
    } else {
      const o = orbit.current.bird;
      o.yaw = (o.yaw - dx * 0.4 + 360) % 360;
      o.pitch = Math.max(5, Math.min(89, o.pitch + dy * 0.3));
    }
    placeCamera();
  };
  const onUp = () => {
    drag.current = null;
  };
  const onWheel = (e: React.WheelEvent) => {
    if (view === "finder") return;
    const f = Math.exp(e.deltaY * 0.0012);
    if (view === "free") orbit.current.free.fov = Math.max(5, Math.min(100, orbit.current.free.fov * f));
    else orbit.current.bird.dist = Math.max(300, Math.min(90_000, orbit.current.bird.dist * f));
    placeCamera();
    bump((n) => n + 1);
  };

  const frameAspect = scene ? scene.fieldOfView.frame.widthMm / scene.fieldOfView.frame.heightMm : 16 / 9;
  const aspect = view === "finder" ? frameAspect : 16 / 9;

  if (!camera) return <p className="muted">Zuerst einen Standort setzen.</p>;
  if (!hasDem) return <p className="muted">Für die 3D-Szene zuerst eine Höhenkachel importieren.</p>;

  return (
    <div className="terrain3d">
      <p className="muted">
        Relief aus dem Höhenmodell, Sonne und Mond an den berechneten Orten. Gelände und Gestirne stehen bei beiden Aussehen an denselben Koordinaten wie im
        Sucher; die Farben sind eine Näherung.
      </p>
      <div className="t3d-controls">
        <label>
          Ansicht
          <select value={view} onChange={(e) => setView(e.target.value as View)}>
            <option value="finder">Wie der Sucher</option>
            <option value="free">Frei umsehen</option>
            <option value="bird">Vogelperspektive</option>
          </select>
        </label>
        <label>
          Aussehen
          <select value={look} onChange={(e) => setLook(e.target.value as Look)}>
            <option value="photo">Foto (Licht, Dunst)</option>
            <option value="precision">Präzision (Silhouette)</option>
          </select>
        </label>
        <label>
          Radius
          <select value={radiusKm} onChange={(e) => setRadiusKm(Number(e.target.value))}>
            {[5, 10, 20, 40, 80].map((r) => (
              <option key={r} value={r}>
                {r} km
              </option>
            ))}
          </select>
        </label>
        <label className="inline">
          <input type="checkbox" checked={fine} onChange={(e) => setFine(e.target.checked)} /> feineres Gitter
        </label>
        {busy && <span className="muted">rechnet …</span>}
      </div>
      {error && <p className="notice error">{error}</p>}
      {noGl && <p className="notice error">Die 3D-Darstellung braucht WebGL; es ist auf diesem Gerät nicht verfügbar.</p>}
      <div className="t3d-stage" style={{ aspectRatio: String(aspect) }}>
        <canvas
          ref={setCanvasEl}
          className="t3d-canvas"
          aria-label="3D-Szene"
          onPointerDown={onDown}
          onPointerMove={onMove}
          onPointerUp={onUp}
          onPointerCancel={onUp}
          onWheel={onWheel}
        />
      </div>
      <p className="muted">
        {view === "finder" && scene && (
          <>
            {viewText(scene.pointing.azimuthDeg, scene.pointing.elevationDeg, scene.fieldOfView.verticalDeg, scene.pointing.rollDeg)}.{" "}
            {scene.fieldOfView.frame.distortion ? "Die Verzeichnung des Objektivprofils ist hier nicht abgebildet (Sucher: ja). " : ""}
          </>
        )}
        {view === "finder" && !scene && "Für den Sucherblick fehlt die Szene (Standort und Höhendaten prüfen). "}
        {view === "free" && "Ziehen: umsehen, Mausrad: Bildwinkel. "}
        {view === "bird" && "Ziehen: drehen und kippen, Mausrad: Abstand; roter Punkt = Standort. "}
        {light && sun && (
          <>
            Sonne {sun.elevationApparentDeg.toLocaleString("de-CH", { maximumFractionDigits: 1 })}° ({light.phase})
            {moon && <>, Mond {moon.elevationApparentDeg.toLocaleString("de-CH", { maximumFractionDigits: 1 })}°</>}.{" "}
          </>
        )}
        {mesh && mesh.missing > 0 && `${mesh.missing.toLocaleString("de-CH")} Gitterpunkte ohne Höhendaten bleiben leer. `}
        Bäume und Gebäude fehlen; das Mondlicht ist fest und folgt der Phase nicht.
      </p>
    </div>
  );
}
