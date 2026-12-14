"""Erzeugt tests/reference/golden/T-06_events_horizons.json aus JPL Horizons (AST-001).

Unabhängige Referenz für Ereignisse von Sonne und Mond:
- Auf-/Untergang (Oberrand und Mitte, ohne Refraktion, geometrischer Horizont 0°) und obere Kulmination,
  abgeleitet aus Horizons-Zeitreihen im 1-Minuten-Raster (quadratische Interpolation);
- Beleuchtungsgrad und Phasenwinkel des Mondes (topozentrisch);
- Mondphasen (Differenz der ekliptikalen Längen 0°/90°/180°/270°) und Perigäum/Apogäum (Extrema der
  geozentrischen Entfernung) für 2027, aus geozentrischen Stundenwerten.

Abfrage nur für öffentliche, gerundete Referenzorte. Ausführen (einmalig, Ergebnis wird versioniert):
    python tests/reference/tools/fetch_horizons_t06.py
"""
import datetime as dt
import json
import pathlib
import sys
import time
import urllib.parse
import urllib.request

API = "https://ssd.jpl.nasa.gov/api/horizons.api"
OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "T-06_events_horizons.json"

SITES = {
    "bern": (46.9480, 7.4474, 600.0),
    "kleine-scheidegg": (46.5850, 7.9614, 2110.0),
    "tromso": (69.6492, 18.9553, 50.0),
    "lisboa": (38.7223, -9.1393, 100.0),
    "helsinki": (60.1699, 24.9384, 30.0),
}
DAYS = ["2027-03-20", "2027-06-21", "2027-09-15", "2027-12-21"]
BODIES = {"moon": "301", "sun": "10"}
ILLUMINATION_TIMES = [
    "2027-01-07T12:00:00Z", "2027-02-20T18:00:00Z", "2027-04-06T03:00:00Z", "2027-05-20T22:00:00Z",
    "2027-07-18T08:00:00Z", "2027-08-17T12:00:00Z", "2027-10-02T20:00:00Z", "2027-11-14T06:00:00Z",
]


def jd(iso):
    t = dt.datetime.strptime(iso, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=dt.timezone.utc)
    return 2440587.5 + t.timestamp() / 86400.0


def iso_from_jd(j):
    t = dt.datetime(1970, 1, 1, tzinfo=dt.timezone.utc) + dt.timedelta(days=j - 2440587.5)
    return t.strftime("%Y-%m-%dT%H:%M:%S.") + f"{t.microsecond // 1000:03d}Z"


def query(params):
    base = {"format": "json", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'", "EPHEM_TYPE": "'OBSERVER'",
            "TIME_TYPE": "'UT'", "ANG_FORMAT": "'DEG'", "APPARENT": "'AIRLESS'", "EXTRA_PREC": "'YES'",
            "CSV_FORMAT": "'YES'", "CAL_FORMAT": "'JD'"}
    base.update(params)
    for attempt in range(3):
        try:
            with urllib.request.urlopen(API + "?" + urllib.parse.urlencode(base), timeout=120) as r:
                res = json.load(r)["result"]
            break
        except OSError:
            if attempt == 2:
                raise
            time.sleep(5)
    src = res.split("{source: ")[1].split("}")[0] if "{source: " in res else "unknown"
    head, rest = res.split("$$SOE")
    header = [h.strip() for h in head.strip().splitlines()[-2].split(",")]
    rows = []
    for line in rest.split("$$EOE")[0].strip().splitlines():
        cols = [c.strip() for c in line.split(",")]
        rows.append(dict(zip(header, cols)))
    return src, header, rows


def site_params(site):
    lat, lon, h = SITES[site]
    return {"CENTER": "'coord@399'", "COORD_TYPE": "'GEODETIC'", "SITE_COORD": f"'{lon},{lat},{h / 1000.0}'"}


def jd_of(row):
    for k in ("Date_________JDUT", "Date_JDUT"):
        if k in row:
            return float(row[k])
    raise KeyError(f"JD-Spalte fehlt: {list(row)}")


def lagrange(ts, ys, t, deriv=False):
    """Quadratisches Lagrange-Polynom durch 3 Punkte (Wert oder Ableitung bei t)."""
    (t0, t1, t2), (y0, y1, y2) = ts, ys
    if deriv:
        return (y0 * ((t - t1) + (t - t2)) / ((t0 - t1) * (t0 - t2)) + y1 * ((t - t0) + (t - t2)) / ((t1 - t0) * (t1 - t2))
                + y2 * ((t - t0) + (t - t1)) / ((t2 - t0) * (t2 - t1)))
    return (y0 * (t - t1) * (t - t2) / ((t0 - t1) * (t0 - t2)) + y1 * (t - t0) * (t - t2) / ((t1 - t0) * (t1 - t2))
            + y2 * (t - t0) * (t - t1) / ((t2 - t0) * (t2 - t1)))


def triple(n, i):
    j = min(i, n - 3)
    return slice(j, j + 3)


def root_between(ts, ys, i):
    """Nullstelle zwischen ts[i] und ts[i+1]: linearer Start, Newton auf der Parabel durch 3 Nachbarpunkte."""
    t = ts[i] - ys[i] * (ts[i + 1] - ts[i]) / (ys[i + 1] - ys[i])
    sl = triple(len(ts), i)
    for _ in range(30):
        t -= lagrange(ts[sl], ys[sl], t) / lagrange(ts[sl], ys[sl], t, deriv=True)
    return t


def interp(ts, ys, t, i):
    sl = triple(len(ts), i)
    return lagrange(ts[sl], ys[sl], t)


def crossings(ts, ys, level=0.0):
    """Alle Durchgänge von ys durch level: (Zeit, Richtung +1 steigend / −1 fallend)."""
    zs = [y - level for y in ys]
    out = []
    for i in range(len(ts) - 1):
        a, b = zs[i], zs[i + 1]
        if (a < 0.0) != (b < 0.0):
            out.append((root_between(ts, zs, i), 1 if b > a else -1))
    return out


def day_events(body, site, day):
    start = f"{day} 00:00"
    stop = (dt.date.fromisoformat(day) + dt.timedelta(days=1)).isoformat() + " 00:00"
    params = {"COMMAND": f"'{BODIES[body]}'", "START_TIME": f"'{start}'", "STOP_TIME": f"'{stop}'",
              "STEP_SIZE": "'1 m'", "QUANTITIES": "'4,13'", **site_params(site)}
    src, _, rows = query(params)
    ts = [jd_of(r) for r in rows]
    el = [float(r["Elevation_(a-app)"]) for r in rows]
    az = [float(r["Azimuth_(a-app)"]) for r in rows]
    sd = [float(r["Ang-diam"]) / 2.0 / 3600.0 for r in rows]
    events = []
    for kind, ys in (("center", el), ("upperLimb", [e + s for e, s in zip(el, sd)])):
        for t, d in crossings(ts, ys):
            events.append({"event": ("rise" if d > 0 else "set"), "limb": kind, "utc": iso_from_jd(t), "jdUtc": t})
    # Obere Kulmination: Azimut steigt durch 180° (Körper im Süden, Europa).
    for i in range(len(ts) - 1):
        if az[i] < 180.0 <= az[i + 1] and az[i + 1] - az[i] < 90.0:
            zs = [x - 180.0 for x in az]
            t = root_between(ts, zs, i)
            events.append({"event": "transit", "limb": "center", "utc": iso_from_jd(t), "jdUtc": t,
                           "elevationDeg": interp(ts, el, t, i)})
    events.sort(key=lambda e: e["jdUtc"])
    return src, {"id": f"{body}-{site}-{day}", "body": body, "site": site, "dayUtc": day, "events": events}


def illumination():
    src, header, rows = query({"COMMAND": "'301'", "TLIST": "'" + " ".join(f"{jd(t):.9f}" for t in ILLUMINATION_TIMES) + "'",
                               "TLIST_TYPE": "'JD'", "QUANTITIES": "'10,24'", **site_params("bern")})
    out = []
    for t, r in zip(ILLUMINATION_TIMES, rows):
        out.append({"utc": t, "site": "bern", "illuminatedFraction": float(r["Illu%"]) / 100.0,
                    "phaseAngleDeg": float(r["S-T-O"])})
    return src, out


def geocentric_year():
    params = {"CENTER": "'500@399'", "START_TIME": "'2027-01-01 00:00'", "STOP_TIME": "'2028-01-02 00:00'", "STEP_SIZE": "'1 h'"}
    src_m, _, moon = query({"COMMAND": "'301'", "QUANTITIES": "'20,31'", **params})
    src_s, _, sun = query({"COMMAND": "'10'", "QUANTITIES": "'31'", **params})
    ts = [jd_of(r) for r in moon]
    dist_km = [float(r["delta"]) * 149_597_870.700 for r in moon]
    rate = [float(r["deldot"]) for r in moon]
    lam_m = [float(r["ObsEcLon"]) for r in moon]
    lam_s = [float(r["ObsEcLon"]) for r in sun]
    extremes = []
    for t, d in crossings(ts, rate):
        i = max(k for k in range(len(ts)) if ts[k] <= t)
        dkm = interp(ts, dist_km, t, i)
        extremes.append({"event": "perigee" if d > 0 else "apogee", "utc": iso_from_jd(t), "jdUtc": t, "distanceKm": dkm})
    # Elongation in ekliptikaler Länge, stetig gemacht.
    elong, prev, off = [], None, 0.0
    for a, b in zip(lam_m, lam_s):
        e = (a - b) % 360.0
        if prev is not None and e + off - prev < -180.0:
            off += 360.0
        elong.append(e + off)
        prev = e + off
    phases = []
    names = {0: "newMoon", 1: "firstQuarter", 2: "fullMoon", 3: "lastQuarter"}
    lo, hi = int(elong[0] // 90.0), int(elong[-1] // 90.0)
    for k in range(lo + 1, hi + 1):
        for t, _ in crossings(ts, elong, level=90.0 * k):
            phases.append({"event": names[k % 4], "utc": iso_from_jd(t), "jdUtc": t})
    return sorted({src_m, src_s}), extremes, sorted(phases, key=lambda p: p["jdUtc"])


def main():
    sources, days = set(), []
    for body in BODIES:
        for site in SITES:
            for day in DAYS:
                src, d = day_events(body, site, day)
                sources.add(src)
                days.append(d)
                print(d["id"], len(d["events"]), "Ereignisse", file=sys.stderr)
    src, illum = illumination()
    sources.add(src)
    srcs, extremes, phases = geocentric_year()
    sources.update(srcs)
    doc = {
        "testId": "T-06",
        "requirement": "AST-001",
        "title": "Sonne/Mond: Auf-/Untergang, Kulmination, Beleuchtung, Mondphasen, Perigäum/Apogäum",
        "source": {
            "service": "NASA/JPL Horizons API (https://ssd.jpl.nasa.gov/api/horizons.api)",
            "ephemerides": sorted(sources),
            "retrievedAtUtc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "settings": "EPHEM_TYPE=OBSERVER, TIME_TYPE=UT, APPARENT=AIRLESS, EXTRA_PREC=YES; Orte COORD_TYPE=GEODETIC (Höhe über WGS84), geozentrisch CENTER=500@399",
            "derivation": "Ereigniszeiten aus Horizons-Zeitreihen (1 min bzw. 1 h) mit quadratischer Interpolation abgeleitet (dieses Skript). "
                          "rise/set: Elevation ohne Refraktion (Mitte) bzw. Elevation + halber Winkeldurchmesser (Oberrand) = 0°. "
                          "transit: Azimut = 180°. Mondphasen: ekliptikale Länge (ObsEcLon, Ekliptik des Datums) Mond − Sonne = 0/90/180/270°. "
                          "Perigäum/Apogäum: Nullstelle von deldot (geozentrische Entfernungsänderung).",
            "note": "Zukünftige Zeitpunkte verwenden in Horizons vorhergesagte Erdorientierungsparameter (UT1).",
        },
        "sites": {k: {"latitudeDeg": v[0], "longitudeDeg": v[1], "ellipsoidalHeightM": v[2]} for k, v in SITES.items()},
        "days": days,
        "illumination": illum,
        "lunarDistanceExtremes": extremes,
        "lunarPhases": phases,
    }
    OUT.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    n = sum(len(d["events"]) for d in days)
    print(f"{n} Tagesereignisse, {len(illum)} Beleuchtungen, {len(extremes)} Extrema, {len(phases)} Phasen → {OUT}")


if __name__ == "__main__":
    sys.exit(main())
