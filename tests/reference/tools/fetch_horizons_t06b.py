"""Erzeugt tests/reference/golden/T-06b_twilight_horizons.json aus JPL Horizons (AST-002).

Unabhängige Referenz für Sonnenhöhen-Durchgänge (Dämmerung, goldene/blaue Stunde, frei gewählte Höhen)
und den Sonnenhöchststand: Höhe des Sonnenmittelpunkts ohne Refraktion (Horizons APPARENT=AIRLESS)
im 1-Minuten-Raster, Durchgänge und Maximum per quadratischer Interpolation.

Orte und Tage wie T-06 (öffentliche, gerundete Referenzorte). Ausführen (einmalig, Ergebnis wird versioniert):
    python tests/reference/tools/fetch_horizons_t06b.py
"""
import datetime as dt
import json
import pathlib
import sys

from fetch_horizons_t06 import DAYS, SITES, crossings, iso_from_jd, jd_of, interp, query, site_params

OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "T-06b_twilight_horizons.json"
# Schwellen der Mittelpunktshöhe ohne Refraktion [°]: astronomisch, nautisch, bürgerlich, blau/golden, Auf-/Untergang (−50′), golden, frei.
LEVELS = [-18.0, -12.0, -6.0, -4.0, -50.0 / 60.0, 6.0, 10.0]


def day(site, day_utc):
    start = f"{day_utc} 00:00"
    stop = (dt.date.fromisoformat(day_utc) + dt.timedelta(days=1)).isoformat() + " 00:00"
    src, _, rows = query({"COMMAND": "'10'", "START_TIME": f"'{start}'", "STOP_TIME": f"'{stop}'",
                          "STEP_SIZE": "'1 m'", "QUANTITIES": "'4'", **site_params(site)})
    ts = [jd_of(r) for r in rows]
    el = [float(r["Elevation_(a-app)"]) for r in rows]
    events = []
    for level in LEVELS:
        for t, d in crossings(ts, el, level=level):
            events.append({"levelDeg": level, "rising": d > 0, "utc": iso_from_jd(t), "jdUtc": t})
    events.sort(key=lambda e: e["jdUtc"])
    # Höchststand: Nullstelle der diskreten Ableitung (Vorzeichenwechsel + → −).
    slope = [el[i + 1] - el[i - 1] for i in range(1, len(el) - 1)]
    maxima = []
    for t, d in crossings(ts[1:-1], slope):
        if d < 0:
            i = max(k for k in range(len(ts)) if ts[k] <= t)
            maxima.append({"utc": iso_from_jd(t), "jdUtc": t, "elevationDeg": interp(ts, el, t, i)})
    return src, {"id": f"sun-{site}-{day_utc}", "site": site, "dayUtc": day_utc,
                 "minElevationDeg": min(el), "maxElevationDeg": max(el), "events": events, "maxima": maxima}


def main():
    sources, days = set(), []
    for site in SITES:
        for d in DAYS:
            src, rec = day(site, d)
            sources.add(src)
            days.append(rec)
            print(rec["id"], len(rec["events"]), "Durchgänge", file=sys.stderr)
    doc = {
        "testId": "T-06b",
        "requirement": "AST-002",
        "title": "Sonne: Dämmerungsschwellen, goldene/blaue Stunde, freie Höhen, Höchststand",
        "source": {
            "service": "NASA/JPL Horizons API (https://ssd.jpl.nasa.gov/api/horizons.api)",
            "ephemerides": sorted(sources),
            "retrievedAtUtc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "settings": "EPHEM_TYPE=OBSERVER, TIME_TYPE=UT, APPARENT=AIRLESS, EXTRA_PREC=YES, STEP_SIZE=1 m, "
                        "COORD_TYPE=GEODETIC (Höhe über WGS84)",
            "derivation": "Durchgänge der Mittelpunktshöhe ohne Refraktion durch die Schwellen levelsDeg sowie Maximum "
                          "der Höhe, aus der 1-Minuten-Reihe mit quadratischer Interpolation (dieses Skript).",
            "note": "Zukünftige Zeitpunkte verwenden in Horizons vorhergesagte Erdorientierungsparameter (UT1).",
        },
        "levelsDeg": LEVELS,
        "sites": {k: {"latitudeDeg": v[0], "longitudeDeg": v[1], "ellipsoidalHeightM": v[2]} for k, v in SITES.items()},
        "days": days,
    }
    OUT.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    n = sum(len(d["events"]) for d in days)
    print(f"{n} Durchgänge, {sum(len(d['maxima']) for d in days)} Höchststände → {OUT}")


if __name__ == "__main__":
    sys.exit(main())
