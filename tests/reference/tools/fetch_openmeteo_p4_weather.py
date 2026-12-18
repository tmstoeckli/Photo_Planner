"""Holt die Wetter-Referenzdaten für P4 Etappe 7 (ADR-0035, Astrowetter) von Open-Meteo.

(Etappe 6, ADR-0034: dieselbe Abfrage ohne Höhenwind 250 hPa, abgelegt unter golden/P4-08_weather/.)

Ablauf wie die App: eine Prognoseabfrage mit allen Modellen (gerundeter Standort Bern 46.948 / 7.4474 -> 46.95 / 7.45)
und die Angaben zu Lauf und Horizont je Modell (meta.json). Ergebnis in tests/reference/golden/P4-09_astroweather/:
forecast_bern.json, models.json, request.txt (die Adresse; ein Test vergleicht sie mit pp_weather::request_url).
Daten: Open-Meteo.com, CC BY 4.0, nichtkommerzielle Nutzung; Modelle MeteoSchweiz ICON, ECMWF IFS, NOAA GFS.
"""
import json
import pathlib
import sys
import time
import urllib.request

OUT = pathlib.Path(__file__).resolve().parents[1] / "golden" / "P4-09_astroweather"
MODELS = ["meteoswiss_icon_ch1", "meteoswiss_icon_ch2", "ecmwf_ifs025", "gfs_global"]
PARAMS = ["temperature_2m", "relative_humidity_2m", "cloud_cover", "cloud_cover_low", "cloud_cover_mid",
          "cloud_cover_high", "precipitation", "wind_speed_10m", "wind_gusts_10m", "visibility",
          "freezing_level_height", "wind_speed_250hPa"]
LEVELS = [1000, 975, 950, 925, 900, 850, 800, 700]


def url(lat, lon):
    v = list(PARAMS)
    for l in LEVELS:
        v += [f"temperature_{l}hPa", f"relative_humidity_{l}hPa", f"geopotential_height_{l}hPa"]
    return (f"https://api.open-meteo.com/v1/forecast?latitude={lat:.2f}&longitude={lon:.2f}&hourly={','.join(v)}"
            f"&models={','.join(MODELS)}&forecast_days=16&timezone=UTC")


def get(u):
    for attempt in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "photoplanner-reference-fetch"}), timeout=60) as r:
                return r.read()
        except Exception as e:  # noqa: BLE001
            print("retry", attempt, e, file=sys.stderr)
            time.sleep(15)
    raise SystemExit("Abruf fehlgeschlagen")


OUT.mkdir(parents=True, exist_ok=True)
u = url(46.948, 7.4474)
(OUT / "request.txt").write_text(u + "\n", encoding="utf-8", newline="\n")
body = get(u)
json.loads(body)
(OUT / "forecast_bern.json").write_bytes(body)
meta = {}
META_IDS = {"gfs_global": "ncep_gfs025"}  # Abrufname -> Name der meta.json
for m in MODELS:
    time.sleep(3)
    d = json.loads(get(f"https://api.open-meteo.com/data/{META_IDS.get(m, m)}/static/meta.json"))
    d.pop("crs_wkt", None)
    meta[META_IDS.get(m, m)] = d
(OUT / "models.json").write_text(json.dumps(meta, indent=1, sort_keys=True) + "\n", encoding="utf-8", newline="\n")
print("ok", len(body), "Byte")
