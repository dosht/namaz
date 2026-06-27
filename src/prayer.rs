//! Offline prayer-time computation using the PrayTimes.org solar algorithm.
//! All angles are in degrees; trig helpers convert to/from radians internally.

use chrono::{Datelike, NaiveDate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prayer {
    Fajr,
    Sunrise,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

impl Prayer {
    pub fn name(&self) -> &'static str {
        match self {
            Prayer::Fajr => "Fajr",
            Prayer::Sunrise => "Sunrise",
            Prayer::Dhuhr => "Dhuhr",
            Prayer::Asr => "Asr",
            Prayer::Maghrib => "Maghrib",
            Prayer::Isha => "Isha",
        }
    }
    pub fn all() -> [Prayer; 6] {
        [
            Prayer::Fajr,
            Prayer::Sunrise,
            Prayer::Dhuhr,
            Prayer::Asr,
            Prayer::Maghrib,
            Prayer::Isha,
        ]
    }
}

/// Calculation method = the Fajr/Isha twilight angle convention used by a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Mwl,     // Muslim World League
    Isna,    // North America
    Egypt,   // Egyptian General Authority
    Makkah,  // Umm al-Qura, Makkah
    Karachi, // Univ. of Islamic Sciences, Karachi
    Tehran,  // Inst. of Geophysics, Tehran
}

impl Method {
    pub fn name(&self) -> &'static str {
        match self {
            Method::Mwl => "MWL",
            Method::Isna => "ISNA",
            Method::Egypt => "Egypt",
            Method::Makkah => "Makkah",
            Method::Karachi => "Karachi",
            Method::Tehran => "Tehran",
        }
    }
    pub fn all() -> [Method; 6] {
        [
            Method::Mwl,
            Method::Isna,
            Method::Egypt,
            Method::Makkah,
            Method::Karachi,
            Method::Tehran,
        ]
    }
    fn fajr_angle(&self) -> f64 {
        match self {
            Method::Mwl => 18.0,
            Method::Isna => 15.0,
            Method::Egypt => 19.5,
            Method::Makkah => 18.5,
            Method::Karachi => 18.0,
            Method::Tehran => 17.7,
        }
    }
    /// Isha: either a twilight angle, or fixed minutes after Maghrib.
    fn isha(&self) -> Isha {
        match self {
            Method::Mwl => Isha::Angle(17.0),
            Method::Isna => Isha::Angle(15.0),
            Method::Egypt => Isha::Angle(17.5),
            Method::Makkah => Isha::Minutes(90.0),
            Method::Karachi => Isha::Angle(18.0),
            Method::Tehran => Isha::Angle(14.0),
        }
    }
}

enum Isha {
    Angle(f64),
    Minutes(f64),
}

/// Asr juristic method: shadow length factor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsrSchool {
    Standard, // Shafi/Maliki/Hanbali, factor 1
    Hanafi,   // factor 2
}

impl AsrSchool {
    pub fn name(&self) -> &'static str {
        match self {
            AsrSchool::Standard => "Standard",
            AsrSchool::Hanafi => "Hanafi",
        }
    }
    fn factor(&self) -> f64 {
        match self {
            AsrSchool::Standard => 1.0,
            AsrSchool::Hanafi => 2.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Params {
    pub method: Method,
    pub asr: AsrSchool,
    pub lat: f64,
    pub lng: f64,
    pub tz_offset_hours: f64,
}

// --- degree-based trig helpers ---
fn dsin(d: f64) -> f64 {
    d.to_radians().sin()
}
fn dcos(d: f64) -> f64 {
    d.to_radians().cos()
}
fn dtan(d: f64) -> f64 {
    d.to_radians().tan()
}
fn darcsin(x: f64) -> f64 {
    x.asin().to_degrees()
}
fn darccos(x: f64) -> f64 {
    x.acos().to_degrees()
}
fn darccot(x: f64) -> f64 {
    (1.0 / x).atan().to_degrees()
}
fn darctan2(y: f64, x: f64) -> f64 {
    y.atan2(x).to_degrees()
}
fn fix_angle(a: f64) -> f64 {
    let a = a - 360.0 * (a / 360.0).floor();
    if a < 0.0 {
        a + 360.0
    } else {
        a
    }
}
fn fix_hour(a: f64) -> f64 {
    let a = a - 24.0 * (a / 24.0).floor();
    if a < 0.0 {
        a + 24.0
    } else {
        a
    }
}

fn julian(year: i32, month: u32, day: u32) -> f64 {
    let (mut y, mut m) = (year, month as i32);
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let a = (y as f64 / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y as f64 + 4716.0)).floor()
        + (30.6001 * (m as f64 + 1.0)).floor()
        + day as f64
        + b
        - 1524.5
}

/// (declination, equation-of-time) for a given Julian day.
fn sun_position(jd: f64) -> (f64, f64) {
    let d = jd - 2451545.0;
    let g = fix_angle(357.529 + 0.98560028 * d);
    let q = fix_angle(280.459 + 0.98564736 * d);
    let l = fix_angle(q + 1.915 * dsin(g) + 0.020 * dsin(2.0 * g));
    let e = 23.439 - 0.00000036 * d;
    let ra = darctan2(dcos(e) * dsin(l), dcos(l)) / 15.0;
    let eqt = q / 15.0 - fix_hour(ra);
    let decl = darcsin(dsin(e) * dsin(l));
    (decl, eqt)
}

fn mid_day(jdate: f64, t: f64) -> f64 {
    let (_, eqt) = sun_position(jdate + t);
    fix_hour(12.0 - eqt)
}

/// Hour offset from noon for the sun to reach `angle` below the horizon.
fn sun_angle_time(jdate: f64, t: f64, angle: f64, lat: f64, ccw: bool) -> f64 {
    let (decl, _) = sun_position(jdate + t);
    let noon = mid_day(jdate, t);
    let inner = (-dsin(angle) - dsin(decl) * dsin(lat)) / (dcos(decl) * dcos(lat));
    let v = darccos(inner) / 15.0;
    if ccw {
        noon - v
    } else {
        noon + v
    }
}

fn asr_time(jdate: f64, t: f64, factor: f64, lat: f64) -> f64 {
    let (decl, _) = sun_position(jdate + t);
    let angle = -darccot(factor + dtan((lat - decl).abs()));
    sun_angle_time(jdate, t, angle, lat, false)
}

/// Prayer times for a date, in fractional local hours (0.0..24.0).
pub struct Times {
    pub fajr: f64,
    pub sunrise: f64,
    pub dhuhr: f64,
    pub asr: f64,
    pub maghrib: f64,
    pub isha: f64,
}

impl Times {
    pub fn get(&self, p: Prayer) -> f64 {
        match p {
            Prayer::Fajr => self.fajr,
            Prayer::Sunrise => self.sunrise,
            Prayer::Dhuhr => self.dhuhr,
            Prayer::Asr => self.asr,
            Prayer::Maghrib => self.maghrib,
            Prayer::Isha => self.isha,
        }
    }
}

const RISE_SET_ANGLE: f64 = 0.833;

pub fn compute(date: NaiveDate, p: &Params) -> Times {
    let jdate = julian(date.year(), date.month(), date.day()) - p.lng / (15.0 * 24.0);
    let adjust = |h: f64| h + p.tz_offset_hours - p.lng / 15.0;

    // initial fraction-of-day guesses, refined in a single pass
    let fajr = adjust(sun_angle_time(
        jdate,
        5.0 / 24.0,
        p.method.fajr_angle(),
        p.lat,
        true,
    ));
    let sunrise = adjust(sun_angle_time(
        jdate,
        6.0 / 24.0,
        RISE_SET_ANGLE,
        p.lat,
        true,
    ));
    let dhuhr = adjust(mid_day(jdate, 12.0 / 24.0));
    let asr = adjust(asr_time(jdate, 13.0 / 24.0, p.asr.factor(), p.lat));
    let maghrib = adjust(sun_angle_time(
        jdate,
        18.0 / 24.0,
        RISE_SET_ANGLE,
        p.lat,
        false,
    ));
    let isha = match p.method.isha() {
        Isha::Angle(a) => adjust(sun_angle_time(jdate, 18.0 / 24.0, a, p.lat, false)),
        Isha::Minutes(m) => maghrib + m / 60.0,
    };

    Times {
        fajr,
        sunrise,
        dhuhr,
        asr,
        maghrib,
        isha,
    }
}

/// Format fractional hours as "HH:MM" (24h).
pub fn fmt_hm(h: f64) -> String {
    let h = fix_hour(h + 0.5 / 60.0); // round to nearest minute
    let hh = h.floor() as u32;
    let mm = ((h - h.floor()) * 60.0).floor() as u32;
    format!("{:02}:{:02}", hh, mm)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn istanbul_summer() {
        // Istanbul ~ 41.0,28.97, UTC+3, 2026-06-26, MWL/Standard
        let p = Params {
            method: Method::Mwl,
            asr: AsrSchool::Standard,
            lat: 41.0082,
            lng: 28.9784,
            tz_offset_hours: 3.0,
        };
        let d = NaiveDate::from_ymd_opt(2026, 6, 26).unwrap();
        let t = compute(d, &p);
        println!("Fajr {} Sunrise {} Dhuhr {} Asr {} Maghrib {} Isha {}",
            fmt_hm(t.fajr), fmt_hm(t.sunrise), fmt_hm(t.dhuhr),
            fmt_hm(t.asr), fmt_hm(t.maghrib), fmt_hm(t.isha));
    }
}
