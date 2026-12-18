"""Holt Stichproben von JPL Horizons (DE441) um Planetenereignisse für die Referenz P4-02 (AST-003).

Schreibt die Rohdaten nach tests/reference/golden/P4-02_planet_events_horizons_raw.json. Die Ereigniszeiten rechnet
danach tests/reference/tools/make_planet_events_p4.py unabhängig (nur Python-Standardbibliothek) aus diesen Rohdaten.
Die Fenster sind grosszügig um die erwarteten Zeitpunkte gelegt; die Lage im Fenster bestimmt allein Horizons.
Freigabe des Downloads durch den Auftraggeber am 2026-12-18 (Register `jpl-horizons-de441`).

Ausführen (einmalig, Ergebnis wird versioniert):  python tests/reference/tools/fetch_horizons_p4_events.py
"""
import datetime as dt
import json
import pathlib
import urllib.parse
import urllib.request

API = "https://ssd.jpl.nasa.gov/api/horizons.api"
OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "P4-02_planet_events_horizons_raw.json"
IDS = {"sun": "10", "moon": "301", "mercury": "199", "venus": "299", "mars": "499", "jupiter": "599", "saturn": "699"}
BERN = (46.9480, 7.4474, 600.0)

# (Name, Körper, Zentrum "geo"/"bern", Beginn, Ende, Schritt, Grössen)
SERIES = [
    # geozentrisch, ekliptikale Länge/Breite des Datums (31) und Elongation (23)
    ("opp-mars", ["mars", "sun"], "geo", "2027-02-17 12:00", "2027-02-21 12:00", "1 h", "31"),
    ("opp-jupiter", ["jupiter", "sun"], "geo", "2027-02-09 00:00", "2027-02-13 00:00", "1 h", "31"),
    ("opp-saturn", ["saturn", "sun"], "geo", "2027-10-16 00:00", "2027-10-20 00:00", "1 h", "31"),
    ("infconj-mercury", ["mercury", "sun"], "geo", "2027-02-16 12:00", "2027-02-20 12:00", "1 h", "31"),
    ("supconj-venus", ["venus", "sun"], "geo", "2027-08-10 00:00", "2027-08-14 00:00", "1 h", "31"),
    ("elong-venus", ["venus"], "geo", "2026-12-28 00:00", "2027-01-10 00:00", "2 h", "23"),
    ("conj-venus-jupiter", ["venus", "jupiter"], "geo", "2027-08-24 00:00", "2027-08-28 00:00", "1 h", "31"),
    ("conj-venus-saturn", ["venus", "saturn"], "geo", "2027-05-05 12:00", "2027-05-09 12:00", "1 h", "31"),
    ("conj-moon-mars", ["moon", "mars"], "geo", "2027-12-29 00:00", "2027-12-30 00:00", "10 m", "31"),
    # topozentrisch Bern, scheinbare RA/Dec des Datums (2) und Entfernung (20), ohne Refraktion
    ("transit-mercury-2019", ["sun", "mercury"], "bern", "2019-11-11 12:20", "2019-11-11 18:20", "1 m", "2,20"),
    # geozentrisch, für den Vergleich mit dem NASA-Katalog (Kontakte vom Erdmittelpunkt)
    ("transit-venus-2012-geo", ["sun", "venus"], "geo", "2012-06-05 21:50", "2012-06-06 05:10", "1 m", "2,20"),
    ("transit-mercury-2019-geo", ["sun", "mercury"], "geo", "2019-11-11 12:20", "2019-11-11 18:20", "1 m", "2,20"),
    ("occ-moon-mercury", ["moon", "mercury"], "bern", "2027-12-28 17:50", "2027-12-28 18:30", "1 m", "2,20"),
    ("sep-moon-venus", ["moon", "venus"], "bern", "2027-03-04 11:30", "2027-03-04 13:30", "1 m", "2,20"),
    ("closest-venus-jupiter", ["venus", "jupiter"], "bern", "2027-08-25 14:00", "2027-08-26 14:00", "1 h", "2,20"),
    ("closest-moon-mars", ["moon", "mars"], "bern", "2027-12-29 09:00", "2027-12-29 15:00", "5 m", "2,20"),
]


def query(body, center, start, stop, step, quantities):
    params = {
        "format": "json", "COMMAND": f"'{IDS[body]}'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
        "EPHEM_TYPE": "'OBSERVER'", "START_TIME": f"'{start}'", "STOP_TIME": f"'{stop}'", "STEP_SIZE": f"'{step}'",
        "TIME_TYPE": "'UT'", "QUANTITIES": f"'{quantities}'", "ANG_FORMAT": "'DEG'", "APPARENT": "'AIRLESS'",
        "EXTRA_PREC": "'YES'", "CSV_FORMAT": "'YES'", "CAL_FORMAT": "'JD'",
    }
    if center == "geo":
        params["CENTER"] = "'500@399'"
    else:
        lat, lon, h = BERN
        params.update({"CENTER": "'coord@399'", "COORD_TYPE": "'GEODETIC'", "SITE_COORD": f"'{lon},{lat},{h / 1000.0}'"})
    with urllib.request.urlopen(API + "?" + urllib.parse.urlencode(params), timeout=60) as r:
        res = json.load(r)["result"]
    src = res.split("{source: ")[1].split("}")[0] if "{source: " in res else "unknown"
    head, rest = res.split("$$SOE")
    header = [h.strip() for h in head.strip().splitlines()[-2].split(",")]
    rows = []
    for line in rest.split("$$EOE")[0].strip().splitlines():
        cols = [c.strip() for c in line.split(",")]
        rows.append(dict(zip(header, cols)))
    return src, header, rows


def main():
    out, sources = {}, set()
    for name, bodies, center, start, stop, step, q in SERIES:
        entry = {"center": center, "start": start, "stop": stop, "step": step, "bodies": {}}
        for body in bodies:
            src, header, rows = query(body, center, start, stop, step, q)
            sources.add(src)
            keep = [k for k in header if k and k not in ("Date_________JDUT", "")]
            entry["bodies"][body] = {
                "jdUt": [float(r["Date_________JDUT"]) for r in rows],
                "columns": {k: [r[k] for r in rows] for k in keep},
            }
        out[name] = entry
    doc = {
        "testId": "P4-02 (Rohdaten)",
        "source": {
            "provider": "NASA/JPL Horizons API", "ephemeris": sorted(sources), "retrieved": dt.date.today().isoformat(),
            "settings": "OBSERVER, Zeit UT (JD), APPARENT=AIRLESS, EXTRA_PREC; geo = Erdmittelpunkt, bern = topozentrisch",
            "register": "jpl-horizons-de441",
        },
        "bern": {"latitudeDeg": BERN[0], "longitudeDeg": BERN[1], "heightM": BERN[2]},
        "series": out,
    }
    OUT.write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    print(f"{len(out)} Reihen -> {OUT}")


if __name__ == "__main__":
    main()
