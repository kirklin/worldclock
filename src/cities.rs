use std::collections::HashSet;

use crate::settings::Clock;
use crate::system::{self, Language};

const EXTRA_CITIES: &[(&str, &str, &str)] = &[
    ("北京", "Beijing", "Asia/Shanghai"),
    ("广州", "Guangzhou", "Asia/Shanghai"),
    ("深圳", "Shenzhen", "Asia/Shanghai"),
    ("杭州", "Hangzhou", "Asia/Shanghai"),
    ("成都", "Chengdu", "Asia/Shanghai"),
    ("重庆", "Chongqing", "Asia/Shanghai"),
    ("武汉", "Wuhan", "Asia/Shanghai"),
    ("西安", "Xi'an", "Asia/Shanghai"),
    ("南京", "Nanjing", "Asia/Shanghai"),
    ("天津", "Tianjin", "Asia/Shanghai"),
    ("苏州", "Suzhou", "Asia/Shanghai"),
    ("厦门", "Xiamen", "Asia/Shanghai"),
    ("青岛", "Qingdao", "Asia/Shanghai"),
    ("长沙", "Changsha", "Asia/Shanghai"),
    ("郑州", "Zhengzhou", "Asia/Shanghai"),
    ("昆明", "Kunming", "Asia/Shanghai"),
    ("三亚", "Sanya", "Asia/Shanghai"),
    ("哈尔滨", "Harbin", "Asia/Shanghai"),
    ("拉萨", "Lhasa", "Asia/Shanghai"),
    ("高雄", "Kaohsiung", "Asia/Taipei"),
    ("大阪", "Osaka", "Asia/Tokyo"),
    ("京都", "Kyoto", "Asia/Tokyo"),
    ("名古屋", "Nagoya", "Asia/Tokyo"),
    ("福冈", "Fukuoka", "Asia/Tokyo"),
    ("札幌", "Sapporo", "Asia/Tokyo"),
    ("冲绳", "Okinawa", "Asia/Tokyo"),
    ("釜山", "Busan", "Asia/Seoul"),
    ("济州", "Jeju", "Asia/Seoul"),
    ("河内", "Hanoi", "Asia/Bangkok"),
    ("清迈", "Chiang Mai", "Asia/Bangkok"),
    ("普吉", "Phuket", "Asia/Bangkok"),
    ("岘港", "Da Nang", "Asia/Ho_Chi_Minh"),
    ("巴厘岛", "Bali", "Asia/Makassar"),
    ("槟城", "Penang", "Asia/Kuala_Lumpur"),
    ("宿务", "Cebu", "Asia/Manila"),
    ("孟买", "Mumbai", "Asia/Calcutta"),
    ("新德里", "New Delhi", "Asia/Calcutta"),
    ("班加罗尔", "Bengaluru", "Asia/Calcutta"),
    ("海得拉巴", "Hyderabad", "Asia/Calcutta"),
    ("金奈", "Chennai", "Asia/Calcutta"),
    ("伊斯兰堡", "Islamabad", "Asia/Karachi"),
    ("阿布扎比", "Abu Dhabi", "Asia/Dubai"),
    ("多哈", "Doha", "Asia/Qatar"),
    ("麦加", "Mecca", "Asia/Riyadh"),
    ("特拉维夫", "Tel Aviv", "Asia/Jerusalem"),
    ("安卡拉", "Ankara", "Europe/Istanbul"),
    ("圣彼得堡", "Saint Petersburg", "Europe/Moscow"),
    ("曼彻斯特", "Manchester", "Europe/London"),
    ("爱丁堡", "Edinburgh", "Europe/London"),
    ("剑桥", "Cambridge", "Europe/London"),
    ("牛津", "Oxford", "Europe/London"),
    ("慕尼黑", "Munich", "Europe/Berlin"),
    ("法兰克福", "Frankfurt", "Europe/Berlin"),
    ("汉堡", "Hamburg", "Europe/Berlin"),
    ("科隆", "Cologne", "Europe/Berlin"),
    ("日内瓦", "Geneva", "Europe/Zurich"),
    ("米兰", "Milan", "Europe/Rome"),
    ("威尼斯", "Venice", "Europe/Rome"),
    ("佛罗伦萨", "Florence", "Europe/Rome"),
    ("巴塞罗那", "Barcelona", "Europe/Madrid"),
    ("里昂", "Lyon", "Europe/Paris"),
    ("尼斯", "Nice", "Europe/Paris"),
    ("鹿特丹", "Rotterdam", "Europe/Amsterdam"),
    ("波尔图", "Porto", "Europe/Lisbon"),
    ("开普敦", "Cape Town", "Africa/Johannesburg"),
    ("旧金山", "San Francisco", "America/Los_Angeles"),
    ("圣何塞", "San Jose", "America/Los_Angeles"),
    ("库比蒂诺", "Cupertino", "America/Los_Angeles"),
    ("西雅图", "Seattle", "America/Los_Angeles"),
    ("圣迭戈", "San Diego", "America/Los_Angeles"),
    ("拉斯维加斯", "Las Vegas", "America/Los_Angeles"),
    ("波特兰", "Portland", "America/Los_Angeles"),
    ("盐湖城", "Salt Lake City", "America/Denver"),
    ("休斯敦", "Houston", "America/Chicago"),
    ("达拉斯", "Dallas", "America/Chicago"),
    ("奥斯汀", "Austin", "America/Chicago"),
    ("新奥尔良", "New Orleans", "America/Chicago"),
    ("明尼阿波利斯", "Minneapolis", "America/Chicago"),
    ("华盛顿", "Washington, D.C.", "America/New_York"),
    ("波士顿", "Boston", "America/New_York"),
    ("费城", "Philadelphia", "America/New_York"),
    ("迈阿密", "Miami", "America/New_York"),
    ("亚特兰大", "Atlanta", "America/New_York"),
    ("奥兰多", "Orlando", "America/New_York"),
    ("匹兹堡", "Pittsburgh", "America/New_York"),
    ("渥太华", "Ottawa", "America/Toronto"),
    ("蒙特利尔", "Montreal", "America/Toronto"),
    ("卡尔加里", "Calgary", "America/Edmonton"),
    ("坎昆", "Cancún", "America/Cancun"),
    ("里约热内卢", "Rio de Janeiro", "America/Sao_Paulo"),
    ("巴西利亚", "Brasília", "America/Sao_Paulo"),
    ("堪培拉", "Canberra", "Australia/Sydney"),
    ("黄金海岸", "Gold Coast", "Australia/Brisbane"),
    ("惠灵顿", "Wellington", "Pacific/Auckland"),
    ("皇后镇", "Queenstown", "Pacific/Auckland"),
    ("协调世界时", "UTC", "UTC"),
];

pub struct City {
    pub clock: Clock,
    zh_key: String,
    en_key: String,
    zone_key: String,
}

impl City {
    fn new(zh: String, en: String, zone: String) -> Self {
        Self {
            zh_key: system::fold(&zh),
            en_key: system::fold(&en),
            zone_key: system::fold(&zone).replace('_', " "),
            clock: Clock { zone, zh, en },
        }
    }

    fn rank(&self, query: &str) -> Option<u8> {
        [&self.zh_key, &self.en_key]
            .into_iter()
            .filter_map(|key| {
                if key.starts_with(query) {
                    Some(0)
                } else if key
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word.starts_with(query))
                {
                    Some(1)
                } else if key.contains(query) {
                    Some(2)
                } else {
                    None
                }
            })
            .min()
            .or_else(|| self.zone_key.contains(query).then_some(3))
    }
}

pub struct CityIndex {
    cities: Vec<City>,
}

impl CityIndex {
    pub fn load() -> Self {
        let known: HashSet<String> = system::known_zones().into_iter().collect();
        let mut cities = Vec::new();
        let mut zones: Vec<&String> = known.iter().filter(|zone| zone.contains('/')).collect();
        zones.sort();
        for zone in zones {
            let zh = system::exemplar_city(zone, Language::Chinese);
            let en = system::exemplar_city(zone, Language::English);
            cities.push(City::new(zh, en, zone.clone()));
        }
        for (zh, en, zone) in EXTRA_CITIES {
            assert!(
                *zone == "UTC" || known.contains(*zone),
                "extra city {en} uses unknown time zone {zone}"
            );
            let city = City::new(zh.to_string(), en.to_string(), zone.to_string());
            let listed = cities.iter().any(|existing: &City| {
                existing.clock.zone == city.clock.zone && existing.en_key == city.en_key
            });
            if !listed {
                cities.push(city);
            }
        }
        Self { cities }
    }

    pub fn city_for_zone(&self, zone: &str) -> &Clock {
        &self
            .cities
            .iter()
            .find(|city| city.clock.zone == zone)
            .unwrap_or_else(|| panic!("no city for time zone {zone}"))
            .clock
    }

    pub fn search(&self, query: &str, language: Language, limit: usize) -> Vec<Clock> {
        let query = system::fold(query.trim());
        if query.is_empty() {
            return Vec::new();
        }
        let mut matches: Vec<(u8, &City)> = self
            .cities
            .iter()
            .filter_map(|city| city.rank(&query).map(|rank| (rank, city)))
            .collect();
        matches.sort_by(|(rank_a, a), (rank_b, b)| {
            rank_a
                .cmp(rank_b)
                .then_with(|| a.clock.name(language).cmp(b.clock.name(language)))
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
    use super::*;

    fn names(index: &CityIndex, query: &str) -> Vec<String> {
        index
            .search(query, Language::English, 10)
            .into_iter()
            .map(|clock| clock.en)
            .collect()
    }

    #[test]
    fn finds_system_city_in_both_languages() {
        let index = CityIndex::load();
        assert_eq!(names(&index, "东京")[0], "Tokyo");
        assert_eq!(names(&index, "tok")[0], "Tokyo");
    }

    #[test]
    fn finds_extra_city() {
        let index = CityIndex::load();
        assert_eq!(names(&index, "旧金山"), vec!["San Francisco"]);
        assert_eq!(index.search("beijing", Language::English, 10)[0].zone, "Asia/Shanghai");
    }

    #[test]
    fn ignores_diacritics_and_case() {
        let index = CityIndex::load();
        let zones = |query: &str| -> Vec<String> {
            index
                .search(query, Language::English, 10)
                .into_iter()
                .map(|clock| clock.zone)
                .collect()
        };
        assert_eq!(zones("SAO PAULO")[0], "America/Sao_Paulo");
        assert_eq!(zones("reunion"), vec!["Indian/Reunion"]);
        assert_eq!(zones("cancun"), vec!["America/Cancun"]);
    }

    #[test]
    fn matches_word_prefix_and_zone_identifier() {
        let index = CityIndex::load();
        assert!(names(&index, "york").contains(&"New York".to_string()));
        assert!(names(&index, "america/new").contains(&"New York".to_string()));
    }

    #[test]
    fn every_city_has_a_real_name() {
        let index = CityIndex::load();
        assert!(index.cities.len() > 400);
        for city in &index.cities {
            let Clock { zone, zh, en } = &city.clock;
            assert!(!zh.is_empty() && !zh.contains("未知"), "{zone}: {zh}");
            assert!(!en.is_empty() && !en.contains("Unknown"), "{zone}: {en}");
        }
    }

    #[test]
    fn every_system_zone_has_a_city() {
        let index = CityIndex::load();
        assert_eq!(index.city_for_zone("Asia/Shanghai").en, "Shanghai");
        assert_eq!(index.city_for_zone(&system::system_zone()).zone, system::system_zone());
    }
}
