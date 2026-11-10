use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::system::Language;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Clock {
    pub zone: String,
    pub zh: String,
    pub en: String,
}

impl Clock {
    pub fn name(&self, language: Language) -> &str {
        match language {
            Language::Chinese => &self.zh,
            Language::English => &self.en,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub clocks: Vec<Clock>,
    pub pinned: Option<usize>,
    pub show_city: bool,
    pub show_weekday: bool,
    pub show_seconds: bool,
    pub use_24_hour: bool,
}

impl Settings {
    pub fn initial(home: Clock, use_24_hour: bool) -> Self {
        Self {
            clocks: vec![home],
            pinned: Some(0),
            show_city: true,
            show_weekday: false,
            show_seconds: false,
            use_24_hour,
        }
    }

    pub fn pinned_clock(&self) -> Option<&Clock> {
        self.pinned.map(|index| &self.clocks[index])
    }

    pub fn contains(&self, clock: &Clock) -> bool {
        self.clocks.contains(clock)
    }

    pub fn add_and_pin(&mut self, clock: Clock) {
        let index = match self.clocks.iter().position(|existing| *existing == clock) {
            Some(index) => index,
            None => {
                self.clocks.push(clock);
                self.clocks.len() - 1
            }
        };
        self.pinned = Some(index);
    }

    pub fn remove(&mut self, index: usize) {
        self.clocks.remove(index);
        self.pinned = match self.pinned {
            Some(pinned) if pinned == index => (!self.clocks.is_empty()).then_some(0),
            Some(pinned) if pinned > index => Some(pinned - 1),
            other => other,
        };
    }

    pub fn pin(&mut self, index: usize) {
        assert!(index < self.clocks.len());
        self.pinned = Some(index);
    }
}

fn path() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME is not set");
    PathBuf::from(home).join("Library/Application Support/hk.kirk.worldclock/settings.json")
}

pub fn load() -> Option<Settings> {
    let path = path();
    if !path.exists() {
        return None;
    }
    let text = fs::read_to_string(&path).expect("cannot read settings file");
    Some(serde_json::from_str(&text).expect("settings file is malformed"))
}

pub fn save(settings: &Settings) {
    let path = path();
    fs::create_dir_all(path.parent().unwrap()).expect("cannot create settings directory");
    let text = serde_json::to_string_pretty(settings).unwrap();
    fs::write(&path, text).expect("cannot write settings file");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(name: &str) -> Clock {
        Clock {
            zone: format!("Test/{name}"),
            zh: name.to_string(),
            en: name.to_string(),
        }
    }

    #[test]
    fn removing_last_clock_clears_pin_and_adding_pins_again() {
        let mut settings = Settings::initial(clock("a"), true);
        settings.remove(0);
        assert_eq!(settings.pinned, None);
        settings.add_and_pin(clock("b"));
        assert_eq!(settings.pinned_clock(), Some(&clock("b")));
    }

    #[test]
    fn adding_existing_clock_only_pins_it() {
        let mut settings = Settings::initial(clock("a"), true);
        settings.add_and_pin(clock("b"));
        settings.add_and_pin(clock("a"));
        assert_eq!(settings.clocks.len(), 2);
        assert_eq!(settings.pinned_clock(), Some(&clock("a")));
    }

    #[test]
    fn removing_before_pinned_keeps_same_clock_pinned() {
        let mut settings = Settings::initial(clock("a"), true);
        settings.add_and_pin(clock("b"));
        settings.add_and_pin(clock("c"));
        settings.remove(0);
        assert_eq!(settings.pinned_clock(), Some(&clock("c")));
    }

    #[test]
    fn removing_pinned_moves_pin_to_first() {
        let mut settings = Settings::initial(clock("a"), true);
        settings.add_and_pin(clock("b"));
        settings.remove(1);
        assert_eq!(settings.pinned_clock(), Some(&clock("a")));
    }

    #[test]
    fn pinning_switches_menu_bar_clock() {
        let mut settings = Settings::initial(clock("a"), true);
        settings.add_and_pin(clock("b"));
        settings.pin(0);
        assert_eq!(settings.pinned_clock(), Some(&clock("a")));
    }
}
