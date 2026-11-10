use std::cell::RefCell;
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSColorSpace};
use objc2_foundation::{
    NSBundle, NSDate, NSDateFormatter, NSLocale, NSString, NSStringCompareOptions, NSTimeZone,
};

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

    fn locale_identifier(self) -> &'static str {
        match self {
            Language::Chinese => "zh_CN",
            Language::English => "en_US",
        }
    }
}

pub fn unix_now() -> f64 {
    NSDate::now().timeIntervalSince1970()
}

fn date(unix: f64) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970(unix)
}

fn time_zone(zone: &str) -> Retained<NSTimeZone> {
    NSTimeZone::timeZoneWithName(&NSString::from_str(zone))
        .unwrap_or_else(|| panic!("unknown time zone {zone}"))
}

pub fn known_zones() -> Vec<String> {
    NSTimeZone::knownTimeZoneNames()
        .iter()
        .map(|name| name.to_string())
        .collect()
}

pub fn system_zone() -> String {
    NSTimeZone::resetSystemTimeZone();
    NSTimeZone::systemTimeZone().name().to_string()
}

pub fn offset_seconds(zone: &str, unix: f64) -> i64 {
    time_zone(zone).secondsFromGMTForDate(&date(unix)) as i64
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
                let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(
                    language.locale_identifier(),
                ));
                formatter.setLocale(Some(&locale));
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
