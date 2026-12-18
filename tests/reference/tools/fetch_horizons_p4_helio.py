"""Heliozentrische Örter der Planeten aus JPL Horizons (DE441) für die Schranke von SOFA `plan94` (Referenz P4-03).

Abtastung alle 61 Tage von 1972 bis 2100 (TDB), Achsen ICRF, Ursprung Sonnenmitte, Einheit au. Der Test
crates/astro/tests/reference_p4_plan94.rs bestimmt daraus den Bahnfehler von plan94 je Planet und leitet die
Richtungsschranke am Himmel ab (Bahnfehler / kleinster Abstand zur Erde).
Freigabe des Downloads (Quelle JPL Horizons, Register `jpl-horizons-de441`) durch den Auftraggeber am 2026-12-18.

Ausführen (einmalig, Ergebnis wird versioniert):  python tests/reference/tools/fetch_horizons_p4_helio.py
"""
import datetime as dt
import json
import pathlib
import urllib.parse
import urllib.request

API = "https://ssd.jpl.nasa.gov/api/horizons.api"
OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "P4-03_planets_heliocentric_horizons.json"
IDS = {"mercury": "199", "venus": "299", "mars": "499", "jupiter": "599", "saturn": "699", "uranus": "799",
       "neptune": "899"}


def query(body):
    params = {
        "format": "json", "COMMAND": f"'{IDS[body]}'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
        "EPHEM_TYPE": "'VECTORS'", "CENTER": "'500@10'", "REF_SYSTEM": "'ICRF'", "REF_PLANE": "'FRAME'",
        "VEC_TABLE": "'1'", "OUT_UNITS": "'AU-D'", "TIME_TYPE": "'TDB'", "START_TIME": "'1972-01-01'",
        "STOP_TIME": "'2100-12-01'", "STEP_SIZE": "'61 d'", "CSV_FORMAT": "'YES'", "VEC_LABELS": "'NO'",
    }
    with urllib.request.urlopen(API + "?" + urllib.parse.urlencode(params), timeout=120) as r:
        res = json.load(r)["result"]
    src = res.split("{source: ")[1].split("}")[0] if "{source: " in res else "unknown"
    rest = res.split("$$SOE")[1].split("$$EOE")[0]
    rows = []
    for line in rest.strip().splitlines():
        c = [x.strip() for x in line.split(",")]
        rows.append([float(c[0]), float(c[2]), float(c[3]), float(c[4])])
    return src, rows


def main():
    data, sources = {}, set()
    for body in IDS:
        src, rows = query(body)
        sources.add(src)
        data[body] = [[round(r[0], 6), round(r[1], 11), round(r[2], 11), round(r[3], 11)] for r in rows]
    doc = {
        "testId": "P4-03",
        "title": "Heliozentrische Örter der Planeten (ICRF, au) alle 61 d 1972–2100 – Schranke für plan94 (AST-003)",
        "source": {"provider": "NASA/JPL Horizons API", "ephemeris": sorted(sources),
                   "retrieved": dt.date.today().isoformat(), "settings": "VECTORS, CENTER 500@10, ICRF, TDB",
                   "register": "jpl-horizons-de441"},
        "columns": ["jdTdb", "x", "y", "z"],
        "planets": data,
    }
    OUT.write_text(json.dumps(doc, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{sum(len(v) for v in data.values())} Zeilen -> {OUT}")


if __name__ == "__main__":
    main()
