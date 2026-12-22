use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::thread;

use gpui::{
    AnyWindowHandle, AppContext, Bounds, HeadlessAppContext, InputEvent, Keystroke, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, OperatingSystem, Pixels, PlatformTextSystem,
    Point, WindowHandle, point, px, size,
};
use worldclock::app::{self, AppState, Environment};
use worldclock::panel::{self, Panel};
use worldclock::preferences::{self, Preferences};
use worldclock::settings::{self, Clock, Settings};
use worldclock::system::{self, Language};
use worldclock::{assets, describe};

const HOME: &str = "America/New_York";
const TUESDAY_NOON: f64 = 1_797_958_800.;
const LIST_TOP: f32 =
    panel::PADDING + panel::FIELD_HEIGHT + 4. + panel::SECTION_HEADER_HEIGHT;

static TEXT_SYSTEM: OnceLock<Arc<dyn PlatformTextSystem>> = OnceLock::new();

struct Screen {
    cx: HeadlessAppContext,
    settings_path: PathBuf,
    name: &'static str,
}

fn clocks() -> Settings {
    let mut settings = Settings {
        use_24_hour: true,
        ..Settings::default()
    };
    settings.add(Clock::new("Asia/Tokyo", "东京", "Tokyo", Some("JP")));
    settings.add(Clock::new("Europe/London", "伦敦", "London", Some("GB")));
    settings.add(Clock::new("America/Los_Angeles", "洛杉矶", "Los Angeles", Some("US")));
    settings
}

impl Screen {
    fn new(name: &'static str, settings: &Settings, now: f64, language: Language) -> Self {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("panel");
        let settings_path = directory.join(name).join("settings.json");
        settings::save(&settings_path, settings).unwrap();
        let mut cx = HeadlessAppContext::with_platform(
            TEXT_SYSTEM.get().unwrap().clone(),
            Arc::new(assets::Assets),
            gpui_platform::current_headless_renderer,
        );
        let environment = Environment {
            language,
            home: HOME.to_string(),
            settings_path: settings_path.clone(),
            fixed_now: Some(now),
        };
        cx.update(|cx| app::init_offscreen(cx, environment));
        Self {
            cx,
            settings_path,
            name,
        }
    }

    fn open_panel(&mut self) -> WindowHandle<Panel> {
        let height = self.cx.update(|cx| panel::height(cx.global::<AppState>(), None));
        let panel = self
            .cx
            .open_window(size(px(panel::WIDTH), px(height)), |window, cx| {
                cx.new(|cx| Panel::new(window, cx))
            })
            .unwrap();
        self.cx.update(|cx| app::set_panel(cx, Some(panel)));
        self.draw(panel.into());
        panel
    }

    fn draw(&mut self, window: AnyWindowHandle) {
        self.cx.run_until_parked();
        self.cx
            .update_window(window, |_, window, cx| {
                window.bounds_changed(cx);
                window.refresh();
                window.draw(cx).clear(cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn capture(&mut self, window: AnyWindowHandle, suffix: &str) {
        self.draw(window);
        let image = self.cx.capture_screenshot(window).unwrap();
        let path = self
            .settings_path
            .ancestors()
            .nth(2)
            .unwrap()
            .join(format!("{}{suffix}.png", self.name));
        image.save(path).unwrap();
    }

    fn keys(&mut self, window: AnyWindowHandle, keys: &str) {
        for key in keys.split(' ') {
            let keystroke = Keystroke::parse_with_os(key, OperatingSystem::Mac).unwrap();
            self.cx
                .update_window(window, |_, window, cx| {
                    window.dispatch_keystroke(keystroke, cx);
                })
                .unwrap();
            self.draw(window);
        }
    }

    fn type_text(&mut self, window: AnyWindowHandle, text: &str) {
        for character in text.chars() {
            let key = match character {
                ' ' => "space".to_string(),
                character => character.to_string(),
            };
            self.keys(window, &key);
        }
    }

    fn event(&mut self, window: AnyWindowHandle, event: impl InputEvent) {
        self.cx
            .update_window(window, |_, window, cx| {
                window.dispatch_event(event.to_platform_input(), cx);
            })
            .unwrap();
        self.draw(window);
    }

    fn hover(&mut self, window: AnyWindowHandle, position: Point<Pixels>, pressed: bool) {
        self.event(
            window,
            MouseMoveEvent {
                position,
                pressed_button: pressed.then_some(MouseButton::Left),
                modifiers: Default::default(),
            },
        );
    }

    fn press(&mut self, window: AnyWindowHandle, position: Point<Pixels>) {
        self.hover(window, position, false);
        self.event(
            window,
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            },
        );
    }

    fn release(&mut self, window: AnyWindowHandle, position: Point<Pixels>) {
        self.event(
            window,
            MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
            },
        );
    }

    fn click(&mut self, window: AnyWindowHandle, x: f32, y: f32) {
        self.press(window, point(px(x), px(y)));
        self.release(window, point(px(x), px(y)));
    }

    fn settings(&mut self) -> Settings {
        let settings = self.cx.update(|cx| cx.global::<AppState>().settings.clone());
        assert_eq!(settings::load(&self.settings_path).as_ref(), Some(&settings));
        settings
    }

    fn rows(&mut self) -> Vec<String> {
        let settings = self.settings();
        settings
            .order(TUESDAY_NOON)
            .into_iter()
            .map(|index| settings.clocks[index].name(Language::English).to_string())
            .collect()
    }

    fn title(&mut self) -> Option<String> {
        self.cx.update(|cx| app::menu_bar_title(cx))
    }

    fn local_time(&mut self, panel: WindowHandle<Panel>) -> String {
        let settings = self.settings();
        let moment = self
            .cx
            .update(|cx| panel.read(cx).unwrap().moment(cx));
        describe::time(HOME, &settings, Language::English, moment)
    }

    fn is_live(&mut self, panel: WindowHandle<Panel>) -> bool {
        self.cx
            .update(|cx| panel.read(cx).unwrap().is_live())
    }

    fn track(&mut self, panel: WindowHandle<Panel>) -> Bounds<Pixels> {
        self.cx
            .update(|cx| panel.read(cx).unwrap().track_bounds())
    }

    fn panel_height(&mut self, panel: WindowHandle<Panel>) -> f32 {
        self.cx
            .update_window(panel.into(), |_, window, _| {
                f32::from(window.bounds().size.height)
            })
            .unwrap()
    }

    fn clipboard(&mut self) -> Option<String> {
        self.cx
            .update(|cx| cx.read_from_clipboard())
            .and_then(|item| item.text())
    }
}

fn row(index: usize) -> f32 {
    LIST_TOP + panel::CLOCK_ROW_HEIGHT * index as f32 + 20.
}

fn shows_clocks_in_both_languages() {
    for (name, language) in [("chinese", Language::Chinese), ("english", Language::English)] {
        let mut screen = Screen::new(name, &clocks(), TUESDAY_NOON, language);
        let panel = screen.open_panel();
        assert_eq!(screen.local_time(panel), "12:00");
        assert!(screen.is_live(panel));
        screen.capture(panel.into(), "");
    }
}

fn dragging_the_timeline_converts_every_clock() {
    let mut screen = Screen::new("timeline", &clocks(), TUESDAY_NOON, Language::Chinese);
    let panel = screen.open_panel();
    let window = panel.into();
    let track = screen.track(panel);
    let at = |hour: f32| point(track.left() + track.size.width * (hour / 24.), track.center().y);
    screen.press(window, at(9.));
    assert_eq!(screen.local_time(panel), "09:00");
    screen.hover(window, at(15.02), true);
    assert_eq!(screen.local_time(panel), "15:00");
    screen.hover(window, point(px(2000.), px(-50.)), true);
    assert_eq!(screen.local_time(panel), "23:45");
    screen.hover(window, at(21.), true);
    screen.release(window, at(21.));
    screen.hover(window, at(3.), false);
    assert_eq!(screen.local_time(panel), "21:00");
    screen.capture(window, "");

    let strip = LIST_TOP + panel::CLOCK_ROW_HEIGHT - 10.;
    screen.click(window, f32::from(at(6.).x), strip);
    assert_eq!(screen.local_time(panel), "06:00");
    assert_eq!(screen.settings(), clocks());

    screen.keys(window, "escape");
    assert!(screen.is_live(panel));
}

fn arrow_keys_step_through_time() {
    let now = TUESDAY_NOON + 7. * 60.;
    let mut screen = Screen::new("arrows", &clocks(), now, Language::English);
    let panel = screen.open_panel();
    let window = panel.into();
    for (keys, time) in [
        ("right", "12:15"),
        ("right", "12:30"),
        ("left", "12:15"),
        ("shift-right", "13:15"),
        ("shift-left", "12:15"),
    ] {
        screen.keys(window, keys);
        assert_eq!(screen.local_time(panel), time, "{keys}");
    }
    let date = |screen: &mut Screen| {
        screen.cx.update(|cx| {
            describe::date(HOME, Language::English, panel.read(cx).unwrap().moment(cx))
        })
    };
    screen.keys(window, "cmd-right");
    assert_eq!(date(&mut screen), "Wed, Dec 23");
    assert_eq!(screen.local_time(panel), "12:15");
    screen.capture(window, "");
    screen.keys(window, "cmd-left cmd-left");
    assert_eq!(date(&mut screen), "Mon, Dec 21");
}

fn searching_adds_a_clock_and_selects_it() {
    let mut screen = Screen::new("search", &clocks(), TUESDAY_NOON, Language::Chinese);
    let panel = screen.open_panel();
    let window = panel.into();
    let full = screen.panel_height(panel);
    screen.type_text(window, "bali");
    screen.capture(window, "-results");
    assert_ne!(screen.panel_height(panel), full);
    screen.keys(window, "down up enter");
    assert_eq!(screen.rows(), ["Los Angeles", "London", "Bali", "Tokyo"]);
    assert_eq!(screen.panel_height(panel), full + panel::CLOCK_ROW_HEIGHT);
    screen.keys(window, "backspace");
    assert_eq!(screen.rows(), ["Los Angeles", "London", "Tokyo"]);

    screen.type_text(window, "xqzx");
    screen.capture(window, "-nothing");
    screen.keys(window, "enter escape");
    assert_eq!(screen.rows(), ["Los Angeles", "London", "Tokyo"]);
    assert_eq!(screen.panel_height(panel), full);
}

fn clicking_clocks_fills_the_menu_bar() {
    let mut screen = Screen::new("menu-bar", &clocks(), TUESDAY_NOON, Language::English);
    let panel = screen.open_panel();
    let window = panel.into();
    assert_eq!(screen.title().unwrap(), "Tokyo 02:00");
    screen.click(window, 80., row(1));
    assert_eq!(screen.title().unwrap(), "London 17:00   Tokyo 02:00");
    screen.click(window, 23., row(2));
    assert_eq!(screen.title().unwrap(), "London 17:00");
    screen.keys(window, "down down enter");
    assert_eq!(screen.title(), None);
}

fn removing_can_be_undone() {
    let mut screen = Screen::new("remove", &clocks(), TUESDAY_NOON, Language::Chinese);
    let panel = screen.open_panel();
    let window = panel.into();
    let full = screen.panel_height(panel);
    let time_width = 58.;
    let remove = panel::WIDTH - panel::PADDING - 8. - time_width - 6. - 11.;
    screen.hover(window, point(px(remove), px(row(1))), false);
    screen.capture(window, "-hover");
    screen.click(window, remove, row(1));
    assert_eq!(screen.rows(), ["Los Angeles", "Tokyo"]);
    assert_eq!(screen.panel_height(panel), full - panel::CLOCK_ROW_HEIGHT);
    screen.capture(window, "-undo");
    screen.keys(window, "cmd-z");
    assert_eq!(screen.settings(), clocks());
    screen.keys(window, "cmd-z");
    assert_eq!(screen.settings(), clocks());

    screen.keys(window, "down backspace backspace backspace backspace");
    assert!(screen.settings().clocks.is_empty());
    assert_eq!(screen.title(), None);
    screen.capture(window, "-empty");
}

fn clocks_can_be_renamed() {
    let mut screen = Screen::new("rename", &clocks(), TUESDAY_NOON, Language::English);
    let panel = screen.open_panel();
    let window = panel.into();
    screen.keys(window, "down down down f2");
    screen.type_text(window, "mum");
    screen.capture(window, "");
    screen.keys(window, "escape");
    assert_eq!(screen.rows()[2], "Tokyo");
    screen.keys(window, "f2");
    screen.type_text(window, "mum");
    screen.keys(window, "enter");
    assert_eq!(screen.rows()[2], "mum");
    assert_eq!(screen.title().unwrap(), "mum 02:00");
    screen.keys(window, "f2 backspace enter");
    assert_eq!(screen.rows()[2], "Tokyo");
}

fn clocks_can_be_reordered() {
    let mut screen = Screen::new("reorder", &clocks(), TUESDAY_NOON, Language::English);
    let panel = screen.open_panel();
    let window = panel.into();
    screen.keys(window, "down cmd-down");
    assert_eq!(screen.rows(), ["London", "Los Angeles", "Tokyo"]);
    screen.keys(window, "cmd-up cmd-up");
    assert_eq!(screen.rows(), ["Los Angeles", "London", "Tokyo"]);
    screen.press(window, point(px(80.), px(row(2))));
    screen.hover(window, point(px(80.), px(row(2) - 20.)), true);
    screen.hover(window, point(px(80.), px(row(0))), true);
    screen.capture(window, "");
    screen.release(window, point(px(80.), px(row(0))));
    assert_eq!(screen.rows(), ["Tokyo", "Los Angeles", "London"]);
    assert!(!screen.settings().sort_by_offset);
}

fn times_are_copied_as_text() {
    let mut screen = Screen::new("copy", &clocks(), TUESDAY_NOON, Language::English);
    let panel = screen.open_panel();
    screen.keys(panel.into(), "cmd-c");
    assert_eq!(
        screen.clipboard().unwrap(),
        "Tue, Dec 22 Local 12:00\nLos Angeles 09:00\nLondon 17:00\nTokyo 02:00 (Wed, Dec 23)"
    );
}

fn buttons_beside_the_date_stay_inside_the_panel() {
    for (name, language) in [
        ("buttons-chinese", Language::Chinese),
        ("buttons-english", Language::English),
    ] {
        let mut settings = clocks();
        settings.use_24_hour = false;
        let mut screen = Screen::new(name, &settings, TUESDAY_NOON, language);
        let panel = screen.open_panel();
        let window = panel.into();
        let track = screen.track(panel);
        let row = f32::from(track.center().y) - 25.;
        let copy = panel::WIDTH - panel::PADDING - 13.;
        let late = track.left() + track.size.width * (22.75 / 24.);
        screen.click(window, f32::from(late), f32::from(track.center().y));
        for _ in 0..7 {
            screen.keys(window, "cmd-right");
            screen.click(window, copy, row);
            let moment = screen
                .cx
                .update(|cx| panel.read(cx).unwrap().moment(cx));
            assert_eq!(
                screen.clipboard().unwrap(),
                describe::share_text(HOME, &settings, language, moment)
            );
        }
        screen.capture(window, "");
        screen.click(window, copy - 34., row);
        assert!(screen.is_live(panel));
    }
}

fn shared_working_hours_can_be_picked() {
    let mut settings = clocks();
    settings.remove(0);
    let mut screen = Screen::new("shared", &settings, TUESDAY_NOON + 3600., Language::Chinese);
    let panel = screen.open_panel();
    let window = panel.into();
    let bottom = screen.panel_height(panel) - panel::PADDING - 12.;
    screen.click(window, 60., bottom);
    assert_eq!(screen.local_time(panel), "12:00");
    screen.capture(window, "");
}

fn coming_clock_change_is_announced() {
    let change = system::next_transition("Europe/London", TUESDAY_NOON).unwrap();
    let mut screen = Screen::new("change", &clocks(), change - 3. * 86_400., Language::Chinese);
    let panel = screen.open_panel();
    screen.capture(panel.into(), "");
    let settings = screen.settings();
    let rows = settings.clocks.len() as f32;
    let mut plain = Screen::new("no-change", &settings, TUESDAY_NOON, Language::Chinese);
    let plain_panel = plain.open_panel();
    assert!(rows > 0.);
    assert!(screen.panel_height(panel) > plain.panel_height(plain_panel));
}

fn many_clocks_scroll() {
    let mut settings = clocks();
    for (zone, zh, en, country) in [
        ("Asia/Shanghai", "北京", "Beijing", "CN"),
        ("Asia/Kolkata", "孟买", "Mumbai", "IN"),
        ("Asia/Dubai", "迪拜", "Dubai", "AE"),
        ("Europe/Paris", "巴黎", "Paris", "FR"),
        ("Australia/Sydney", "悉尼", "Sydney", "AU"),
        ("Pacific/Auckland", "奥克兰", "Auckland", "NZ"),
    ] {
        settings.add(Clock::new(zone, zh, en, Some(country)));
    }
    settings.use_24_hour = false;
    let mut screen = Screen::new("many", &settings, TUESDAY_NOON, Language::English);
    let panel = screen.open_panel();
    screen.keys(panel.into(), "up");
    screen.capture(panel.into(), "");
    screen.keys(panel.into(), "backspace");
    assert!(!screen.rows().contains(&"Auckland".to_string()));
}

fn settings_window_changes_settings() {
    let mut screen = Screen::new("settings", &clocks(), TUESDAY_NOON, Language::Chinese);
    screen
        .cx
        .update(|cx| cx.global_mut::<AppState>().login_available = true);
    let height = screen
        .cx
        .update(|cx| preferences::height(cx.global::<AppState>()));
    let window: AnyWindowHandle = screen
        .cx
        .open_window(size(px(preferences::WIDTH), px(height)), |window, cx| {
            cx.new(|cx| Preferences::new(window, cx))
        })
        .unwrap()
        .into();
    screen.capture(window, "");
    let switch = preferences::WIDTH - 20. - 12. - 17.;
    screen.click(window, switch, 20. + 24. + 19.);
    assert!(!screen.settings().show_city);
    screen.click(window, switch, 20. + 24. + 38. * 2. + 19.);
    assert!(screen.settings().show_seconds);
    let clocks_top = 20. + 24. + 38. * 3. + 16. + 24.;
    screen.click(window, switch, clocks_top + 19.);
    assert!(!screen.settings().use_24_hour);
    let later = preferences::WIDTH - 20. - 12. - 11.;
    screen.click(window, later, clocks_top + 38. * 2. + 19.);
    assert_eq!(screen.settings().work_start, 9 * 60 + 30);
    for _ in 0..14 {
        screen.click(window, later, clocks_top + 38. * 3. + 19.);
    }
    assert_eq!(screen.settings().work_end, 24 * 60);
    screen.capture(window, "-changed");
}

const TESTS: &[(&str, fn())] = &[
    ("shows_clocks_in_both_languages", shows_clocks_in_both_languages),
    ("dragging_the_timeline_converts_every_clock", dragging_the_timeline_converts_every_clock),
    ("arrow_keys_step_through_time", arrow_keys_step_through_time),
    ("searching_adds_a_clock_and_selects_it", searching_adds_a_clock_and_selects_it),
    ("clicking_clocks_fills_the_menu_bar", clicking_clocks_fills_the_menu_bar),
    ("removing_can_be_undone", removing_can_be_undone),
    ("clocks_can_be_renamed", clocks_can_be_renamed),
    ("clocks_can_be_reordered", clocks_can_be_reordered),
    ("times_are_copied_as_text", times_are_copied_as_text),
    (
        "buttons_beside_the_date_stay_inside_the_panel",
        buttons_beside_the_date_stay_inside_the_panel,
    ),
    ("shared_working_hours_can_be_picked", shared_working_hours_can_be_picked),
    ("coming_clock_change_is_announced", coming_clock_change_is_announced),
    ("many_clocks_scroll", many_clocks_scroll),
    ("settings_window_changes_settings", settings_window_changes_settings),
];

fn main() {
    let filter = std::env::args().skip(1).find(|argument| !argument.starts_with('-'));
    let text_system = gpui_platform::current_platform(true).text_system();
    assert!(TEXT_SYSTEM.set(text_system).is_ok());
    let running: Vec<_> = TESTS
        .iter()
        .filter(|(name, _)| filter.as_ref().is_none_or(|filter| name.contains(filter)))
        .map(|(name, test)| {
            let thread = thread::Builder::new().name(name.to_string());
            (name, thread.spawn(test).unwrap())
        })
        .collect();
    let mut failed = false;
    for (name, thread) in running {
        let passed = thread.join().is_ok();
        println!("test {name} ... {}", if passed { "ok" } else { "FAILED" });
        failed |= !passed;
    }
    std::process::exit(failed.into());
}
