"""Erzeugt tests/reference/golden/P4-01_planets_horizons.json aus JPL Horizons (DE441).

Unabhängige Referenz für P4 Etappe 1 (AST-003): scheinbare topozentrische Örter, Helligkeit (APmag),
Winkeldurchmesser, Entfernung, Elongation und Phasenwinkel der Planeten Merkur bis Neptun.
Freigabe des Downloads durch den Auftraggeber am 2026-12-18 (Register `jpl-horizons-de441`).
Abfrage nur für öffentliche Referenzorte.

Ausführen (einmalig, Ergebnis wird versioniert):  python tests/reference/tools/fetch_horizons_p4_planets.py
"""
import datetime as dt
import json
import pathlib
import urllib.parse
import urllib.request

API = "https://ssd.jpl.nasa.gov/api/horizons.api"
OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "P4-01_planets_horizons.json"

# Referenzorte: Breite, Länge (WGS84, Grad), Höhe über dem Ellipsoid (m). Gerundet, öffentlich (wie T-03).
SITES = {
    "bern": (46.9480, 7.4474, 600.0),
    "lisboa": (38.7223, -9.1393, 100.0),
}
# Über den ganzen Gültigkeitsbereich der Ephemeride (1900–2100), dichter im Planungszeitraum.
TIMES = [
    "1905-06-01T04:00:00Z", "1931-02-11T22:00:00Z", "1956-09-08T01:30:00Z", "1979-12-24T18:00:00Z",
    "2001-03-15T21:00:00Z", "2010-07-04T03:30:00Z", "2018-01-31T13:30:00Z", "2024-04-08T18:00:00Z",
    "2026-12-14T00:00:00Z", "2027-09-15T20:15:00Z", "2030-06-21T02:00:00Z", "2035-11-11T17:45:00Z",
    "2048-03-03T05:00:00Z", "2063-10-20T23:00:00Z", "2081-08-01T12:00:00Z", "2097-01-15T06:00:00Z",
]
BODIES = {
    "mercury": "199", "venus": "299", "mars": "499", "jupiter": "599",
    "saturn": "699", "uranus": "799", "neptune": "899",
}


def jd(iso):
    t = dt.datetime.strptime(iso, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=dt.timezone.utc)
    return 2440587.5 + t.timestamp() / 86400.0


def query(body, site, tlist, quantities):
    lat, lon, h = SITES[site]
    params = {
        "format": "json", "COMMAND": f"'{BODIES[body]}'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
        "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'coord@399'", "COORD_TYPE": "'GEODETIC'",
        "SITE_COORD": f"'{lon},{lat},{h / 1000.0}'", "TLIST": "'" + " ".join(f"{jd(t):.9f}" for t in tlist) + "'",
        "TLIST_TYPE": "'JD'", "TIME_TYPE": "'UT'", "QUANTITIES": f"'{quantities}'", "ANG_FORMAT": "'DEG'",
        "APPARENT": "'AIRLESS'", "EXTRA_PREC": "'YES'", "CSV_FORMAT": "'YES'",
    }
    with urllib.request.urlopen(API + "?" + urllib.parse.urlencode(params), timeout=60) as r:
        res = json.load(r)["result"]
    src = res.split("{source: ")[1].split("}")[0] if "{source: " in res else "unknown"
    head, rest = res.split("$$SOE")
    header = [h.strip() for h in head.strip().splitlines()[-2].split(",")]
    rows = []
    for line in rest.split("$$EOE")[0].strip().splitlines():
        cols = [c.strip() for c in line.split(",")]
        rows.append(dict(zip(header, cols)))
    return src, rows


def num(r, key):
    v = r.get(key, "n.a.")
    try:
        return float(v)
    except ValueError:
        return None


def case(body, site, t, r):
    return {
        "id": f"{body}-{site}-{t[:16]}", "body": body, "site": site, "utc": t,
        "raOfDateDeg": num(r, "R.A.__(a-app)"), "decOfDateDeg": num(r, "DEC___(a-app)"),
        "azimuthDeg": num(r, "Azimuth_(a-app)"), "elevationDeg": num(r, "Elevation_(a-app)"),
        "magnitude": num(r, "APmag"), "illuminatedPercent": num(r, "Illu%"),
        "angularDiameterArcsec": num(r, "Ang-diam"), "distanceAu": num(r, "delta"),
        "heliocentricDistanceAu": num(r, "r"), "elongationDeg": num(r, "S-O-T"), "phaseAngleDeg": num(r, "S-T-O"),
    }


def main():
    cases, sources = [], set()
    for body in BODIES:
        for site in SITES:
            src, rows = query(body, site, TIMES, "2,4,9,10,13,19,20,23,24")
            sources.add(src)
            cases += [case(body, site, t, r) for t, r in zip(TIMES, rows)]
    out = {
        "testId": "P4-01",
        "title": "Planeten Merkur bis Neptun: scheinbare topozentrische Örter, Helligkeit, Durchmesser (AST-003)",
        "source": {
            "provider": "NASA/JPL Horizons API",
            "ephemeris": sorted(sources),
            "retrieved": dt.date.today().isoformat(),
            "settings": "OBSERVER, topozentrisch geodätisch, APPARENT=AIRLESS, Zeit UT, EXTRA_PREC",
            "register": "jpl-horizons-de441",
        },
        "sites": {k: {"latitudeDeg": v[0], "longitudeDeg": v[1], "heightM": v[2]} for k, v in SITES.items()},
        "cases": cases,
    }
    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{len(cases)} Fälle -> {OUT}")


if __name__ == "__main__":
    main()
