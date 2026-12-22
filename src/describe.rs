use crate::planner::{Change, Day};
use crate::settings::Settings;
use crate::strings::strings;
use crate::system::{self, Language};

const DAY: i64 = 86_400;
const MENU_BAR_GAP: &str = "   ";

fn time_template(settings: &Settings) -> &'static str {
    if settings.use_24_hour { "Hmm" } else { "hmma" }
}

pub fn menu_bar_title(
    settings: &Settings,
    language: Language,
    unix: f64,
    limit: usize,
) -> Option<String> {
    let mut template = String::new();
    if settings.show_weekday {
        template.push_str("EEE");
    }
    template.push_str(time_template(settings));
    if settings.show_seconds {
        template.push_str("ss");
    }
    let titles: Vec<String> = settings
        .menu_bar_clocks(unix)
        .take(limit)
        .map(|clock| {
            let time = system::format_template(&clock.zone, &template, language, unix);
            if settings.show_city {
                format!("{} {time}", clock.name(language))
            } else {
                time
            }
        })
        .collect();
    (!titles.is_empty()).then(|| titles.join(MENU_BAR_GAP))
}

pub fn time(zone: &str, settings: &Settings, language: Language, unix: f64) -> String {
    system::format_template(zone, time_template(settings), language, unix)
}

pub fn date(zone: &str, language: Language, unix: f64) -> String {
    system::format_template(zone, "MMMdEEE", language, unix)
}

pub fn time_of_day(minutes: u32, settings: &Settings, language: Language) -> String {
    time("UTC", settings, language, f64::from(minutes) * 60.)
}

pub fn difference(home: &str, zone: &str, language: Language, unix: f64) -> String {
    let difference = system::offset_seconds(zone, unix) - system::offset_seconds(home, unix);
    if difference == 0 {
        return strings(language).same_time.to_string();
    }
    let sign = if difference < 0 { '−' } else { '+' };
    let minutes = difference.abs() / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match language {
        _ if minutes != 0 => format!("{sign}{hours}:{minutes:02}"),
        Language::Chinese => format!("{sign}{hours} 小时"),
        Language::English if hours == 1 => format!("{sign}1 hr"),
        Language::English => format!("{sign}{hours} hrs"),
    }
}

pub fn relative_day(home: &str, zone: &str, language: Language, unix: f64) -> &'static str {
    let day = |zone| (unix.floor() as i64 + system::offset_seconds(zone, unix)).div_euclid(DAY);
    let strings = strings(language);
    match day(zone) - day(home) {
        0 => strings.today,
        1 => strings.tomorrow,
        -1 => strings.yesterday,
        days if days > 0 => strings.in_two_days,
        _ => strings.two_days_ago,
    }
}

pub fn row_detail(home: &str, zone: &str, language: Language, unix: f64, is_today: bool) -> String {
    let day = if is_today {
        relative_day(home, zone, language, unix).to_string()
    } else {
        date(zone, language, unix)
    };
    let difference = difference(home, zone, language, unix);
    match language {
        Language::Chinese => format!("{day}，{difference}"),
        Language::English => format!("{day}, {difference}"),
    }
}

pub fn shared_work(
    home: &str,
    settings: &Settings,
    language: Language,
    (start, end): (f64, f64),
) -> String {
    format!(
        "{} {}–{}",
        strings(language).shared_work,
        time(home, settings, language, start),
        time(home, settings, language, end)
    )
}

pub fn clock_change(names: &[&str], zone: &str, language: Language, change: Change) -> String {
    let date = system::format_template(zone, "MMMd", language, change.at);
    let minutes = change.seconds.abs() / 60;
    let forward = change.seconds > 0;
    match language {
        Language::Chinese => {
            let direction = if forward { "拨快" } else { "拨慢" };
            let amount = match minutes {
                60 => "1 小时".to_string(),
                minutes => format!("{minutes} 分钟"),
            };
            format!("{} {date}{direction} {amount}", names.join("、"))
        }
        Language::English => {
            let direction = if forward { "forward" } else { "back" };
            let amount = match minutes {
                60 => "1 hour".to_string(),
                minutes => format!("{minutes} minutes"),
            };
            format!("{}: clocks go {direction} {amount} on {date}", names.join(", "))
        }
    }
}

pub fn menu_bar_is_full(shown: usize, language: Language) -> String {
    match language {
        Language::Chinese if shown == 0 => "放不下，只显示图标".to_string(),
        Language::English if shown == 0 => "Not enough room, showing an icon".to_string(),
        Language::Chinese => format!("放不下，只显示 {shown} 个"),
        Language::English => format!("Not enough room, showing {shown}"),
    }
}

pub fn removed(name: &str, language: Language) -> String {
    match language {
        Language::Chinese => format!("已移除 {name}"),
        Language::English => format!("Removed {name}"),
    }
}

pub fn share_text(home: &str, settings: &Settings, language: Language, unix: f64) -> String {
    let day = Day::containing(home, unix);
    let line = |name: &str, zone: &str| {
        let time = time(zone, settings, language, unix);
        let there = Day::containing(zone, unix);
        let offset = |zone| system::offset_seconds(zone, unix) as f64;
        if there.start + offset(zone) == day.start + offset(home) {
            format!("{name} {time}")
        } else {
            format!("{name} {time} ({})", date(zone, language, unix))
        }
    };
    let mut lines = vec![format!(
        "{} {}",
        date(home, language, unix),
        line(strings(language).local, home)
    )];
    lines.extend(settings.order(unix).into_iter().map(|index| {
        let clock = &settings.clocks[index];
        line(clock.name(language), &clock.zone)
    }));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Clock;

    const HOUR: f64 = 3600.;
    const NOON_UTC: f64 = 1_797_940_800.;
    const SHANGHAI: &str = "Asia/Shanghai";
    const LOS_ANGELES: &str = "America/Los_Angeles";

    fn settings() -> Settings {
        Settings::initial(Clock::new("Asia/Tokyo", "东京", "Tokyo", Some("JP")), true)
    }

    fn today(home: &str, zone: &str, language: Language, unix: f64) -> String {
        row_detail(home, zone, language, unix, true)
    }

    #[test]
    fn detail_tells_day_and_difference() {
        use Language::{Chinese, English};
        assert_eq!(today(SHANGHAI, "Asia/Tokyo", Chinese, NOON_UTC), "今天，+1 小时");
        assert_eq!(today(SHANGHAI, "Asia/Tokyo", English, NOON_UTC), "Today, +1 hr");
        assert_eq!(today(SHANGHAI, "Asia/Singapore", Chinese, NOON_UTC), "今天，时间相同");
        assert_eq!(
            today(SHANGHAI, LOS_ANGELES, Chinese, NOON_UTC + 5. * HOUR),
            "昨天，−16 小时"
        );
        assert_eq!(
            today(LOS_ANGELES, "Pacific/Auckland", English, NOON_UTC),
            "Tomorrow, +21 hrs"
        );
        assert_eq!(today(SHANGHAI, "Asia/Kolkata", Chinese, NOON_UTC), "今天，−2:30");
        assert_eq!(today("UTC", "Asia/Kathmandu", English, NOON_UTC), "Today, +5:45");
        assert_eq!(
            row_detail(SHANGHAI, "Asia/Tokyo", Chinese, NOON_UTC, false),
            "12月22日 周二，+1 小时"
        );
    }

    #[test]
    fn days_two_apart_have_a_name() {
        let unix = NOON_UTC - 1.5 * HOUR;
        assert_eq!(
            relative_day("Etc/GMT+12", "Pacific/Kiritimati", Language::Chinese, unix),
            "后天"
        );
        assert_eq!(
            relative_day("Pacific/Kiritimati", "Etc/GMT+12", Language::Chinese, unix),
            "前天"
        );
    }

    #[test]
    fn title_follows_settings() {
        let mut settings = settings();
        let unix = NOON_UTC + 62.;
        let title = |settings: &Settings| {
            menu_bar_title(settings, Language::English, unix, usize::MAX)
        };
        assert_eq!(title(&settings).unwrap(), "Tokyo 21:01");
        settings.rename(0, "TYO");
        let london = settings.add(Clock::new("Europe/London", "伦敦", "London", Some("GB")));
        assert_eq!(title(&settings).unwrap(), "TYO 21:01");
        settings.toggle_menu_bar(london);
        assert_eq!(title(&settings).unwrap(), "London 12:01   TYO 21:01");
        settings.toggle_menu_bar(london);
        settings.show_seconds = true;
        settings.show_weekday = true;
        settings.show_city = false;
        assert!(title(&settings).unwrap().ends_with("21:01:02"));
        settings.use_24_hour = false;
        settings.show_seconds = false;
        settings.show_weekday = false;
        assert_eq!(title(&settings).unwrap(), "9:01\u{202f}PM");
        settings.toggle_menu_bar(0);
        assert_eq!(title(&settings), None);
    }

    #[test]
    fn shared_text_dates_only_the_cities_on_another_day() {
        let mut settings = settings();
        settings.add(Clock::new("Europe/London", "伦敦", "London", Some("GB")));
        assert_eq!(
            share_text("America/New_York", &settings, Language::Chinese, NOON_UTC + 5. * HOUR),
            "12月22日 周二 本地 12:00\n伦敦 17:00\n东京 02:00 (12月23日 周三)"
        );
    }

    #[test]
    fn clock_change_reads_naturally() {
        let at = system::next_transition("Europe/London", NOON_UTC).unwrap();
        let change = Change { at, seconds: 3600 };
        let zone = "Europe/London";
        assert_eq!(
            clock_change(&["伦敦", "巴黎"], zone, Language::Chinese, change),
            "伦敦、巴黎 3月28日拨快 1 小时"
        );
        let change = Change { seconds: -1800, ..change };
        assert_eq!(
            clock_change(&["London"], zone, Language::English, change),
            "London: clocks go back 30 minutes on Mar 28"
        );
    }
}
