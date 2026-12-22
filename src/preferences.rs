use gpui::{
    App, Context, Div, ElementId, FocusHandle, FontWeight, KeyBinding, Role, SharedString,
    Subscription, Window, actions, div, prelude::*, px,
};

use crate::app::{self, AppState, Quit};
use crate::assets;
use crate::describe;
use crate::hotkey::Hotkey;
use crate::login;
use crate::settings::{DAY_MINUTES, Settings};
use crate::strings::strings;
use crate::theme::{Theme, theme};
use crate::widgets::{icon_button, link, switch, tabular, text_button};

actions!(preferences, [CloseWindow, FocusNext, FocusPrevious]);

pub const WIDTH: f32 = 400.;
const PADDING: f32 = 20.;
const ROW_HEIGHT: f32 = 38.;
const HEADING_HEIGHT: f32 = 24.;
const GROUP_GAP: f32 = 16.;
const FOOTER_HEIGHT: f32 = 24.;
const HALF_HOUR: u32 = 30;
const CONTEXT: &str = "Preferences";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const AUTHOR: &str = env!("CARGO_PKG_AUTHORS");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

pub fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("cmd-w", CloseWindow, context),
        KeyBinding::new("escape", CloseWindow, context),
        KeyBinding::new("tab", FocusNext, context),
        KeyBinding::new("shift-tab", FocusPrevious, context),
    ]);
}

pub fn height(state: &AppState) -> f32 {
    let general_rows = if state.login_available { 2. } else { 1. };
    let rows = 3. + 4. + general_rows + 3.;
    PADDING * 2. + rows * ROW_HEIGHT + 4. * (HEADING_HEIGHT + GROUP_GAP) + FOOTER_HEIGHT
}

pub struct Preferences {
    focus_handle: FocusHandle,
    recording: Option<Subscription>,
    login_failed: bool,
    _subscriptions: Vec<Subscription>,
}

impl Preferences {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let subscriptions = vec![
            cx.observe_window_appearance(window, |_, _, cx| cx.notify()),
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() && this.recording.is_some() {
                    this.stop_recording(cx);
                }
            }),
        ];
        Self {
            focus_handle,
            recording: None,
            login_failed: false,
            _subscriptions: subscriptions,
        }
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        app::update_settings(cx, change);
        cx.notify();
    }

    fn start_recording(&mut self, cx: &mut Context<Self>) {
        app::suspend_hotkey(cx);
        let this = cx.weak_entity();
        self.recording = Some(cx.intercept_keystrokes(move |event, _, cx| {
            cx.stop_propagation();
            let keystroke = event.keystroke.clone();
            let _ = this.update(cx, |this, cx| {
                if keystroke.key == "escape" && !keystroke.modifiers.modified() {
                    this.stop_recording(cx);
                } else if let Some(hotkey) =
                    Hotkey::from_current_event(&keystroke.key, &keystroke.modifiers)
                {
                    this.recording = None;
                    app::set_hotkey(cx, Some(hotkey));
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        app::register_hotkey(cx);
        cx.notify();
    }

    fn render_hours(
        &self,
        ids: [&'static str; 2],
        minutes: u32,
        label: String,
        change: impl Fn(&mut Settings, u32) + Copy + 'static,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let strings = strings(cx.global::<AppState>().language);
        let button = |id: &'static str, icon, text, minutes: u32, cx: &mut Context<Self>| {
            icon_button(
                id,
                icon,
                text,
                theme,
                cx.listener(move |this, _, _, cx| {
                    this.change(cx, |settings| change(settings, minutes));
                }),
            )
        };
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(button(
                ids[0],
                assets::MINUS,
                strings.earlier,
                minutes.saturating_sub(HALF_HOUR),
                cx,
            ))
            .child(
                tabular(div())
                    .min_w(px(64.))
                    .text_center()
                    .text_color(theme.text)
                    .child(label),
            )
            .child(button(
                ids[1],
                assets::PLUS,
                strings.later,
                minutes + HALF_HOUR,
                cx,
            ))
    }

    fn render_hotkey(
        &self,
        hotkey: Option<&Hotkey>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let strings = strings(cx.global::<AppState>().language);
        let recording = self.recording.is_some();
        let label = match hotkey {
            _ if recording => SharedString::from(strings.press_keys),
            Some(hotkey) => SharedString::from(hotkey.label.clone()),
            None => SharedString::from(strings.record_hotkey),
        };
        let accent = theme.accent;
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                text_button(
                    "record-hotkey",
                    label,
                    theme,
                    cx.listener(move |this, _, _, cx| {
                        if this.recording.is_some() {
                            this.stop_recording(cx);
                        } else {
                            this.start_recording(cx);
                        }
                    }),
                )
                .when(recording, |button| button.border_color(accent)),
            )
            .when(hotkey.is_some() && !recording, |row| {
                row.child(icon_button(
                    "clear-hotkey",
                    assets::CLOSE,
                    strings.clear_hotkey,
                    theme,
                    cx.listener(|_, _, _, cx| {
                        app::set_hotkey(cx, None);
                        cx.notify();
                    }),
                ))
            })
    }
}

fn group(id: &'static str, heading: &'static str, rows: Vec<Div>, theme: &Theme) -> Div {
    let separator = theme.separator;
    div()
        .mb(px(GROUP_GAP))
        .child(
            div()
                .id(ElementId::Name(id.into()))
                .role(Role::Heading)
                .aria_level(2)
                .aria_label(heading)
                .h(px(HEADING_HEIGHT))
                .px(px(2.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.secondary)
                .child(heading),
        )
        .child(
            div()
                .rounded(px(9.))
                .bg(theme.card)
                .children(rows.into_iter().enumerate().map(|(index, row)| {
                    row.when(index > 0, |row| row.border_t_1().border_color(separator))
                })),
        )
}

fn row(
    label: &'static str,
    note: Option<&'static str>,
    control: impl IntoElement,
    theme: &Theme,
) -> Div {
    div()
        .h(px(ROW_HEIGHT))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(theme.text)
                .child(label)
                .when_some(note, |label, note| {
                    label.child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(13.))
                            .text_color(theme.secondary)
                            .child(note),
                    )
                }),
        )
        .child(control)
}

impl Render for Preferences {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &theme(window.appearance());
        let state = cx.global::<AppState>();
        let settings = state.settings.clone();
        let language = state.language;
        let login_available = state.login_available;
        let hotkey_taken = state.hotkey_taken;
        let strings = strings(language);

        let toggle = |id: &'static str,
                      label: &'static str,
                      on: bool,
                      change: fn(&mut Settings),
                      cx: &mut Context<Self>| {
            let control = switch(
                id,
                label,
                on,
                theme,
                cx.listener(move |this, _, _, cx| this.change(cx, change)),
            );
            row(label, None, control, theme)
        };

        let menu_bar = vec![
            toggle(
                "show-city",
                strings.show_city,
                settings.show_city,
                |settings| settings.show_city = !settings.show_city,
                cx,
            ),
            toggle(
                "show-weekday",
                strings.show_weekday,
                settings.show_weekday,
                |settings| settings.show_weekday = !settings.show_weekday,
                cx,
            ),
            toggle(
                "show-seconds",
                strings.show_seconds,
                settings.show_seconds,
                |settings| settings.show_seconds = !settings.show_seconds,
                cx,
            ),
        ];

        let hours = |minutes| describe::time_of_day(minutes, &settings, language);
        let clocks = vec![
            toggle(
                "use-24-hour",
                strings.use_24_hour,
                settings.use_24_hour,
                |settings| settings.use_24_hour = !settings.use_24_hour,
                cx,
            ),
            toggle(
                "sort-by-offset",
                strings.sort_by_offset,
                settings.sort_by_offset,
                |settings| settings.sort_by_offset = !settings.sort_by_offset,
                cx,
            ),
            row(
                strings.work_start,
                None,
                self.render_hours(
                    ["start-earlier", "start-later"],
                    settings.work_start,
                    hours(settings.work_start),
                    |settings, minutes| {
                        settings.work_start = minutes.min(settings.work_end - HALF_HOUR);
                    },
                    theme,
                    cx,
                ),
                theme,
            ),
            row(
                strings.work_end,
                None,
                self.render_hours(
                    ["end-earlier", "end-later"],
                    settings.work_end,
                    hours(settings.work_end),
                    |settings, minutes| {
                        settings.work_end =
                            minutes.clamp(settings.work_start + HALF_HOUR, DAY_MINUTES);
                    },
                    theme,
                    cx,
                ),
                theme,
            ),
        ];

        let mut general = vec![row(
            strings.hotkey,
            hotkey_taken.then_some(strings.hotkey_taken),
            self.render_hotkey(settings.hotkey.as_ref(), theme, cx),
            theme,
        )];
        if login_available {
            let enabled = login::is_enabled();
            general.push(row(
                strings.open_at_login,
                self.login_failed.then_some(strings.login_failed),
                switch(
                    "open-at-login",
                    strings.open_at_login,
                    enabled,
                    theme,
                    cx.listener(move |this, _, _, cx| {
                        this.login_failed = !login::set_enabled(!enabled);
                        cx.notify();
                    }),
                ),
                theme,
            ));
        }

        let value = |text: &'static str| div().text_color(theme.secondary).child(text);
        let about = vec![
            row(strings.version, None, value(VERSION), theme),
            row(strings.author, None, value(AUTHOR), theme),
            row(
                strings.source_code,
                None,
                link("source-code", strings.source_code, REPOSITORY, theme),
                theme,
            ),
        ];

        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .size_full()
            .p(px(PADDING))
            .bg(theme.window)
            .text_size(px(13.))
            .line_height(px(17.))
            .text_color(theme.text)
            .child(group("menu-bar", strings.menu_bar, menu_bar, theme))
            .child(group("clocks", strings.clocks, clocks, theme))
            .child(group("general", strings.general, general, theme))
            .child(group("about", strings.about, about, theme))
            .child(
                div()
                    .h(px(FOOTER_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(text_button("quit", strings.quit, theme, |_, window, cx| {
                        window.dispatch_action(Box::new(Quit), cx);
                    })),
            )
    }
}
