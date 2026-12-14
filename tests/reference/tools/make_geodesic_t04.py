"""Erzeugt tests/reference/golden/T-04_geodesic.json aus GeographicLib (C. F. F. Karney).

Unabhängige Referenz für GEO-003 (geodätische Messungen). GeographicLib löst die geodätische
Hauptaufgabe nach Karney (2013) auf Rundungsfehlergenauigkeit; der Rust-Kern verwendet ein anderes
Verfahren (Vincenty 1975). Schrägdistanz und Höhenwinkel folgen hier aus den geschlossenen
Formeln für ECEF und das lokale Horizontsystem (die Python-Fassung von GeographicLib enthält
keine Geocentric-Klasse); der Rust-Kern rechnet sie mit eigenem Code in `pp-core`. Ausführen (einmalig, Ergebnis wird versioniert):

    python -m pip install geographiclib==2.1
    python tests/reference/tools/make_geodesic_t04.py
"""
import json
import math
import pathlib

import geographiclib
from geographiclib.geodesic import Geodesic

OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "T-04_geodesic.json"

# (Name, Punkt 1 (Breite °, Länge °, Höhe über Ellipsoid m), Punkt 2). Öffentliche, gerundete Orte.
CASES = [
    ("identisch", (46.6122, 7.9416, 2230.0), (46.6122, 7.9416, 2230.0)),
    ("10 m nach Norden", (46.6122, 7.9416, 2230.0), (46.61229, 7.9416, 2231.0)),
    ("Männlichen → Eiger", (46.6122, 7.9416, 2230.0), (46.5776, 8.0053, 3967.0)),
    ("Männlichen → Mönch", (46.6122, 7.9416, 2230.0), (46.5585, 7.9974, 4107.0)),
    ("Männlichen → Jungfrau", (46.6122, 7.9416, 2230.0), (46.5367, 7.9625, 4158.0)),
    ("Bern → Säntis", (46.9480, 7.4474, 540.0), (47.2493, 9.3433, 2502.0)),
    ("Zürich → Genf", (47.3769, 8.5417, 408.0), (46.2044, 6.1432, 375.0)),
    ("Ost-West auf 46.5° N", (46.5, 6.0, 0.0), (46.5, 10.0, 0.0)),
    ("Nord-Süd auf 8° O", (45.0, 8.0, 0.0), (48.0, 8.0, 0.0)),
    ("Lissabon → Helsinki", (38.7223, -9.1393, 100.0), (60.1699, 24.9384, 30.0)),
    ("über den Nullmeridian", (51.5072, -0.1276, 20.0), (48.8566, 2.3522, 35.0)),
    ("Tromsø → Heraklion", (69.6492, 18.9553, 50.0), (35.3387, 25.1442, 50.0)),
    ("Spitzbergen, hohe Breite", (78.2232, 15.6267, 10.0), (79.0, 30.0, 0.0)),
    ("Südwärts über 180 km", (47.0, 8.0, 500.0), (45.4, 8.3, 500.0)),
]


A = Geodesic.WGS84.a
F = Geodesic.WGS84.f
E2 = F * (2 - F)


def ecef(lat, lon, h):
    la, lo = math.radians(lat), math.radians(lon)
    n = A / math.sqrt(1 - E2 * math.sin(la) ** 2)
    return ((n + h) * math.cos(la) * math.cos(lo), (n + h) * math.cos(la) * math.sin(lo), (n * (1 - E2) + h) * math.sin(la))


def enu(origin, d):
    la, lo = math.radians(origin[0]), math.radians(origin[1])
    e = -math.sin(lo) * d[0] + math.cos(lo) * d[1]
    n = -math.sin(la) * math.cos(lo) * d[0] - math.sin(la) * math.sin(lo) * d[1] + math.cos(la) * d[2]
    u = math.cos(la) * math.cos(lo) * d[0] + math.cos(la) * math.sin(lo) * d[1] + math.sin(la) * d[2]
    return e, n, u


def case(name, p1, p2):
    g = Geodesic.WGS84.Inverse(p1[0], p1[1], p2[0], p2[1])
    a = ecef(*p1)
    b = ecef(*p2)
    slant = math.dist(a, b)
    x, y, z = enu(p1, [bi - ai for ai, bi in zip(a, b)])
    elevation = math.degrees(math.atan2(z, math.hypot(x, y))) if slant > 0 else 0.0
    return {
        "name": name,
        "from": {"latitudeDeg": p1[0], "longitudeDeg": p1[1], "heightM": p1[2]},
        "to": {"latitudeDeg": p2[0], "longitudeDeg": p2[1], "heightM": p2[2]},
        "expected": {
            "geodesicDistanceM": g["s12"],
            "azimuthDeg": g["azi1"] % 360.0,
            "reverseAzimuthDeg": g["azi2"] % 360.0,
            "heightDifferenceM": p2[2] - p1[2],
            "slantDistanceM": slant,
            "elevationGeometricDeg": elevation,
        },
    }


def main():
    doc = {
        "testId": "T-04",
        "title": "Geodätische Messungen auf dem WGS84-Ellipsoid (GEO-003)",
        "source": f"GeographicLib {geographiclib.__version__} (Python), Geodesic.WGS84.Inverse; ECEF/ENU nach geschlossenen Formeln",
        "conventions": {
            "geodesicDistanceM": "Länge der Geodäte auf dem Ellipsoid (Höhen ignoriert), m",
            "azimuthDeg": "Azimut der Geodäte am Startpunkt, ab Nord im Uhrzeigersinn, 0…360°",
            "reverseAzimuthDeg": "Azimut der Geodäte am Endpunkt (Vorwärtsrichtung), 0…360°",
            "heightDifferenceM": "Höhe Ziel − Höhe Start (ellipsoidisch), m",
            "slantDistanceM": "Gerade Verbindung im Raum (ECEF), m",
            "elevationGeometricDeg": "Höhenwinkel im lokalen Horizontsystem des Startpunkts, ohne Refraktion, °",
        },
        "cases": [case(*c) for c in CASES],
    }
    OUT.write_text(json.dumps(doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{len(doc['cases'])} Fälle → {OUT}")


if __name__ == "__main__":
    main()
