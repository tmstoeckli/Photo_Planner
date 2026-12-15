//! Tagesereignisse von Sonne und Mond für einen Standort (AST-001): Auf-/Untergang am
//! mathematischen Horizont, Kulmination und **Scheibenkontakte am Geländehorizont**, dazu
//! Beleuchtung, nächste Mondphasen und Perigäum/Apogäum. Für die Zeitleiste (AST-002) zusätzlich
//! Dämmerung, goldene/blaue Stunde, frei gewählte Sonnenhöhen und die Bahnkurven über den Tag.
//!
//! Geländehorizont: Strahlen im Höhenmodell mit terrestrischer Refraktion k = 0,13 (wie im
//! Sucher), Himmelskörper mit Refraktion der Standardatmosphäre. Ohne Gelände in einer Richtung
//! (Strahl trifft nichts) gilt die Kimmtiefe des Meereshorizonts aus der Kamerahöhe.

use crate::{push_source, push_unique, TERRAIN_REFRACTION_K};
use pp_astro::{
    elevation_crossings, horizon_crossings, lunar_distance_extremes, lunar_phases, moon_illumination, sun_bands, track,
    transits, BandInterval, Body, DistanceExtreme, ElevationCrossing, HorizonCrossing, Illumination, Limb, PhaseEvent,
    RefractionMode, SofaEphemeris, TrackPoint, Transit,
};
use pp_core::coords::GeodeticPosition;
use pp_core::provenance::{
    units_map, CalculationResult, DataSourceRef, MethodInfo, Uncertainty, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::{horizon_profile, ElevationModel};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Azimutraster des Geländehorizonts für die Kontaktsuche [°].
const AZ_BUCKET_DEG: f64 = 0.05;
/// Raster der Grobabtastung für die Höchstwerte des Horizonts [°].
const COARSE_STEP_DEG: f64 = 0.5;
/// Sicherheitsabstand zur groben Horizont-Schranke [°] (schmale Gipfel zwischen den Grobstrahlen).
const COARSE_MARGIN_DEG: f64 = 1.5;
/// Abtastschritt am Gelände [s] (Mond bewegt sich ≈ 0,25°/min; Scheibe 0,5°).
const TERRAIN_STEP_S: f64 = 60.0;
/// Abtastschritt am mathematischen Horizont [s].
const SKY_STEP_S: f64 = 600.0;
/// Punktabstand der Bahnkurven für die Zeitleiste [s].
pub const TIMELINE_STEP_S: f64 = 600.0;

/// Ereignisse eines Körpers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyEvents {
    /// `sun` oder `moon`.
    pub body: String,
    /// Auf-/Untergang des Oberrands am mathematischen Horizont, Refraktion 34′ (Almanach).
    pub astronomical: Vec<HorizonCrossing>,
    /// Obere Kulmination(en).
    pub transits: Vec<Transit>,
    /// Durchgänge von Oberrand, Mitte und Unterrand durch den Geländehorizont, zeitlich sortiert.
    pub terrain_contacts: Vec<HorizonCrossing>,
}

/// Ergebnis für einen Tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayEvents {
    /// Zeitfenster Anfang (UTC).
    pub from: UtcInstant,
    /// Zeitfenster Ende (UTC).
    pub to: UtcInstant,
    /// Sonne und Mond.
    pub bodies: Vec<BodyEvents>,
    /// Beleuchtung des Mondes zum gewählten Zeitpunkt.
    pub moon_illumination: Illumination,
    /// Hauptphasen ab Fensterbeginn (die nächsten vier).
    pub next_phases: Vec<PhaseEvent>,
    /// Nächstes Perigäum und Apogäum ab Fensterbeginn.
    pub next_distance_extremes: Vec<DistanceExtreme>,
    /// `true`, wenn alle verwendeten Horizontrichtungen bis zur Suchdistanz auf Höhendaten beruhen.
    pub horizon_complete: bool,
    /// Helligkeitsbänder der Sonne (Nacht, Dämmerungen, Tag, blaue und goldene Stunde), nach Beginn sortiert.
    pub sun_bands: Vec<BandInterval>,
    /// Durchgänge des Sonnenmittelpunkts durch die frei gewählten Höhen (geometrisch, ohne Refraktion).
    pub sun_elevation_crossings: Vec<ElevationCrossing>,
    /// Bahnkurven von Sonne und Mond über das Fenster im Abstand [`TIMELINE_STEP_S`] (Zeitleiste).
    pub timeline: Vec<TimelineCurve>,
}

/// Bahnkurve eines Körpers für die Zeitleiste; dieselbe Rechnung wie die Körper im Sucher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineCurve {
    /// `sun` oder `moon`.
    pub body: String,
    /// Punkte mit Azimut, Höhe ohne und mit Refraktion.
    pub points: Vec<TrackPoint>,
}

/// Geländehorizont mit Zwischenspeicher je Azimutraster.
struct TerrainHorizon<'a> {
    camera: &'a GeodeticPosition,
    dem: &'a dyn ElevationModel,
    max_distance_m: f64,
    cache: HashMap<i64, f64>,
    complete: bool,
    dip_deg: f64,
    max_deg: f64,
    min_deg: f64,
    warnings: Vec<Warning>,
    sources: Vec<DataSourceRef>,
}

impl<'a> TerrainHorizon<'a> {
    fn new(camera: &'a GeodeticPosition, dem: &'a dyn ElevationModel, max_distance_m: f64) -> CoreResult<Self> {
        // Kimmtiefe (geometrisch, mit k = 0,13 reduziert) aus der Höhe über dem Gelände-Nullpunkt.
        let r = 6_371_000.0;
        let dip_deg = -(2.0 * camera.height.meters.max(0.0) / r).sqrt().to_degrees() * (1.0 - TERRAIN_REFRACTION_K);
        let coarse = horizon_profile(
            camera,
            dem,
            0.0,
            360.0 - COARSE_STEP_DEG,
            COARSE_STEP_DEG,
            max_distance_m,
            TERRAIN_REFRACTION_K,
        )?;
        let mut me = TerrainHorizon {
            camera,
            dem,
            max_distance_m,
            cache: HashMap::new(),
            complete: coarse.value.complete,
            dip_deg,
            max_deg: f64::MIN,
            min_deg: f64::MAX,
            warnings: Vec::new(),
            sources: Vec::new(),
        };
        push_unique(&mut me.warnings, &coarse.warnings);
        push_source(&mut me.sources, &coarse.sources);
        for p in &coarse.value.points {
            let e = me.effective(p.elevation_deg);
            me.max_deg = me.max_deg.max(e);
            me.min_deg = me.min_deg.min(e);
        }
        Ok(me)
    }

    fn effective(&self, elevation_deg: f64) -> f64 {
        if elevation_deg < -89.0 {
            self.dip_deg
        } else {
            elevation_deg.max(self.dip_deg)
        }
    }

    fn ray(&mut self, bucket: i64) -> CoreResult<f64> {
        if let Some(v) = self.cache.get(&bucket) {
            return Ok(*v);
        }
        let az = (bucket as f64 * AZ_BUCKET_DEG).rem_euclid(360.0);
        let p = horizon_profile(
            self.camera,
            self.dem,
            az,
            az,
            1.0,
            self.max_distance_m,
            TERRAIN_REFRACTION_K,
        )?;
        self.complete &= p.value.complete;
        let e = self.effective(p.value.points.first().map_or(-90.0, |x| x.elevation_deg));
        self.cache.insert(bucket, e);
        Ok(e)
    }

    /// Horizonthöhe in Richtung `az`; weit über/unter dem Horizont nur eine Schranke.
    fn at(&mut self, az: f64, limb_elevation_deg: f64) -> CoreResult<f64> {
        if limb_elevation_deg > self.max_deg + COARSE_MARGIN_DEG {
            return Ok(self.max_deg + COARSE_MARGIN_DEG);
        }
        if limb_elevation_deg < self.min_deg - COARSE_MARGIN_DEG {
            return Ok(self.min_deg - COARSE_MARGIN_DEG);
        }
        let x = az / AZ_BUCKET_DEG;
        let b0 = x.floor() as i64;
        let f = x - x.floor();
        let (e0, e1) = (self.ray(b0)?, self.ray(b0 + 1)?);
        Ok(e0 + f * (e1 - e0))
    }
}

/// Tagesereignisse für Kamera und Zeitfenster. `instant` bestimmt die Beleuchtung des Mondes,
/// `sun_elevations_deg` sind frei gewählte Sonnenhöhen (Mittelpunkt, ohne Refraktion).
pub fn day_events(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    from: UtcInstant,
    to: UtcInstant,
    instant: UtcInstant,
    max_distance_m: f64,
    sun_elevations_deg: &[f64],
) -> CoreResult<CalculationResult<DayEvents>> {
    let eph = SofaEphemeris;
    let mut terrain = TerrainHorizon::new(camera, dem, max_distance_m)?;
    let mut bodies = Vec::new();
    for body in [Body::Sun, Body::Moon] {
        let mut flat = |_az: f64, _h: f64| Ok(0.0);
        let astronomical = horizon_crossings(
            &eph,
            body,
            camera,
            from,
            to,
            Limb::Upper,
            RefractionMode::Almanac,
            SKY_STEP_S,
            &mut flat,
        )?;
        let tr = transits(&eph, body, camera, from, to)?;
        let mut contacts = Vec::new();
        for limb in [Limb::Upper, Limb::Center, Limb::Lower] {
            let mut h = |az: f64, e: f64| terrain.at(az, e);
            contacts.extend(horizon_crossings(
                &eph,
                body,
                camera,
                from,
                to,
                limb,
                RefractionMode::Standard,
                TERRAIN_STEP_S,
                &mut h,
            )?);
        }
        contacts.sort_by_key(|c| c.utc);
        bodies.push(BodyEvents {
            body: body.as_str().to_owned(),
            astronomical,
            transits: tr,
            terrain_contacts: contacts,
        });
    }
    let lookahead = from.plus_seconds(35.0 * 86_400.0)?;
    let mut next_phases = lunar_phases(&eph, from, lookahead)?;
    next_phases.truncate(4);
    let mut extremes = lunar_distance_extremes(&eph, from, lookahead)?;
    extremes.truncate(2);
    let bands = sun_bands(&eph, camera, from, to)?;
    let custom = elevation_crossings(&eph, camera, from, to, sun_elevations_deg, RefractionMode::None)?;
    let mut timeline = Vec::new();
    for body in [Body::Sun, Body::Moon] {
        timeline.push(TimelineCurve {
            body: body.as_str().to_owned(),
            points: track(&eph, body, camera, from, to, TIMELINE_STEP_S)?,
        });
    }

    let mut warnings = terrain.warnings.clone();
    if !terrain.complete {
        warnings.push(Warning::new(
            WarningCode::ApproximateModel,
            "Geländehorizont nicht überall bis zur Suchdistanz durch Höhendaten gedeckt; Kontakte in diesen Richtungen können fehlen oder zu früh/spät sein.",
        ));
    }
    warnings.push(Warning::new(
        WarningCode::Ut1Assumed,
        "UT1 = UTC angenommen (Zeitfehler der Ereignisse < 1 s).",
    ));
    warnings.push(Warning::new(
        WarningCode::ApproximateModel,
        "Kontakte am Gelände mit Standardatmosphäre (10 °C, 1010 hPa); Auf-/Untergang am mathematischen Horizont nach Almanach-Konvention (34′). \
         Anomale Refraktion kann Kontakte in Horizontnähe um Minuten verschieben.",
    ));
    let mut sources = terrain.sources.clone();
    push_source(
        &mut sources,
        &[DataSourceRef {
            id: "sofa-ephemerides".into(),
            version: "sofars 0.6.3 (IAU SOFA moon98/epv00)".into(),
        }],
    );
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: DayEvents {
            from,
            to,
            bodies,
            moon_illumination: moon_illumination(&eph, camera, instant)?,
            next_phases,
            next_distance_extremes: extremes,
            horizon_complete: terrain.complete,
            sun_bands: bands,
            sun_elevation_crossings: custom,
            timeline,
        },
        units: units_map(&[
            ("bodies[].terrainContacts[].azimuthDeg", "deg"),
            ("bodies[].terrainContacts[].horizonElevationDeg", "deg"),
            ("moonIllumination.distanceKm", "km"),
            ("sunBands[].lowerDeg", "deg"),
            ("sunElevationCrossings[].levelDeg", "deg"),
            ("timeline[].points[].elevationObservedDeg", "deg"),
        ]),
        method: MethodInfo {
            id: "viewfinder.day-events.v1".into(),
            description: "Ereignissuche (Abtastung + Bisektion) gegen mathematischen und Geländehorizont (AST-001, T-06); \
                          Dämmerung/goldene/blaue Stunde nach geometrischer Mittelpunktshöhe (AST-002, T-06b)"
                .into(),
            implementation_version: env!("CARGO_PKG_VERSION").into(),
        },
        sources,
        uncertainty: Uncertainty::unknown(
            "Astronomie gegen JPL Horizons ≤ 1 s (T-06, T-06b); Kontakte am Gelände zusätzlich durch Höhenmodell (Raster, Gipfelunterschätzung) und Refraktion begrenzt",
        ),
        warnings,
        calculated_at: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_core::coords::{Height, VerticalReference};
    use pp_core::CoreError;

    /// Ringwall: Gelände 1 000 m hoch ab 5 km Entfernung um (46.6, 7.9), sonst 0 m.
    struct Ring {
        lat0: f64,
        lon0: f64,
        radius_m: f64,
        height_m: f64,
    }

    impl ElevationModel for Ring {
        fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
            let dy = (lat - self.lat0).to_radians() * 6_371_000.0;
            let dx = (lon - self.lon0).to_radians() * 6_371_000.0 * self.lat0.to_radians().cos();
            Ok(Some(if dx.hypot(dy) >= self.radius_m {
                self.height_m
            } else {
                0.0
            }))
        }
        fn vertical_reference(&self) -> VerticalReference {
            VerticalReference::Egm2008
        }
        fn ground_spacing_m(&self) -> f64 {
            30.0
        }
        fn source(&self) -> DataSourceRef {
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "ring".into(),
            }
        }
    }

    fn utc(s: &str) -> UtcInstant {
        UtcInstant::parse_iso8601(s).expect("utc")
    }

    #[test]
    fn contacts_follow_limb_order_and_lie_on_the_ring() {
        let dem = Ring {
            lat0: 46.6,
            lon0: 7.9,
            radius_m: 5_000.0,
            height_m: 1_000.0,
        };
        let camera =
            GeodeticPosition::from_degrees(46.6, 7.9, Height::new(1.6, VerticalReference::Egm2008).expect("h"))
                .expect("p");
        let r = day_events(
            &camera,
            &dem,
            utc("2027-03-20T00:00:00Z"),
            utc("2027-03-21T00:00:00Z"),
            utc("2027-03-20T12:00:00Z"),
            20_000.0,
            &[],
        )
        .expect("ok")
        .value;
        let sun = &r.bodies[0];
        // Ring ≈ atan(1000/5000) ≈ 11,3° (mit Erdkrümmung/Refraktion knapp darunter).
        let rising: Vec<_> = sun.terrain_contacts.iter().filter(|c| c.rising).collect();
        let setting: Vec<_> = sun.terrain_contacts.iter().filter(|c| !c.rising).collect();
        assert_eq!(rising.len(), 3, "{:?}", sun.terrain_contacts);
        assert_eq!(setting.len(), 3);
        assert_eq!(
            rising.iter().map(|c| c.limb).collect::<Vec<_>>(),
            vec![Limb::Upper, Limb::Center, Limb::Lower]
        );
        assert_eq!(
            setting.iter().map(|c| c.limb).collect::<Vec<_>>(),
            vec![Limb::Lower, Limb::Center, Limb::Upper]
        );
        for c in &sun.terrain_contacts {
            assert!((10.9..11.4).contains(&c.horizon_elevation_deg), "{c:?}");
        }
        // Die Sonne erscheint über dem Ringwall deutlich nach dem astronomischen Aufgang.
        let astro_rise = sun.astronomical.iter().find(|c| c.rising).expect("Aufgang");
        assert!(rising[0].utc.unix_seconds() - astro_rise.utc.unix_seconds() > 3_600.0);
        // Oberrand → Unterrand dauert bei 0,53° Durchmesser einige Minuten.
        let dur = rising[2].utc.unix_seconds() - rising[0].utc.unix_seconds();
        assert!((120.0..600.0).contains(&dur), "{dur} s");
        assert!(r.horizon_complete);
        assert_eq!(r.next_phases.len(), 4);
    }

    #[test]
    fn missing_data_is_reported_not_invented() {
        struct Empty;
        impl ElevationModel for Empty {
            fn elevation_m(&self, _: f64, _: f64) -> CoreResult<Option<f64>> {
                Ok(None)
            }
            fn vertical_reference(&self) -> VerticalReference {
                VerticalReference::Egm2008
            }
            fn ground_spacing_m(&self) -> f64 {
                30.0
            }
            fn source(&self) -> DataSourceRef {
                DataSourceRef {
                    id: "synthetic-test-data".into(),
                    version: "leer".into(),
                }
            }
        }
        let camera =
            GeodeticPosition::from_degrees(46.6, 7.9, Height::new(500.0, VerticalReference::Egm2008).expect("h"))
                .expect("p");
        let r = day_events(
            &camera,
            &Empty,
            utc("2027-03-20T00:00:00Z"),
            utc("2027-03-21T00:00:00Z"),
            utc("2027-03-20T12:00:00Z"),
            20_000.0,
            &[],
        );
        match r {
            Ok(r) => {
                assert!(!r.value.horizon_complete);
                assert!(r.warnings.iter().any(|w| w.message.contains("nicht überall")));
            }
            Err(e) => assert!(matches!(e, CoreError::ElevationDataUnavailable { .. }), "{e:?}"),
        }
    }
}
