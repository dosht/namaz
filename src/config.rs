//! Persisted config: saved cities + calculation preferences.
//! Stored at ~/.config/namaz/config.json.

use crate::prayer::{AsrSchool, Method};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
pub struct SavedCity {
    pub name: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
    pub tz: String,
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    pub cities: Vec<SavedCity>,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub asr: String,
    #[serde(default)]
    pub selected: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            cities: Vec::new(),
            method: "MWL".into(),
            asr: "Standard".into(),
            selected: 0,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let mut p = dirs::config_dir()?;
    p.push("namaz");
    p.push("config.json");
    Some(p)
}

impl Config {
    pub fn load() -> Config {
        config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(p) = config_path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(s) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(p, s);
            }
        }
    }

    pub fn method(&self) -> Method {
        Method::all()
            .into_iter()
            .find(|m| m.name() == self.method)
            .unwrap_or(Method::Mwl)
    }

    pub fn asr_school(&self) -> AsrSchool {
        if self.asr == "Hanafi" {
            AsrSchool::Hanafi
        } else {
            AsrSchool::Standard
        }
    }
}
