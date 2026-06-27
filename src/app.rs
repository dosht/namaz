//! Application state and the logic that drives the UI.

use crate::cities::{self, City};
use crate::config::{Config, SavedCity};
use crate::location;
use crate::prayer::{self, AsrSchool, Method, Params, Prayer, Times};
use chrono::{Datelike, Duration, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Today,
    Month,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Content,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Search,
}

pub struct App {
    pub cities: Vec<SavedCity>,
    pub selected: usize,
    pub view: View,
    pub focus: Focus,
    pub mode: Mode,
    pub method: Method,
    pub asr: AsrSchool,
    pub month_offset: i32, // months relative to current
    pub month_cursor: usize,
    pub search_query: String,
    pub search_results: Vec<&'static City>,
    pub search_cursor: usize,
    pub show_help: bool,
    pub status: String,
    pub should_quit: bool,
}

/// Snapshot of where "now" sits between two prayers, for the progress gauge.
pub struct PrayerStatus {
    pub current: Option<Prayer>,
    pub next: Prayer,
    pub next_is_tomorrow: bool,
    pub remaining_hours: f64,
    pub progress: f64,
}

impl App {
    pub fn new() -> App {
        let cfg = Config::load();
        let mut app = App {
            cities: cfg.cities.clone(),
            selected: cfg.selected.min(cfg.cities.len().saturating_sub(1)),
            view: View::Today,
            focus: Focus::Sidebar,
            mode: Mode::Normal,
            method: cfg.method(),
            asr: cfg.asr_school(),
            month_offset: 0,
            month_cursor: 0,
            search_query: String::new(),
            search_results: Vec::new(),
            search_cursor: 0,
            show_help: false,
            status: String::new(),
            should_quit: false,
        };
        if app.cities.is_empty() {
            app.auto_detect();
        }
        app
    }

    pub fn save(&self) {
        let cfg = Config {
            cities: self.cities.clone(),
            method: self.method.name().into(),
            asr: self.asr.name().into(),
            selected: self.selected,
        };
        cfg.save();
    }

    pub fn auto_detect(&mut self) {
        self.status = "Detecting location...".into();
        match location::detect() {
            Some(loc) => {
                // resolve to a DB city for a clean IANA timezone + label
                let (name, country, tz) = match cities::nearest(loc.lat, loc.lon) {
                    Some(c) => (loc.city.clone(), c.country.clone(), c.tz.clone()),
                    None => (loc.city.clone(), loc.country.clone(), loc.tz.clone()),
                };
                let city = SavedCity {
                    name,
                    country,
                    lat: loc.lat,
                    lon: loc.lon,
                    tz,
                };
                if !self.cities.iter().any(|c| c.name == city.name) {
                    self.cities.push(city);
                    self.selected = self.cities.len() - 1;
                }
                self.status = "Location detected.".into();
                self.save();
            }
            None => {
                self.status = "Auto-detect failed (offline?). Press / to add a city.".into();
            }
        }
    }

    pub fn current_city(&self) -> Option<&SavedCity> {
        self.cities.get(self.selected)
    }

    fn tz_of(city: &SavedCity) -> Tz {
        city.tz.parse().unwrap_or(chrono_tz::UTC)
    }

    /// Today's date in the selected city's timezone.
    pub fn local_date(&self) -> NaiveDate {
        match self.current_city() {
            Some(c) => Utc::now().with_timezone(&Self::tz_of(c)).date_naive(),
            None => Utc::now().date_naive(),
        }
    }

    /// Current fractional hour (0..24) in the selected city's timezone.
    fn local_now_hours(&self) -> f64 {
        match self.current_city() {
            Some(c) => {
                let n = Utc::now().with_timezone(&Self::tz_of(c));
                use chrono::Timelike;
                n.hour() as f64 + n.minute() as f64 / 60.0 + n.second() as f64 / 3600.0
            }
            None => 0.0,
        }
    }

    fn tz_offset_hours(&self, date: NaiveDate) -> f64 {
        match self.current_city() {
            Some(c) => {
                use chrono::Offset;
                let tz = Self::tz_of(c);
                let dt = date.and_hms_opt(12, 0, 0).unwrap();
                let off = tz.offset_from_local_datetime(&dt).single();
                off.map(|o| o.fix().local_minus_utc() as f64 / 3600.0)
                    .unwrap_or(0.0)
            }
            None => 0.0,
        }
    }

    pub fn params_for(&self, date: NaiveDate) -> Option<Params> {
        let c = self.current_city()?;
        Some(Params {
            method: self.method,
            asr: self.asr,
            lat: c.lat,
            lng: c.lon,
            tz_offset_hours: self.tz_offset_hours(date),
        })
    }

    pub fn times_for(&self, date: NaiveDate) -> Option<Times> {
        self.params_for(date).map(|p| prayer::compute(date, &p))
    }

    pub fn today_times(&self) -> Option<Times> {
        self.times_for(self.local_date())
    }

    /// Where "now" sits relative to today's prayers, for the countdown gauge.
    pub fn prayer_status(&self) -> Option<PrayerStatus> {
        let date = self.local_date();
        let t = self.times_for(date)?;
        let now = self.local_now_hours();
        let markers: Vec<(Prayer, f64)> = Prayer::all().iter().map(|p| (*p, t.get(*p))).collect();

        let next = markers.iter().find(|(_, h)| *h > now).copied();
        match next {
            Some((np, nh)) => {
                // previous marker today, or yesterday's Isha
                let prev = markers
                    .iter()
                    .rev()
                    .find(|(_, h)| *h <= now)
                    .copied()
                    .map(|(p, h)| (Some(p), h))
                    .unwrap_or_else(|| {
                        let y = self.times_for(date - Duration::days(1));
                        (None, y.map(|yt| yt.isha - 24.0).unwrap_or(now - 1.0))
                    });
                let span = (nh - prev.1).max(0.0001);
                Some(PrayerStatus {
                    current: prev.0,
                    next: np,
                    next_is_tomorrow: false,
                    remaining_hours: nh - now,
                    progress: ((now - prev.1) / span).clamp(0.0, 1.0),
                })
            }
            None => {
                // after Isha: next is tomorrow's Fajr
                let tf = self.times_for(date + Duration::days(1));
                let nh = tf.map(|tt| tt.fajr + 24.0).unwrap_or(now + 1.0);
                let prev_h = t.isha;
                let span = (nh - prev_h).max(0.0001);
                Some(PrayerStatus {
                    current: Some(Prayer::Isha),
                    next: Prayer::Fajr,
                    next_is_tomorrow: true,
                    remaining_hours: nh - now,
                    progress: ((now - prev_h) / span).clamp(0.0, 1.0),
                })
            }
        }
    }

    pub fn month_date(&self) -> NaiveDate {
        let base = self.local_date();
        add_months(NaiveDate::from_ymd_opt(base.year(), base.month(), 1).unwrap(), self.month_offset)
    }

    // --- navigation / actions ---

    pub fn move_down(&mut self) {
        match (self.focus, self.view, self.mode) {
            (_, _, Mode::Search) => {
                if !self.search_results.is_empty() {
                    self.search_cursor = (self.search_cursor + 1).min(self.search_results.len() - 1);
                }
            }
            (Focus::Sidebar, _, _) => {
                if !self.cities.is_empty() {
                    self.selected = (self.selected + 1) % self.cities.len();
                }
            }
            (Focus::Content, View::Month, _) => {
                let dim = days_in_month(self.month_date());
                self.month_cursor = (self.month_cursor + 1).min(dim as usize - 1);
            }
            _ => {}
        }
    }

    pub fn move_up(&mut self) {
        match (self.focus, self.view, self.mode) {
            (_, _, Mode::Search) => {
                self.search_cursor = self.search_cursor.saturating_sub(1);
            }
            (Focus::Sidebar, _, _) => {
                if !self.cities.is_empty() {
                    self.selected = (self.selected + self.cities.len() - 1) % self.cities.len();
                }
            }
            (Focus::Content, View::Month, _) => {
                self.month_cursor = self.month_cursor.saturating_sub(1);
            }
            _ => {}
        }
    }

    pub fn prev_month(&mut self) {
        self.month_offset -= 1;
        self.month_cursor = 0;
    }
    pub fn next_month(&mut self) {
        self.month_offset += 1;
        self.month_cursor = 0;
    }

    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Sidebar => Focus::Content,
            Focus::Content => Focus::Sidebar,
        };
    }

    pub fn cycle_method(&mut self) {
        let all = Method::all();
        let i = all.iter().position(|m| *m == self.method).unwrap_or(0);
        self.method = all[(i + 1) % all.len()];
        self.status = format!("Method: {}", self.method.name());
        self.save();
    }

    pub fn cycle_asr(&mut self) {
        self.asr = match self.asr {
            AsrSchool::Standard => AsrSchool::Hanafi,
            AsrSchool::Hanafi => AsrSchool::Standard,
        };
        self.status = format!("Asr: {}", self.asr.name());
        self.save();
    }

    pub fn delete_city(&mut self) {
        if self.cities.is_empty() {
            return;
        }
        let removed = self.cities.remove(self.selected);
        if self.selected >= self.cities.len() {
            self.selected = self.cities.len().saturating_sub(1);
        }
        self.status = format!("Removed {}", removed.name);
        self.save();
    }

    // --- search mode ---

    pub fn open_search(&mut self) {
        self.mode = Mode::Search;
        self.search_query.clear();
        self.search_cursor = 0;
        self.update_search();
    }

    pub fn close_search(&mut self) {
        self.mode = Mode::Normal;
    }

    pub fn search_push(&mut self, ch: char) {
        self.search_query.push(ch);
        self.search_cursor = 0;
        self.update_search();
    }

    pub fn search_pop(&mut self) {
        self.search_query.pop();
        self.search_cursor = 0;
        self.update_search();
    }

    fn update_search(&mut self) {
        self.search_results = cities::search(&self.search_query, 200);
    }

    pub fn confirm_search(&mut self) {
        if let Some(c) = self.search_results.get(self.search_cursor) {
            let city = SavedCity {
                name: c.name.clone(),
                country: c.country.clone(),
                lat: c.lat,
                lon: c.lon,
                tz: c.tz.clone(),
            };
            if let Some(i) = self.cities.iter().position(|x| x.name == city.name) {
                self.selected = i;
            } else {
                self.cities.push(city.clone());
                self.selected = self.cities.len() - 1;
            }
            self.status = format!("Added {}", city.name);
            self.save();
        }
        self.close_search();
    }
}

fn add_months(d: NaiveDate, months: i32) -> NaiveDate {
    let total = d.year() * 12 + (d.month() as i32 - 1) + months;
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) as u32 + 1;
    NaiveDate::from_ymd_opt(y, m, 1).unwrap()
}

pub fn days_in_month(d: NaiveDate) -> u32 {
    let (y, m) = (d.year(), d.month());
    let first_next = if m == 12 {
        NaiveDate::from_ymd_opt(y + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(y, m + 1, 1).unwrap()
    };
    first_next.signed_duration_since(NaiveDate::from_ymd_opt(y, m, 1).unwrap()).num_days() as u32
}
