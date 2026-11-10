use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    App, AppContext, Bounds, Global, KeyBinding, Task, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, actions, point, px, size,
};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

use crate::cities::CityIndex;
use crate::describe;
use crate::panel::{self, Panel};
use crate::settings::{self, Settings};
use crate::status_item::{Event, StatusItem};
use crate::system::{self, Language};
use crate::text_input;

actions!(worldclock, [Quit]);

const PANEL_GAP: f32 = 5.;
const SCREEN_MARGIN: f32 = 8.;
const REOPEN_GUARD: Duration = Duration::from_millis(250);

pub struct AppState {
    pub settings: Settings,
    pub language: Language,
    pub cities: CityIndex,
    pub login_available: bool,
    status: StatusItem,
    title: Option<String>,
    panel: Option<WindowHandle<Panel>>,
    panel_closed_at: Option<Instant>,
    ticker: Option<Task<()>>,
}

impl Global for AppState {}

pub fn init(cx: &mut App) {
    let mtm = MainThreadMarker::new().expect("gpui must start on the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let cities = CityIndex::load();
    let settings = settings::load().unwrap_or_else(|| {
        let home = cities.city_for_zone(&system::system_zone()).clone();
        let settings = Settings::initial(home, system::prefers_24_hour());
        settings::save(&settings);
        settings
    });

    let (sender, mut receiver) = mpsc::unbounded();
    cx.set_global(AppState {
        settings,
        language: Language::current(),
        cities,
        login_available: system::runs_from_bundle(),
        status: StatusItem::new(mtm, sender),
        title: None,
        panel: None,
        panel_closed_at: None,
        ticker: None,
    });

    text_input::bind_keys(cx);
    panel::bind_keys(cx);
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.on_action(|_: &Quit, cx| cx.quit());

    cx.spawn(async move |cx| {
        while let Some(event) = receiver.next().await {
            cx.update(|cx| match event {
                Event::Clicked => toggle_panel(cx),
                Event::EnvironmentChanged => {
                    restart_ticker(cx);
                    notify_panel(cx);
                }
            })
            .expect("application is gone");
        }
    })
    .detach();

    restart_ticker(cx);
}

pub fn update_settings(cx: &mut App, change: impl FnOnce(&mut Settings)) {
    let state = cx.global_mut::<AppState>();
    change(&mut state.settings);
    settings::save(&state.settings);
    restart_ticker(cx);
}

fn refresh_title(cx: &mut App) {
    let state = cx.global_mut::<AppState>();
    let title = describe::menu_bar_title(&state.settings, state.language, system::unix_now());
    if state.title != title || title.is_none() {
        state.status.set_title(title.as_deref());
        state.title = title;
    }
}

fn restart_ticker(cx: &mut App) {
    refresh_title(cx);
    let task = cx.spawn(async move |cx| {
        loop {
            let period = cx
                .update(|cx| {
                    if cx.global::<AppState>().settings.show_seconds {
                        1.0
                    } else {
                        60.0
                    }
                })
                .expect("application is gone");
            let until_boundary = period - system::unix_now().rem_euclid(period);
            cx.background_executor()
                .timer(Duration::from_secs_f64(until_boundary + 0.005))
                .await;
            cx.update(|cx| {
                refresh_title(cx);
                notify_panel(cx);
            })
            .expect("application is gone");
        }
    });
    cx.global_mut::<AppState>().ticker = Some(task);
}

fn notify_panel(cx: &mut App) {
    if let Some(panel) = cx.global::<AppState>().panel {
        panel
            .update(cx, |_, _, cx| cx.notify())
            .expect("panel window is gone");
    }
}

pub fn panel_window(cx: &App) -> Option<WindowHandle<Panel>> {
    cx.global::<AppState>().panel
}

pub fn menu_bar_title(cx: &App) -> Option<String> {
    cx.global::<AppState>().title.clone()
}

pub fn toggle_panel(cx: &mut App) {
    let state = cx.global::<AppState>();
    if let Some(panel) = state.panel {
        panel
            .update(cx, |_, window, _| window.remove_window())
            .expect("panel window is gone");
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
    let anchor = state.status.anchor();
    let height = panel::height(state.settings.clocks.len(), None, state.login_available);
    let display = cx
        .displays()
        .into_iter()
        .find(|display| u32::from(display.id()) == anchor.display)
        .expect("status item is on an unknown display");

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
        display_id: Some(display.id()),
        window_background: WindowBackgroundAppearance::Blurred,
        ..Default::default()
    };
    let panel = cx
        .open_window(options, |window, cx| cx.new(|cx| Panel::new(window, cx)))
        .expect("cannot open panel window");
    cx.activate(true);

    let state = cx.global_mut::<AppState>();
    state.panel = Some(panel);
    state.status.set_highlighted(true);
}

pub fn panel_closed(cx: &mut App) {
    let state = cx.global_mut::<AppState>();
    state.panel = None;
    state.panel_closed_at = Some(Instant::now());
    state.status.set_highlighted(false);
}
