use crate::settings::Settings;
use crate::strings::strings;
use crate::system::{self, Language};

const DAY: i64 = 86_400;

pub fn menu_bar_title(settings: &Settings, language: Language, unix: f64) -> Option<String> {
    let clock = settings.pinned_clock()?;
    let mut template = String::new();
    if settings.show_weekday {
        template.push_str("EEE");
    }
    template.push_str(if settings.use_24_hour { "Hmm" } else { "hmma" });
    if settings.show_seconds {
        template.push_str("ss");
    }
    let time = system::format_template(&clock.zone, &template, language, unix);
    Some(if settings.show_city {
        format!("{} {}", clock.name(language), time)
    } else {
        time
    })
}

pub fn row_time(zone: &str, settings: &Settings, language: Language, unix: f64) -> String {
    let template = if settings.use_24_hour { "Hmm" } else { "hmma" };
    system::format_template(zone, template, language, unix)
}

pub fn relative_to_local(zone: &str, language: Language, unix: f64) -> String {
    let local_offset = system::offset_seconds(&system::system_zone(), unix);
    let offset = system::offset_seconds(zone, unix);
    relative(unix as i64, local_offset, offset, language)
}

fn relative(unix: i64, local_offset: i64, offset: i64, language: Language) -> String {
    let strings = strings(language);
    let day_difference = (unix + offset).div_euclid(DAY) - (unix + local_offset).div_euclid(DAY);
    let day = match day_difference {
        -1 => strings.yesterday,
        0 => strings.today,
        1 => strings.tomorrow,
        -2 => strings.two_days_ago,
        2 => strings.in_two_days,
        other => panic!("time zones differ by {other} days"),
    };

    let difference = offset - local_offset;
    let sign = if difference < 0 { '-' } else { '+' };
    let minutes = difference.abs() / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    let amount = if minutes != 0 {
        format!("{sign}{hours}:{minutes:02}")
    } else {
        match language {
            Language::Chinese => format!("{sign}{hours} 小时"),
            Language::English if hours == 1 => format!("{sign}1 hr"),
            Language::English => format!("{sign}{hours} hrs"),
        }
    };
    match language {
        Language::Chinese => format!("{day}，{amount}"),
        Language::English => format!("{day}, {amount}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3600;
    const NOON_UTC: i64 = 1_800_000_000 / DAY * DAY + 12 * HOUR;

    #[test]
    fn same_day_whole_hours() {
        assert_eq!(
            relative(NOON_UTC, 8 * HOUR, 9 * HOUR, Language::Chinese),
            "今天，+1 小时"
        );
        assert_eq!(
            relative(NOON_UTC, 8 * HOUR, 9 * HOUR, Language::English),
            "Today, +1 hr"
        );
        assert_eq!(
            relative(NOON_UTC, 8 * HOUR, 8 * HOUR, Language::English),
            "Today, +0 hrs"
        );
    }

    #[test]
    fn crossing_midnight() {
        assert_eq!(
            relative(NOON_UTC + 5 * HOUR, 8 * HOUR, -8 * HOUR, Language::Chinese),
            "昨天，-16 小时"
        );
        assert_eq!(
            relative(NOON_UTC, -8 * HOUR, 13 * HOUR, Language::English),
            "Tomorrow, +21 hrs"
        );
    }

    #[test]
    fn fractional_offsets() {
        assert_eq!(
            relative(NOON_UTC, 8 * HOUR, 5 * HOUR + 1800, Language::Chinese),
            "今天，-2:30"
        );
        assert_eq!(
            relative(NOON_UTC, 0, 5 * HOUR + 2700, Language::English),
            "Today, +5:45"
        );
    }

    #[test]
    fn title_follows_settings() {
        use crate::settings::Clock;
        let tokyo = Clock {
            zone: "Asia/Tokyo".into(),
            zh: "东京".into(),
            en: "Tokyo".into(),
        };
        let mut settings = Settings::initial(tokyo, true);
        let unix = NOON_UTC as f64 + 62.0;
        assert_eq!(
            menu_bar_title(&settings, Language::English, unix).unwrap(),
            "Tokyo 21:01"
        );
        settings.show_seconds = true;
        settings.show_weekday = true;
        settings.show_city = false;
        let title = menu_bar_title(&settings, Language::English, unix).unwrap();
        assert!(title.ends_with("21:01:02"), "{title}");
        settings.use_24_hour = false;
        settings.show_seconds = false;
        settings.show_weekday = false;
        assert_eq!(
            menu_bar_title(&settings, Language::English, unix).unwrap(),
            "9:01\u{202f}PM"
        );
        settings.remove(0);
        assert_eq!(menu_bar_title(&settings, Language::English, unix), None);
    }
}
