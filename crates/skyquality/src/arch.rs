//! Milchstrassenbogen (AST-004, UC-02, P3 Etappe 10, ADR-0027): Lage des galaktischen Äquators und des Bands
//! ±10° im 360°-Horizont, galaktisches Zentrum, Bogenlage (Scheitel, Fusspunkte, Neigung) und ihr Verlauf in der
//! Nacht.
//!
//! Geometrie (ohne Refraktion, horizontales System N/O/oben): Der galaktische Äquator ist der Grosskreis mit dem
//! galaktischen Nordpol P als Pol. Mit der Höhe h_P und dem Azimut A_P des Pols gilt
//! * **Scheitel** (höchster Punkt des Bogens): Höhe 90° − |h_P|, Azimut A_P + 180° für h_P > 0, sonst A_P
//!   (gerechnet als Maximum längs des scheinbaren Äquators; die Aberration verschiebt um wenige Bogensekunden);
//! * **Fusspunkte** am mathematischen Horizont: Azimut A_P ± 90°;
//! * **Neigung** des Bogens gegen den Horizont (Winkel an den Fusspunkten) = 90° − |h_P| (senkrechter Bogen bei
//!   Pol im Horizont).
//!
//! Die Punkte für die Darstellung tragen die **beobachtete** Höhe (gewähltes Refraktionsmodell) wie die übrigen
//! Ebenen des 360°-Horizonts. Fusspunkte am Gelände: Schnitt der beobachteten Äquatorhöhe mit der Geländekante der
//! Horizontmaske (lineare Interpolation zwischen Maskenpunkten), gesucht vom Scheitel aus nach beiden Seiten.

use pp_astro::galactic::{
    galactic_to_icrs, icrs_to_galactic, BAND_HALF_WIDTH_DEG, SGR_A_STAR_DEC_DEG, SGR_A_STAR_RA_DEG,
};
use pp_astro::stars::StarFrame;
use pp_astro::{EarthOrientation, Ephemeris};
use pp_core::atmosphere::{Atmosphere, RefractionModel};
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Schritt der galaktischen Länge für Äquator und Bandränder [°].
pub const LONGITUDE_STEP_DEG: f64 = 1.0;
/// Standard-Schritt des Verlaufs in der Nacht [s].
pub const TIMELINE_STEP_S: f64 = 900.0;
/// Höchstzahl der Schritte im Verlauf.
pub const MAX_TIMELINE_STEPS: usize = 400;

/// Geländekante der Horizontmaske (beobachtete Höhen) für die Fusspunkte am Gelände.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerrainEdge {
    /// Azimutschritt [°] (erster Punkt bei 0°).
    pub step_deg: f64,
    /// Höhenwinkel der Kante je Schritt [°]; −90° = kein Gelände über dem Strahl.
    pub elevation_deg: Vec<f64>,
}

impl TerrainEdge {
    /// Prüft Schritt und Länge (360°/Schritt Punkte).
    pub fn validate(&self) -> CoreResult<()> {
        let n = self.elevation_deg.len();
        let ok = self.step_deg.is_finite()
            && self.step_deg > 0.0
            && n > 0
            && (n as f64 * self.step_deg - 360.0).abs() < 1e-6
            && self
                .elevation_deg
                .iter()
                .all(|e| e.is_finite() && (-90.0..=90.0).contains(e));
        if ok {
            Ok(())
        } else {
            Err(CoreError::ValueOutOfRange {
                field: "terrain",
                reason: "Geländekante: Schritt × Punktzahl muss 360° ergeben, Höhen −90° bis 90°",
            })
        }
    }

    /// Kante bei `az` (linear zwischen zwei Maskenpunkten); `None` ohne Gelände (−90°) an einem der Punkte.
    pub fn at(&self, az_deg: f64) -> Option<f64> {
        let n = self.elevation_deg.len();
        let x = az_deg.rem_euclid(360.0) / self.step_deg;
        let i0 = (x.floor() as usize) % n;
        let i1 = (i0 + 1) % n;
        let (a, b) = (self.elevation_deg[i0], self.elevation_deg[i1]);
        if a <= -89.0 || b <= -89.0 {
            return None;
        }
        Some(a + (x - x.floor()) * (b - a))
    }
}

/// Eingaben des Bogens.
#[derive(Debug, Clone)]
pub struct ArchInput<'a> {
    /// Beobachter (Kamera).
    pub observer: &'a GeodeticPosition,
    /// Zeitpunkt.
    pub instant: UtcInstant,
    /// Refraktionsmodell für die beobachteten Höhen.
    pub refraction: RefractionModel,
    /// Geländekante (optional).
    pub terrain: Option<&'a TerrainEdge>,
}

/// Punkt des Bands im horizontalen System.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyPoint {
    /// Galaktische Länge [°].
    pub l_deg: f64,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
}

/// Fusspunkt des Bogens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FootPoint {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°] (am mathematischen Horizont: die Refraktion bei 0° geometrisch).
    pub elevation_deg: f64,
    /// Galaktische Länge [°] (nahe 0° = Seite des Zentrums, nahe 180° = Gegenrichtung).
    pub l_deg: f64,
}

/// Galaktisches Zentrum (Sgr A*).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CenterPoint {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
    /// Geländekante bei diesem Azimut [°], falls eine Maske vorliegt.
    pub terrain_deg: Option<f64>,
    /// Über dem Gelände (ohne Maske: über dem mathematischen Horizont, beobachtet).
    pub visible: bool,
}

/// Lage des Bogens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchGeometry {
    /// Azimut des galaktischen Nordpols [°].
    pub pole_azimuth_deg: f64,
    /// Höhe des galaktischen Nordpols ohne Refraktion [°].
    pub pole_elevation_deg: f64,
    /// Azimut des Scheitels [°].
    pub apex_azimuth_deg: f64,
    /// Höhe des Scheitels ohne Refraktion [°] = 90° − |Polhöhe|.
    pub apex_elevation_deg: f64,
    /// Beobachtete Höhe des Scheitels [°].
    pub apex_elevation_observed_deg: f64,
    /// Galaktische Länge des Scheitels [°].
    pub apex_l_deg: f64,
    /// Neigung des Bogens gegen den Horizont [°] (90° = senkrecht), = Scheitelhöhe ohne Refraktion.
    pub tilt_deg: f64,
    /// Neigung aus der Polhöhe, 90° − |h_P| (geometrisch; weicht um die Aberration, wenige ″, ab).
    pub pole_tilt_deg: f64,
    /// Seite, nach der sich der Bogen neigt: Azimut des Pols, wenn er über dem Horizont steht (der Bogen kippt
    /// vom Pol weg, also nach `apexAzimuthDeg`).
    pub leans_toward_deg: f64,
    /// Fusspunkte am mathematischen Horizont (geometrisch), nach galaktischer Länge: erst die Seite des Zentrums.
    pub feet_horizon: [FootPoint; 2],
    /// Fusspunkte an der Geländekante (gleiche Reihenfolge), falls Maske vorhanden und Schnitt gefunden.
    pub feet_terrain: [Option<FootPoint>; 2],
}

/// Vorschlag für den Ausschnitt des Panorama-Rasters (gleiche Felder wie `SkyExtent` im Rechner).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchExtent {
    /// Azimut links [°] (im Uhrzeigersinn bis `azimuthToDeg`).
    pub azimuth_from_deg: f64,
    /// Azimut rechts [°].
    pub azimuth_to_deg: f64,
    /// Untere Höhe [°].
    pub elevation_from_deg: f64,
    /// Obere Höhe [°].
    pub elevation_to_deg: f64,
}

/// Rand neben den Fusspunkten höchstens [°].
pub const MAX_SIDE_MARGIN_DEG: f64 = 30.0;
/// Rand unter der tiefsten Geländekante bzw. über dem obersten Bandrand [°].
pub const VERTICAL_MARGIN_DEG: f64 = 2.0;

/// Vorschlag: von Fusspunkt zu Fusspunkt (Scheitel ± 90°) plus die halbe Bandbreite längs des Horizonts
/// (10° / sin Neigung, höchstens 30°); unten 2° unter der tiefsten Geländekante in diesem Bereich (ohne Gelände
/// 2° unter dem mathematischen Horizont, nicht unter −10°), oben 2° über dem Bandrand über dem Scheitel (höchstens
/// 90°).
pub fn proposed_extent(geometry: &ArchGeometry, terrain: Option<&TerrainEdge>) -> ArchExtent {
    let tilt = geometry.tilt_deg.to_radians().sin();
    let margin = if tilt > 1e-6 {
        (BAND_HALF_WIDTH_DEG / tilt).min(MAX_SIDE_MARGIN_DEG)
    } else {
        MAX_SIDE_MARGIN_DEG
    };
    let from = (geometry.apex_azimuth_deg - 90.0 - margin).rem_euclid(360.0);
    let span = 180.0 + 2.0 * margin;
    let lowest = terrain.and_then(|t| {
        let steps = (span / t.step_deg).ceil() as usize;
        (0..=steps)
            .filter_map(|i| t.at(from + (i as f64 * t.step_deg).min(span)))
            .reduce(f64::min)
    });
    ArchExtent {
        azimuth_from_deg: from,
        azimuth_to_deg: (from + span).rem_euclid(360.0),
        elevation_from_deg: (lowest.unwrap_or(0.0) - VERTICAL_MARGIN_DEG).max(-10.0),
        elevation_to_deg: (geometry.apex_elevation_observed_deg + BAND_HALF_WIDTH_DEG + VERTICAL_MARGIN_DEG).min(90.0),
    }
}

/// Milchstrassenbogen zu einem Zeitpunkt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MilkyWayArch {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Halbe Bandbreite [°] (schematisch).
    pub band_half_width_deg: f64,
    /// Galaktischer Äquator, l = 0° … 360° im Schritt 1°.
    pub equator: Vec<SkyPoint>,
    /// Nordrand des Bands (b = +10°).
    pub north_edge: Vec<SkyPoint>,
    /// Südrand des Bands (b = −10°).
    pub south_edge: Vec<SkyPoint>,
    /// Galaktisches Zentrum.
    pub center: CenterPoint,
    /// Bogenlage.
    pub geometry: ArchGeometry,
    /// Vorschlag für den Ausschnitt des Panorama-Rasters.
    pub proposal: ArchExtent,
}

/// Ein Schritt des Verlaufs in der Nacht.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchStep {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Scheitel: Azimut [°].
    pub apex_azimuth_deg: f64,
    /// Scheitel: beobachtete Höhe [°].
    pub apex_elevation_deg: f64,
    /// Neigung gegen den Horizont [°].
    pub tilt_deg: f64,
    /// Zentrum: Azimut [°].
    pub center_azimuth_deg: f64,
    /// Zentrum: beobachtete Höhe [°].
    pub center_elevation_deg: f64,
    /// Zentrum über dem Gelände.
    pub center_visible: bool,
}

struct Sky<'a> {
    frame: StarFrame,
    atm: Atmosphere,
    terrain: Option<&'a TerrainEdge>,
}

impl Sky<'_> {
    /// Azimut und Höhe ohne Refraktion bei galaktischer Länge/Breite.
    fn airless(&self, l: f64, b: f64) -> (f64, f64) {
        let (ra, dec) = galactic_to_icrs(l, b);
        let (az, el) = self.frame.horizontal_fixed(ra, dec);
        (az.degrees().rem_euclid(360.0), el.degrees())
    }

    fn observed(&self, l: f64, b: f64) -> SkyPoint {
        let (az, el) = self.airless(l, b);
        SkyPoint {
            l_deg: l,
            azimuth_deg: az,
            elevation_deg: self.atm.apparent_elevation_deg(el),
        }
    }

    /// Höhe über dem Gelände (beobachtet − Kante); `None` ohne Kante.
    fn above_terrain(&self, l: f64) -> Option<f64> {
        let p = self.observed(l, 0.0);
        self.terrain?.at(p.azimuth_deg).map(|t| p.elevation_deg - t)
    }

    /// Nullstelle von `f` zwischen `a` und `b` (Vorzeichenwechsel vorausgesetzt), Bisektion auf 1e-9°.
    fn bisect(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
        let fa0 = f(a);
        for _ in 0..60 {
            let m = 0.5 * (a + b);
            if (f(m) > 0.0) == (fa0 > 0.0) {
                a = m;
            } else {
                b = m;
            }
        }
        0.5 * (a + b)
    }

    fn foot(&self, l: f64, terrain_el: Option<f64>) -> FootPoint {
        let p = self.observed(l, 0.0);
        FootPoint {
            azimuth_deg: p.azimuth_deg,
            elevation_deg: terrain_el.unwrap_or(p.elevation_deg),
            l_deg: l.rem_euclid(360.0),
        }
    }

    fn geometry(&self) -> ArchGeometry {
        let (pa, pe) = self.airless(0.0, 90.0);
        // Scheitel: grösste Höhe längs des Äquators (1°-Raster, dann goldener Schnitt). Geometrisch liegt er bei
        // 90° − |h_P| im Azimut A_P + 180° (bzw. A_P); die Aberration verformt den Kreis um wenige Bogensekunden,
        // daher gilt der Punkt auf dem gezeichneten Äquator.
        let el_at = |l: f64| self.airless(l, 0.0).1;
        let mut best = 0.0;
        for i in 0..360 {
            let l = f64::from(i);
            if el_at(l) > el_at(best) {
                best = l;
            }
        }
        let (mut lo, mut hi) = (best - 1.0, best + 1.0);
        let g = (5f64.sqrt() - 1.0) / 2.0;
        for _ in 0..80 {
            let m1 = hi - g * (hi - lo);
            let m2 = lo + g * (hi - lo);
            if el_at(m1) < el_at(m2) {
                lo = m1;
            } else {
                hi = m2;
            }
        }
        let apex_l = (0.5 * (lo + hi)).rem_euclid(360.0);
        let (apex_az, apex_el) = self.airless(apex_l, 0.0);
        // Fusspunkte am mathematischen Horizont: Nullstellen der Höhe ±90° vom Scheitel
        let feet_l = [apex_l - 90.0, apex_l + 90.0].map(|guess| {
            // Vorzeichenwechsel zwischen Scheitel (h > 0 oder = 0) und der Gegenseite (h < 0)
            let dir = if guess < apex_l { -1.0 } else { 1.0 };
            let lo = apex_l + dir * 1e-6;
            let hi = apex_l + dir * 180.0;
            Self::bisect(el_at, lo, hi)
        });
        let feet_l = order_by_center(feet_l);
        let feet_horizon = feet_l.map(|l| self.foot(l, None));
        let feet_terrain = feet_l.map(|lf| {
            let dir = if angle_between(lf, apex_l) < 0.0 { -1.0 } else { 1.0 };
            self.terrain_foot(apex_l, dir)
        });
        ArchGeometry {
            pole_azimuth_deg: pa,
            pole_elevation_deg: pe,
            apex_azimuth_deg: apex_az,
            apex_elevation_deg: apex_el,
            apex_elevation_observed_deg: self.atm.apparent_elevation_deg(apex_el),
            apex_l_deg: apex_l,
            tilt_deg: apex_el,
            leans_toward_deg: apex_az,
            pole_tilt_deg: 90.0 - pe.abs(),
            feet_horizon,
            feet_terrain,
        }
    }

    /// Erster Schnitt mit der Geländekante vom Scheitel aus in Richtung `dir` (±1 in galaktischer Länge).
    fn terrain_foot(&self, apex_l: f64, dir: f64) -> Option<FootPoint> {
        self.terrain?;
        let f = |l: f64| self.above_terrain(l).unwrap_or(f64::NAN);
        let step = 0.25;
        let mut prev = apex_l;
        if f(prev).is_nan() || f(prev) <= 0.0 {
            return None;
        }
        let mut k = 1.0;
        while k * step <= 180.0 {
            let l = apex_l + dir * k * step;
            let fl = f(l);
            if fl.is_nan() {
                return None;
            }
            if fl <= 0.0 {
                let root = Self::bisect(f, prev, l);
                let p = self.observed(root, 0.0);
                return Some(self.foot(root, self.terrain.and_then(|t| t.at(p.azimuth_deg))));
            }
            prev = l;
            k += 1.0;
        }
        None
    }

    fn center(&self) -> CenterPoint {
        let (az, el) = self
            .frame
            .horizontal_fixed(SGR_A_STAR_RA_DEG.to_radians(), SGR_A_STAR_DEC_DEG.to_radians());
        let (az, el) = (az.degrees().rem_euclid(360.0), el.degrees());
        let obs = self.atm.apparent_elevation_deg(el);
        let terrain = self.terrain.and_then(|t| t.at(az));
        CenterPoint {
            azimuth_deg: az,
            elevation_airless_deg: el,
            elevation_deg: obs,
            terrain_deg: terrain,
            visible: obs >= terrain.unwrap_or(0.0),
        }
    }
}

/// Vorzeichenbehafteter Unterschied a − b in galaktischer Länge (−180…180°).
fn angle_between(a: f64, b: f64) -> f64 {
    (a - b + 180.0).rem_euclid(360.0) - 180.0
}

/// Fusspunkte so ordnen, dass der dem Zentrum (l = 0°) nähere zuerst steht.
fn order_by_center(l: [f64; 2]) -> [f64; 2] {
    if angle_between(l[0], 0.0).abs() <= angle_between(l[1], 0.0).abs() {
        l
    } else {
        [l[1], l[0]]
    }
}

fn sky<'a>(ephemeris: &impl Ephemeris, input: &ArchInput<'a>, instant: UtcInstant) -> CoreResult<Sky<'a>> {
    if let Some(t) = input.terrain {
        t.validate()?;
    }
    let (frame, _) = StarFrame::topocentric(ephemeris, input.observer, instant, EarthOrientation::default())?;
    Ok(Sky {
        frame,
        atm: input.refraction.atmosphere(),
        terrain: input.terrain,
    })
}

/// Milchstrassenbogen zu `input.instant`.
pub fn milky_way_arch(ephemeris: &impl Ephemeris, input: &ArchInput) -> CoreResult<MilkyWayArch> {
    let s = sky(ephemeris, input, input.instant)?;
    let n = (360.0 / LONGITUDE_STEP_DEG).round() as usize;
    let line = |b: f64| -> Vec<SkyPoint> { (0..=n).map(|i| s.observed(i as f64 * LONGITUDE_STEP_DEG, b)).collect() };
    let geometry = s.geometry();
    Ok(MilkyWayArch {
        proposal: proposed_extent(&geometry, input.terrain),
        geometry,
        utc: input.instant,
        band_half_width_deg: BAND_HALF_WIDTH_DEG,
        equator: line(0.0),
        north_edge: line(BAND_HALF_WIDTH_DEG),
        south_edge: line(-BAND_HALF_WIDTH_DEG),
        center: s.center(),
    })
}

/// Verlauf des Bogens von `from` bis `to` im Schritt `step_s` (Scheitel, Neigung, Zentrum).
pub fn arch_timeline(
    ephemeris: &impl Ephemeris,
    input: &ArchInput,
    from: UtcInstant,
    to: UtcInstant,
    step_s: f64,
) -> CoreResult<Vec<ArchStep>> {
    let span = to.unix_seconds() - from.unix_seconds();
    if !(step_s.is_finite() && step_s >= 60.0)
        || span.is_nan()
        || span < 0.0
        || span / step_s > MAX_TIMELINE_STEPS as f64
    {
        return Err(CoreError::ValueOutOfRange {
            field: "timeline",
            reason: "Verlauf: Schritt mindestens 60 s, höchstens 400 Schritte",
        });
    }
    let steps = (span / step_s).floor() as usize;
    let mut out = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = UtcInstant::from_unix_seconds(from.unix_seconds() + i as f64 * step_s)?;
        let s = sky(ephemeris, input, t)?;
        let g = s.geometry();
        let c = s.center();
        out.push(ArchStep {
            utc: t,
            apex_azimuth_deg: g.apex_azimuth_deg,
            apex_elevation_deg: g.apex_elevation_observed_deg,
            tilt_deg: g.tilt_deg,
            center_azimuth_deg: c.azimuth_deg,
            center_elevation_deg: c.elevation_deg,
            center_visible: c.visible,
        });
    }
    Ok(out)
}

/// Galaktische Länge/Breite eines Himmelspunkts (ICRS) – für Prüfungen und Anzeige.
pub fn galactic_of(ra_rad: f64, dec_rad: f64) -> (f64, f64) {
    icrs_to_galactic(ra_rad, dec_rad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_edge_interpolates_and_validates() {
        let t = TerrainEdge {
            step_deg: 90.0,
            elevation_deg: vec![0.0, 2.0, 4.0, -90.0],
        };
        t.validate().expect("gültig");
        assert_eq!(t.at(45.0), Some(1.0));
        assert_eq!(t.at(405.0), Some(1.0));
        assert_eq!(t.at(200.0), None);
        let bad = TerrainEdge {
            step_deg: 90.0,
            elevation_deg: vec![0.0; 3],
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn ordering_puts_the_center_side_first() {
        assert_eq!(order_by_center([170.0, 350.0]), [350.0, 170.0]);
        assert_eq!(order_by_center([10.0, 190.0]), [10.0, 190.0]);
        assert!((angle_between(350.0, 10.0) + 20.0).abs() < 1e-12);
    }
}
