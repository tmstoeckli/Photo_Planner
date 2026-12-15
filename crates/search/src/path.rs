//! Himmelsbahn für lange Zeiträume: exakte Stützpunkte (SOFA) im Stundenraster, dazwischen kubische
//! Lagrange-Interpolation der Richtungsvektoren. Bei 10-min-Stützweite ist der Fehler < 0,1″ (T-06,
//! `pp_astro`); er wächst mit der vierten Potenz der Stützweite, bei 60 min also auf < 30″ – genug für die
//! Vorauswahl. Jeder Treffer wird anschliessend mit exakten Positionen nachgerechnet.

use pp_astro::{apparent_topocentric, Body, EarthOrientation, Ephemeris};
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};

/// Stützweite der Vorauswahl [s].
pub const COARSE_STEP_S: f64 = 3600.0;

/// (Azimut °, Höhe ohne Refraktion °, Halbmesser °) zur Unix-Zeit `t`, exakt.
pub fn exact(
    ephemeris: &impl Ephemeris,
    body: Body,
    observer: &GeodeticPosition,
    t: f64,
) -> CoreResult<(f64, f64, f64)> {
    let p = apparent_topocentric(
        ephemeris,
        body,
        observer,
        UtcInstant::from_unix_seconds(t)?,
        EarthOrientation::default(),
    )?
    .value;
    Ok((
        p.azimuth.degrees(),
        p.elevation_airless.degrees(),
        p.angular_diameter.degrees() / 2.0,
    ))
}

/// Interpolierte Bahn eines Körpers für einen Beobachter.
pub struct SkyTrack {
    t0: f64,
    step: f64,
    samples: Vec<[f64; 4]>,
}

impl SkyTrack {
    /// Baut die Bahn für `[from, to]` (Unix-Sekunden), parallel in Abschnitten.
    /// `tick` wird nach jedem Stützpunkt aufgerufen; `false` bricht ab.
    pub fn build<E: Ephemeris + Sync>(
        ephemeris: &E,
        body: Body,
        observer: &GeodeticPosition,
        from: f64,
        to: f64,
        tick: &(dyn Fn() -> bool + Sync),
    ) -> CoreResult<Self> {
        let step = COARSE_STEP_S;
        let t0 = from - 2.0 * step;
        let n = ((to - t0) / step).ceil() as usize + 4;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 16);
        let chunk = n.div_ceil(threads);
        let parts: Vec<CoreResult<Vec<[f64; 4]>>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|k| {
                    let (a, b) = (k * chunk, ((k + 1) * chunk).min(n));
                    scope.spawn(move || -> CoreResult<Vec<[f64; 4]>> {
                        let mut out = Vec::with_capacity(b.saturating_sub(a));
                        for i in a..b {
                            if !tick() {
                                return Err(CoreError::Cancelled);
                            }
                            let (az, el, sd) = exact(ephemeris, body, observer, t0 + i as f64 * step)?;
                            let (az, el) = (az.to_radians(), el.to_radians());
                            out.push([el.cos() * az.sin(), el.cos() * az.cos(), el.sin(), sd]);
                        }
                        Ok(out)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or(Err(CoreError::Cancelled)))
                .collect()
        });
        let mut samples = Vec::with_capacity(n);
        for p in parts {
            samples.extend(p?);
        }
        Ok(SkyTrack { t0, step, samples })
    }

    /// Anzahl Stützpunkte (für die Fortschrittsanzeige).
    pub fn sample_count(from: f64, to: f64) -> usize {
        ((to - from + 2.0 * COARSE_STEP_S) / COARSE_STEP_S).ceil() as usize + 4
    }

    /// Zeit des Stützpunkts `i`.
    pub fn time_of(&self, i: usize) -> f64 {
        self.t0 + i as f64 * self.step
    }

    /// Index des Stützpunkts an oder vor `t`.
    pub fn index_at(&self, t: f64) -> usize {
        (((t - self.t0) / self.step).floor().max(0.0) as usize).min(self.samples.len().saturating_sub(1))
    }

    /// (Azimut °, Höhe ohne Refraktion °, Halbmesser °) zur Zeit `t` (interpoliert).
    pub fn at(&self, t: f64) -> (f64, f64, f64) {
        let x = (t - self.t0) / self.step;
        let i = (x.floor().max(1.0) as usize).min(self.samples.len() - 3);
        let u = x - i as f64;
        let w = [
            -u * (u - 1.0) * (u - 2.0) / 6.0,
            (u + 1.0) * (u - 1.0) * (u - 2.0) / 2.0,
            -(u + 1.0) * u * (u - 2.0) / 2.0,
            (u + 1.0) * u * (u - 1.0) / 6.0,
        ];
        let mut v = [0.0; 4];
        for (k, wk) in w.iter().enumerate() {
            for (c, vc) in v.iter_mut().enumerate() {
                *vc += wk * self.samples[i - 1 + k][c];
            }
        }
        let horizontal = v[0].hypot(v[1]);
        (
            v[0].atan2(v[1]).to_degrees().rem_euclid(360.0),
            v[2].atan2(horizontal).to_degrees(),
            v[3],
        )
    }
}

/// Minimum einer unimodalen Funktion auf `[a, b]` (Goldener Schnitt), `n` Auswertungen.
pub fn golden_min(mut a: f64, mut b: f64, n: usize, f: &mut dyn FnMut(f64) -> f64) -> (f64, f64) {
    const R: f64 = 0.618_033_988_749_894_9;
    let mut c = b - R * (b - a);
    let mut d = a + R * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..n {
        if fc <= fd {
            b = d;
            d = c;
            fd = fc;
            c = b - R * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + R * (b - a);
            fd = f(d);
        }
    }
    if fc <= fd {
        (c, fc)
    } else {
        (d, fd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_astro::SofaEphemeris;
    use pp_core::coords::{Height, VerticalReference};

    /// Die Stunden-Interpolation bleibt über einen Monat unter 30″ (Vorauswahl), geprüft gegen exakte Werte.
    #[test]
    fn hourly_interpolation_error_is_small() {
        let o = GeodeticPosition::from_degrees(46.6, 7.94, Height::new(2230.0, VerticalReference::Egm2008).expect("h"))
            .expect("pos");
        let from = UtcInstant::parse_iso8601("2027-06-01T00:00:00Z")
            .expect("t")
            .unix_seconds();
        let to = from + 30.0 * 86_400.0;
        let track = SkyTrack::build(&SofaEphemeris, Body::Moon, &o, from, to, &|| true).expect("Bahn");
        let mut worst: f64 = 0.0;
        let mut t = from + 1234.0;
        while t < to {
            let (a1, e1, _) = track.at(t);
            let (a2, e2, _) = exact(&SofaEphemeris, Body::Moon, &o, t).expect("exakt");
            let da = ((a1 - a2 + 540.0).rem_euclid(360.0) - 180.0) * e2.to_radians().cos();
            worst = worst.max(da.hypot(e1 - e2) * 3600.0);
            t += 7.0 * 3600.0 + 17.0 * 60.0;
        }
        assert!(worst < 30.0, "Interpolationsfehler {worst:.2}″");
    }

    #[test]
    fn golden_finds_minimum() {
        let (x, fx) = golden_min(0.0, 4.0, 40, &mut |x| (x - 1.3).powi(2) + 2.0);
        assert!((x - 1.3).abs() < 1e-6 && (fx - 2.0).abs() < 1e-9);
    }
}
