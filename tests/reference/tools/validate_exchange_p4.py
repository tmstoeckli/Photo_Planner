#!/usr/bin/env python3
"""Unabhängige Prüfung der Exportbeispiele P4 Etappe 2 (PRJ-002).

Prüft die Dateien in tests/reference/golden/P4-05_exchange/ (vom Rust-Test `exchange_p4` erzeugt und dort auf
Unverändertheit geprüft):

- sample.gpx gegen das offizielle Schema GPX 1.1 (topografix.com), Validierung mit lxml.
- sample.kml gegen das offizielle Schema OGC KML 2.2 (mit Atom und xAL), Validierung mit lxml.
- shapes.gpx und shapes.kml (eigene Linien und Flächen, GEO-002) gegen dieselben Schemas; Spuren, Linie und Ring.
- sample.ics mit einem eigenen Leser nach RFC 5545 (CRLF, Faltung ≤ 75 Byte, Pflichtfelder, UTC-Format,
  Maskierung) und gegen Referenzzeiten, die hier unabhängig aus Ortszeit (zoneinfo, IANA) gerechnet werden.
- sample.csv mit dem csv-Modul: Spalten, UTC ↔ Ortszeit (zoneinfo), LV95 gegen die swisstopo-Näherungsformeln
  (unabhängige Umsetzung, Genauigkeit ≈ 1 m) und gegen die Referenzwerte aus T-01.
- sample.pdf mit einem eigenen Leser: Querverweise, Seitenbaum, Text der Inhaltsströme (WinAnsi = cp1252).
- sample.ppproj.json: Prüfsumme SHA-256 der kanonischen Form unabhängig nachgerechnet.

Ergebnis: tests/reference/golden/P4-05_exchange_validation.json. Aufruf aus dem Projektordner:
    python -I tests/reference/tools/validate_exchange_p4.py
"""

from __future__ import annotations

import csv
import datetime as dt
import hashlib
import io
import json
import math
import re
import sys
from pathlib import Path
from zoneinfo import ZoneInfo

from lxml import etree

ROOT = Path(__file__).resolve().parents[3]
SAMPLES = ROOT / "tests/reference/golden/P4-05_exchange"
SCHEMAS = ROOT / "tests/reference/schemas/p4-exchange"
OUT = ROOT / "tests/reference/golden/P4-05_exchange_validation.json"
ZURICH = ZoneInfo("Europe/Zurich")

results: list[dict] = []


def record(check: str, ok: bool, detail: str) -> None:
    results.append({"check": check, "ok": bool(ok), "detail": detail})
    print(("OK   " if ok else "FAIL ") + check + ": " + detail)


# --------------------------------------------------------------------------------------------- XML-Schemas


class LocalResolver(etree.Resolver):
    """Lädt die Schemas aus dem Projektordner statt aus dem Netz."""

    def resolve(self, url, pubid, context):  # noqa: D401
        name = url.rsplit("/", 1)[-1]
        local = SCHEMAS / name
        if local.exists():
            return self.resolve_filename(str(local), context)
        raise RuntimeError(f"Schema nicht lokal vorhanden: {url}")


def schema(name: str) -> etree.XMLSchema:
    parser = etree.XMLParser(no_network=True, resolve_entities=False)
    parser.resolvers.add(LocalResolver())
    return etree.XMLSchema(etree.parse(str(SCHEMAS / name), parser))


def validate_xml(sample: str, xsd: str) -> etree._ElementTree:
    doc = etree.parse(str(SAMPLES / sample), etree.XMLParser(no_network=True, resolve_entities=False))
    s = schema(xsd)
    ok = s.validate(doc)
    errors = "; ".join(f"Zeile {e.line}: {e.message}" for e in s.error_log)
    record(f"{sample} gegen {xsd}", ok, "gültig" if ok else errors)
    return doc


# --------------------------------------------------------------------------------------------- LV95


def lv95_approx(lat: float, lon: float) -> tuple[float, float]:
    """swisstopo-Näherungsformeln WGS84 → LV95 (Genauigkeit etwa 1 m)."""
    phi = (lat * 3600 - 169028.66) / 10000
    lam = (lon * 3600 - 26782.5) / 10000
    e = (
        2600072.37
        + 211455.93 * lam
        - 10938.51 * lam * phi
        - 0.36 * lam * phi**2
        - 44.54 * lam**3
    )
    n = (
        1200147.07
        + 308807.95 * phi
        + 3745.25 * lam**2
        + 76.63 * phi**2
        - 194.56 * lam**2 * phi
        + 119.79 * phi**3
    )
    return e, n


def check_geo() -> None:
    gpx = validate_xml("sample.gpx", "gpx.xsd")
    ns = {"g": "http://www.topografix.com/GPX/1/1"}
    wpts = gpx.findall("g:wpt", ns)
    eles = [w.findtext("g:ele", namespaces=ns) for w in wpts]
    record(
        "GPX: Wegpunkte und Höhen",
        len(wpts) == 4 and eles == ["858.0", None, "3967.0", None],
        f"{len(wpts)} Wegpunkte, ele = {eles} (ellipsoidische und unbekannte Höhe ohne ele)",
    )
    kml = validate_xml("sample.kml", "ogckml22.xsd")
    kns = {"k": "http://www.opengis.net/kml/2.2"}
    pts = [p.text for p in kml.iterfind(".//k:Point/k:coordinates", kns)]
    first = pts[0].split(",") if pts else []
    record(
        "KML: Reihenfolge Länge,Breite",
        len(pts) == 4 and first == ["7.4396000", "46.9188000"],
        f"{len(pts)} Punkte, erster {pts[0] if pts else '-'}",
    )
    ring = kml.findtext(".//k:Polygon//k:coordinates", namespaces=kns) or ""
    coords = [tuple(map(float, c.split(","))) for c in ring.split()]
    closed = len(coords) > 3 and coords[0] == coords[-1]
    # Fächer: Abstand der Bogenpunkte vom Standort (Kugel, mittlerer Radius) ≈ 60 km.
    lon0, lat0 = coords[0] if coords else (0, 0)
    d = [
        2 * 6371008.8 * math.asin(math.sqrt(
            math.sin(math.radians(la - lat0) / 2) ** 2
            + math.cos(math.radians(lat0)) * math.cos(math.radians(la)) * math.sin(math.radians(lo - lon0) / 2) ** 2
        ))
        for lo, la in coords[1:-1]
    ]
    record(
        "KML: Bildwinkel-Fächer",
        closed and d and all(abs(x - 60000) < 300 for x in d),
        f"geschlossen={closed}, {len(d)} Bogenpunkte, Abstand {min(d):.0f}…{max(d):.0f} m (Kugel; Soll 60 km ± 0,5 %)",
    )


def check_shapes() -> None:
    gpx = validate_xml("shapes.gpx", "gpx.xsd")
    ns = {"g": "http://www.topografix.com/GPX/1/1"}
    tracks = gpx.findall("g:trk", ns)
    pts = [[(p.get("lat"), p.get("lon")) for p in t.iterfind(".//g:trkpt", ns)] for t in tracks]
    record(
        "GPX: Linie und Fläche als Spur",
        [t.findtext("g:type", namespaces=ns) for t in tracks] == ["Linie", "Fläche"]
        and [len(p) for p in pts] == [3, 4] and pts[1][0] == pts[1][-1] and pts[0][0] != pts[0][-1],
        f"{len(tracks)} Spuren mit {[len(p) for p in pts]} Punkten, Fläche geschlossen",
    )
    kml = validate_xml("shapes.kml", "ogckml22.xsd")
    kns = {"k": "http://www.opengis.net/kml/2.2"}
    folder = next(f for f in kml.iterfind(".//k:Folder", kns) if f.findtext("k:name", namespaces=kns) == "Linien und Flächen")
    line = (folder.findtext(".//k:LineString/k:coordinates", namespaces=kns) or "").split()
    ring = (folder.findtext(".//k:LinearRing/k:coordinates", namespaces=kns) or "").split()
    record(
        "KML: Linie und Fläche",
        len(line) == 3 and len(ring) == 4 and ring[0] == ring[-1] and line[0] == "7.4400000,46.9500000",
        f"Linie {len(line)} Punkte, Ring {len(ring)} Punkte, Länge,Breite",
    )


# --------------------------------------------------------------------------------------------- ICS


def ics_unescape(v: str) -> str:
    out, i = [], 0
    while i < len(v):
        c = v[i]
        if c == "\\" and i + 1 < len(v):
            n = v[i + 1]
            out.append({"n": "\n", "N": "\n", "\\": "\\", ";": ";", ",": ","}.get(n, n))
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def read_ics(raw: bytes) -> list[dict]:
    text = raw.decode("utf-8")
    assert text.endswith("\r\n"), "letzte Zeile ohne CRLF"
    physical = text[:-2].split("\r\n")
    assert all("\n" not in l and "\r" not in l for l in physical), "LF ohne CR"
    too_long = [l for l in physical if len(l.encode("utf-8")) > 75]
    assert not too_long, f"{len(too_long)} Zeilen über 75 Byte"
    logical: list[str] = []
    for l in physical:
        if l.startswith((" ", "\t")):
            logical[-1] += l[1:]
        else:
            logical.append(l)
    stack, events, cal = [], [], {}
    for l in logical:
        name, _, value = l.partition(":")
        key = name.split(";")[0].upper()
        if key == "BEGIN":
            stack.append(value)
            if value == "VEVENT":
                events.append({"_alarms": []})
            elif value == "VALARM":
                assert stack[:-1] == ["VCALENDAR", "VEVENT"], "VALARM ausserhalb eines Termins"
                events[-1]["_alarms"].append({})
        elif key == "END":
            assert stack and stack[-1] == value, f"END:{value} passt nicht"
            stack.pop()
        elif stack == ["VCALENDAR"]:
            cal[key] = value
        elif stack == ["VCALENDAR", "VEVENT"]:
            assert key not in events[-1], f"{key} doppelt"
            events[-1][key] = value
        elif stack == ["VCALENDAR", "VEVENT", "VALARM"]:
            events[-1]["_alarms"][-1][key] = value
    assert not stack, "nicht geschlossen"
    assert cal.get("VERSION") == "2.0" and cal.get("PRODID"), "VERSION/PRODID fehlt"
    return events


def utc(s: str) -> dt.datetime:
    assert re.fullmatch(r"\d{8}T\d{6}Z", s), f"kein UTC-Format: {s}"
    return dt.datetime.strptime(s, "%Y%m%dT%H%M%SZ").replace(tzinfo=dt.timezone.utc)


def check_ics() -> None:
    try:
        events = read_ics((SAMPLES / "sample.ics").read_bytes())
    except AssertionError as e:
        record("ICS: Aufbau nach RFC 5545", False, str(e))
        return
    uids = [e.get("UID") for e in events]
    ok = all(e.get("UID") and e.get("DTSTAMP") and e.get("DTSTART") for e in events) and len(set(uids)) == len(uids)
    for e in events:
        utc(e["DTSTAMP"])
        if "DTEND" in e:
            ok &= utc(e["DTEND"]) >= utc(e["DTSTART"])
        if "GEO" in e:
            lat, lon = map(float, e["GEO"].split(";"))
            ok &= -90 <= lat <= 90 and -180 <= lon <= 180
    record("ICS: Aufbau nach RFC 5545", ok, f"{len(events)} Termine, Kennungen eindeutig, Zeiten in UTC, Faltung ≤ 75 Byte")
    # Referenzzeiten: Ortszeit Zürich, unabhängig nach UTC gerechnet.
    ref = {
        "Fotoeinsatz: Gurten, Vollmond": (dt.datetime(2027, 2, 20, 17, 0), dt.datetime(2027, 2, 20, 19, 30)),
        "Mars in Opposition": (dt.datetime(2027, 2, 19, 16, 49, 31), None),
        "Merkurtransit": (dt.datetime(2032, 11, 13, 7, 41, 28), dt.datetime(2032, 11, 13, 12, 7, 48)),
    }
    for e in events:
        summary = ics_unescape(e["SUMMARY"])
        start, end = ref[summary]
        s_ok = utc(e["DTSTART"]) == start.replace(tzinfo=ZURICH).astimezone(dt.timezone.utc)
        e_ok = (end is None and "DTEND" not in e) or (
            end is not None and utc(e["DTEND"]) == end.replace(tzinfo=ZURICH).astimezone(dt.timezone.utc)
        )
        record(f"ICS: «{summary}»", s_ok and e_ok, f"DTSTART {e['DTSTART']} (Soll aus Ortszeit {start:%d.%m.%Y %H:%M:%S})")
    desc = ics_unescape(events[0].get("DESCRIPTION", ""))
    # Alarme (VALARM, RFC 5545 §3.6.6): ACTION:DISPLAY mit DESCRIPTION, TRIGGER als negative Dauer vor Beginn.
    want = {"Fotoeinsatz: Gurten, Vollmond": [1440, 120], "Mars in Opposition": [], "Merkurtransit": [4320]}
    got, a_ok = {}, True
    for e in events:
        mins = []
        for a in e["_alarms"]:
            a_ok &= a.get("ACTION") == "DISPLAY" and bool(a.get("DESCRIPTION"))
            m = re.fullmatch(r"-PT(\d+)M", a.get("TRIGGER", ""))
            a_ok &= m is not None
            if m:
                mins.append(int(m.group(1)))
        got[ics_unescape(e["SUMMARY"])] = mins
    record("ICS: Alarme (VALARM)", a_ok and got == want, f"Minuten vor Beginn: {got}")
    record(
        "ICS: Maskierung",
        "Stativ; Ersatzakku, Stirnlampe" in desc and "Backslash \\ bleibt." in desc and "\n" in desc,
        "Semikolon, Komma, Backslash und Zeilenumbruch nach dem Entfalten wiederhergestellt",
    )


# --------------------------------------------------------------------------------------------- CSV


def check_csv() -> None:
    raw = (SAMPLES / "sample.csv").read_bytes()
    record("CSV: UTF-8 mit BOM, CRLF", raw.startswith(b"\xef\xbb\xbf") and b"\r\n" in raw and b"\n" not in raw.replace(b"\r\n", b""), "ja")
    rows = list(csv.reader(io.StringIO(raw.decode("utf-8-sig"), newline=""), delimiter=";"))
    rows = [r for r in rows if r]
    head = rows[0]
    record("CSV: Spaltentitel", head[1] == "Zeit UTC" and head[2] == "Zeit Ortszeit (Europe/Zurich)" and head[6] == "Ort Ost LV95 [m]", " | ".join(head))
    ok_t, n_t = True, 0
    for r in rows[1:]:
        if r[1]:
            u = dt.datetime.strptime(r[1], "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=dt.timezone.utc)
            loc = dt.datetime.fromisoformat(r[2])
            ok_t &= loc == u and loc.utcoffset() == u.astimezone(ZURICH).utcoffset()
            n_t += 1
    record("CSV: UTC ↔ Ortszeit", ok_t, f"{n_t} Zeiten, Zeitversatz wie zoneinfo (Winter +01:00, Sommer +02:00)")
    worst, n_l = 0.0, 0
    for r in rows[1:]:
        if r[6]:
            e, n = lv95_approx(float(r[4]), float(r[5]))
            worst = max(worst, abs(e - float(r[6])), abs(n - float(r[7])))
            n_l += 1
    record("CSV: LV95 gegen swisstopo-Näherung", worst < 1.5, f"{n_l} Orte, grösste Abweichung {worst:.2f} m (Näherung ≈ 1 m)")
    t01 = json.loads((ROOT / "tests/reference/golden/T-01_lv95.json").read_text(encoding="utf-8"))
    cases = {c["id"]: c for c in t01["cases"]}
    ex = cases["lv95-approx-worked-example"]["lv95"]
    origin = cases["lv95-approx-bern-inverse"]["lv95"]
    by_name = {r[0]: r for r in rows[1:]}
    d1 = max(abs(float(by_name["swisstopo-Rechenbeispiel"][6]) - ex["east"]), abs(float(by_name["swisstopo-Rechenbeispiel"][7]) - ex["north"]))
    d2 = max(abs(float(by_name["LV95-Projektionszentrum"][6]) - origin["east"]), abs(float(by_name["LV95-Projektionszentrum"][7]) - origin["north"]))
    record("CSV: LV95 gegen T-01", d1 < 1.5 and d2 < 1.5, f"Rechenbeispiel {d1:.2f} m, Projektionszentrum {d2:.2f} m (Toleranz 1,5 m)")
    outside = [r for r in rows[1:] if r[0].startswith("ausserhalb")]
    record("CSV: ausserhalb LV95 leer", outside and outside[0][6] == "" and outside[0][7] == "", "Sydney ohne LV95-Werte")


# --------------------------------------------------------------------------------------------- PDF


def check_pdf() -> None:
    pdf = (SAMPLES / "sample.pdf").read_bytes()
    ok = pdf.startswith(b"%PDF-1.4") and pdf.rstrip().endswith(b"%%EOF")
    start = int(re.findall(rb"startxref\s+(\d+)", pdf)[-1])
    m = re.match(rb"xref\s+0 (\d+)\s+", pdf[start:])
    count = int(m.group(1)) if m else 0
    entries = pdf[start + m.end(): start + m.end() + 20 * count] if m else b""
    offsets = [int(entries[i * 20: i * 20 + 10]) for i in range(count)]
    xref_ok = all(pdf[o:].startswith(f"{i} 0 obj".encode()) for i, o in enumerate(offsets) if i > 0)
    record("PDF: Kopf, Querverweise, Ende", ok and xref_ok and count > 5, f"{count - 1} Objekte, alle Querverweise zeigen auf ihr Objekt")
    pages = len(re.findall(rb"/Type /Page\b(?!s)", pdf))
    kids = re.search(rb"/Count (\d+)", pdf)
    record("PDF: Seitenbaum", kids is not None and int(kids.group(1)) == pages and pages >= 2, f"{pages} Seiten")
    text = []
    for s in re.finditer(rb"stream\n(.*?)\nendstream", pdf, re.S):
        body = s.group(1)
        if b"BT" not in body:
            continue
        for lit in re.finditer(rb"\(((?:\\.|[^\\)])*)\) Tj", body):
            raw = re.sub(rb"\\([0-7]{3})", lambda x: bytes([int(x.group(1), 8)]), lit.group(1))
            raw = re.sub(rb"\\(.)", rb"\1", raw)
            text.append(raw.decode("cp1252"))
    joined = " ".join(text)
    want = ["Mond über dem Eiger", "Höhe", "± ° × « » –", "Seite 1 von", "Zeit (MEZ)"]
    missing = [w for w in want if w not in joined]
    record("PDF: Text (WinAnsi)", not missing, "gefunden: " + ", ".join(want) if not missing else "fehlt: " + ", ".join(missing))
    img = re.search(rb"/Subtype /Image /Width (\d+) /Height (\d+)", pdf)
    record("PDF: Bild", img is not None and img.group(1) == b"240" and img.group(2) == b"160", "JPEG 240 × 160 eingebettet (DCTDecode)")


# --------------------------------------------------------------------------------------------- Projekt


def check_project() -> None:
    doc = json.loads((SAMPLES / "sample.ppproj.json").read_text(encoding="utf-8"))
    canonical = json.dumps(doc["project"], sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    digest = hashlib.sha256(canonical.encode("utf-8")).hexdigest()
    record("Projekt: Prüfsumme", digest == doc["sha256"], f"SHA-256 unabhängig gerechnet: {digest[:16]}…")
    fixture = json.loads((ROOT / "tests/contracts/valid/project.with-sessions.v1.json").read_text(encoding="utf-8"))
    record("Projekt: Inhalt = Fixture", doc["project"] == fixture, "project.with-sessions.v1.json unverändert")
    record(
        "Projekt: Hülle",
        doc["format"] == "photoplanner-pro/project-export" and doc["exportVersion"] == 1 and doc["projectSchemaVersion"] == 1,
        f"format={doc['format']}, exportVersion={doc['exportVersion']}, exportedAt={doc['exportedAt']}",
    )


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    check_geo()
    check_shapes()
    check_ics()
    check_csv()
    check_pdf()
    check_project()
    failed = [r for r in results if not r["ok"]]
    OUT.write_text(
        json.dumps(
            {
                "testId": "P4-05",
                "title": "Exportformate PRJ-002: unabhängige Prüfung der Beispiele",
                "tool": "tests/reference/tools/validate_exchange_p4.py",
                "python": sys.version.split()[0],
                "lxml": ".".join(map(str, etree.LXML_VERSION)),
                "libxml2": ".".join(map(str, etree.LIBXML_VERSION)),
                "schemas": sorted(p.name for p in SCHEMAS.glob("*.xsd")),
                "samplesSha256": {
                    p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                    for p in sorted(SAMPLES.iterdir())
                    if p.is_file()
                },
                "results": results,
                "allOk": not failed,
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print(f"{len(results) - len(failed)}/{len(results)} Prüfungen bestanden → {OUT.relative_to(ROOT)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
