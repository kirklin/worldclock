use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc::{self, UnboundedSender};
use gpui::{
    App, AppContext, AsyncApp, Bounds, Global, KeyBinding, Task, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, actions,
    point, px, size,
};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

use crate::cities::CityIndex;
use crate::describe;
use crate::hotkey::{Hotkey, Registration};
use crate::panel::{self, Panel};
use crate::planner::Place;
use crate::preferences::{self, Preferences};
use crate::settings::{self, Settings};
use crate::status_item::{Event, StatusItem};
use crate::strings::strings;
use crate::system::{self, Language};
use crate::text_input;

actions!(worldclock, [Quit, OpenSettings]);

const PANEL_GAP: f32 = 5.;
const SCREEN_MARGIN: f32 = 8.;
const REOPEN_GUARD: Duration = Duration::from_millis(250);
const MENU_BAR_SETTLES: Duration = Duration::from_millis(400);

pub struct AppState {
    pub settings: Settings,
    pub language: Language,
    pub cities: CityIndex,
    pub home: String,
    pub login_available: bool,
    pub save_failed: bool,
    pub hotkey_taken: bool,
    settings_path: PathBuf,
    fixed_now: Option<f64>,
    events: UnboundedSender<Event>,
    status: Option<StatusItem>,
    hotkey: Option<Registration>,
    title: Option<String>,
    title_limit: usize,
    fitting: Option<Task<()>>,
    panel: Option<WindowHandle<Panel>>,
    panel_closed_at: Option<Instant>,
    preferences: Option<WindowHandle<Preferences>>,
    ticker: Option<Task<()>>,
}

impl Global for AppState {}

impl AppState {
    pub fn now(&self) -> f64 {
        self.fixed_now.unwrap_or_else(system::unix_now)
    }

    fn full_title(&self, now: f64) -> Option<String> {
        describe::menu_bar_title(&self.settings, self.language, now, usize::MAX)
    }

    pub fn menu_bar_shortage(&self) -> Option<usize> {
        let wanted = self.settings.menu_bar_clocks(self.now()).count();
        (self.title_limit < wanted).then_some(self.title_limit)
    }

    pub fn is_in_menu_bar(&self) -> bool {
        self.status.as_ref().is_some_and(StatusItem::is_visible)
    }

    pub fn home_place(&self) -> Place<'_> {
        Place {
            zone: &self.home,
            country: self.cities.country_of_zone(&self.home),
        }
    }
}

pub fn init(cx: &mut App) {
    let mtm = MainThreadMarker::new().expect("gpui must start on the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let language = Language::current();
    let (events, mut receiver) = mpsc::unbounded();
    let status = StatusItem::new(mtm, events.clone(), strings(language));
    let environment = Environment {
        language,
        home: system::system_zone(),
        settings_path: settings::path(),
        fixed_now: None,
    };
    install(cx, environment, events, Some(status));
    register_hotkey(cx);
    fit_title(cx);

    cx.spawn(async move |cx| {
        while let Some(event) = receiver.next().await {
            cx.update(|cx| match event {
                Event::Clicked | Event::HotkeyPressed => toggle_panel(cx),
                Event::SettingsChosen => open_preferences(cx),
                Event::QuitChosen => cx.quit(),
                Event::EnvironmentChanged => {
                    cx.global_mut::<AppState>().home = system::system_zone();
                    restart_ticker(cx);
                    fit_title(cx);
                    refresh_windows(cx);
                }
            });
        }
    })
    .detach();
}

pub struct Environment {
    pub language: Language,
    pub home: String,
    pub settings_path: PathBuf,
    pub fixed_now: Option<f64>,
}

pub fn init_offscreen(cx: &mut App, environment: Environment) {
    let (events, _) = mpsc::unbounded();
    install(cx, environment, events, None);
}

fn install(
    cx: &mut App,
    environment: Environment,
    events: UnboundedSender<Event>,
    status: Option<StatusItem>,
) {
    let Environment {
        language,
        home,
        settings_path,
        fixed_now,
    } = environment;
    let cities = CityIndex::load();
    let settings = settings::load(&settings_path).unwrap_or_else(|| {
        Settings::initial(cities.city_for_zone(&home), system::prefers_24_hour())
    });
    cx.set_global(AppState {
        settings,
        language,
        cities,
        home,
        login_available: system::runs_from_bundle(),
        save_failed: false,
        hotkey_taken: false,
        settings_path,
        fixed_now,
        events,
        status,
        hotkey: None,
        title: None,
        title_limit: usize::MAX,
        fitting: None,
        panel: None,
        panel_closed_at: None,
        preferences: None,
        ticker: None,
    });

    text_input::bind_keys(cx);
    panel::bind_keys(cx);
    preferences::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &OpenSettings, cx| cx.defer(open_preferences));
    update_settings(cx, |_| {});
}

pub fn update_settings<R>(cx: &mut App, change: impl FnOnce(&mut Settings) -> R) -> R {
    let state = cx.global_mut::<AppState>();
    let now = state.now();
    let title = state.full_title(now);
    let result = change(&mut state.settings);
    let title_changed = state.full_title(now) != title;
    let saved = settings::save(&state.settings_path, &state.settings);
    if let Err(error) = &saved {
        eprintln!("cannot save {}: {error}", state.settings_path.display());
    }
    state.save_failed = saved.is_err();
    restart_ticker(cx);
    if title_changed {
        fit_title(cx);
    }
    cx.defer(refresh_windows);
    result
}

pub fn set_hotkey(cx: &mut App, hotkey: Option<Hotkey>) {
    update_settings(cx, |settings| settings.hotkey = hotkey);
    register_hotkey(cx);
}

pub fn suspend_hotkey(cx: &mut App) {
    cx.global_mut::<AppState>().hotkey = None;
}

pub fn register_hotkey(cx: &mut App) {
    let state = cx.global_mut::<AppState>();
    state.hotkey = None;
    state.hotkey_taken = false;
    if let Some(hotkey) = &state.settings.hotkey {
        state.hotkey = Registration::new(hotkey, state.events.clone());
        state.hotkey_taken = state.hotkey.is_none();
    }
}

fn refresh_title(cx: &mut App) {
    let state = cx.global_mut::<AppState>();
    let title = describe::menu_bar_title(
        &state.settings,
        state.language,
        state.now(),
        state.title_limit,
    );
    if state.title != title || title.is_none() {
        if let Some(status) = &state.status {
            status.set_title(title.as_deref());
        }
        state.title = title;
    }
}

fn limit_title(cx: &mut App, limit: usize) {
    cx.global_mut::<AppState>().title_limit = limit;
    refresh_title(cx);
    cx.defer(refresh_windows);
}

async fn settles_in_menu_bar(cx: &mut AsyncApp) -> bool {
    cx.background_executor().timer(MENU_BAR_SETTLES).await;
    cx.update(|cx| cx.global::<AppState>().is_in_menu_bar())
}

fn fit_title(cx: &mut App) {
    limit_title(cx, usize::MAX);
    let state = cx.global::<AppState>();
    let count = state.settings.menu_bar_clocks(state.now()).count();
    let task = (state.status.is_some() && count > 0).then(|| {
        cx.spawn(async move |cx| {
            let mut limit = count;
            while !settles_in_menu_bar(cx).await {
                if limit == 0 {
                    cx.update(|cx| limit_title(cx, usize::MAX));
                    return;
                }
                limit -= 1;
                cx.update(|cx| limit_title(cx, limit));
            }
            while limit < count {
                cx.update(|cx| limit_title(cx, limit + 1));
                if !settles_in_menu_bar(cx).await {
                    cx.update(|cx| limit_title(cx, limit));
                    return;
                }
                limit += 1;
            }
        })
    });
    cx.global_mut::<AppState>().fitting = task;
}

fn restart_ticker(cx: &mut App) {
    refresh_title(cx);
    let task = cx.spawn(async move |cx| {
        loop {
            let period = cx.update(|cx| {
                if cx.global::<AppState>().settings.show_seconds {
                    1.0
                } else {
                    60.0
                }
            });
            let until_boundary = period - system::unix_now().rem_euclid(period);
            cx.background_executor()
                .timer(Duration::from_secs_f64(until_boundary + 0.005))
                .await;
            cx.update(|cx| {
                refresh_title(cx);
                refresh_windows(cx);
            });
        }
    });
    cx.global_mut::<AppState>().ticker = Some(task);
}

fn refresh_windows(cx: &mut App) {
    let state = cx.global::<AppState>();
    let (panel, preferences) = (state.panel, state.preferences);
    if let Some(panel) = panel {
        let _ = panel.update(cx, |panel, window, cx| panel.refresh(window, cx));
    }
    if let Some(preferences) = preferences {
        let _ = preferences.update(cx, |_, _, cx| cx.notify());
    }
}

pub fn panel_window(cx: &App) -> Option<WindowHandle<Panel>> {
    cx.global::<AppState>().panel
}

pub fn preferences_window(cx: &App) -> Option<WindowHandle<Preferences>> {
    cx.global::<AppState>().preferences
}

pub fn menu_bar_title(cx: &App) -> Option<String> {
    cx.global::<AppState>().title.clone()
}

pub fn toggle_panel(cx: &mut App) {
    let state = cx.global::<AppState>();
    if let Some(panel) = state.panel {
        let _ = panel.update(cx, |_, window, _| window.remove_window());
        panel_closed(cx);
        return;
    }
    if state
        .panel_closed_at
        .is_some_and(|closed_at| closed_at.elapsed() < REOPEN_GUARD)
    {
        return;
    }
    open_panel(cx);
}

fn open_panel(cx: &mut App) {
    let state = cx.global::<AppState>();
    let Some(anchor) = state.status.as_ref().and_then(StatusItem::anchor) else {
        return;
    };
    let height = panel::height(state, None);
    let displays = cx.displays();
    let display = displays
        .iter()
        .find(|display| u64::from(display.id()) == anchor.display)
        .or(displays.first())
        .map(|display| display.id());

    let left = anchor
        .left
        .min(anchor.screen_width - panel::WIDTH - SCREEN_MARGIN)
        .max(SCREEN_MARGIN);
    let bounds = Bounds::new(
        point(px(left), px(anchor.top + PANEL_GAP)),
        size(px(panel::WIDTH), px(height)),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: true,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id: display,
        window_background: WindowBackgroundAppearance::Blurred,
        ..Default::default()
    };
    let panel = match cx.open_window(options, |window, cx| cx.new(|cx| Panel::new(window, cx))) {
        Ok(panel) => panel,
        Err(error) => {
            eprintln!("cannot open the panel: {error}");
            return;
        }
    };
    cx.activate(true);
    set_panel(cx, Some(panel));
}

pub fn panel_closed(cx: &mut App) {
    cx.global_mut::<AppState>().panel_closed_at = Some(Instant::now());
    set_panel(cx, None);
}

pub fn set_panel(cx: &mut App, panel: Option<WindowHandle<Panel>>) {
    let state = cx.global_mut::<AppState>();
    state.panel = panel;
    if let Some(status) = &state.status {
        status.set_highlighted(panel.is_some());
    }
}

pub fn open_preferences(cx: &mut App) {
    let state = cx.global::<AppState>();
    let title = strings(state.language).settings;
    let window_size = size(px(preferences::WIDTH), px(preferences::height(state)));
    if let Some(preferences) = state.preferences
        && preferences
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        cx.activate(true);
        return;
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, window_size, cx)),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| cx.new(|cx| Preferences::new(window, cx))) {
        Ok(preferences) => cx.global_mut::<AppState>().preferences = Some(preferences),
        Err(error) => eprintln!("cannot open the settings: {error}"),
    }
    cx.activate(true);
}
