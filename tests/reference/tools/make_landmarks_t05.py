"""Erzeugt tests/reference/golden/T-05_viewfinder_landmarks.json (VIS-001, Referenzlandmarken).

Unabhängige Rechnung der Lage von Eiger, Mönch und Jungfrau im Sucher, vom Männlichen aus:
Richtung über ECEF/ENU (geschlossene Formeln), terrestrische Refraktion k·s/(2R) mit dem Gausschen
Krümmungsradius, Lochkamera-Projektion mit Roll. Der Rust-Kern rechnet dasselbe mit eigenem Code
(`pp_viewfinder::direction_to`, `pp_photo::CameraPointing::project`); die Geodäte prüft T-04 gegen
GeographicLib. Gipfelkoordinaten: gerundete Werte aus der Landeskarte (swisstopo), Höhen ü. M.
Die Höhen werden hier wie im Kern ellipsoidisch gerechnet (Bezug für beide Seiten gleich).

    python tests/reference/tools/make_landmarks_t05.py
"""
import json
import math
import pathlib

OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "T-05_viewfinder_landmarks.json"

A = 6378137.0
F = 1 / 298.257223563
E2 = F * (2 - F)
K = 0.13

CAMERA = {"name": "Männlichen", "latitudeDeg": 46.6122, "longitudeDeg": 7.9416, "heightM": 2231.6}
LANDMARKS = [
    {"name": "Eiger", "latitudeDeg": 46.5775, "longitudeDeg": 8.0053, "heightM": 3967.0},
    {"name": "Mönch", "latitudeDeg": 46.5589, "longitudeDeg": 7.9972, "heightM": 4107.0},
    {"name": "Jungfrau", "latitudeDeg": 46.5364, "longitudeDeg": 7.9625, "heightM": 4158.0},
]
# Kameras: Sensor 36 × 24 mm (Querformat); Achse auf den Mönch, Brennweite und Roll variieren.
SETUPS = [
    {"focalLengthMm": 24.0, "rollDeg": 0.0},
    {"focalLengthMm": 35.0, "rollDeg": 0.0},
    {"focalLengthMm": 24.0, "rollDeg": 5.0},
    {"focalLengthMm": 200.0, "rollDeg": 0.0},
]
SENSOR = (36.0, 24.0)


def ecef(lat, lon, h):
    la, lo = math.radians(lat), math.radians(lon)
    n = A / math.sqrt(1 - E2 * math.sin(la) ** 2)
    return ((n + h) * math.cos(la) * math.cos(lo), (n + h) * math.cos(la) * math.sin(lo), (n * (1 - E2) + h) * math.sin(la))


def gaussian_radius(lat):
    s2 = math.sin(math.radians(lat)) ** 2
    w2 = 1 - E2 * s2
    return math.sqrt((A * (1 - E2) / w2 ** 1.5) * (A / math.sqrt(w2)))


def direction(cam, p):
    a = ecef(cam["latitudeDeg"], cam["longitudeDeg"], cam["heightM"])
    b = ecef(p["latitudeDeg"], p["longitudeDeg"], p["heightM"])
    d = [bi - ai for ai, bi in zip(a, b)]
    la, lo = math.radians(cam["latitudeDeg"]), math.radians(cam["longitudeDeg"])
    e = -math.sin(lo) * d[0] + math.cos(lo) * d[1]
    n = -math.sin(la) * math.cos(lo) * d[0] - math.sin(la) * math.sin(lo) * d[1] + math.cos(la) * d[2]
    u = math.cos(la) * math.cos(lo) * d[0] + math.cos(la) * math.sin(lo) * d[1] + math.sin(la) * d[2]
    horizontal = math.hypot(e, n)
    az = math.degrees(math.atan2(e, n)) % 360
    el = math.degrees(math.atan2(u, horizontal)) + math.degrees(K * horizontal / (2 * gaussian_radius(cam["latitudeDeg"])))
    return az, el


def unit(az, el):
    a, e = math.radians(az), math.radians(el)
    return (math.sin(a) * math.cos(e), math.cos(a) * math.cos(e), math.sin(e))


def project(axis_az, axis_el, roll, f, az, el):
    """Lochkamera: Achse (axis_az, axis_el), Roll positiv = Kamera im Uhrzeigersinn (von hinten)."""
    fwd = unit(axis_az, axis_el)
    # Rechts = horizontal, senkrecht zur Achse; oben = rechts × vorne (rechtshändig).
    a = math.radians(axis_az)
    right = (math.cos(a), -math.sin(a), 0.0)
    up = (right[1] * fwd[2] - right[2] * fwd[1], right[2] * fwd[0] - right[0] * fwd[2], right[0] * fwd[1] - right[1] * fwd[0])
    r = math.radians(roll)
    right_r = tuple(rc * math.cos(r) - uc * math.sin(r) for rc, uc in zip(right, up))
    up_r = tuple(uc * math.cos(r) + rc * math.sin(r) for rc, uc in zip(right, up))
    d = unit(az, el)
    z = sum(x * y for x, y in zip(d, fwd))
    x_mm = f * sum(x * y for x, y in zip(d, right_r)) / z
    y_mm = f * sum(x * y for x, y in zip(d, up_r)) / z
    return x_mm, y_mm


def main():
    dirs = {lm["name"]: direction(CAMERA, lm) for lm in LANDMARKS}
    axis_az, axis_el = dirs["Mönch"]
    cases = []
    for s in SETUPS:
        for lm in LANDMARKS:
            az, el = dirs[lm["name"]]
            x, y = project(axis_az, axis_el, s["rollDeg"], s["focalLengthMm"], az, el)
            cases.append({
                "landmark": lm["name"],
                "focalLengthMm": s["focalLengthMm"],
                "rollDeg": s["rollDeg"],
                "expected": {
                    "azimuthDeg": az,
                    "elevationApparentDeg": el,
                    "xMm": x,
                    "yMm": y,
                    "u": x / (SENSOR[0] / 2),
                    "v": y / (SENSOR[1] / 2),
                    "inFrame": abs(x) <= SENSOR[0] / 2 and abs(y) <= SENSOR[1] / 2,
                },
            })
    doc = {
        "testId": "T-05",
        "title": "Referenzlandmarken im Sucher: Eiger, Mönch, Jungfrau vom Männlichen (VIS-001)",
        "source": "Unabhängige Python-Rechnung (dieses Skript); Gipfelkoordinaten gerundet nach Landeskarte swisstopo",
        "refractionCoefficient": K,
        "sensorMm": {"width": SENSOR[0], "height": SENSOR[1]},
        "camera": CAMERA,
        "landmarks": LANDMARKS,
        "pointing": {"target": "Mönch", "azimuthDeg": axis_az, "elevationDeg": axis_el},
        "cases": cases,
    }
    OUT.write_text(json.dumps(doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{len(cases)} Fälle → {OUT}")
    for c in cases:
        e = c["expected"]
        print(f"  {c['landmark']:9} f={c['focalLengthMm']:5.0f} roll={c['rollDeg']:3.0f}  az={e['azimuthDeg']:8.4f} el={e['elevationApparentDeg']:7.4f}  x={e['xMm']:8.3f} y={e['yMm']:8.3f} im Bild={e['inFrame']}")


if __name__ == "__main__":
    main()
