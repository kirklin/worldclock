use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::hotkey::Hotkey;
use crate::system::{self, Language};

pub const DAY_MINUTES: u32 = 24 * 60;
const WORK_START: u32 = 9 * 60;
const WORK_END: u32 = 18 * 60;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Clock {
    pub zone: String,
    pub zh: String,
    pub en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub in_menu_bar: bool,
}

impl Clock {
    pub fn new(zone: &str, zh: &str, en: &str, country: Option<&str>) -> Self {
        Self {
            zone: zone.to_string(),
            zh: zh.to_string(),
            en: en.to_string(),
            country: country.map(str::to_string),
            label: None,
            in_menu_bar: false,
        }
    }

    pub fn city(&self, language: Language) -> &str {
        match language {
            Language::Chinese => &self.zh,
            Language::English => &self.en,
        }
    }

    pub fn name(&self, language: Language) -> &str {
        self.label.as_deref().unwrap_or(self.city(language))
    }

    pub fn is_same_place(&self, other: &Clock) -> bool {
        self.zone == other.zone && self.en == other.en
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub clocks: Vec<Clock>,
    pub show_city: bool,
    pub show_weekday: bool,
    pub show_seconds: bool,
    pub use_24_hour: bool,
    pub sort_by_offset: bool,
    pub work_start: u32,
    pub work_end: u32,
    pub hotkey: Option<Hotkey>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            clocks: Vec::new(),
            show_city: true,
            show_weekday: false,
            show_seconds: false,
            use_24_hour: system::prefers_24_hour(),
            sort_by_offset: true,
            work_start: WORK_START,
            work_end: WORK_END,
            hotkey: None,
        }
    }
}

impl Settings {
    pub fn initial(home: Clock, use_24_hour: bool) -> Self {
        let mut settings = Self {
            use_24_hour,
            ..Self::default()
        };
        settings.add(home);
        settings
    }

    pub fn menu_bar_clocks(&self, at: f64) -> impl Iterator<Item = &Clock> {
        self.order(at)
            .into_iter()
            .map(|index| &self.clocks[index])
            .filter(|clock| clock.in_menu_bar)
    }

    pub fn order(&self, at: f64) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.clocks.len()).collect();
        if self.sort_by_offset {
            order.sort_by_cached_key(|&index| system::offset_seconds(&self.clocks[index].zone, at));
        }
        order
    }

    pub fn position(&self, clock: &Clock) -> Option<usize> {
        self.clocks
            .iter()
            .position(|existing| existing.is_same_place(clock))
    }

    pub fn add(&mut self, mut clock: Clock) -> usize {
        if let Some(index) = self.position(&clock) {
            return index;
        }
        clock.in_menu_bar = !self.clocks.iter().any(|clock| clock.in_menu_bar);
        self.clocks.push(clock);
        self.clocks.len() - 1
    }

    pub fn restore(&mut self, index: usize, clock: Clock) {
        self.clocks.insert(index.min(self.clocks.len()), clock);
    }

    pub fn remove(&mut self, index: usize) -> Clock {
        self.clocks.remove(index)
    }

    pub fn toggle_menu_bar(&mut self, index: usize) {
        let clock = &mut self.clocks[index];
        clock.in_menu_bar = !clock.in_menu_bar;
    }

    pub fn rename(&mut self, index: usize, label: &str) {
        let label = label.trim();
        let clock = &mut self.clocks[index];
        clock.label = (!label.is_empty()).then(|| label.to_string());
    }

    pub fn move_clock(&mut self, from: usize, to: usize, at: f64) {
        let order = self.order(at);
        if from == to || from >= order.len() || to >= order.len() {
            return;
        }
        let mut clocks: Vec<Clock> = order
            .into_iter()
            .map(|index| self.clocks[index].clone())
            .collect();
        let clock = clocks.remove(from);
        clocks.insert(to, clock);
        self.clocks = clocks;
        self.sort_by_offset = false;
    }

    fn repaired(mut self) -> Self {
        self.clocks.retain(|clock| system::is_zone(&clock.zone));
        if self.work_start >= self.work_end || self.work_end > DAY_MINUTES {
            self.work_start = WORK_START;
            self.work_end = WORK_END;
        }
        self
    }
}

pub fn path() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME is not set");
    PathBuf::from(home).join("Library/Application Support/hk.kirk.worldclock/settings.json")
}

pub fn load(path: &Path) -> Option<Settings> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            eprintln!("cannot read {}: {error}", path.display());
            set_aside(path);
            return None;
        }
    };
    match parse(&text) {
        Ok(settings) => Some(settings.repaired()),
        Err(error) => {
            eprintln!("cannot understand {}: {error}", path.display());
            set_aside(path);
            None
        }
    }
}

fn parse(text: &str) -> serde_json::Result<Settings> {
    let mut value: Value = serde_json::from_str(text)?;
    mark_pinned_clock(&mut value);
    serde_json::from_value(value)
}

fn mark_pinned_clock(value: &mut Value) {
    let Some(pinned) = value.get("pinned").and_then(Value::as_u64) else {
        return;
    };
    let clock = value
        .get_mut("clocks")
        .and_then(|clocks| clocks.get_mut(pinned as usize))
        .and_then(Value::as_object_mut);
    if let Some(clock) = clock {
        clock.insert("in_menu_bar".into(), Value::Bool(true));
    }
}

fn set_aside(path: &Path) {
    let backup = path.with_extension("broken.json");
    if let Err(error) = fs::rename(path, &backup) {
        eprintln!("cannot keep a copy at {}: {error}", backup.display());
    }
}

pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    let draft = path.with_extension("draft.json");
    fs::write(&draft, serde_json::to_string_pretty(settings)?)?;
    fs::rename(&draft, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINTER: f64 = 1_798_000_000.;

    fn tokyo() -> Clock {
        Clock::new("Asia/Tokyo", "东京", "Tokyo", Some("JP"))
    }

    fn london() -> Clock {
        Clock::new("Europe/London", "伦敦", "London", Some("GB"))
    }

    fn new_york() -> Clock {
        Clock::new("America/New_York", "纽约", "New York", Some("US"))
    }

    fn file(name: &str, text: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("worldclock-{}-{name}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("settings.json");
        fs::write(&path, text).unwrap();
        path
    }

    fn names(settings: &Settings) -> Vec<&str> {
        settings
            .order(WINTER)
            .into_iter()
            .map(|index| settings.clocks[index].en.as_str())
            .collect()
    }

    #[test]
    fn only_the_first_clock_joins_the_menu_bar_by_itself() {
        let mut settings = Settings::initial(tokyo(), true);
        settings.add(london());
        assert!(settings.clocks[0].in_menu_bar);
        assert!(!settings.clocks[1].in_menu_bar);
        settings.toggle_menu_bar(1);
        assert_eq!(settings.menu_bar_clocks(WINTER).count(), 2);
    }

    #[test]
    fn adding_a_clock_twice_keeps_one() {
        let mut settings = Settings::initial(tokyo(), true);
        settings.add(london());
        assert_eq!(settings.add(tokyo()), 0);
        assert_eq!(settings.clocks.len(), 2);
    }

    #[test]
    fn removed_clock_returns_to_its_place() {
        let mut settings = Settings::initial(tokyo(), true);
        settings.add(london());
        settings.rename(0, " 客户 ");
        let before = settings.clone();
        let removed = settings.remove(0);
        settings.restore(0, removed);
        assert_eq!(settings, before);
        assert_eq!(settings.clocks[0].name(Language::English), "客户");
        settings.rename(0, "  ");
        assert_eq!(settings.clocks[0].name(Language::English), "Tokyo");
    }

    #[test]
    fn moving_a_clock_starts_from_the_order_on_screen() {
        let mut settings = Settings::initial(tokyo(), true);
        settings.add(london());
        settings.add(new_york());
        assert_eq!(names(&settings), ["New York", "London", "Tokyo"]);
        settings.move_clock(2, 0, WINTER);
        assert!(!settings.sort_by_offset);
        assert_eq!(names(&settings), ["Tokyo", "New York", "London"]);
        settings.move_clock(0, 9, WINTER);
        assert_eq!(names(&settings), ["Tokyo", "New York", "London"]);
    }

    #[test]
    fn reads_the_first_version_of_the_file() {
        let path = file(
            "first-version",
            r#"{"clocks":[{"zone":"Asia/Tokyo","zh":"东京","en":"Tokyo"},
                {"zone":"Europe/London","zh":"伦敦","en":"London"}],
                "pinned":1,"show_city":false,"show_weekday":true,"show_seconds":false,
                "use_24_hour":true}"#,
        );
        let settings = load(&path).unwrap();
        assert!(!settings.clocks[0].in_menu_bar && settings.clocks[1].in_menu_bar);
        assert!(!settings.show_city && settings.show_weekday);
        assert_eq!((settings.work_start, settings.work_end), (WORK_START, WORK_END));
    }

    #[test]
    fn damaged_file_is_set_aside() {
        for (name, text) in [("empty", ""), ("truncated", r#"{"clocks":["#), ("wrong", "[1]")] {
            let path = file(name, text);
            assert_eq!(load(&path), None);
            assert!(!path.exists());
            let backup = path.with_extension("broken.json");
            assert_eq!(fs::read_to_string(backup).unwrap(), text);
        }
    }

    #[test]
    fn unusable_values_are_repaired() {
        let path = file(
            "unusable",
            r#"{"clocks":[{"zone":"Mars/Olympus","zh":"火星","en":"Mars"}],
                "work_start":1200,"work_end":60}"#,
        );
        let settings = load(&path).unwrap();
        assert!(settings.clocks.is_empty());
        assert_eq!((settings.work_start, settings.work_end), (WORK_START, WORK_END));
    }

    #[test]
    fn saved_settings_load_again() {
        let path = file("saved", "{}");
        let mut settings = Settings::initial(tokyo(), false);
        settings.rename(0, "Mum");
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), Some(settings));
        assert!(!path.with_extension("draft.json").exists());
    }
}
