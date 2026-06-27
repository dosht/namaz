//! IP-based location auto-detection via ip-api.com (no key required).

use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize)]
struct IpApi {
    city: String,
    lat: f64,
    lon: f64,
    timezone: String,
    #[serde(rename = "countryCode")]
    country_code: String,
}

#[derive(Clone, Debug)]
pub struct DetectedLocation {
    pub city: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
    pub tz: String,
}

/// Best-effort geolocation. Returns None if offline or the request fails.
pub fn detect() -> Option<DetectedLocation> {
    let url = "http://ip-api.com/json/?fields=city,lat,lon,timezone,countryCode";
    let resp = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(6))
        .build()
        .get(url)
        .call()
        .ok()?;
    let r: IpApi = resp.into_json().ok()?;
    Some(DetectedLocation {
        city: r.city,
        country: r.country_code,
        lat: r.lat,
        lon: r.lon,
        tz: r.timezone,
    })
}
