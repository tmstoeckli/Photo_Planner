"""Erzeugt tests/reference/golden/T-03_sun_moon_horizons.json aus JPL Horizons.

Unabhängige Referenz für T-03 / Gate B. Abfrage nur für öffentliche Referenzorte.
Ausführen (einmalig, Ergebnis wird versioniert):  python tests/reference/tools/fetch_horizons_t03.py
"""
import datetime as dt
import json
import pathlib
import sys
import urllib.parse
import urllib.request

API = "https://ssd.jpl.nasa.gov/api/horizons.api"
OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "T-03_sun_moon_horizons.json"

# Referenzorte: Breite, Länge (WGS84, Grad), Höhe über dem Ellipsoid (m). Gerundet, öffentlich.
SITES = {
    "kleine-scheidegg": (46.5850, 7.9614, 2110.0),
    "bern": (46.9480, 7.4474, 600.0),
    "tromso": (69.6492, 18.9553, 50.0),
    "lisboa": (38.7223, -9.1393, 100.0),
    "heraklion": (35.3387, 25.1442, 50.0),
    "helsinki": (60.1699, 24.9384, 30.0),
}
TIMES = [
    "2001-03-15T21:00:00Z", "2010-07-04T03:30:00Z", "2018-01-31T13:30:00Z", "2024-04-08T18:00:00Z",
    "2026-12-14T00:00:00Z", "2027-09-15T20:15:00Z", "2030-06-21T02:00:00Z", "2035-11-11T17:45:00Z",
]
BODIES = {"moon": "301", "sun": "10"}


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


def case(body, site, t, r):
    return {
        "id": f"{body}-{site}-{t[:16]}", "body": body, "site": site, "utc": t,
        "raOfDateDeg": float(r["R.A.__(a-app)"]), "decOfDateDeg": float(r["DEC___(a-app)"]),
        "azimuthDeg": float(r["Azimuth_(a-app)"]), "elevationDeg": float(r["Elevation_(a-app)"]),
        "angularDiameterArcsec": float(r["Ang-diam"]), "distanceAu": float(r["delta"]),
    }


def main():
    cases, sources = [], set()
    for body in BODIES:
        for site in SITES:
            src, rows = query(body, site, TIMES, "2,4,13,20")
            sources.add(src)
            cases += [case(body, site, t, r) for t, r in zip(TIMES, rows)]
    # Horizontnahe Mondfälle: stündliche Abtastung an der Kleinen Scheidegg, |Elevation| < 6°
    scan = [(dt.datetime(2027, 9, 15, tzinfo=dt.timezone.utc) + dt.timedelta(minutes=20 * k)).strftime("%Y-%m-%dT%H:%M:%SZ") for k in range(72)]
    src, rows = query("moon", "kleine-scheidegg", scan, "2,4,13,20")
    for t, r in zip(scan, rows):
        if abs(float(r["Elevation_(a-app)"])) < 6.0:
            c = case("moon", "kleine-scheidegg", t, r)
            c["id"] = "moon-horizon-" + c["id"][5:]
            cases.append(c)
    doc = {
        "testId": "T-03",
        "goldenCase": "GC-03",
        "title": "Sonne/Mond: topozentrisch scheinbares Azimut/Elevation ohne Refraktion",
        "source": {
            "service": "NASA/JPL Horizons API (https://ssd.jpl.nasa.gov/api/horizons.api)",
            "ephemerides": sorted(sources),
            "retrievedAtUtc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "settings": "EPHEM_TYPE=OBSERVER, COORD_TYPE=GEODETIC (Höhe über WGS84-Ellipsoid), TIME_TYPE=UT (=UTC ab 1972), QUANTITIES=2,4,13,20, APPARENT=AIRLESS, EXTRA_PREC=YES",
            "columns": "raOfDateDeg/decOfDateDeg: topozentrisch scheinbar, wahrer Äquator und Äquinoktium des Datums; azimuthDeg/elevationDeg: scheinbar, ohne Refraktion",
            "note": "Azimut von Nord über Ost. 'Apparent' = Lichtlaufzeit, Aberration, Präzession/Nutation; ohne Refraktion. Zukünftige Zeitpunkte verwenden in Horizons vorhergesagte Erdorientierungsparameter.",
        },
        "sites": {k: {"latitudeDeg": v[0], "longitudeDeg": v[1], "ellipsoidalHeightM": v[2]} for k, v in SITES.items()},
        "cases": cases,
    }
    OUT.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(cases)} Fälle geschrieben nach {OUT} (Quellen: {sorted(sources)})")


if __name__ == "__main__":
    sys.exit(main())
