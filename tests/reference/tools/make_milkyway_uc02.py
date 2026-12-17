"""Unabhängige Sollwerte für die Abnahme UC-02 (Milchstrassenbogen, P3 Etappe 10).

Nur Standardbibliothek, eigene Formeln (kein SOFA, kein Code aus dem Projekt):
* Erdrotationswinkel ERA (IAU 2000) und mittlere Sternzeit GMST (IAU 2006, Polynom), UT1 = UTC, TT = UTC + 69,184 s;
* Präzession J2000 → Datum nach IAU 1976 (Lieske: zeta, z, theta); Nutation und Aberration vernachlässigt
  (zusammen < 0,01°);
* galaktisches System: Pol und Ursprung nach Hipparcos (Bd. 1, 1.5.3), Sgr A* nach Reid & Brunthaler 2004;
* Sonne nach Meeus, Kap. 25 (niedrige Genauigkeit, ~0,01°) für die astronomische Dämmerung (−18°).

Aufruf: python tests/reference/tools/make_milkyway_uc02.py
"""

import math

LAT, LON = 46.585, 7.9614  # Kleine Scheidegg (geodätisch)
UTC = (2027, 4, 7, 2, 30, 0)  # 04:30 MESZ
# Weitere Orte für die galaktische Ausrichtung (AST-004): Kapstadt im Südwinter, Reykjavík im Spätsommer
MORE = [(-33.9, 18.4, (2027, 7, 15, 20, 0, 0)), (64.1, -21.9, (2027, 9, 1, 23, 0, 0))]
D = math.radians


def jd(y, mo, d, h=0, mi=0, s=0.0):
    if mo <= 2:
        y, mo = y - 1, mo + 12
    a = y // 100
    b = 2 - a + a // 4
    return int(365.25 * (y + 4716)) + int(30.6001 * (mo + 1)) + d + b - 1524.5 + (h + mi / 60 + s / 3600) / 24


def gmst_rad(jd_ut1):
    era = 2 * math.pi * ((0.7790572732640 + 1.00273781191135448 * (jd_ut1 - 2451545.0)) % 1.0)
    t = (jd_ut1 + 69.184 / 86400 - 2451545.0) / 36525
    poly = 0.014506 + 4612.156534 * t + 1.3915817 * t**2 - 0.00000044 * t**3
    return (era + math.radians(poly / 3600)) % (2 * math.pi)


def vec(ra, dec):
    return [math.cos(dec) * math.cos(ra), math.cos(dec) * math.sin(ra), math.sin(dec)]


def matmul(m, v):
    return [sum(m[i][k] * v[k] for k in range(3)) for i in range(3)]


def transpose(m):
    return [[m[j][i] for j in range(3)] for i in range(3)]


def rz(a):
    c, s = math.cos(a), math.sin(a)
    return [[c, s, 0], [-s, c, 0], [0, 0, 1]]


def ry(a):
    c, s = math.cos(a), math.sin(a)
    return [[c, 0, -s], [0, 1, 0], [s, 0, c]]


def mm(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def precession(t):
    """J2000 → mittleres Äquinoktium des Datums (IAU 1976)."""
    asec = lambda x: math.radians(x / 3600)
    zeta = asec(2306.2181 * t + 0.30188 * t**2 + 0.017998 * t**3)
    z = asec(2306.2181 * t + 1.09468 * t**2 + 0.018203 * t**3)
    theta = asec(2004.3109 * t - 0.42665 * t**2 - 0.041833 * t**3)
    return mm(rz(-z), mm(ry(theta), rz(-zeta)))


def galactic_matrix():
    """ICRS → galaktisch aus Pol (192,85948°, 27,12825°) und Knotenlänge 32,93192°."""
    ra_p, de_p, l_omega = D(192.85948), D(27.12825), D(32.93192)
    # Achsen: z = Pol, x = Richtung l = 0
    z = vec(ra_p, de_p)
    node = vec(ra_p + math.pi / 2, 0.0)  # aufsteigender Knoten des galaktischen Äquators auf dem Äquator
    y_node = [z[1] * node[2] - z[2] * node[1], z[2] * node[0] - z[0] * node[2], z[0] * node[1] - z[1] * node[0]]
    # x = Knoten gedreht um -l_omega in der galaktischen Ebene (Knoten hat l = l_omega)
    c, s = math.cos(l_omega), math.sin(l_omega)
    x = [c * node[i] - s * y_node[i] for i in range(3)]
    y = [z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0]]
    return [x, y, z]


def horizontal(v_date, lst, lat):
    ra = math.atan2(v_date[1], v_date[0])
    dec = math.asin(v_date[2])
    h = lst - ra
    el = math.asin(math.sin(lat) * math.sin(dec) + math.cos(lat) * math.cos(dec) * math.cos(h))
    az = math.atan2(-math.cos(dec) * math.sin(h), math.sin(dec) * math.cos(lat) - math.cos(dec) * math.cos(h) * math.sin(lat))
    return math.degrees(az) % 360, math.degrees(el)


def from_horizontal(az, el, lst, lat):
    """Horizontal → Äquator des Datums (Vektor)."""
    az, el = D(az), D(el)
    dec = math.asin(math.sin(lat) * math.sin(el) + math.cos(lat) * math.cos(el) * math.cos(az))
    h = math.atan2(-math.cos(el) * math.sin(az), math.sin(el) * math.cos(lat) - math.cos(el) * math.cos(az) * math.sin(lat))
    return vec(lst - h, dec)


def main():
    for la, lo, utc in [(LAT, LON, UTC)] + MORE:
        case(la, lo, utc)
    twilight()


def case(lat_deg, lon_deg, utc):
    j = jd(*utc)
    t = (j + 69.184 / 86400 - 2451545.0) / 36525
    lst = gmst_rad(j) + D(lon_deg)
    lat = D(lat_deg)
    p = precession(t)
    g = galactic_matrix()
    gt = transpose(g)

    def gal_to_hor(l, b):
        v_icrs = matmul(gt, vec(D(l), D(b)))
        return horizontal(matmul(p, v_icrs), lst, lat)

    def hor_to_gal(az, el):
        v_icrs = matmul(transpose(p), from_horizontal(az, el, lst, lat))
        v = matmul(g, v_icrs)
        return math.degrees(math.atan2(v[1], v[0])) % 360, math.degrees(math.asin(v[2]))

    pa, pe = gal_to_hor(0, 90)
    apex_el = 90 - abs(pe)
    apex_az = (pa + 180) % 360 if pe > 0 else pa
    gc = horizontal(matmul(p, vec(D(266.416837083), D(-29.007810556))), lst, lat)
    print(f"Ort {lat_deg} {lon_deg}, Zeit UTC {utc}")
    print(f"Pol: Az {pa:.4f}  Höhe {pe:.4f}")
    print(f"Scheitel: Az {apex_az:.4f}  Höhe {apex_el:.4f}  l {hor_to_gal(apex_az, apex_el)[0]:.3f}")
    print(f"Neigung {apex_el:.4f}")
    for f in ((pa + 90) % 360, (pa - 90) % 360):
        print(f"Fusspunkt Az {f:.4f}  l {hor_to_gal(f, 0.0)[0]:.3f}")
    print(f"Zentrum Sgr A*: Az {gc[0]:.4f}  Höhe {gc[1]:.4f}")
    print(f"Ursprung l=0: Az {gal_to_hor(0, 0)[0]:.4f}  Höhe {gal_to_hor(0, 0)[1]:.4f}")


def twilight():
    lat = D(LAT)

    # Astronomische Dämmerung (Sonne −18°) am Morgen des 7.4.2027 und am Abend des 6.4.2027
    def sun_el(jdx):
        n = jdx - 2451545.0
        tt = (jdx + 69.184 / 86400 - 2451545.0) / 36525
        l0 = (280.46646 + 36000.76983 * tt + 0.0003032 * tt**2) % 360
        m = D((357.52911 + 35999.05029 * tt - 0.0001537 * tt**2) % 360)
        c = (1.914602 - 0.004817 * tt) * math.sin(m) + (0.019993 - 0.000101 * tt) * math.sin(2 * m) + 0.000289 * math.sin(3 * m)
        lam = D(l0 + c - 0.00569 - 0.00478 * math.sin(D(125.04 - 1934.136 * tt)))
        eps = D(23.439291 - 0.0130042 * tt + 0.00256 * math.cos(D(125.04 - 1934.136 * tt)))
        ra = math.atan2(math.cos(eps) * math.sin(lam), math.cos(lam))
        dec = math.asin(math.sin(eps) * math.sin(lam))
        h = gmst_rad(jdx) + D(LON) - ra
        _ = n
        return math.degrees(math.asin(math.sin(lat) * math.sin(dec) + math.cos(lat) * math.cos(dec) * math.cos(h)))

    def crossing(a, b):
        fa = sun_el(a) + 18
        for _ in range(60):
            m = (a + b) / 2
            if (sun_el(m) + 18 > 0) == (fa > 0):
                a = m
            else:
                b = m
        s = round(((a + b) / 2 - jd(2027, 4, 6)) * 86400)
        return f"2027-04-{6 + s // 86400:02d} {s % 86400 // 3600:02d}:{s % 3600 // 60:02d}:{s % 60:02d} UTC"

    print("Dämmerung -18° Abend:", crossing(jd(2027, 4, 6, 18), jd(2027, 4, 6, 22)))
    print("Dämmerung -18° Morgen:", crossing(jd(2027, 4, 7, 1), jd(2027, 4, 7, 5)))


if __name__ == "__main__":
    main()
