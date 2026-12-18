//! Suchaufträge in Zeitabschnitten (SRCH-004, P4 Etappe 3, ADR-0031).
//!
//! Ein Auftrag über bis zu zehn Jahre wird in **Kalendermonate (UTC)** geteilt (ein Rest unter einem Tag am
//! Anfang gehört zum folgenden Monat). Jeder Abschnitt ist eine
//! gewöhnliche Rückwärtssuche ([`crate::run_search`]); sein Ende reicht [`OVERLAP_S`] in den nächsten Monat,
//! damit ein Ereignis an der Grenze sicher erfasst wird. [`merge`] führt die Ergebnisse zusammen: Treffer
//! desselben Ereignisses (weniger als 10 min und 150 m auseinander) erscheinen einmal, mit dem besseren Score;
//! Rangfolge und Kürzung wie in der Einzelsuche. Die Scores sind absolut (nicht relativ zu anderen Treffern),
//! deshalb ist die Rangfolge nach dem Zusammenführen dieselbe wie bei einer Suche am Stück.

use crate::{Candidate, Rejection, SearchReport, SearchRequest};
use pp_core::provenance::CalculationResult;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::Serialize;

/// Längster Zeitraum eines Auftrags [Tage] (10 Jahre).
pub const MAX_JOB_SPAN_DAYS: f64 = 10.0 * 366.0;

/// Überlappung eines Abschnitts in den nächsten [s].
pub const OVERLAP_S: f64 = 3600.0;

/// Treffer gelten als dasselbe Ereignis, wenn sie zeitlich näher liegen [s] …
pub const SAME_EVENT_S: f64 = 600.0;

/// … und räumlich näher [m].
pub const SAME_EVENT_M: f64 = 150.0;

/// Höchstzahl Erklärungen im zusammengeführten Ergebnis.
const MAX_EXPLANATIONS: usize = 12;

/// Höchstzahl Warnungen im zusammengeführten Ergebnis.
const MAX_WARNINGS: usize = 20;

/// Zeitabschnitt eines Auftrags.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chunk {
    /// Index (0 = erster).
    pub index: usize,
    /// Beginn (UTC).
    pub start_utc: String,
    /// Ende einschliesslich Überlappung (UTC).
    pub end_utc: String,
}

/// Tage seit 1970-01-01 für ein Datum des gregorianischen Kalenders (Howard Hinnant, «days_from_civil»).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Datum zu Tagen seit 1970-01-01 (Umkehrung von [`days_from_civil`]).
fn civil_from_days(z: i64) -> (i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m)
}

/// Beginn des nächsten Kalendermonats (UTC) nach `t` [Unix-Sekunden].
fn next_month_start(t: f64) -> f64 {
    let (y, m) = civil_from_days((t / 86_400.0).floor() as i64);
    let (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_from_civil(y, m, 1) as f64 * 86_400.0
}

fn iso(t: f64) -> CoreResult<String> {
    Ok(UtcInstant::from_unix_seconds(t)?.to_iso8601())
}

/// Prüft einen Auftrag (Anfrage wie die Einzelsuche, Zeitraum bis 10 Jahre) und teilt ihn in Monate.
pub fn plan_chunks(req: &SearchRequest) -> CoreResult<Vec<Chunk>> {
    req.validate()?;
    let from = UtcInstant::parse_iso8601(&req.start_utc)?.unix_seconds();
    let to = UtcInstant::parse_iso8601(&req.end_utc)?.unix_seconds();
    if to <= from || (to - from) / 86_400.0 > MAX_JOB_SPAN_DAYS {
        return Err(CoreError::ValueOutOfRange {
            field: "endUtc",
            reason: "Zeitraum muss positiv und höchstens 10 Jahre lang sein",
        });
    }
    let mut out = Vec::new();
    let mut t = from;
    while t < to {
        let mut next = next_month_start(t);
        // Ein Rest unter einem Tag (z. B. 31.12. 23:00 UTC = 1.1. 00:00 Ortszeit) gehört zum nächsten Monat.
        if next - t < 86_400.0 && next < to {
            next = next_month_start(next);
        }
        let next = next.min(to);
        out.push(Chunk {
            index: out.len(),
            start_utc: iso(t)?,
            end_utc: iso((next + OVERLAP_S).min(to))?,
        });
        t = next;
    }
    Ok(out)
}

/// Anfrage für einen Abschnitt.
pub fn chunk_request(req: &SearchRequest, chunk: &Chunk) -> SearchRequest {
    SearchRequest {
        start_utc: chunk.start_utc.clone(),
        end_utc: chunk.end_utc.clone(),
        ..req.clone()
    }
}

fn seconds(c: &Candidate) -> f64 {
    UtcInstant::parse_iso8601(&c.utc).map_or(f64::NAN, |t| t.unix_seconds())
}

/// Abstand zweier Standorte [m] (lokal eben, für die Grenze von 150 m genau genug).
fn distance_m(a: &Candidate, b: &Candidate) -> f64 {
    const R: f64 = 6_371_000.0;
    let lat = 0.5 * (a.observer.latitude_deg + b.observer.latitude_deg).to_radians();
    let dy = (a.observer.latitude_deg - b.observer.latitude_deg).to_radians() * R;
    let dx = (a.observer.longitude_deg - b.observer.longitude_deg).to_radians() * R * lat.cos();
    dx.hypot(dy)
}

fn same_event(a: &Candidate, b: &Candidate) -> bool {
    (seconds(a) - seconds(b)).abs() < SAME_EVENT_S && distance_m(a, b) < SAME_EVENT_M
}

/// Reihenfolge wie in der Einzelsuche: Score absteigend, dann Zeit, dann Standort.
fn order(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    b.score
        .total_cmp(&a.score)
        .then_with(|| a.utc.cmp(&b.utc))
        .then_with(|| a.observer.latitude_deg.total_cmp(&b.observer.latitude_deg))
        .then_with(|| a.observer.longitude_deg.total_cmp(&b.observer.longitude_deg))
}

/// Führt das Ergebnis eines weiteren Abschnitts in den bisherigen Stand ein.
pub fn merge(
    acc: Option<CalculationResult<SearchReport>>,
    next: CalculationResult<SearchReport>,
    max_results: usize,
) -> CalculationResult<SearchReport> {
    let Some(mut acc) = acc else {
        let mut first = next;
        let r = &mut first.value;
        let candidates = std::mem::take(&mut r.candidates);
        r.candidates = rank(Vec::new(), candidates, max_results);
        r.explanation = explanation(Vec::new(), std::mem::take(&mut r.explanation), r.candidates.is_empty());
        return first;
    };
    let a = &mut acc.value;
    let b = next.value;
    a.candidates = rank(std::mem::take(&mut a.candidates), b.candidates, max_results);
    a.rejections = rejections(std::mem::take(&mut a.rejections), b.rejections);
    a.explanation = explanation(
        std::mem::take(&mut a.explanation),
        b.explanation,
        a.candidates.is_empty(),
    );
    a.stats.ephemeris_samples += b.stats.ephemeris_samples;
    a.stats.raw_candidates += b.stats.raw_candidates;
    a.stats.after_prefilter += b.stats.after_prefilter;
    a.stats.evaluated += b.stats.evaluated;
    a.stats.duration_ms += b.stats.duration_ms;
    for w in next.warnings {
        if acc.warnings.len() < MAX_WARNINGS && !acc.warnings.iter().any(|x| x.code == w.code && x.message == w.message)
        {
            acc.warnings.push(w);
        }
    }
    for s in next.sources {
        if !acc.sources.iter().any(|x| x.id == s.id && x.version == s.version) {
            acc.sources.push(s);
        }
    }
    acc.calculated_at = next.calculated_at.or(acc.calculated_at);
    acc
}

fn rank(mut all: Vec<Candidate>, more: Vec<Candidate>, max_results: usize) -> Vec<Candidate> {
    for c in more {
        match all.iter().position(|x| same_event(x, &c)) {
            Some(i) => {
                if order(&c, &all[i]).is_lt() {
                    all[i] = c;
                }
            }
            None => all.push(c),
        }
    }
    all.sort_by(order);
    all.truncate(max_results);
    for (i, c) in all.iter_mut().enumerate() {
        c.rank = i + 1;
    }
    all
}

fn rejections(mut all: Vec<Rejection>, more: Vec<Rejection>) -> Vec<Rejection> {
    for r in more {
        match all.iter_mut().find(|x| x.code == r.code) {
            Some(x) => x.count += r.count,
            None => all.push(r),
        }
    }
    all
}

/// Erklärungen nur, solange es keine Treffer gibt (wie in der Einzelsuche); gleiche Texte einmal.
fn explanation(mut all: Vec<String>, more: Vec<String>, empty: bool) -> Vec<String> {
    if !empty {
        return Vec::new();
    }
    for e in more {
        if !all.contains(&e) {
            all.push(e);
        }
    }
    if all.len() > MAX_EXPLANATIONS {
        let rest = all.len() - (MAX_EXPLANATIONS - 1);
        all.truncate(MAX_EXPLANATIONS - 1);
        all.push(format!("… und {rest} weitere Hinweise aus anderen Monaten."));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_helpers_round_trip() {
        for (y, m) in [(1970, 1), (2000, 2), (2024, 2), (2026, 12), (2100, 3)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, 1)), (y, m));
            assert_eq!(civil_from_days(days_from_civil(y, m, 28)), (y, m));
        }
        // 1.3.2024 nach dem Schalttag.
        assert_eq!(days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 1), 29);
        let t = days_from_civil(2026, 12, 18) as f64 * 86_400.0 + 3600.0;
        assert_eq!(next_month_start(t), days_from_civil(2027, 1, 1) as f64 * 86_400.0);
    }
}
