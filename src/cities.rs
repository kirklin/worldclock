use std::collections::HashMap;

use crate::settings::Clock;
use crate::system::{self, Language};

const CITIES: &str = include_str!("../assets/cities.txt");
const PLACE_SUFFIXES: [char; 5] = ['市', '都', '府', '省', '县'];
const COUNTRY_ALIASES: &[(&str, &[&str])] = &[
    ("AE", &["uae", "阿联酋"]),
    ("CN", &["china", "中国", "prc"]),
    ("CZ", &["czech", "捷克"]),
    ("GB", &["uk", "england", "britain", "英格兰"]),
    ("KR", &["korea", "南韩"]),
    ("NL", &["holland"]),
    ("NZ", &["纽西兰"]),
    ("US", &["usa", "america", "united states of america"]),
];

struct City {
    clock: Clock,
    major: bool,
    zh: String,
    en: String,
    zone: String,
    pinyin: String,
    initials: String,
    aliases: Vec<String>,
}

fn key(text: &str) -> String {
    system::fold(&system::simplified(text.trim()))
        .replace('_', " ")
        .replace(['\'', '’', '.'], "")
}

impl City {
    fn new(clock: Clock) -> Self {
        let pinyin = system::pinyin(&clock.zh);
        Self {
            major: false,
            zh: key(&clock.zh),
            en: key(&clock.en),
            zone: key(&clock.zone),
            initials: pinyin
                .split_whitespace()
                .filter_map(|syllable| syllable.chars().next())
                .collect(),
            pinyin: pinyin.split_whitespace().collect(),
            aliases: Vec::new(),
            clock,
        }
    }

    fn rank(&self, query: &str, countries: &HashMap<String, Vec<String>>) -> Option<u8> {
        let names = [&self.zh, &self.en];
        let compact = query.replace(' ', "");
        if names.iter().any(|name| *name == query)
            || self.aliases.iter().any(|alias| alias == query)
        {
            return Some(0);
        }
        if self.pinyin == compact {
            return Some(1);
        }
        let country = self
            .clock
            .country
            .as_ref()
            .and_then(|country| countries.get(country));
        if country.is_some_and(|names| names.iter().any(|name| name == query)) {
            return Some(2);
        }
        if names.iter().any(|name| name.starts_with(query)) || self.pinyin.starts_with(&compact) {
            return Some(3);
        }
        let mut words = self.en.split(|c: char| !c.is_alphanumeric());
        if words.any(|word| word.starts_with(query)) || self.initials == compact {
            return Some(4);
        }
        let long_enough = query.chars().count() > 1 || !query.is_ascii();
        if !long_enough {
            return None;
        }
        if self.aliases.iter().any(|alias| alias.starts_with(query)) {
            return Some(5);
        }
        if country.is_some_and(|names| names.iter().any(|name| name.starts_with(query))) {
            return Some(6);
        }
        if names.iter().any(|name| name.contains(query)) {
            return Some(7);
        }
        let is_zone_city = self.zone.ends_with(&self.en);
        (query.len() > 2 && self.zone.contains(query)).then_some(if is_zone_city { 8 } else { 9 })
    }
}

fn parse_offset(query: &str) -> Option<i64> {
    let offset = query
        .strip_prefix("utc")
        .or_else(|| query.strip_prefix("gmt"))
        .unwrap_or(query)
        .trim_start();
    let (sign, offset) = match offset.chars().next()? {
        '+' => (1, &offset[1..]),
        '-' => (-1, &offset[1..]),
        '−' => (-1, &offset['−'.len_utf8()..]),
        _ => return None,
    };
    let (hours, minutes) = match offset.trim().split_once(':') {
        Some((hours, minutes)) => (hours, minutes.parse().ok()?),
        None => (offset.trim(), 0),
    };
    let hours: i64 = hours.parse().ok()?;
    (hours <= 14 && (0..60).contains(&minutes)).then_some(sign * (hours * 3600 + minutes * 60))
}

pub struct CityIndex {
    cities: Vec<City>,
    countries: HashMap<String, Vec<String>>,
}

impl CityIndex {
    pub fn load() -> Self {
        let mut zone_countries = HashMap::new();
        let mut cities = Vec::new();
        for (zone, country) in system::zones_with_country() {
            let zh = system::exemplar_city(&zone, Language::Chinese);
            let en = system::exemplar_city(&zone, Language::English);
            cities.push(City::new(Clock::new(&zone, &zh, &en, country.as_deref())));
            zone_countries.insert(zone, country);
        }

        let mut zone = "";
        let mut country = None;
        for line in CITIES.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(header) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
                let mut parts = header.split(' ');
                zone = parts.next().unwrap_or_default();
                country = parts
                    .next()
                    .map(str::to_string)
                    .or_else(|| zone_countries.get(zone).cloned().flatten());
                continue;
            }
            if !system::is_zone(zone) {
                continue;
            }
            let (major, line) = match line.strip_prefix('*') {
                Some(line) => (true, line),
                None => (false, line),
            };
            let mut fields = line.split('|');
            let (Some(zh), Some(en)) = (fields.next(), fields.next()) else {
                continue;
            };
            let aliases = fields.next().unwrap_or_default();
            let city = City::new(Clock::new(zone, zh, en, country.as_deref()));
            let index = cities
                .iter()
                .position(|existing: &City| {
                    existing.clock.zone == zone
                        && (existing.en == city.en || existing.zh == city.zh)
                })
                .unwrap_or_else(|| {
                    cities.push(city);
                    cities.len() - 1
                });
            cities[index].major = major;
            cities[index].aliases = aliases
                .split(',')
                .filter(|alias| !alias.is_empty())
                .map(key)
                .collect();
        }

        let mut countries: HashMap<String, Vec<String>> = HashMap::new();
        for country in cities.iter().filter_map(|city| city.clock.country.as_ref()) {
            countries.entry(country.clone()).or_insert_with(|| {
                let aliases = COUNTRY_ALIASES
                    .iter()
                    .filter(|(code, _)| code == country)
                    .flat_map(|(_, aliases)| aliases.iter().map(|alias| alias.to_string()));
                [Language::Chinese, Language::English]
                    .into_iter()
                    .filter_map(|language| system::country_name(country, language))
                    .flat_map(|name| [key(&name), system::pinyin(&name).replace(' ', "")])
                    .chain([country.to_lowercase()])
                    .chain(aliases)
                    .collect()
            });
        }
        Self { cities, countries }
    }

    pub fn city_for_zone(&self, zone: &str) -> Clock {
        if let Some(city) = self.cities.iter().find(|city| city.clock.zone == zone) {
            return city.clock.clone();
        }
        let en = system::exemplar_city(zone, Language::English);
        if let Some(city) = self.cities.iter().find(|city| city.en == key(&en)) {
            return Clock {
                zone: zone.to_string(),
                ..city.clock.clone()
            };
        }
        if system::offset_seconds(zone, system::unix_now()) == 0
            && let Some(city) = self.cities.iter().find(|city| city.clock.zone == "UTC")
        {
            return city.clock.clone();
        }
        let offset = |language| system::gmt_offset(zone, language, system::unix_now());
        Clock::new(
            zone,
            &offset(Language::Chinese),
            &offset(Language::English),
            None,
        )
    }

    pub fn country_of_zone(&self, zone: &str) -> Option<&str> {
        self.cities
            .iter()
            .find(|city| city.clock.zone == zone)
            .and_then(|city| city.clock.country.as_deref())
    }

    pub fn search(&self, query: &str, language: Language, now: f64, limit: usize) -> Vec<Clock> {
        let query = key(query);
        if query.is_empty() {
            return Vec::new();
        }
        if let Some(offset) = parse_offset(&query) {
            return self.collect(language, limit, |city| {
                (system::offset_seconds(&city.clock.zone, now) == offset).then_some(0)
            });
        }
        let found = self.collect(language, limit, |city| city.rank(&query, &self.countries));
        if found.is_empty()
            && query.chars().count() > 2
            && let Some(query) = query.strip_suffix(PLACE_SUFFIXES)
        {
            return self.collect(language, limit, |city| city.rank(query, &self.countries));
        }
        found
    }

    fn collect(
        &self,
        language: Language,
        limit: usize,
        rank: impl Fn(&City) -> Option<u8>,
    ) -> Vec<Clock> {
        let mut matches: Vec<(u8, &City)> = self
            .cities
            .iter()
            .filter_map(|city| rank(city).map(|rank| (rank, city)))
            .collect();
        matches.sort_by(|(rank_a, a), (rank_b, b)| {
            rank_a
                .cmp(rank_b)
                .then_with(|| b.major.cmp(&a.major))
                .then_with(|| a.clock.city(language).cmp(b.clock.city(language)))
        });
        matches
            .into_iter()
            .take(limit)
            .map(|(_, city)| city.clock.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const WINTER: f64 = 1_798_000_000.;

    fn names(index: &CityIndex, query: &str) -> Vec<String> {
        index
            .search(query, Language::English, WINTER, 10)
            .into_iter()
            .map(|clock| clock.en)
            .collect()
    }

    #[test]
    fn finds_a_city_however_it_is_written() {
        let index = CityIndex::load();
        for (query, city) in [
            ("东京", "Tokyo"),
            ("東京", "Tokyo"),
            ("东京都", "Tokyo"),
            ("tok", "Tokyo"),
            ("dongjing", "Tokyo"),
            ("dong jing", "Tokyo"),
            ("紐約", "New York"),
            ("niuyue", "New York"),
            ("NYC", "New York"),
            ("america/new_york", "New York"),
            ("york", "New York"),
            ("LA", "Los Angeles"),
            ("SF", "San Francisco"),
            ("旧金山", "San Francisco"),
            ("三藩市", "San Francisco"),
            ("bj", "Beijing"),
            ("bali", "Bali"),
            ("beijing", "Beijing"),
            ("sz", "Shenzhen"),
            ("宁波", "Ningbo"),
            ("xian", "Xi'an"),
            ("雪梨", "Sydney"),
            ("saigon", "Ho Chi Minh City"),
            ("bangalore", "Bengaluru"),
            ("SAO PAULO", "São Paulo"),
            ("cancun", "Cancún"),
            ("washington dc", "Washington, D.C."),
            ("PST", "Los Angeles"),
            ("EST", "New York"),
            ("JST", "Tokyo"),
            ("GMT", "UTC"),
        ] {
            assert_eq!(names(&index, query).first().map(String::as_str), Some(city), "{query}");
        }
    }

    #[test]
    fn country_lists_its_cities_with_major_ones_first() {
        let index = CityIndex::load();
        for query in ["日本", "japan", "jp", "riben"] {
            assert_eq!(names(&index, query)[..2], ["Osaka", "Tokyo"], "{query}");
        }
        for query in ["印度", "india"] {
            let found = names(&index, query);
            assert_eq!(found[..3], ["Bengaluru", "Mumbai", "New Delhi"], "{query}");
        }
        assert!(names(&index, "uk").contains(&"London".to_string()));
    }

    #[test]
    fn offset_lists_cities_that_share_it() {
        let index = CityIndex::load();
        for query in ["UTC+8", "gmt +8", "+8", "+08:00"] {
            assert!(names(&index, query).contains(&"Shanghai".to_string()), "{query}");
        }
        assert!(names(&index, "UTC+5:30").contains(&"Mumbai".to_string()));
        assert!(names(&index, "-5").contains(&"New York".to_string()));
        assert!(names(&index, "UTC+99").is_empty());
    }

    #[test]
    fn unknown_text_finds_nothing() {
        let index = CityIndex::load();
        assert!(names(&index, "xqzx").is_empty());
        assert!(names(&index, "  ").is_empty());
    }

    #[test]
    fn every_listed_city_is_usable_and_listed_once() {
        for header in CITIES.lines().filter_map(|line| line.strip_prefix('[')) {
            let zone = header.trim_end_matches(']').split(' ').next().unwrap();
            assert!(system::is_zone(zone), "{zone}");
        }
        let index = CityIndex::load();
        assert!(index.cities.len() > 600, "{}", index.cities.len());
        let mut seen = HashSet::new();
        for city in &index.cities {
            let Clock { zone, zh, en, .. } = &city.clock;
            assert!(!zh.is_empty() && !zh.contains("未知"), "{zone}: {zh}");
            assert!(!en.is_empty() && !en.contains("Unknown"), "{zone}: {en}");
            assert!(seen.insert((zone, en)), "{zone}: {en} is listed twice");
            assert!(zone == "UTC" || city.clock.country.is_some(), "{zone}: {en}");
        }
    }

    #[test]
    fn any_system_zone_has_a_clock() {
        let index = CityIndex::load();
        for (zone, name) in [
            ("Asia/Shanghai", "Shanghai"),
            ("Asia/Kolkata", "Kolkata"),
            ("Asia/Calcutta", "Kolkata"),
            ("US/Pacific", "Los Angeles"),
            ("GMT", "UTC"),
            ("UTC", "UTC"),
            ("Etc/GMT+8", "GMT-8"),
        ] {
            assert_eq!(index.city_for_zone(zone).en, name, "{zone}");
        }
    }
}
