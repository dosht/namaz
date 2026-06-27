//! Tabular Islamic (Hijri) calendar conversion + notable events.
//! Uses the widely-cited Kuwaiti arithmetic algorithm. May differ +/-1 day
//! from sighting-based Umm al-Qura dates; adequate for showing upcoming events.

use chrono::{Datelike, NaiveDate};

#[derive(Clone, Copy, Debug)]
pub struct HijriDate {
    pub year: i64,
    pub month: u32, // 1..=12
    pub day: u32,
}

const MONTHS: [&str; 12] = [
    "Muharram",
    "Safar",
    "Rabi al-Awwal",
    "Rabi al-Thani",
    "Jumada al-Awwal",
    "Jumada al-Thani",
    "Rajab",
    "Shaban",
    "Ramadan",
    "Shawwal",
    "Dhul-Qadah",
    "Dhul-Hijjah",
];

impl HijriDate {
    pub fn month_name(&self) -> &'static str {
        MONTHS[(self.month - 1) as usize]
    }
    pub fn format(&self) -> String {
        format!("{} {} {} AH", self.day, self.month_name(), self.year)
    }
}

fn gregorian_to_jdn(y: i64, m: i64, d: i64) -> i64 {
    (1461 * (y + 4800 + (m - 14) / 12)) / 4
        + (367 * (m - 2 - 12 * ((m - 14) / 12))) / 12
        - (3 * ((y + 4900 + (m - 14) / 12) / 100)) / 4
        + d
        - 32075
}

fn jdn_to_hijri(jd: i64) -> HijriDate {
    let mut l = jd - 1948440 + 10632;
    let n = (l - 1) / 10631;
    l = l - 10631 * n + 354;
    let j = ((10985 - l) / 5316) * ((50 * l) / 17719) + (l / 5670) * ((43 * l) / 15238);
    l = l - ((30 - j) / 15) * ((17719 * j) / 50) - (j / 16) * ((15238 * j) / 43) + 29;
    let month = (24 * l) / 709;
    let day = l - (709 * month) / 24;
    let year = 30 * n + j - 30;
    HijriDate {
        year,
        month: month as u32,
        day: day as u32,
    }
}

pub fn from_gregorian(date: NaiveDate) -> HijriDate {
    let jd = gregorian_to_jdn(date.year() as i64, date.month() as i64, date.day() as i64);
    jdn_to_hijri(jd)
}

/// Notable event for a given Hijri month/day, if any.
pub fn event_for(h: &HijriDate) -> Option<&'static str> {
    match (h.month, h.day) {
        (1, 1) => Some("Islamic New Year"),
        (1, 10) => Some("Day of Ashura"),
        (3, 12) => Some("Mawlid an-Nabi"),
        (7, 27) => Some("Isra and Mi'raj"),
        (8, 15) => Some("Mid-Sha'ban"),
        (9, 1) => Some("Ramadan begins"),
        (9, 27) => Some("Laylat al-Qadr (est.)"),
        (10, 1) => Some("Eid al-Fitr"),
        (12, 9) => Some("Day of Arafah"),
        (12, 10) => Some("Eid al-Adha"),
        _ => None,
    }
}

/// Next notable event at or after `date`, scanning up to ~13 months ahead.
pub fn next_event(date: NaiveDate) -> Option<(NaiveDate, &'static str)> {
    for offset in 0..400 {
        let d = date + chrono::Duration::days(offset);
        let h = from_gregorian(d);
        if let Some(ev) = event_for(&h) {
            return Some((d, ev));
        }
    }
    None
}
