"""Erzeugt tests/reference/golden/P4-07_sky_horizons.json aus JPL Horizons.

Unabhängige Referenz für P4 Etappe 5 (AST-007):
* ISS (Horizons -125544): topozentrische Richtung und Entfernung in Bern zu den höchsten Punkten der mit den
  CelesTrak-Elementen vom 2026-12-18 gerechneten Überflüge (prüft die Kette SGP4 → erdfest → Standort und das
  Altern der Elemente);
* Kometen 2P/Encke, C/2025 A6 (Lemmon), C/2025 B2 (Borisov): astrometrische RA/Dec (ICRF), Δ, r, T-mag
  (prüft Zweikörperbahn und Kette; Störungen sind in Horizons enthalten, in der App nicht);
* Mond: Richtung und Durchmesser in Bern zu gerechneten Kontaktzeiten der Sternbedeckungen und geozentrische
  Entfernung zu Super-/Minimond.

Freigabe der Abfragen durch den Auftraggeber am 2026-12-18 (Register `jpl-horizons-de441`). Nur öffentlicher
Referenzort Bern.

Ausführen (einmalig, Ergebnis wird versioniert):  python tests/reference/tools/fetch_horizons_p4_sky.py
"""
import datetime as dt
import json
import pathlib
import urllib.parse
import urllib.request

API = "https://ssd.jpl.nasa.gov/api/horizons.api"
OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "P4-07_sky_horizons.json"
BERN = (46.9480, 7.4474, 600.0)

ISS_TIMES = [
    "2026-12-18T05:41:30Z", "2026-12-19T04:53:08Z", "2026-12-20T04:04:48Z", "2026-12-21T08:07:33Z",
    "2026-12-23T06:30:51Z", "2026-12-25T06:30:57Z", "2026-12-27T04:54:10Z",
]
COMET_TIMES = [
    "2026-12-18T18:00:00Z", "2027-01-20T18:00:00Z", "2027-02-10T18:00:00Z", "2027-03-15T04:00:00Z",
    "2027-06-18T00:00:00Z", "2027-12-18T00:00:00Z",
]
COMETS = {"2P/Encke": "DES=2P;CAP;NOFRAG", "C/2025 A6 (Lemmon)": "DES=C/2025 A6;CAP;NOFRAG",
          "C/2025 B2 (Borisov)": "DES=C/2025 B2;CAP;NOFRAG"}
# Gerechnete Kontaktzeiten (Verschwinden/Wiedererscheinen) und Abstände (moon_specials, Bern, 2027).
MOON_TOPO_TIMES = [
    "2027-04-10T03:28:42Z", "2027-04-10T04:11:34Z", "2027-08-24T22:51:31Z", "2027-08-24T23:31:55Z",
    "2027-11-14T17:51:14Z", "2027-11-14T18:16:25Z", "2027-12-25T19:03:26Z", "2027-12-25T19:49:01Z",
]
# Zeiten aufsteigend: Horizons liefert die Zeilen sortiert.
MOON_GEO_TIMES = ["2027-01-22T12:17:17Z", "2027-07-04T03:02:07Z", "2027-07-18T15:44:53Z", "2027-08-17T07:28:43Z"]


def jd(iso):
    t = dt.datetime.strptime(iso, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=dt.timezone.utc)
    return 2440587.5 + t.timestamp() / 86400.0


def query(command, tlist, quantities, center="coord@399", extra=None):
    assert tlist == sorted(tlist), "Zeiten müssen aufsteigend sein (Horizons sortiert die Zeilen)"
    params = {
        "format": "json", "COMMAND": f"'{command}'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
        "EPHEM_TYPE": "'OBSERVER'", "CENTER": f"'{center}'",
        "TLIST": "'" + " ".join(f"{jd(t):.9f}" for t in tlist) + "'",
        "TLIST_TYPE": "'JD'", "TIME_TYPE": "'UT'", "QUANTITIES": f"'{quantities}'", "ANG_FORMAT": "'DEG'",
        "APPARENT": "'AIRLESS'", "EXTRA_PREC": "'YES'", "CSV_FORMAT": "'YES'",
    }
    if center == "coord@399":
        lat, lon, h = BERN
        params.update({"COORD_TYPE": "'GEODETIC'", "SITE_COORD": f"'{lon},{lat},{h / 1000.0}'"})
    params.update(extra or {})
    with urllib.request.urlopen(API + "?" + urllib.parse.urlencode(params), timeout=90) as r:
        res = json.load(r)["result"]
    if "$$SOE" not in res:
        raise SystemExit(f"Horizons ohne Daten für {command}:\n{res[:2000]}")
    src = res.split("{source: ")[1].split("}")[0] if "{source: " in res else "unknown"
    head, rest = res.split("$$SOE")
    header = [h.strip() for h in head.strip().splitlines()[-2].split(",")]
    rows = [dict(zip(header, [c.strip() for c in line.split(",")]))
            for line in rest.split("$$EOE")[0].strip().splitlines()]
    return src, rows


def num(r, key):
    try:
        return float(r.get(key, "n.a."))
    except ValueError:
        return None


def main():
    sources = set()
    src, rows = query("-125544", ISS_TIMES, "4,20")
    sources.add(src)
    iss = [{"utc": t, "azimuthDeg": num(r, "Azimuth_(a-app)"), "elevationDeg": num(r, "Elevation_(a-app)"),
            "rangeKm": num(r, "delta") * 149597870.7 if num(r, "delta") is not None else None}
           for t, r in zip(ISS_TIMES, rows)]
    comets = []
    for name, cmd in COMETS.items():
        src, rows = query(cmd, COMET_TIMES, "1,9,19,20")
        sources.add(src)
        comets += [{"designation": name, "utc": t, "raIcrsDeg": num(r, "R.A.___(ICRF)"),
                    "decIcrsDeg": num(r, "DEC____(ICRF)"), "distanceAu": num(r, "delta"),
                    "sunDistanceAu": num(r, "r"), "totalMagnitude": num(r, "T-mag")} for t, r in zip(COMET_TIMES, rows)]
    src, rows = query("301", MOON_TOPO_TIMES, "4,13")
    sources.add(src)
    moon_topo = [{"utc": t, "azimuthDeg": num(r, "Azimuth_(a-app)"), "elevationDeg": num(r, "Elevation_(a-app)"),
                  "angularDiameterArcsec": num(r, "Ang-diam")} for t, r in zip(MOON_TOPO_TIMES, rows)]
    src, rows = query("301", MOON_GEO_TIMES, "20", center="500@399")
    sources.add(src)
    moon_geo = [{"utc": t, "distanceKm": num(r, "delta") * 149597870.7} for t, r in zip(MOON_GEO_TIMES, rows)]
    out = {
        "testId": "P4-07",
        "title": "Satelliten, Kometen, Mond: Referenzen aus JPL Horizons (AST-007)",
        "source": {"provider": "NASA/JPL Horizons API", "ephemeris": sorted(sources),
                   "retrieved": dt.date.today().isoformat(),
                   "settings": "OBSERVER, Bern geodätisch bzw. geozentrisch, APPARENT=AIRLESS, Zeit UT, EXTRA_PREC",
                   "register": "jpl-horizons-de441"},
        "site": {"latitudeDeg": BERN[0], "longitudeDeg": BERN[1], "heightM": BERN[2]},
        "iss": iss, "comets": comets, "moonTopocentric": moon_topo, "moonGeocentric": moon_geo,
    }
    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"ISS {len(iss)}, Kometen {len(comets)}, Mond {len(moon_topo)}+{len(moon_geo)} -> {OUT}")


if __name__ == "__main__":
    main()
