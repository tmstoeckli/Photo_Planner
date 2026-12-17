//! Suche nach Himmelsobjekten: HIP-Nummer, IAU-Name, Bayer-Bezeichnung, Sternbild, Deep-Sky (M/NGC/IC und Namen).

use crate::hipparcos::StarCatalog;
use crate::{SkyData, StarRef};
use serde::{Deserialize, Serialize};

/// Art eines Treffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HitKind {
    /// Stern.
    Star,
    /// Sternbild (Ort der Beschriftung).
    Constellation,
    /// Deep-Sky-Objekt (OpenNGC).
    DeepSky,
}

/// Treffer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyHit {
    /// Art.
    pub kind: HitKind,
    /// Stabile Kennung: `HIP 32349` oder `CON Ori`.
    pub id: String,
    /// Anzeigetext, z. B. «Sirius (α CMa, HIP 32349)».
    pub label: String,
    /// Helligkeit [mag], falls Stern.
    pub mag: Option<f64>,
    /// Sternbild (Abkürzung).
    pub constellation: Option<String>,
    /// `true`, wenn der Stern im geladenen Hipparcos-Paket steht (sonst Ort aus der IAU-Liste, ohne Eigenbewegung).
    pub in_catalog: bool,
    /// Typ des Deep-Sky-Objekts (deutsch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_type: Option<String>,
    /// Grosse Achse [′] (Deep-Sky).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub major_arcmin: Option<f64>,
    /// Kleine Achse [′] (Deep-Sky).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minor_arcmin: Option<f64>,
}

/// Treffer zu einem Deep-Sky-Objekt.
pub fn deep_sky_hit(o: &crate::DeepSkyObject) -> SkyHit {
    SkyHit {
        kind: HitKind::DeepSky,
        id: format!("DSO {}", o.id),
        label: o.label(),
        mag: o.mag(),
        constellation: Some(o.constellation.clone()),
        in_catalog: true,
        object_type: Some(o.kind_de().to_string()),
        major_arcmin: o.major_arcmin,
        minor_arcmin: o.minor_arcmin,
    }
}

const GREEK: &[(&str, &str, &str)] = &[
    ("alf", "α", "alpha"),
    ("bet", "β", "beta"),
    ("gam", "γ", "gamma"),
    ("del", "δ", "delta"),
    ("eps", "ε", "epsilon"),
    ("zet", "ζ", "zeta"),
    ("eta", "η", "eta"),
    ("tet", "θ", "theta"),
    ("iot", "ι", "iota"),
    ("kap", "κ", "kappa"),
    ("lam", "λ", "lambda"),
    ("mu.", "μ", "mu"),
    ("nu.", "ν", "nu"),
    ("ksi", "ξ", "xi"),
    ("omi", "ο", "omicron"),
    ("pi.", "π", "pi"),
    ("rho", "ρ", "rho"),
    ("sig", "σ", "sigma"),
    ("tau", "τ", "tau"),
    ("ups", "υ", "upsilon"),
    ("phi", "φ", "phi"),
    ("chi", "χ", "chi"),
    ("psi", "ψ", "psi"),
    ("ome", "ω", "omega"),
];

/// Text für den Vergleich: Kleinbuchstaben, ohne Diakritika, Apostrophe, Bindestriche und Punkte.
pub(crate) fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ā' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'ō' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .flat_map(char::to_lowercase)
        .filter(|c| !matches!(c, '\'' | '-' | '.'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Bayer-Kürzel normalisieren: `α`, `alf`, `alpha` → `alf`; Ziffern bleiben (`tet01` → `tet1`).
fn bayer_key(s: &str) -> Option<String> {
    let lower = s.to_lowercase();
    let letters: String = lower.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let digits: String = lower
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .collect::<String>()
        .trim_start_matches('0')
        .to_string();
    let base = GREEK
        .iter()
        .find(|(a, g, l)| letters == a.trim_end_matches('.') || letters == *g || letters == *l)?;
    Some(format!("{}{}", base.0.trim_end_matches('.'), digits))
}

/// Text eines Sterntreffers.
pub fn star_label(data: &SkyData, hip: Option<u32>, name: Option<&crate::names::StarName>) -> String {
    let mut parts = Vec::new();
    if let Some(n) = name {
        if let (Some(g), c) = (&n.bayer_greek, &n.constellation) {
            parts.push(format!("{g} {c}"));
        }
    }
    if let Some(h) = hip {
        parts.push(format!("HIP {h}"));
    }
    let _ = data;
    match name {
        Some(n) if parts.is_empty() => n.name.clone(),
        Some(n) => format!("{} ({})", n.name, parts.join(", ")),
        None => parts.join(", "),
    }
}

/// Sucht nach Objekten. Höchstens `limit` Treffer, hellste Sterne zuerst.
pub fn search(data: &SkyData, catalog: Option<&StarCatalog>, query: &str, limit: usize) -> Vec<SkyHit> {
    let q = fold(query);
    if q.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<SkyHit> = Vec::new();
    let star_hit = |hip: Option<u32>, name: Option<&crate::names::StarName>| -> Option<SkyHit> {
        let r = data.star(catalog, hip, name)?;
        Some(SkyHit {
            kind: HitKind::Star,
            id: match (hip, name) {
                (Some(h), _) => format!("HIP {h}"),
                (None, Some(n)) => format!("IAU {}", n.name_ascii),
                _ => return None,
            },
            label: star_label(data, hip, name),
            mag: r.mag,
            constellation: name.map(|n| n.constellation.clone()),
            in_catalog: matches!(r.source, StarRef::Catalog(_)),
            object_type: None,
            major_arcmin: None,
            minor_arcmin: None,
        })
    };

    // HIP-Nummer
    let digits = q.trim_start_matches("hip").trim();
    if let Ok(hip) = digits.parse::<u32>() {
        let name = data.names.iter().find(|n| n.hip == Some(hip));
        if let Some(h) = star_hit(Some(hip), name) {
            hits.push(h);
        }
        return hits;
    }

    // Deep-Sky-Bezeichnung: «M 31», «NGC 7000», «IC 434», «Mel 22»
    let dso_key = crate::deepsky::key(query);
    if dso_key.starts_with(|c: char| c.is_ascii_alphabetic())
        && dso_key.chars().any(|c| c.is_ascii_digit())
        && !q.starts_with("hip")
    {
        let found = data.deep_sky.search(query, &q, limit);
        if !found.is_empty() {
            return found.into_iter().map(deep_sky_hit).collect();
        }
    }

    // Bayer: «α CMa», «alf cma», «alpha ori»
    let words: Vec<&str> = q.split(' ').collect();
    if words.len() == 2 {
        if let (Some(key), Some(con)) = (
            bayer_key(words[0]),
            data.constellations.list.iter().find(|c| {
                c.id.eq_ignore_ascii_case(words[1]) || fold(&c.genitive) == words[1] || fold(&c.name) == words[1]
            }),
        ) {
            for n in data.names.iter().filter(|n| {
                n.constellation.eq_ignore_ascii_case(&con.id)
                    && n.bayer_ascii.as_deref().and_then(bayer_key).as_deref() == Some(key.as_str())
            }) {
                if let Some(h) = star_hit(n.hip, Some(n)) {
                    hits.push(h);
                }
            }
            if !hits.is_empty() {
                return hits;
            }
        }
    }

    // Namen (Anfang passt), Sternbilder
    for n in &data.names {
        if fold(&n.name).starts_with(&q) || fold(&n.name_ascii).starts_with(&q) {
            if let Some(h) = star_hit(n.hip, Some(n)) {
                hits.push(h);
            }
        }
    }
    for c in &data.constellations.list {
        if c.id.eq_ignore_ascii_case(&q)
            || fold(&c.name).starts_with(&q)
            || fold(&c.name_de).starts_with(&q)
            || fold(&c.genitive).starts_with(&q)
        {
            hits.push(SkyHit {
                kind: HitKind::Constellation,
                id: format!("CON {}", c.id),
                label: if c.name_de == c.name {
                    format!("Sternbild {} ({})", c.name, c.id)
                } else {
                    format!("Sternbild {} – {} ({})", c.name_de, c.name, c.id)
                },
                mag: None,
                constellation: Some(c.id.clone()),
                in_catalog: true,
                object_type: None,
                major_arcmin: None,
                minor_arcmin: None,
            });
        }
    }
    // Deep-Sky-Namen (Teilwort, deutsch oder englisch); nach Sternen und Sternbildern
    let named: Vec<SkyHit> = data
        .deep_sky
        .search(query, &q, limit)
        .into_iter()
        .map(deep_sky_hit)
        .collect();
    hits.sort_by(|a, b| {
        let exact = |h: &SkyHit| !fold(&h.label).starts_with(&format!("{q} ")) && fold(&h.label) != q;
        exact(a)
            .cmp(&exact(b))
            .then(a.mag.unwrap_or(99.0).total_cmp(&b.mag.unwrap_or(99.0)))
    });
    hits.extend(named);
    hits.truncate(limit);
    hits
}
