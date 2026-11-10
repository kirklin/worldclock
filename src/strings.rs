use crate::system::Language;

pub struct Strings {
    pub search_placeholder: &'static str,
    pub menu_bar_section: &'static str,
    pub empty_clocks: &'static str,
    pub no_results: &'static str,
    pub added: &'static str,
    pub show_city: &'static str,
    pub show_weekday: &'static str,
    pub show_seconds: &'static str,
    pub use_24_hour: &'static str,
    pub open_at_login: &'static str,
    pub quit: &'static str,
    pub yesterday: &'static str,
    pub today: &'static str,
    pub tomorrow: &'static str,
    pub two_days_ago: &'static str,
    pub in_two_days: &'static str,
}

const CHINESE: Strings = Strings {
    search_placeholder: "搜索城市",
    menu_bar_section: "在菜单栏显示",
    empty_clocks: "搜索城市，添加到这里",
    no_results: "没有找到城市",
    added: "已添加",
    show_city: "显示城市名称",
    show_weekday: "显示星期",
    show_seconds: "显示秒",
    use_24_hour: "24 小时制",
    open_at_login: "登录时打开",
    quit: "退出世界时钟",
    yesterday: "昨天",
    today: "今天",
    tomorrow: "明天",
    two_days_ago: "前天",
    in_two_days: "后天",
};

const ENGLISH: Strings = Strings {
    search_placeholder: "Search for a city",
    menu_bar_section: "Show in Menu Bar",
    empty_clocks: "Search for a city to add it here",
    no_results: "No Cities Found",
    added: "Added",
    show_city: "Show City Name",
    show_weekday: "Show Day of the Week",
    show_seconds: "Show Seconds",
    use_24_hour: "24-Hour Time",
    open_at_login: "Open at Login",
    quit: "Quit World Clock",
    yesterday: "Yesterday",
    today: "Today",
    tomorrow: "Tomorrow",
    two_days_ago: "2 Days Ago",
    in_two_days: "In 2 Days",
};

pub fn strings(language: Language) -> &'static Strings {
    match language {
        Language::Chinese => &CHINESE,
        Language::English => &ENGLISH,
    }
}
