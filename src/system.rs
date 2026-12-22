use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;

use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSColorSpace};
use objc2_foundation::{
    NSBundle, NSCalendar, NSCalendarIdentifierGregorian, NSDate, NSDateFormatter, NSLocale,
    NSString, NSStringCompareOptions, NSStringTransformMandarinToLatin, NSTimeZone, ns_string,
};

const DAY: f64 = 86_400.;
const ZONE_TABLE: &str = "/usr/share/zoneinfo/zone.tab";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Language {
    Chinese,
    English,
}

impl Language {
    pub fn current() -> Self {
        let languages = NSLocale::preferredLanguages();
        let first = languages
            .firstObject()
            .expect("system reports no preferred language")
            .to_string();
        if first.starts_with("zh") {
            Language::Chinese
        } else {
            Language::English
        }
    }

    fn locale(self) -> Retained<NSLocale> {
        NSLocale::localeWithLocaleIdentifier(match self {
            Language::Chinese => ns_string!("zh_CN"),
            Language::English => ns_string!("en_US"),
        })
    }
}

pub fn unix_now() -> f64 {
    NSDate::now().timeIntervalSince1970()
}

fn date(unix: f64) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970(unix)
}

thread_local! {
    static ZONES: RefCell<HashMap<String, Retained<NSTimeZone>>> = RefCell::new(HashMap::new());
    static WEEKENDS: RefCell<HashMap<String, [bool; 7]>> = RefCell::new(HashMap::new());
}

fn time_zone(zone: &str) -> Retained<NSTimeZone> {
    ZONES.with_borrow_mut(|zones| {
        if let Some(zone) = zones.get(zone) {
            return zone.clone();
        }
        let loaded = NSTimeZone::timeZoneWithName(&NSString::from_str(zone))
            .unwrap_or_else(|| panic!("unknown time zone {zone}"));
        zones.insert(zone.to_string(), loaded.clone());
        loaded
    })
}

pub fn is_zone(zone: &str) -> bool {
    NSTimeZone::timeZoneWithName(&NSString::from_str(zone)).is_some()
}

pub fn zones_with_country() -> Vec<(String, Option<String>)> {
    let table = fs::read_to_string(ZONE_TABLE).unwrap_or_default();
    let mut zones: Vec<(String, Option<String>)> = table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let country = fields.next()?;
            let zone = fields.nth(1)?;
            Some((zone.to_string(), Some(country.to_string())))
        })
        .filter(|(zone, _)| is_zone(zone))
        .collect();
    if zones.is_empty() {
        zones = NSTimeZone::knownTimeZoneNames()
            .iter()
            .map(|name| (name.to_string(), None))
            .filter(|(zone, _)| zone.contains('/'))
            .collect();
    }
    zones.sort();
    zones
}

pub fn system_zone() -> String {
    NSTimeZone::resetSystemTimeZone();
    NSTimeZone::systemTimeZone().name().to_string()
}

pub fn offset_seconds(zone: &str, unix: f64) -> i64 {
    time_zone(zone).secondsFromGMTForDate(&date(unix)) as i64
}

pub fn next_transition(zone: &str, after: f64) -> Option<f64> {
    time_zone(zone)
        .nextDaylightSavingTimeTransitionAfterDate(&date(after))
        .map(|date| date.timeIntervalSince1970())
}

fn calendar() -> Retained<NSCalendar> {
    NSCalendar::calendarWithIdentifier(unsafe { NSCalendarIdentifierGregorian })
        .expect("system has no Gregorian calendar")
}

pub fn day_start(zone: &str, unix: f64) -> f64 {
    let calendar = calendar();
    calendar.setTimeZone(&time_zone(zone));
    calendar
        .startOfDayForDate(&date(unix))
        .timeIntervalSince1970()
}

pub fn weekend(country: &str) -> [bool; 7] {
    if let Some(days) = WEEKENDS.with_borrow(|weekends| weekends.get(country).copied()) {
        return days;
    }
    let calendar = calendar();
    calendar.setTimeZone(&time_zone("UTC"));
    let locale = NSString::from_str(&format!("en_{country}"));
    calendar.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&locale)));
    const FIRST_SUNDAY_NOON: f64 = 3. * DAY + DAY / 2.;
    let days = std::array::from_fn(|day| {
        calendar.isDateInWeekend(&date(FIRST_SUNDAY_NOON + day as f64 * DAY))
    });
    WEEKENDS.with_borrow_mut(|weekends| weekends.insert(country.to_string(), days));
    days
}

pub fn country_name(country: &str, language: Language) -> Option<String> {
    language
        .locale()
        .localizedStringForCountryCode(&NSString::from_str(country))
        .map(|name| name.to_string())
}

pub fn pinyin(text: &str) -> String {
    NSString::from_str(text)
        .stringByApplyingTransform_reverse(unsafe { NSStringTransformMandarinToLatin }, false)
        .map(|latin| fold(&latin.to_string()))
        .unwrap_or_default()
}

pub fn simplified(text: &str) -> String {
    NSString::from_str(text)
        .stringByApplyingTransform_reverse(ns_string!("Hant-Hans"), false)
        .map_or_else(|| text.to_string(), |text| text.to_string())
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Pattern {
    Template(String),
    Raw(String),
}

thread_local! {
    static FORMATTERS: RefCell<HashMap<(String, Pattern, Language), Retained<NSDateFormatter>>> =
        RefCell::new(HashMap::new());
}

fn format(zone: &str, pattern: Pattern, language: Language, unix: f64) -> String {
    FORMATTERS.with_borrow_mut(|formatters| {
        let formatter = formatters
            .entry((zone.to_string(), pattern.clone(), language))
            .or_insert_with(|| {
                let formatter = NSDateFormatter::new();
                formatter.setLocale(Some(&language.locale()));
                formatter.setTimeZone(Some(&time_zone(zone)));
                match &pattern {
                    Pattern::Template(template) => formatter
                        .setLocalizedDateFormatFromTemplate(&NSString::from_str(template)),
                    Pattern::Raw(raw) => formatter.setDateFormat(Some(&NSString::from_str(raw))),
                }
                formatter
            });
        formatter.stringFromDate(&date(unix)).to_string()
    })
}

pub fn format_template(zone: &str, template: &str, language: Language, unix: f64) -> String {
    format(zone, Pattern::Template(template.to_string()), language, unix)
}

pub fn exemplar_city(zone: &str, language: Language) -> String {
    format(zone, Pattern::Raw("VVV".to_string()), language, 0.0)
}

pub fn zone_name(zone: &str, language: Language, unix: f64) -> String {
    format(zone, Pattern::Raw("vvvv".to_string()), language, unix)
}

pub fn gmt_offset(zone: &str, language: Language, unix: f64) -> String {
    format(zone, Pattern::Raw("O".to_string()), language, unix)
}

pub fn prefers_24_hour() -> bool {
    let format = NSDateFormatter::dateFormatFromTemplate_options_locale(
        &NSString::from_str("j"),
        0,
        Some(&NSLocale::currentLocale()),
    )
    .expect("system returned no hour format")
    .to_string();
    format.contains('H') || format.contains('k')
}

pub fn fold(text: &str) -> String {
    let options = NSStringCompareOptions::CaseInsensitiveSearch
        | NSStringCompareOptions::DiacriticInsensitiveSearch
        | NSStringCompareOptions::WidthInsensitiveSearch;
    NSString::from_str(text)
        .stringByFoldingWithOptions_locale(options, None)
        .to_string()
}

pub fn accent_color() -> (f32, f32, f32) {
    let color = NSColor::controlAccentColor()
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .expect("accent color has no sRGB representation");
    (
        color.redComponent() as f32,
        color.greenComponent() as f32,
        color.blueComponent() as f32,
    )
}

pub fn runs_from_bundle() -> bool {
    NSBundle::mainBundle().bundleIdentifier().is_some()
}
