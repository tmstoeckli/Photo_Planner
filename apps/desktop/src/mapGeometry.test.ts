import { describe, expect, it } from "vitest";
import { aimedAzimuthDeg, bearingDeg, coneRing, destination, type MapCone } from "./mapGeometry.ts";
import { withDrag, type DragProps } from "./mapDrag.ts";

const R = 6_371_000;
const rad = (d: number) => (d * Math.PI) / 180;
const deg = (r: number) => (r * 180) / Math.PI;

/** Unabhängige Gegenrechnung: Entfernung (Haversine) und Anfangsrichtung auf der Kugel. */
function distanceAndBearing(from: { latitudeDeg: number; longitudeDeg: number }, to: [number, number]) {
  const [lon2, lat2] = to;
  const p1 = rad(from.latitudeDeg);
  const p2 = rad(lat2);
  const dl = rad(lon2 - from.longitudeDeg);
  const a = Math.sin((p2 - p1) / 2) ** 2 + Math.cos(p1) * Math.cos(p2) * Math.sin(dl / 2) ** 2;
  const distance = 2 * R * Math.asin(Math.sqrt(a));
  const bearing = (deg(Math.atan2(Math.sin(dl) * Math.cos(p2), Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl))) + 360) % 360;
  return { distance, bearing };
}

const cone: MapCone = { origin: { latitudeDeg: 46.6, longitudeDeg: 8.0 }, azimuthDeg: 90, horizontalFovDeg: 40, radiusM: 10_000 };

describe("Sichtkegel auf der Karte", () => {
  it("geht vom Standort aus und kehrt dahin zurück", () => {
    const ring = coneRing(cone);
    expect(ring[0]).toEqual([8.0, 46.6]);
    expect(ring[ring.length - 1]).toEqual([8.0, 46.6]);
    // Bogen alle 2° über 40°: 21 Punkte, dazu Anfang und Ende.
    expect(ring).toHaveLength(23);
  });

  it("liegt mit dem Bogen auf der Reichweite und überspannt genau den Bildwinkel um die Blickrichtung", () => {
    const arc = coneRing(cone).slice(1, -1);
    for (const p of arc) expect(distanceAndBearing(cone.origin, p).distance).toBeCloseTo(10_000, 3);
    expect(distanceAndBearing(cone.origin, arc[0]!).bearing).toBeCloseTo(70, 4);
    expect(distanceAndBearing(cone.origin, arc[10]!).bearing).toBeCloseTo(90, 4);
    expect(distanceAndBearing(cone.origin, arc[20]!).bearing).toBeCloseTo(110, 4);
  });

  it("läuft über den Nordsprung (Blickrichtung 5°, Bildwinkel 30°) ohne Sprung", () => {
    const arc = coneRing({ ...cone, azimuthDeg: 5, horizontalFovDeg: 30 }).slice(1, -1);
    expect(distanceAndBearing(cone.origin, arc[0]!).bearing).toBeCloseTo(350, 4);
    expect(distanceAndBearing(cone.origin, arc[arc.length - 1]!).bearing).toBeCloseTo(20, 4);
    // Die Längen wachsen gleichmässig durch Null: keine Lücke im Umriss.
    const lons = arc.map((p) => p[0]);
    expect(lons.every((v, i) => i === 0 || v > lons[i - 1]!)).toBe(true);
  });

  it("begrenzt unsinnige Bildwinkel", () => {
    expect(coneRing({ ...cone, horizontalFovDeg: 0 }).length).toBeGreaterThanOrEqual(4);
    expect(coneRing({ ...cone, horizontalFovDeg: 500 }).length).toBeLessThan(200);
  });

  it("destination: 111,195 km nach Norden sind 1° Breite", () => {
    const [lon, lat] = destination({ latitudeDeg: 10, longitudeDeg: 20 }, 0, (Math.PI / 180) * R);
    expect(lon).toBeCloseTo(20, 9);
    expect(lat).toBeCloseTo(11, 9);
  });

  it("bearingDeg ist die Umkehrung von destination, auch über den Nordsprung", () => {
    for (const az of [0, 1, 45, 90, 179.5, 270, 359, 5]) {
      const [lon, lat] = destination(cone.origin, az, 8_000);
      expect(bearingDeg(cone.origin, { latitudeDeg: lat, longitudeDeg: lon })).toBeCloseTo(az === 0 ? 0 : az, 6);
    }
    // Unabhängig: rein nach Osten (gleiche Breite, grössere Länge) ist knapp nördlich von 90° (Grosskreis).
    const east = bearingDeg(cone.origin, { latitudeDeg: 46.6, longitudeDeg: 8.1 });
    expect(east).toBeGreaterThan(89.9);
    expect(east).toBeLessThan(90);
    expect(bearingDeg(cone.origin, { latitudeDeg: 46.5, longitudeDeg: 8.0 })).toBeCloseTo(180, 9);
    expect(bearingDeg(cone.origin, { latitudeDeg: 46.6, longitudeDeg: 7.9 })).toBeGreaterThan(270);
  });

  it("beim Ziehen des Griffs dreht der Kegel auf die Richtung des Mauszeigers, sonst nichts", () => {
    const props: DragProps & { cone: MapCone } = { observers: [], targets: [], sightLines: [], cone };
    const to = { latitudeDeg: 46.7, longitudeDeg: 8.0 };
    const [tipLon, tipLat] = destination(cone.origin, cone.azimuthDeg, cone.radiusM);
    const moved = withDrag(props, { kind: "aim", id: "cone", from: { latitudeDeg: tipLat, longitudeDeg: tipLon }, to });
    expect(((moved.cone?.azimuthDeg ?? 0) + 180) % 360 - 180).toBeCloseTo(0, 6); // 0° und 360° sind dieselbe Richtung
    expect(moved.cone?.horizontalFovDeg).toBe(40);
    expect(moved.cone?.radiusM).toBe(10_000);
    // Gefasst in der Fläche des Kegels: der Kegel dreht um den Winkel, den der Zeiger zurücklegt (nicht auf den Zeiger).
    const inside = destination(cone.origin, 80, 4_000); // 10° neben der Achse
    const grabbed = { latitudeDeg: inside[1], longitudeDeg: inside[0] };
    const swung = destination(cone.origin, 50, 4_000); // Zeiger um 30° nach links gewandert
    const turned = withDrag(props, { kind: "aim", id: "cone", from: grabbed, to: { latitudeDeg: swung[1], longitudeDeg: swung[0] } });
    expect(turned.cone?.azimuthDeg).toBeCloseTo(60, 6);
    expect(aimedAzimuthDeg(cone, grabbed, grabbed)).toBeCloseTo(90, 6);
    // über Nord hinweg
    const west = destination(cone.origin, 350, 4_000);
    expect(aimedAzimuthDeg({ ...cone, azimuthDeg: 10 }, { latitudeDeg: swung[1], longitudeDeg: swung[0] }, { latitudeDeg: west[1], longitudeDeg: west[0] })).toBeCloseTo(310, 6);
    expect(withDrag({ ...props, cone: undefined as never }, { kind: "aim", id: "cone", from: to, to }).cone).toBeUndefined();
  });
});
