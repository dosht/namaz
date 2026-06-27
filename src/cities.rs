//! Embedded world-city database (GeoNames cities15000, population-sorted)
//! with fuzzy search. Each row: name, country, admin, lat, lon, timezone.

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::sync::OnceLock;

const RAW: &str = include_str!("../data/cities.tsv");

#[derive(Clone, Debug)]
pub struct City {
    pub name: String,
    pub country: String,
    #[allow(dead_code)]
    pub admin: String,
    pub lat: f64,
    pub lon: f64,
    pub tz: String,
}

impl City {
    /// "Istanbul, TR" — compact label for lists.
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        format!("{}, {}", self.name, self.country)
    }
}

static DB: OnceLock<Vec<City>> = OnceLock::new();

pub fn db() -> &'static Vec<City> {
    DB.get_or_init(|| {
        RAW.lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                let name = f.next()?.to_string();
                let country = f.next()?.to_string();
                let admin = f.next()?.to_string();
                let lat = f.next()?.parse().ok()?;
                let lon = f.next()?.parse().ok()?;
                let tz = f.next()?.to_string();
                Some(City {
                    name,
                    country,
                    admin,
                    lat,
                    lon,
                    tz,
                })
            })
            .collect()
    })
}

/// Fuzzy-search cities; returns up to `limit` best matches.
/// Ties are broken by population order (DB is pre-sorted), via index bonus.
pub fn search(query: &str, limit: usize) -> Vec<&'static City> {
    let cities = db();
    if query.trim().is_empty() {
        return cities.iter().take(limit).collect();
    }
    let matcher = SkimMatcherV2::default().ignore_case();
    let mut scored: Vec<(i64, usize, &'static City)> = cities
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            // match against "Name, COUNTRY" so country codes are searchable too
            let hay = format!("{}, {}", c.name, c.country);
            matcher.fuzzy_match(&hay, query).map(|s| (s, i, c))
        })
        .collect();
    // higher score first; for equal scores, earlier index (= larger city) first
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().take(limit).map(|(_, _, c)| c).collect()
}

/// Find the DB city nearest to a lat/lon (for resolving auto-detected coords
/// to a known timezone + label).
pub fn nearest(lat: f64, lon: f64) -> Option<&'static City> {
    db().iter().min_by(|a, b| {
        let da = (a.lat - lat).powi(2) + (a.lon - lon).powi(2);
        let db_ = (b.lat - lat).powi(2) + (b.lon - lon).powi(2);
        da.partial_cmp(&db_).unwrap_or(std::cmp::Ordering::Equal)
    })
}
