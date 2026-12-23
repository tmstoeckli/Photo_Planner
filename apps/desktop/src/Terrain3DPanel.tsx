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
  CanvasTexture,
  Color,
  DirectionalLight,
  DoubleSide,
  Euler,
  FogExp2,
  Line,
  LineBasicMaterial,
  Mesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  PerspectiveCamera,
  Scene as ThreeScene,
  ShaderChunk,
  SphereGeometry,
  SRGBColorSpace,
  WebGLRenderer,
} from "three";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { friendlyError, obstacleMesh, terrainMesh, terrainPath, type GroundPoint, type ObstacleOptions, type RefractionModel, type Scene } from "./api.ts";
import type { ObstacleSolids } from "./obstacle3d.ts";
import { FLIGHT_HEIGHTS_M, flightPath, flightSeconds, poseAt, type FlightKind } from "./cameraPath.ts";
import type { Shape } from "./shapes.ts";
import { direction, fanIndices, extinctionPerM, lighting, meshIndices, sky, threePositions, viewText, VISIBILITY_KM, type Sky, type TerrainMesh } from "./terrain3d.ts";
import { composeTexture, NEAR_RADIUS_M, splitIndices, textureUv, tilePlan } from "./terrainTexture.ts";

type View = "finder" | "free" | "bird";
type Look = "photo" | "precision";

// Dunst nach Koschmieder: exponentiell mit dem Abstand (Three.js rechnet für FogExp2 sonst mit dem Quadrat).
ShaderChunk.fog_fragment = ShaderChunk.fog_fragment.replace("fogDensity * fogDensity * vFogDepth * vFogDepth", "fogDensity * vFogDepth");

const VISIBILITY_KEY = "photoplanner.terrainVisibilityKm";
const TEXTURE_KEY = "photoplanner.terrainTexture";
const TEXTURE_GAIN = 1.8;
const SKY_RADIUS_M = 150_000;
const BODY_DISTANCE_M = 120_000;

interface Rig {
  renderer: WebGLRenderer;
  scene: ThreeScene;
  camera: PerspectiveCamera;
  terrain: Mesh;
  /** Nahbereich mit eigenem, schärferem Luftbild. */
  near: Mesh;
  dome: Mesh;
  sun: Mesh;
  moon: Mesh;
  marker: Mesh;
  sunLight: DirectionalLight;
  moonLight: DirectionalLight;
  ambient: AmbientLight;
  fog: FogExp2;
  photoMaterial: MeshLambertMaterial;
  precisionMaterial: MeshBasicMaterial;
  farTexture: MeshLambertMaterial;
  nearTexture: MeshLambertMaterial;
  buildings: Mesh;
  vegetation: Mesh;
  /** Oberfläche (swisstopo). */
  surface: Mesh;
  /** Gewählte Linie der Kamerafahrt am Boden. */
  route: Line;
  obstacleMaterials: {
    building: MeshLambertMaterial;
    vegetation: MeshLambertMaterial;
    surface: MeshLambertMaterial;
    precision: MeshBasicMaterial;
  };
}

function solidGeometry(positions: Float32Array): BufferGeometry {
  const g = new BufferGeometry();
  g.setAttribute("position", new BufferAttribute(positions, 3));
  g.computeVertexNormals();
  return g;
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

/** `groundY`: Boden unter der Kamera (die Kamera steht im Ursprung). */
function buildGeometry(mesh: TerrainMesh, groundY: number): BufferGeometry {
  const positions = threePositions(mesh);
  for (let i = 0; i < positions.length; i++) if (!Number.isFinite(positions[i])) positions[i] = 0;
  // Mitte unter der Kamera als zusätzliche Ecke, damit im Gitter kein Loch bleibt.
  const count = positions.length / 3;
  const withCenter = new Float32Array(positions.length + 3);
  withCenter.set(positions);
  withCenter[positions.length + 1] = groundY;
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
  // Logarithmische Tiefe: nah ab 0,5 m (sonst schaut man am Hang durch den Boden), fern bis 300 km.
  const renderer = new WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true, logarithmicDepthBuffer: true });
  const scene = new ThreeScene();
  const camera = new PerspectiveCamera(40, 16 / 9, 0.5, 300_000);
  const photoMaterial = new MeshLambertMaterial({ vertexColors: true });
  const precisionMaterial = new MeshBasicMaterial({ color: "#262626", fog: false });
  const terrain = new Mesh(new BufferGeometry(), photoMaterial);
  const near = new Mesh(new BufferGeometry(), photoMaterial);
  near.visible = false;
  const farTexture = new MeshLambertMaterial();
  const nearTexture = new MeshLambertMaterial();
  // Luftbilder sind dunkel (Wald, Fels); aufhellen, das Licht der Szene wirkt weiter.
  farTexture.color.setScalar(TEXTURE_GAIN);
  nearTexture.color.setScalar(TEXTURE_GAIN);
  const obstacleMaterials = {
    building: new MeshLambertMaterial({ color: "#b9ada0", flatShading: true, side: DoubleSide }),
    vegetation: new MeshLambertMaterial({ color: "#3f5c34", flatShading: true, side: DoubleSide }),
    surface: new MeshLambertMaterial({ color: "#8a7ab5", flatShading: true, side: DoubleSide }),
    precision: new MeshBasicMaterial({ color: "#262626", fog: false, side: DoubleSide }),
  };
  const buildings = new Mesh(new BufferGeometry(), obstacleMaterials.building);
  const route = new Line(new BufferGeometry(), new LineBasicMaterial({ color: "#ffd400", fog: false }));
  const vegetation = new Mesh(new BufferGeometry(), obstacleMaterials.vegetation);
  const surface = new Mesh(new BufferGeometry(), obstacleMaterials.surface);
  const dome = new Mesh(
    new SphereGeometry(SKY_RADIUS_M, 96, 48),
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
  const fog = new FogExp2("#aaaaaa", extinctionPerM(60));
  scene.add(dome, terrain, near, buildings, vegetation, surface, route, sun, moon, marker, sunLight, moonLight, ambient);
  scene.fog = fog;
  return { renderer, scene, camera, terrain, dome, sun, moon, marker, sunLight, moonLight, ambient, fog, photoMaterial, precisionMaterial, near, farTexture, nearTexture, buildings, vegetation, surface, obstacleMaterials, route };
}

/** Färbt die Himmelskuppel; ohne `sky` einfarbig (Präzision). */
function paintDome(dome: Mesh, sky: Sky | null, flat: string) {
  const g = dome.geometry as SphereGeometry;
  const pos = g.getAttribute("position");
  const colors = new Float32Array(pos.count * 3);
  const c = new Color(flat);
  for (let i = 0; i < pos.count; i++) {
    // Three-Rahmen (z = Süd) in (Ost, oben, Nord).
    if (sky) c.set(sky.color([pos.getX(i) / SKY_RADIUS_M, pos.getY(i) / SKY_RADIUS_M, -pos.getZ(i) / SKY_RADIUS_M]));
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
  /** Luftbild auf dem Gelände: nur mit Online-Karte, erst nach Zustimmung zu swisstopo. */
  texture: { available: boolean; consent: boolean };
  onTextureConsent: () => void;
  /** Dieselben Hindernis-Ebenen wie im Sucher. */
  obstacles: ObstacleOptions;
  /** Gezeichnete Linien für die Kamerafahrt. */
  lines: Shape[];
}

export function Terrain3DPanel({ camera, refraction, scene, hasDem, texture, onTextureConsent, obstacles, lines }: Terrain3DProps) {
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
  const [wantTexture, setWantTexture] = useState(() => localStorage.getItem(TEXTURE_KEY) === "yes");
  const [images, setImages] = useState<{ far: HTMLCanvasElement; near: HTMLCanvasElement; uvFar: Float32Array; uvNear: Float32Array; mesh: TerrainMesh } | null>(null);
  const [textureNote, setTextureNote] = useState<string | null>(null);
  const [solids, setSolids] = useState<ObstacleSolids | null>(null);
  const [visibilityKm, setVisibilityKm] = useState<number>(() => {
    const stored = Number(localStorage.getItem(VISIBILITY_KEY));
    return (VISIBILITY_KM as readonly number[]).includes(stored) ? stored : 60;
  });

  const [flight, setFlight] = useState<FlightKind>("orbit");
  const [lineId, setLineId] = useState("");
  const [heightM, setHeightM] = useState<number>(100);
  const [tempo, setTempo] = useState(1);
  const [running, setRunning] = useState<"off" | "play" | "pause">("off");
  const [ground, setGround] = useState<Float32Array | null>(null);
  /** Fortschritt und Ausgangsblick der laufenden Fahrt; `null` = keine Fahrt. */
  const flying = useRef<{ t: number; yaw0: number } | null>(null);
  const [percent, setPercent] = useState(0);
  const line = lines.find((l) => l.id === lineId) ?? lines[0] ?? null;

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
      rig.near.geometry.dispose();
      rig.buildings.geometry.dispose();
      rig.vegetation.geometry.dispose();
      rig.surface.geometry.dispose();
      rig.route.geometry.dispose();
      rig.farTexture.map?.dispose();
      rig.nearTexture.map?.dispose();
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
      // 0,25° je Schritt: in 6 km Abstand rund 26 m, also etwa das Raster des Höhenmodells; «feiner» verdichtet die Ringe.
      rings: fine ? 400 : 200,
      azimuthSteps: 1440,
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

  // Gebäude und Bewuchs holen.
  useEffect(() => {
    setSolids(null);
    if (!camera || !hasDem || (!obstacles.buildings && !obstacles.vegetation && !obstacles.surface)) return;
    let live = true;
    obstacleMesh(camera, refraction, obstacles)
      .then((s) => live && setSolids(s))
      .catch((e: unknown) => live && setError(friendlyError(e)));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cameraKey, refractionKey, hasDem, obstacles.buildings, obstacles.vegetation, obstacles.surface]);

  useEffect(() => {
    const rig = rigRef.current;
    if (!rig) return;
    rig.buildings.geometry.dispose();
    rig.vegetation.geometry.dispose();
    rig.surface.geometry.dispose();
    rig.buildings.geometry = solids ? solidGeometry(solids.buildings) : new BufferGeometry();
    rig.vegetation.geometry = solids ? solidGeometry(solids.vegetation) : new BufferGeometry();
    rig.surface.geometry = solids ? solidGeometry(solids.surface) : new BufferGeometry();
    draw();
  }, [solids, draw, noGl, canvasEl]);

  const textured = wantTexture && texture.available && texture.consent && look === "photo";

  // Luftbild holen: fern für den ganzen Radius, nah schärfer um den Standort.
  useEffect(() => {
    setImages(null);
    setTextureNote(null);
    if (!textured || !mesh || !camera) return;
    let stale = false;
    const far = tilePlan(camera.latitudeDeg, camera.longitudeDeg, radiusKm * 1000);
    const near = tilePlan(camera.latitudeDeg, camera.longitudeDeg, NEAR_RADIUS_M);
    setTextureNote("Luftbild wird geladen …");
    void Promise.all([composeTexture(far, () => stale), composeTexture(near, () => stale)]).then(([f, n]) => {
      if (stale || !f || !n) return;
      const failed = f.failed + n.failed;
      if (f.loaded + n.loaded === 0) {
        setTextureNote(failed > 0 ? "Das Luftbild liess sich nicht laden (Netz?)." : "Hier gibt es kein Luftbild von swisstopo.");
        return;
      }
      setTextureNote(failed > 0 ? `${failed} Kacheln fehlen.` : null);
      setImages({ far: f.canvas, near: n.canvas, uvFar: textureUv(mesh.geo, camera, far), uvNear: textureUv(mesh.geo, camera, near), mesh });
    });
    return () => {
      stale = true;
    };
    // `cameraKey` steht für `camera`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [textured, mesh, cameraKey, radiusKm]);

  // Gitter in die Szene.
  useEffect(() => {
    const rig = rigRef.current;
    if (!rig) return;
    rig.terrain.geometry.dispose();
    rig.near.geometry.dispose();
    const full = mesh ? buildGeometry(mesh, -(camera?.heightAboveGroundM ?? 0)) : new BufferGeometry();
    rig.near.visible = false;
    rig.near.geometry = new BufferGeometry();
    rig.terrain.geometry = full;
    if (mesh && images && images.mesh === mesh && full.index) {
      const split = splitIndices(full.index.array as Uint32Array, mesh.azimuthSteps, mesh.ringDistanceM, NEAR_RADIUS_M);
      const near = full.clone();
      near.setIndex(new BufferAttribute(split.near, 1));
      near.setAttribute("uv", new BufferAttribute(images.uvNear, 2));
      full.setIndex(new BufferAttribute(split.far, 1));
      full.setAttribute("uv", new BufferAttribute(images.uvFar, 2));
      rig.near.geometry = near;
      rig.near.visible = true;
      for (const [material, canvas] of [
        [rig.farTexture, images.far],
        [rig.nearTexture, images.near],
      ] as const) {
        material.map?.dispose();
        material.map = new CanvasTexture(canvas);
        material.map.colorSpace = SRGBColorSpace;
        material.map.anisotropy = rig.renderer.capabilities.getMaxAnisotropy();
        material.needsUpdate = true;
      }
    }
    draw();
  }, [mesh, images, draw, noGl, canvasEl]);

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
    const drape = !precision && images !== null && images.mesh === mesh;
    rig.terrain.material = precision ? rig.precisionMaterial : drape ? rig.farTexture : rig.photoMaterial;
    rig.near.material = drape ? rig.nearTexture : rig.photoMaterial;
    rig.buildings.material = precision ? rig.obstacleMaterials.precision : rig.obstacleMaterials.building;
    rig.vegetation.material = precision ? rig.obstacleMaterials.precision : rig.obstacleMaterials.vegetation;
    rig.surface.material = precision ? rig.obstacleMaterials.precision : rig.obstacleMaterials.surface;
    const l = light ?? lighting(30, null);
    const heaven = sky(l, sun?.azimuthDeg ?? 180, sun?.elevationApparentDeg ?? 30, visibilityKm);
    paintDome(rig.dome, precision ? null : heaven, "#f2f4f7");
    rig.fog.color = new Color(heaven.haze);
    rig.fog.density = extinctionPerM(visibilityKm);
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
  }, [light, sun, moon, look, mesh, images, visibilityKm, draw, noGl, canvasEl]);

  // Kamera.
  const placeCamera = useCallback(() => {
    const rig = rigRef.current;
    if (!rig || flying.current) return; // während einer Fahrt führt diese die Kamera
    const cam = rig.camera;
    cam.position.set(0, 0, 0);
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

  // Bodenpunkte der gewählten Linie.
  const routeKey = flight === "line" && line ? JSON.stringify(line.points) : "";
  useEffect(() => {
    setGround(null);
    if (!camera || !hasDem || !routeKey || !line) return;
    let live = true;
    terrainPath(camera, refraction, line.points)
      .then((g) => live && setGround(g))
      .catch((e: unknown) => live && setError(friendlyError(e)));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [routeKey, cameraKey, refractionKey, hasDem]);
  const path = useMemo(() => (ground ? flightPath(ground, heightM) : null), [ground, heightM]);

  useEffect(() => {
    const rig = rigRef.current;
    if (!rig) return;
    rig.route.geometry.dispose();
    const points = new Float32Array(ground?.length ?? 0);
    ground?.forEach((v, i) => (points[i] = i % 3 === 2 ? -v : i % 3 === 1 ? v + 4 : v));
    rig.route.geometry = new BufferGeometry();
    rig.route.geometry.setAttribute("position", new BufferAttribute(points, 3));
    draw();
  }, [ground, draw, noGl, canvasEl]);

  /** Stellt die Kamera auf den Fortschritt `t` der Fahrt. */
  const fly = useCallback(
    (t: number, yaw0: number) => {
      const rig = rigRef.current;
      if (!rig) return;
      const cam = rig.camera;
      cam.rotation.order = "YXZ";
      rig.marker.visible = flight === "orbit";
      if (flight === "orbit") {
        const o = orbit.current.bird;
        const yaw = ((yaw0 + 360 * t) * Math.PI) / 180;
        const pitch = (o.pitch * Math.PI) / 180;
        cam.position.set(o.dist * Math.sin(yaw) * Math.cos(pitch), o.dist * Math.sin(pitch), -o.dist * Math.cos(yaw) * Math.cos(pitch));
        cam.lookAt(0, 0, 0);
        cam.fov = 45;
        rig.marker.scale.setScalar(Math.max(8, o.dist * 0.012));
      } else if (flight === "pan") {
        const o = orbit.current.free;
        cam.position.set(0, 0, 0);
        cam.rotation.set((o.pitch * Math.PI) / 180, (-(yaw0 + 360 * t) * Math.PI) / 180, 0, "YXZ");
        cam.fov = o.fov;
      } else if (path) {
        const pose = poseAt(path, t);
        cam.position.set(...pose.position);
        cam.rotation.set((pose.pitchDeg * Math.PI) / 180, (-pose.yawDeg * Math.PI) / 180, 0, "YXZ");
        cam.fov = 60;
      }
      cam.updateProjectionMatrix();
      draw();
    },
    [flight, path, draw],
  );

  const stopFlight = useCallback(() => {
    flying.current = null;
    setRunning("off");
    setPercent(0);
    placeCamera();
  }, [placeCamera]);

  const startFlight = () => {
    flying.current ??= { t: 0, yaw0: flight === "orbit" ? orbit.current.bird.yaw : orbit.current.free.yaw };
    setRunning("play");
  };

  useEffect(() => {
    if (running !== "play") return;
    let handle = 0;
    let last = performance.now();
    const step = (now: number) => {
      const f = flying.current;
      if (!f) return;
      f.t = Math.min(1, f.t + ((now - last) / 1000 / flightSeconds(flight, path)) * tempo);
      last = now;
      fly(f.t, f.yaw0);
      setPercent(Math.round(100 * f.t));
      if (f.t < 1) handle = requestAnimationFrame(step);
      else {
        flying.current = null;
        setRunning("off");
      }
    };
    handle = requestAnimationFrame(step);
    return () => cancelAnimationFrame(handle);
  }, [running, flight, path, tempo, fly]);

  // Andere Fahrt, Linie, Ansicht oder anderer Standort: Fahrt beenden.
  useEffect(() => {
    if (flying.current) stopFlight();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, flight, lineId, cameraKey]);

  // Bedienung mit der Maus.
  const drag = useRef<{ x: number; y: number } | null>(null);
  const onDown = (e: React.PointerEvent) => {
    if (running !== "off") stopFlight();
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
    if (view === "finder" || flying.current) return;
    const f = Math.exp(e.deltaY * 0.0012);
    if (view === "free") orbit.current.free.fov = Math.max(5, Math.min(100, orbit.current.free.fov * f));
    else orbit.current.bird.dist = Math.max(300, Math.min(90_000, orbit.current.bird.dist * f));
    placeCamera();
    bump((n) => n + 1);
  };

  const frameAspect = scene ? scene.fieldOfView.frame.widthMm / scene.fieldOfView.frame.heightMm : 16 / 9;
  const aspect = view === "finder" && running === "off" ? frameAspect : 16 / 9;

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
          Sichtweite
          <select
            value={visibilityKm}
            disabled={look === "precision"}
            onChange={(e) => {
              localStorage.setItem(VISIBILITY_KEY, e.target.value);
              setVisibilityKm(Number(e.target.value));
            }}
          >
            {VISIBILITY_KM.map((v) => (
              <option key={v} value={v}>
                {v} km{v === 150 ? " (sehr klar)" : v === 60 ? " (klar)" : v === 20 ? " (dunstig)" : " (Nebel)"}
              </option>
            ))}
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
        {texture.available && (
          <label className="inline">
            <input
              type="checkbox"
              checked={wantTexture}
              disabled={look === "precision"}
              onChange={(e) => {
                localStorage.setItem(TEXTURE_KEY, e.target.checked ? "yes" : "no");
                setWantTexture(e.target.checked);
              }}
            />{" "}
            Luftbild auf dem Gelände (swisstopo, online)
          </label>
        )}
        {busy && <span className="muted">rechnet …</span>}
      </div>
      <div className="t3d-controls">
        <label>
          Kamerafahrt
          <select value={flight} onChange={(e) => setFlight(e.target.value as FlightKind)}>
            <option value="orbit">Rundflug um den Standort</option>
            <option value="pan">Schwenk 360° vom Standort</option>
            <option value="line">Flug entlang einer Linie</option>
          </select>
        </label>
        {flight === "line" && lines.length > 0 && (
          <>
            <label>
              Linie
              <select value={line?.id ?? ""} onChange={(e) => setLineId(e.target.value)}>
                {lines.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Flughöhe
              <select value={heightM} onChange={(e) => setHeightM(Number(e.target.value))}>
                {FLIGHT_HEIGHTS_M.map((h) => (
                  <option key={h} value={h}>
                    {h} m über Grund
                  </option>
                ))}
              </select>
            </label>
          </>
        )}
        <label>
          Tempo
          <select value={tempo} onChange={(e) => setTempo(Number(e.target.value))}>
            {[0.5, 1, 2, 4].map((v) => (
              <option key={v} value={v}>
                {v.toLocaleString("de-CH")}×
              </option>
            ))}
          </select>
        </label>
        <button type="button" disabled={flight === "line" && !path} onClick={() => (running === "play" ? setRunning("pause") : startFlight())}>
          {running === "play" ? "Pause" : running === "pause" ? "Weiter" : "Start"}
        </button>
        <button type="button" disabled={running === "off"} onClick={stopFlight}>
          Stopp
        </button>
        {running !== "off" && <span className="muted">{percent} %</span>}
      </div>
      {flight === "line" && lines.length === 0 && <p className="muted">Zuerst links unter «Linien und Flächen» eine Linie zeichnen und speichern.</p>}
      {flight === "line" && ground && !path && <p className="muted">Entlang dieser Linie fehlen Höhendaten.</p>}
      {error && <p className="notice error">{error}</p>}
      {texture.available && wantTexture && !texture.consent && (
        <p className="notice">
          Das Luftbild lädt Kacheln von <strong>swisstopo</strong> (wmts.geo.admin.ch) rund um den Standort. Der Anbieter sieht dabei, welches Gebiet du
          anschaust.{" "}
          <button type="button" onClick={onTextureConsent}>
            Luftbild aktivieren
          </button>
        </p>
      )}
      {textured && textureNote && <p className="muted">{textureNote}</p>}
      {textured && images && <p className="muted">Luftbild: SWISSIMAGE © swisstopo; bei Seen teils «Includes material © Planet». Schatten im Bild stammen vom Aufnahmetag.</p>}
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
        {running === "off" && view === "finder" && scene && (
          <>
            {viewText(scene.pointing.azimuthDeg, scene.pointing.elevationDeg, scene.fieldOfView.verticalDeg, scene.pointing.rollDeg)}.{" "}
            {scene.fieldOfView.frame.distortion ? "Die Verzeichnung des Objektivprofils ist hier nicht abgebildet (Sucher: ja). " : ""}
          </>
        )}
        {running !== "off" && "Kamerafahrt; Ziehen beendet sie. "}
        {running === "off" && view === "finder" && !scene && "Für den Sucherblick fehlt die Szene (Standort und Höhendaten prüfen). "}
        {running === "off" && view === "free" && "Ziehen: umsehen, Mausrad: Bildwinkel. "}
        {running === "off" && view === "bird" && "Ziehen: drehen und kippen, Mausrad: Abstand; roter Punkt = Standort. "}
        {light && sun && (
          <>
            Sonne {sun.elevationApparentDeg.toLocaleString("de-CH", { maximumFractionDigits: 1 })}° ({light.phase})
            {moon && <>, Mond {moon.elevationApparentDeg.toLocaleString("de-CH", { maximumFractionDigits: 1 })}°</>}.{" "}
          </>
        )}
        {mesh && mesh.missing > 0 && `${mesh.missing.toLocaleString("de-CH")} Gitterpunkte ohne Höhendaten bleiben leer. `}
        {solids && solids.buildingCount > 0 && `${solids.buildingCount.toLocaleString("de-CH")} Gebäude bis 2 km (${solids.estimatedCount.toLocaleString("de-CH")} mit angenommener Höhe). `}
        {solids && solids.vegetation.length > 0 && "Bewuchs ab 10 m bis 1 km (Stand 2020). "}
        {solids && solids.surface.length > 0 && "Oberfläche (swissSURFACE3D © swisstopo, violett: Gebäude und Bäume nicht getrennt) ab 3 m bis 1 km in Säulen zu 8 m. "}
        {((!obstacles.buildings && !obstacles.vegetation && !obstacles.surface) ||
          (solids && solids.buildingCount === 0 && solids.vegetation.length === 0 && solids.surface.length === 0)) &&
          "Gebäude, Bewuchs und Oberfläche: keine Daten oder ausgeschaltet. "}
        Das Mondlicht ist fest und folgt der Phase nicht.
      </p>
    </div>
  );
}
