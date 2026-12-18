//! Meteorströme (AST-007, P4 Etappe 5, ADR-0033): eingebaute Tabelle der grossen Ströme nach der Working List of
//! Visual Meteor Showers der International Meteor Organization (IMO), Meteor Shower Calendar 2027 (Tabellen 5 und 6).
//!
//! * Maximum: Zeitpunkt, an dem die geozentrische ekliptikale Länge der Sonne (Äquinoktium J2000.0) den Wert λ☉ der
//!   Tabelle erreicht – damit gilt die Tabelle auch für andere Jahre (Maxima verschieben sich höchstens um
//!   Stunden; periodische Ausbrüche sind nicht vorhersagbar).
//! * Aktivitätszeitraum und Radiantenwanderung: die Kalenderdaten der Tabelle (für 2027) werden in Sonnenlängen
//!   umgerechnet; der Radiant wird linear in der Sonnenlänge zwischen den Stützpunkten von Tabelle 6 interpoliert.
//! * Stündliche Rate am Standort: HR = ZHR · sin(h_Radiant) für eine Grenzgrösse von 6,5 mag ohne Mondlicht; die
//!   wirkliche Rate ist bei hellerem Himmel deutlich kleiner. Ausserhalb des Maximums ist die Rate kleiner als die
//!   ZHR (Aktivitätsprofil nicht modelliert).

use crate::ephemeris::{Body, Ephemeris};
use crate::events::moon_illumination;
use crate::stars::StarFrame;
use crate::topocentric::{apparent_topocentric, EarthOrientation};
use pp_core::coords::GeodeticPosition;
use pp_core::time::time_scales;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Quelle der eingebauten Tabelle.
pub const SOURCE: &str =
    "IMO Meteor Shower Calendar 2027 (J. Rendtel), Working List of Visual Meteor Showers, Tabellen 5 und 6";
/// Mittlere Änderung der Sonnenlänge [°/s].
const SUN_RATE_DEG_PER_S: f64 = 0.985_647 / 86_400.0;
/// Schiefe der Ekliptik J2000 (IAU 1976) [rad].
const OBLIQUITY_J2000_RAD: f64 = 84_381.448 / 3600.0 * std::f64::consts::PI / 180.0;
/// Jahr, für das die Kalenderdaten der Tabelle gelten.
const TABLE_YEAR: i32 = 2027;

/// Ein Meteorstrom der IMO-Liste.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shower {
    /// IMO-Kürzel, z. B. «PER».
    pub code: &'static str,
    /// IAU-Nummer.
    pub iau_number: u32,
    /// Deutscher Name.
    pub name: &'static str,
    /// Beginn der Aktivität (Monat, Tag; Kalender 2027).
    pub begin: (u32, u32),
    /// Ende der Aktivität.
    pub end: (u32, u32),
    /// Sonnenlänge des Maximums [°, J2000.0].
    pub peak_solar_longitude_deg: f64,
    /// Radiant im Maximum: Rektaszension [°] (J2000).
    pub ra_deg: f64,
    /// Radiant im Maximum: Deklination [°].
    pub dec_deg: f64,
    /// Eintrittsgeschwindigkeit [km/s].
    pub velocity_km_s: f64,
    /// Populationsindex r.
    pub population_index: f64,
    /// ZHR wie in der Tabelle («110+», «Var» = veränderlich).
    pub zhr_text: &'static str,
    /// Radiantenwanderung (Monat, Tag, RA °, Dec °) aus Tabelle 6.
    pub drift: &'static [(u32, u32, f64, f64)],
}

impl Shower {
    /// ZHR als Zahl (ohne «+»), `None` bei veränderlicher Rate.
    pub fn zhr(&self) -> Option<f64> {
        self.zhr_text.trim_end_matches('+').parse().ok()
    }
}

/// Die grossen Ströme der IMO-Liste (ZHR ≥ 5 oder bekannte Ausbrüche), Werte aus Tabelle 5, Wanderung aus Tabelle 6.
pub const SHOWERS: &[Shower] = &[
    Shower {
        code: "QUA",
        iau_number: 10,
        name: "Quadrantiden",
        begin: (12, 28),
        end: (1, 12),
        peak_solar_longitude_deg: 283.15,
        ra_deg: 230.0,
        dec_deg: 49.0,
        velocity_km_s: 41.0,
        population_index: 2.1,
        zhr_text: "80+",
        drift: &[
            (12, 30, 226.0, 50.0),
            (1, 0, 228.0, 50.0),
            (1, 5, 231.0, 49.0),
            (1, 10, 234.0, 48.0),
        ],
    },
    Shower {
        code: "LYR",
        iau_number: 6,
        name: "Lyriden",
        begin: (4, 14),
        end: (4, 30),
        peak_solar_longitude_deg: 32.32,
        ra_deg: 271.0,
        dec_deg: 34.0,
        velocity_km_s: 49.0,
        population_index: 2.1,
        zhr_text: "18",
        drift: &[
            (4, 15, 263.0, 34.0),
            (4, 20, 269.0, 34.0),
            (4, 25, 274.0, 34.0),
            (4, 30, 279.0, 34.0),
        ],
    },
    Shower {
        code: "ETA",
        iau_number: 31,
        name: "Eta-Aquariiden",
        begin: (4, 19),
        end: (5, 28),
        peak_solar_longitude_deg: 45.5,
        ra_deg: 338.0,
        dec_deg: -1.0,
        velocity_km_s: 66.0,
        population_index: 2.4,
        zhr_text: "50",
        drift: &[
            (4, 20, 323.0, -7.0),
            (4, 25, 328.0, -5.0),
            (4, 30, 332.0, -3.0),
            (5, 5, 337.0, -1.0),
            (5, 10, 341.0, 1.0),
            (5, 15, 345.0, 3.0),
            (5, 20, 349.0, 5.0),
            (5, 25, 353.0, 7.0),
        ],
    },
    Shower {
        code: "SDA",
        iau_number: 5,
        name: "Südliche Delta-Aquariiden",
        begin: (7, 12),
        end: (8, 23),
        peak_solar_longitude_deg: 128.0,
        ra_deg: 340.0,
        dec_deg: -16.0,
        velocity_km_s: 41.0,
        population_index: 2.5,
        zhr_text: "25",
        drift: &[
            (7, 10, 325.0, -19.0),
            (7, 15, 329.0, -19.0),
            (7, 20, 333.0, -18.0),
            (7, 25, 337.0, -17.0),
            (7, 30, 340.0, -16.0),
            (8, 5, 345.0, -14.0),
            (8, 10, 349.0, -13.0),
            (8, 15, 352.0, -12.0),
            (8, 20, 356.0, -11.0),
        ],
    },
    Shower {
        code: "CAP",
        iau_number: 1,
        name: "Alpha-Capricorniden",
        begin: (7, 3),
        end: (8, 15),
        peak_solar_longitude_deg: 128.0,
        ra_deg: 307.0,
        dec_deg: -10.0,
        velocity_km_s: 23.0,
        population_index: 2.5,
        zhr_text: "5",
        drift: &[
            (7, 5, 285.0, -16.0),
            (7, 10, 289.0, -15.0),
            (7, 15, 294.0, -14.0),
            (7, 20, 299.0, -12.0),
            (7, 25, 303.0, -11.0),
            (7, 30, 307.0, -10.0),
            (8, 5, 313.0, -8.0),
            (8, 10, 318.0, -6.0),
        ],
    },
    Shower {
        code: "PER",
        iau_number: 7,
        name: "Perseiden",
        begin: (7, 17),
        end: (8, 24),
        peak_solar_longitude_deg: 140.0,
        ra_deg: 48.0,
        dec_deg: 58.0,
        velocity_km_s: 59.0,
        population_index: 2.2,
        zhr_text: "110+",
        drift: &[
            (7, 15, 6.0, 50.0),
            (7, 20, 11.0, 52.0),
            (7, 25, 22.0, 53.0),
            (7, 30, 29.0, 54.0),
            (8, 5, 37.0, 56.0),
            (8, 10, 45.0, 57.0),
            (8, 15, 51.0, 58.0),
            (8, 20, 57.0, 58.0),
            (8, 25, 63.0, 58.0),
        ],
    },
    Shower {
        code: "DRA",
        iau_number: 9,
        name: "Draconiden",
        begin: (10, 6),
        end: (10, 10),
        peak_solar_longitude_deg: 195.4,
        ra_deg: 263.0,
        dec_deg: 56.0,
        velocity_km_s: 20.0,
        population_index: 2.6,
        zhr_text: "5",
        drift: &[],
    },
    Shower {
        code: "ORI",
        iau_number: 8,
        name: "Orioniden",
        begin: (10, 2),
        end: (11, 7),
        peak_solar_longitude_deg: 208.0,
        ra_deg: 95.0,
        dec_deg: 16.0,
        velocity_km_s: 66.0,
        population_index: 2.5,
        zhr_text: "20",
        drift: &[
            (10, 5, 85.0, 14.0),
            (10, 10, 88.0, 15.0),
            (10, 15, 91.0, 15.0),
            (10, 20, 94.0, 16.0),
            (10, 25, 98.0, 16.0),
            (10, 30, 101.0, 16.0),
            (11, 5, 105.0, 17.0),
        ],
    },
    Shower {
        code: "STA",
        iau_number: 2,
        name: "Südliche Tauriden",
        begin: (9, 20),
        end: (11, 20),
        peak_solar_longitude_deg: 223.0,
        ra_deg: 52.0,
        dec_deg: 15.0,
        velocity_km_s: 27.0,
        population_index: 2.3,
        zhr_text: "7",
        drift: &[
            (9, 20, 18.0, 5.0),
            (9, 25, 21.0, 6.0),
            (9, 30, 25.0, 7.0),
            (10, 5, 28.0, 8.0),
            (10, 10, 32.0, 9.0),
            (10, 15, 36.0, 11.0),
            (10, 20, 40.0, 12.0),
            (10, 25, 43.0, 13.0),
            (10, 30, 47.0, 14.0),
            (11, 5, 52.0, 15.0),
            (11, 10, 56.0, 15.0),
            (11, 15, 60.0, 16.0),
            (11, 20, 64.0, 16.0),
        ],
    },
    Shower {
        code: "NTA",
        iau_number: 17,
        name: "Nördliche Tauriden",
        begin: (10, 20),
        end: (12, 10),
        peak_solar_longitude_deg: 230.0,
        ra_deg: 58.0,
        dec_deg: 22.0,
        velocity_km_s: 29.0,
        population_index: 2.3,
        zhr_text: "5",
        drift: &[
            (10, 20, 38.0, 18.0),
            (10, 25, 43.0, 19.0),
            (10, 30, 47.0, 20.0),
            (11, 5, 52.0, 21.0),
            (11, 10, 56.0, 22.0),
            (11, 15, 61.0, 23.0),
            (11, 20, 65.0, 24.0),
            (11, 25, 70.0, 24.0),
            (11, 30, 74.0, 24.0),
        ],
    },
    Shower {
        code: "LEO",
        iau_number: 13,
        name: "Leoniden",
        begin: (11, 6),
        end: (11, 30),
        peak_solar_longitude_deg: 235.27,
        ra_deg: 152.0,
        dec_deg: 22.0,
        velocity_km_s: 71.0,
        population_index: 2.5,
        zhr_text: "15+",
        drift: &[
            (11, 10, 147.0, 24.0),
            (11, 15, 150.0, 23.0),
            (11, 20, 153.0, 21.0),
            (11, 25, 156.0, 20.0),
            (11, 30, 159.0, 19.0),
        ],
    },
    Shower {
        code: "GEM",
        iau_number: 4,
        name: "Geminiden",
        begin: (12, 4),
        end: (12, 20),
        peak_solar_longitude_deg: 262.2,
        ra_deg: 112.0,
        dec_deg: 33.0,
        velocity_km_s: 35.0,
        population_index: 2.6,
        zhr_text: "150",
        drift: &[
            (12, 5, 103.0, 33.0),
            (12, 10, 108.0, 33.0),
            (12, 15, 113.0, 33.0),
            (12, 20, 118.0, 32.0),
        ],
    },
    Shower {
        code: "URS",
        iau_number: 15,
        name: "Ursiden",
        begin: (12, 17),
        end: (12, 26),
        peak_solar_longitude_deg: 270.7,
        ra_deg: 217.0,
        dec_deg: 76.0,
        velocity_km_s: 33.0,
        population_index: 2.8,
        zhr_text: "10",
        drift: &[(12, 20, 217.0, 76.0), (12, 25, 217.0, 74.0)],
    },
];

fn wrap180(x: f64) -> f64 {
    (x + 180.0).rem_euclid(360.0) - 180.0
}

/// Geozentrische geometrische ekliptikale Länge der Sonne, Äquinoktium J2000.0 [°], zur Zeit `t` (Unix-Sekunden).
pub fn solar_longitude_deg(ephemeris: &impl Ephemeris, t: f64) -> CoreResult<f64> {
    let ts = time_scales(UtcInstant::from_unix_seconds(t)?, None)?;
    let tt = (2_451_545.0, ts.value.jd_tt - 2_451_545.0);
    let e = ephemeris.earth(tt)?.heliocentric_position_au;
    let s = [-e[0], -e[1], -e[2]];
    let (se, ce) = OBLIQUITY_J2000_RAD.sin_cos();
    let y = s[1] * ce + s[2] * se;
    Ok(y.atan2(s[0]).to_degrees().rem_euclid(360.0))
}

/// Zeitpunkt [Unix-Sekunden] nahe `near`, an dem die Sonnenlänge den Wert `lambda_deg` erreicht (auf 1 s).
pub fn time_of_solar_longitude(ephemeris: &impl Ephemeris, lambda_deg: f64, near: f64) -> CoreResult<f64> {
    let mut t = near;
    for _ in 0..20 {
        let d = wrap180(solar_longitude_deg(ephemeris, t)? - lambda_deg);
        let step = d / SUN_RATE_DEG_PER_S;
        t -= step;
        if step.abs() < 0.5 {
            return Ok(t);
        }
    }
    Err(CoreError::ConvergenceFailure { method: "Sonnenlänge" })
}

fn table_time(month: u32, day: u32) -> CoreResult<f64> {
    // Tage seit 1970-01-01 nach H. Hinnant («days_from_civil»); «Jan 0» der Tabelle 6 = 31. Dezember.
    let (y, m) = if month <= 2 {
        (TABLE_YEAR - 1, month + 9)
    } else {
        (TABLE_YEAR, month - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m as i32 + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468 + day as i32 - 1;
    Ok(f64::from(days) * 86_400.0)
}

/// Sonnenlänge eines Kalenderdatums der Tabelle (0 h UT, Jahr 2027).
fn table_lambda(ephemeris: &impl Ephemeris, (month, day): (u32, u32)) -> CoreResult<f64> {
    solar_longitude_deg(ephemeris, table_time(month, day)?)
}

/// Radiant (RA, Dec J2000 [°]) bei der Sonnenlänge `lambda_deg`.
pub fn radiant(ephemeris: &impl Ephemeris, shower: &Shower, lambda_deg: f64) -> CoreResult<(f64, f64)> {
    if shower.drift.len() < 2 {
        return Ok((shower.ra_deg, shower.dec_deg));
    }
    let mut pts = Vec::with_capacity(shower.drift.len());
    for &(m, d, ra, dec) in shower.drift {
        pts.push((
            wrap180(table_lambda(ephemeris, (m, d))? - shower.peak_solar_longitude_deg),
            ra,
            dec,
        ));
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let x = wrap180(lambda_deg - shower.peak_solar_longitude_deg);
    let i = pts
        .iter()
        .position(|p| p.0 > x)
        .unwrap_or(pts.len())
        .clamp(1, pts.len() - 1);
    let (a, b) = (pts[i - 1], pts[i]);
    let u = (x - a.0) / (b.0 - a.0);
    let ra = a.1 + u * wrap180(b.1 - a.1);
    Ok((ra.rem_euclid(360.0), a.2 + u * (b.2 - a.2)))
}

/// Aktivität eines Stroms in einem Jahr.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowerCycle {
    /// IMO-Kürzel.
    pub code: String,
    /// Beginn der Aktivität.
    pub begin: UtcInstant,
    /// Maximum.
    pub peak: UtcInstant,
    /// Ende der Aktivität.
    pub end: UtcInstant,
}

fn cycle_near(ephemeris: &impl Ephemeris, shower: &Shower, near: f64) -> CoreResult<(f64, f64, f64)> {
    let peak = time_of_solar_longitude(ephemeris, shower.peak_solar_longitude_deg, near)?;
    let lb = table_lambda(ephemeris, shower.begin)?;
    let le = table_lambda(ephemeris, shower.end)?;
    let db = wrap180(lb - shower.peak_solar_longitude_deg);
    let de = wrap180(le - shower.peak_solar_longitude_deg);
    let begin = time_of_solar_longitude(ephemeris, lb, peak + db / SUN_RATE_DEG_PER_S)?;
    let end = time_of_solar_longitude(ephemeris, le, peak + de / SUN_RATE_DEG_PER_S)?;
    Ok((begin, peak, end))
}

/// Alle Aktivitätszeiträume, die das Zeitfenster berühren (höchstens 5 Jahre).
pub fn shower_cycles(
    ephemeris: &impl Ephemeris,
    from: UtcInstant,
    to: UtcInstant,
) -> CoreResult<Vec<(Shower, ShowerCycle)>> {
    let (a, b) = (from.unix_seconds(), to.unix_seconds());
    if b <= a || b - a > 5.0 * 366.0 * 86_400.0 {
        return Err(CoreError::ValueOutOfRange {
            field: "timeWindow",
            reason: "Ende nach Anfang, höchstens 5 Jahre",
        });
    }
    let year = 365.2422 * 86_400.0;
    let mut out = Vec::new();
    for s in SHOWERS {
        // Ein Maximum je Jahr: vom ersten Maximum nach a − 1 Jahr bis b + 1 Jahr fortschreiten.
        let la = solar_longitude_deg(ephemeris, a)?;
        let mut near = a + wrap180(s.peak_solar_longitude_deg - la) / SUN_RATE_DEG_PER_S - year;
        while near < b + year {
            let (begin, peak, end) = cycle_near(ephemeris, s, near)?;
            if end >= a && begin <= b {
                out.push((
                    *s,
                    ShowerCycle {
                        code: s.code.into(),
                        begin: UtcInstant::from_unix_seconds(begin)?,
                        peak: UtcInstant::from_unix_seconds(peak)?,
                        end: UtcInstant::from_unix_seconds(end)?,
                    },
                ));
            }
            near = peak + year;
        }
    }
    out.sort_by(|x, y| x.1.peak.unix_seconds().total_cmp(&y.1.peak.unix_seconds()));
    Ok(out)
}

/// Bericht zu einem Strom am Standort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowerReport {
    /// IMO-Kürzel.
    pub code: String,
    /// IAU-Nummer.
    pub iau_number: u32,
    /// Name.
    pub name: String,
    /// Zeiten.
    pub cycle: ShowerCycle,
    /// ZHR wie in der Liste.
    pub zhr_text: String,
    /// Eintrittsgeschwindigkeit [km/s].
    pub velocity_km_s: f64,
    /// Populationsindex.
    pub population_index: f64,
    /// Radiant im Maximum (RA, Dec J2000 [°]).
    pub radiant_ra_deg: f64,
    /// Deklination des Radianten [°].
    pub radiant_dec_deg: f64,
    /// Beste Zeit in der Nacht des Maximums (± 12 h, Sonne unter −12°, Radiant am höchsten).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best: Option<ShowerMoment>,
    /// Zum Maximum.
    pub at_peak: ShowerMoment,
}

/// Radiant, Rate und Mond zu einem Zeitpunkt.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowerMoment {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Azimut des Radianten [°].
    pub radiant_azimuth_deg: f64,
    /// Höhe des Radianten ohne Refraktion [°].
    pub radiant_elevation_deg: f64,
    /// Erwartete stündliche Rate bei Grenzgrösse 6,5 mag ohne Mond (ZHR · sin h), wenn der Radiant über dem Horizont
    /// steht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hourly_rate: Option<f64>,
    /// Sonnenhöhe ohne Refraktion [°].
    pub sun_elevation_deg: f64,
    /// Mondhöhe ohne Refraktion [°].
    pub moon_elevation_deg: f64,
    /// Beleuchteter Anteil des Mondes (0–1).
    pub moon_illuminated_fraction: f64,
}

fn moment(
    ephemeris: &impl Ephemeris,
    shower: &Shower,
    observer: &GeodeticPosition,
    t: f64,
) -> CoreResult<ShowerMoment> {
    let utc = UtcInstant::from_unix_seconds(t)?;
    let (ra, dec) = radiant(ephemeris, shower, solar_longitude_deg(ephemeris, t)?)?;
    let (frame, _) = StarFrame::topocentric(ephemeris, observer, utc, EarthOrientation::default())?;
    let (az, el) = frame.horizontal_fixed(ra.to_radians(), dec.to_radians());
    let sun = apparent_topocentric(ephemeris, Body::Sun, observer, utc, EarthOrientation::default())?.value;
    let moon = apparent_topocentric(ephemeris, Body::Moon, observer, utc, EarthOrientation::default())?.value;
    let ill = moon_illumination(ephemeris, observer, utc)?;
    let el_deg = el.degrees();
    Ok(ShowerMoment {
        utc,
        radiant_azimuth_deg: az.degrees(),
        radiant_elevation_deg: el_deg,
        hourly_rate: shower
            .zhr()
            .filter(|_| el_deg > 0.0)
            .map(|z| z * el_deg.to_radians().sin()),
        sun_elevation_deg: sun.elevation_airless.degrees(),
        moon_elevation_deg: moon.elevation_airless.degrees(),
        moon_illuminated_fraction: ill.illuminated_fraction,
    })
}

/// Ströme mit Aktivität im Zeitfenster, mit Maximum, bester Zeit und Mond am Standort.
pub fn shower_reports(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
) -> CoreResult<Vec<ShowerReport>> {
    let mut out = Vec::new();
    for (s, cycle) in shower_cycles(ephemeris, from, to)? {
        let peak = cycle.peak.unix_seconds();
        let at_peak = moment(ephemeris, &s, observer, peak)?;
        let mut best: Option<ShowerMoment> = None;
        let mut t = peak - 12.0 * 3600.0;
        while t <= peak + 12.0 * 3600.0 {
            let m = moment(ephemeris, &s, observer, t)?;
            if m.sun_elevation_deg < -12.0
                && m.radiant_elevation_deg > 0.0
                && best.is_none_or(|b| m.radiant_elevation_deg > b.radiant_elevation_deg)
            {
                best = Some(m);
            }
            t += 1800.0;
        }
        let (ra, dec) = radiant(ephemeris, &s, s.peak_solar_longitude_deg)?;
        out.push(ShowerReport {
            code: s.code.into(),
            iau_number: s.iau_number,
            name: s.name.into(),
            cycle,
            zhr_text: s.zhr_text.into(),
            velocity_km_s: s.velocity_km_s,
            population_index: s.population_index,
            radiant_ra_deg: ra,
            radiant_dec_deg: dec,
            best,
            at_peak,
        });
    }
    Ok(out)
}

/// Radiant eines aktiven Stroms (für Sucher und Horizont).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadiantView {
    /// IMO-Kürzel.
    pub code: String,
    /// Name.
    pub name: String,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// ZHR wie in der Liste.
    pub zhr_text: String,
    /// Tage bis zum Maximum (negativ: danach).
    pub days_to_peak: f64,
}

/// Radianten aller zum Zeitpunkt aktiven Ströme.
pub fn active_radiants(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    utc: UtcInstant,
) -> CoreResult<Vec<RadiantView>> {
    let t = utc.unix_seconds();
    let lambda = solar_longitude_deg(ephemeris, t)?;
    let (frame, _) = StarFrame::topocentric(ephemeris, observer, utc, EarthOrientation::default())?;
    let mut out = Vec::new();
    for s in SHOWERS {
        let lb = wrap180(table_lambda(ephemeris, s.begin)? - s.peak_solar_longitude_deg);
        let le = wrap180(table_lambda(ephemeris, s.end)? - s.peak_solar_longitude_deg);
        let x = wrap180(lambda - s.peak_solar_longitude_deg);
        if x < lb || x > le {
            continue;
        }
        let (ra, dec) = radiant(ephemeris, s, lambda)?;
        let (az, el) = frame.horizontal_fixed(ra.to_radians(), dec.to_radians());
        out.push(RadiantView {
            code: s.code.into(),
            name: s.name.into(),
            azimuth_deg: az.degrees(),
            elevation_airless_deg: el.degrees(),
            zhr_text: s.zhr_text.into(),
            days_to_peak: -x / (SUN_RATE_DEG_PER_S * 86_400.0),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SofaEphemeris;

    fn t(iso: &str) -> f64 {
        UtcInstant::parse_iso8601(iso).expect("t").unix_seconds()
    }

    /// Die Maxima 2027 fallen auf die Daten der IMO-Tabelle 5 (Datum des Maximums in UT).
    #[test]
    fn peaks_2027_fall_on_the_imo_dates() {
        let e = SofaEphemeris;
        let cases = [
            ("QUA", "2027-01-04"),
            ("LYR", "2027-04-23"),
            ("ETA", "2027-05-06"),
            ("SDA", "2027-07-31"),
            ("PER", "2027-08-13"),
            ("DRA", "2027-10-09"),
            ("ORI", "2027-10-22"),
            ("LEO", "2027-11-18"),
            ("GEM", "2027-12-14"),
            ("URS", "2027-12-23"),
        ];
        let cycles = shower_cycles(
            &e,
            UtcInstant::parse_iso8601("2027-01-01T00:00:00Z").expect("a"),
            UtcInstant::parse_iso8601("2027-12-31T23:59:59Z").expect("b"),
        )
        .expect("cycles");
        for (code, date) in cases {
            let c = cycles
                .iter()
                .find(|(s, c)| s.code == code && c.peak.to_iso8601().starts_with("2027"))
                .expect(code);
            assert!(
                c.1.peak.to_iso8601().starts_with(date),
                "{code}: {}",
                c.1.peak.to_iso8601()
            );
        }
    }

    #[test]
    fn radiant_follows_the_drift_table() {
        let e = SofaEphemeris;
        let per = SHOWERS.iter().find(|s| s.code == "PER").expect("PER");
        // Am 10. August 2027 0 h UT genau der Stützpunkt 45°/+57°.
        let l = solar_longitude_deg(&e, t("2027-08-10T00:00:00Z")).expect("l");
        let (ra, dec) = radiant(&e, per, l).expect("r");
        assert!((ra - 45.0).abs() < 1e-6 && (dec - 57.0).abs() < 1e-6, "{ra} {dec}");
        // Quadrantiden über den Jahreswechsel: zwischen 228°/+50° (31.12.) und 231°/+49° (5.1.).
        let qua = SHOWERS.iter().find(|s| s.code == "QUA").expect("QUA");
        let l = solar_longitude_deg(&e, t("2027-01-03T00:00:00Z")).expect("l");
        let (ra, dec) = radiant(&e, qua, l).expect("r");
        assert!(ra > 228.0 && ra < 231.0 && dec > 49.0 && dec < 50.0, "{ra} {dec}");
    }
}
