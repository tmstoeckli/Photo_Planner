"""Unabhängige Ereigniszeiten für P4-02 (AST-003) aus den Horizons-Rohdaten – nur Python-Standardbibliothek.

Liest tests/reference/golden/P4-02_planet_events_horizons_raw.json (fetch_horizons_p4_events.py) und schreibt
tests/reference/golden/P4-02_planet_events_horizons.json mit:
* Opposition/Konjunktion: Nullstelle der Längendifferenz (geozentrisch, ekliptikal, des Datums) – Lagrange-Interpolation
  4. Ordnung der Reihen, Bisektion auf 0,1 s;
* grösste Elongation: Maximum der Elongation (S-O-T) – Interpolation und Goldener Schnitt;
* topozentrisch Bern: Abstand der Mittelpunkte aus RA/Dec (interpoliert als Einheitsvektor), Halbmesser aus der
  Entfernung mit denselben Radien wie der Kern (Sonne 695 700 km, Mond 1737,4 km, Merkur 2440,53 km); Kontakte,
  Kreuzung eines Winkelabstands und engster Abstand.

Ausführen:  python tests/reference/tools/make_planet_events_p4.py
"""
import datetime as dt
import json
import math
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1] / "golden"
RAW = ROOT / "P4-02_planet_events_horizons_raw.json"
OUT = ROOT / "P4-02_planet_events_horizons.json"
AU_KM = 149_597_870.7
RADIUS_KM = {"sun": 695_700.0, "moon": 1_737.4, "mercury": 2_440.53, "venus": 6_051.8}


def iso(jd):
    t = dt.datetime(1970, 1, 1, tzinfo=dt.timezone.utc) + dt.timedelta(seconds=(jd - 2440587.5) * 86400.0)
    return t.strftime("%Y-%m-%dT%H:%M:%S.") + f"{t.microsecond // 1000:03d}Z"


def lagrange(xs, ys, x, order=4):
    """Interpolation durch `order` benachbarte Stützpunkte (gleichabständig)."""
    n = len(xs)
    h = xs[1] - xs[0]
    i = int((x - xs[0]) / h) - order // 2 + 1
    i = max(0, min(n - order, i))
    total = 0.0
    for j in range(i, i + order):
        w = 1.0
        for k in range(i, i + order):
            if k != j:
                w *= (x - xs[k]) / (xs[j] - xs[k])
        total += w * ys[j]
    return total


def unwrap(values):
    out, off = [values[0]], 0.0
    for a, b in zip(values, values[1:]):
        d = b - a
        if d > 180:
            off -= 360
        elif d < -180:
            off += 360
        out.append(b + off)
    return out


def bisect(f, lo, hi, tol_days=0.1 / 86400.0):
    flo = f(lo)
    while hi - lo > tol_days:
        mid = 0.5 * (lo + hi)
        fm = f(mid)
        if (fm < 0) == (flo < 0):
            lo, flo = mid, fm
        else:
            hi = mid
    return 0.5 * (lo + hi)


def golden_min(f, a, b, tol_days=1.0 / 86400.0):
    r = (math.sqrt(5) - 1) / 2
    c, d = b - r * (b - a), a + r * (b - a)
    fc, fd = f(c), f(d)
    while b - a > tol_days:
        if fc < fd:
            b, d, fd = d, c, fc
            c = b - r * (b - a)
            fc = f(c)
        else:
            a, c, fc = c, d, fd
            d = a + r * (b - a)
            fd = f(d)
    t = 0.5 * (a + b)
    return t, f(t)


def roots(f, xs):
    out = []
    for a, b in zip(xs, xs[1:]):
        if (f(a) < 0) != (f(b) < 0):
            out.append(bisect(f, a, b))
    return out


def wrap180(x):
    return (x + 180.0) % 360.0 - 180.0


def lon_event(series, x, y, target):
    bx, by = series["bodies"][x], series["bodies"][y]
    xs = bx["jdUt"]
    lx = unwrap([float(v) for v in bx["columns"]["ObsEcLon"]])
    ly = unwrap([float(v) for v in by["columns"]["ObsEcLon"]])
    bxl = [float(v) for v in bx["columns"]["ObsEcLat"]]
    byl = [float(v) for v in by["columns"]["ObsEcLat"]]

    def f(t):
        return wrap180(lagrange(xs, lx, t) - lagrange(xs, ly, t) - target)

    inner = xs[2:-2]
    found = roots(f, inner)
    assert len(found) == 1, found
    t = found[0]
    h = 1.0 / 24.0
    rate = abs(f(t + h) - f(t - h)) / (2 * h)
    return {"utc": iso(t), "latitudeDifferenceDeg": lagrange(xs, bxl, t) - lagrange(xs, byl, t),
            "rateDegPerDay": rate}


def topo(series, x, y):
    bx, by = series["bodies"][x], series["bodies"][y]
    xs = bx["jdUt"]

    def vec(b):
        ra = [math.radians(float(v)) for v in b["columns"]["R.A.__(a-app)"]]
        de = [math.radians(float(v)) for v in b["columns"]["DEC___(a-app)"]]
        d = [float(v) for v in b["columns"]["delta"]]
        return ([math.cos(q) * math.cos(p) for p, q in zip(ra, de)],
                [math.cos(q) * math.sin(p) for p, q in zip(ra, de)],
                [math.sin(q) for q in de], d)

    vx, vy = vec(bx), vec(by)

    def at(v, t):
        u = [lagrange(xs, v[k], t) for k in range(3)]
        n = math.sqrt(sum(c * c for c in u))
        return [c / n for c in u], lagrange(xs, v[3], t)

    def sep(t):
        (u, dx), (w, dy) = at(vx, t), at(vy, t)
        c = sum(a * b for a, b in zip(u, w))
        s = math.sqrt(sum((a - b) ** 2 for a, b in zip(u, w)))  # Sehne, stabil für kleine Winkel
        ang = 2 * math.degrees(math.asin(min(1.0, s / 2)))
        rx = math.degrees(math.asin(RADIUS_KM.get(x, 0.0) / (dx * AU_KM)))
        ry = math.degrees(math.asin(RADIUS_KM.get(y, 0.0) / (dy * AU_KM)))
        return ang, rx, ry

    return xs, sep


def main():
    raw = json.loads(RAW.read_text(encoding="utf-8"))
    s = raw["series"]
    ref = {}
    ref["oppositionMars"] = lon_event(s["opp-mars"], "mars", "sun", 180.0)
    ref["oppositionJupiter"] = lon_event(s["opp-jupiter"], "jupiter", "sun", 180.0)
    ref["oppositionSaturn"] = lon_event(s["opp-saturn"], "saturn", "sun", 180.0)
    ref["inferiorConjunctionMercury"] = lon_event(s["infconj-mercury"], "mercury", "sun", 0.0)
    ref["superiorConjunctionVenus"] = lon_event(s["supconj-venus"], "venus", "sun", 0.0)
    ref["conjunctionVenusJupiter"] = lon_event(s["conj-venus-jupiter"], "venus", "jupiter", 0.0)
    ref["conjunctionVenusSaturn"] = lon_event(s["conj-venus-saturn"], "venus", "saturn", 0.0)
    ref["conjunctionMoonMars"] = lon_event(s["conj-moon-mars"], "moon", "mars", 0.0)

    e = s["elong-venus"]["bodies"]["venus"]
    xs, ys = e["jdUt"], [float(v) for v in e["columns"]["S-O-T"]]
    k = max(range(2, len(ys) - 2), key=lambda i: ys[i])
    t, v = golden_min(lambda t: -lagrange(xs, ys, t), xs[k - 1], xs[k + 1], 60.0 / 86400.0)
    ref["greatestElongationVenus"] = {"utc": iso(t), "elongationDeg": -v}

    # Merkurtransit 11.11.2019, Bern
    xs, sep = topo(s["transit-mercury-2019"], "sun", "mercury")
    inner = xs[2:-2]
    tm, sm = golden_min(lambda t: sep(t)[0], inner[0], inner[-1], 0.1 / 86400.0)
    ext = lambda t: sep(t)[0] - (sep(t)[1] + sep(t)[2])
    intl = lambda t: sep(t)[0] - (sep(t)[1] - sep(t)[2])
    c1, c4 = roots(ext, inner)
    c2, c3 = roots(intl, inner)
    ref["transitMercury2019Bern"] = {"I": iso(c1), "II": iso(c2), "Max": iso(tm), "III": iso(c3), "IV": iso(c4),
                                     "minSeparationDeg": sm}

    # Geozentrische Transitkontakte (Vergleich mit dem NASA-Katalog)
    for key, name, planet in [("transitVenus2012Geo", "transit-venus-2012-geo", "venus"),
                              ("transitMercury2019Geo", "transit-mercury-2019-geo", "mercury")]:
        xs, sep = topo(s[name], "sun", planet)
        inner = xs[2:-2]
        tm, sm = golden_min(lambda t: sep(t)[0], inner[0], inner[-1], 0.1 / 86400.0)
        c1, c4 = roots(lambda t: sep(t)[0] - (sep(t)[1] + sep(t)[2]), inner)
        c2, c3 = roots(lambda t: sep(t)[0] - (sep(t)[1] - sep(t)[2]), inner)
        ref[key] = {"I": iso(c1), "II": iso(c2), "Max": iso(tm), "III": iso(c3), "IV": iso(c4), "minSeparationDeg": sm}

    # Mond bedeckt Merkur 28.12.2027, Bern
    xs, sep = topo(s["occ-moon-mercury"], "moon", "mercury")
    inner = xs[2:-2]
    tm, sm = golden_min(lambda t: sep(t)[0], inner[0], inner[-1], 0.1 / 86400.0)
    ext = lambda t: sep(t)[0] - (sep(t)[1] + sep(t)[2])
    intl = lambda t: sep(t)[0] - (sep(t)[1] - sep(t)[2])
    c = {"Max": iso(tm), "minSeparationDeg": sm}
    r_ext, r_int = roots(ext, inner), roots(intl, inner)
    if len(r_ext) == 2:
        c["I"], c["IV"] = iso(r_ext[0]), iso(r_ext[1])
    if len(r_int) == 2:
        c["II"], c["III"] = iso(r_int[0]), iso(r_int[1])
    ref["occultationMoonMercuryBern"] = c

    # Mond–Venus: Abstand 5° unterschritten, Bern
    xs, sep = topo(s["sep-moon-venus"], "moon", "venus")
    r5 = roots(lambda t: sep(t)[0] - 5.0, xs[2:-2])
    h = 60.0 / 86400.0
    ref["separationMoonVenus5Bern"] = {"crossings": [iso(t) for t in r5],
                                       "rateDegPerDay": [abs(sep(t + h)[0] - sep(t - h)[0]) / (2 * h) for t in r5]}

    # Engster Abstand am Standort
    for key, name, a, b in [("closestVenusJupiterBern", "closest-venus-jupiter", "venus", "jupiter"),
                            ("closestMoonMarsBern", "closest-moon-mars", "moon", "mars")]:
        xs, sep = topo(s[name], a, b)
        tm, sm = golden_min(lambda t: sep(t)[0], xs[2], xs[-3], 1.0 / 86400.0)
        ref[key] = {"utc": iso(tm), "separationDeg": sm}

    doc = {
        "testId": "P4-02",
        "title": "Planetenereignisse aus JPL Horizons DE441, unabhängig gerechnet (AST-003)",
        "source": raw["source"],
        "method": "make_planet_events_p4.py: Lagrange-Interpolation 4. Ordnung, Bisektion 0,1 s, Goldener Schnitt",
        "bern": raw["bern"],
        "events": ref,
    }
    OUT.write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    for k, v in ref.items():
        print(k, v)


if __name__ == "__main__":
    main()
