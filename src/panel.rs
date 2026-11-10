use std::sync::Arc;

use gpui::{
    App, ClickEvent, Context, Div, ElementId, Entity, Focusable, FontFeatures, FontWeight,
    KeyBinding,
    ScrollHandle, SharedString, Stateful, Subscription, Window, actions, div, prelude::*, px,
    size, svg,
};

use crate::app::{self, AppState, Quit};
use crate::assets;
use crate::describe;
use crate::login;
use crate::settings::{Clock, Settings};
use crate::strings::{Strings, strings};
use crate::system::{self, Language};
use crate::text_input::{Changed, TextInput};
use crate::theme::{Theme, theme};

actions!(panel, [SelectPrevious, SelectNext, Confirm, Dismiss]);

pub const WIDTH: f32 = 300.;
const PADDING: f32 = 6.;
const FIELD_HEIGHT: f32 = 30.;
const FIELD_GAP: f32 = 6.;
const SECTION_HEADER_HEIGHT: f32 = 24.;
const CLOCK_ROW_HEIGHT: f32 = 46.;
const RESULT_ROW_HEIGHT: f32 = 40.;
const MENU_ROW_HEIGHT: f32 = 24.;
const SEPARATOR_HEIGHT: f32 = 11.;
const EMPTY_HEIGHT: f32 = 56.;
const MAX_VISIBLE_CLOCKS: usize = 8;
const MAX_VISIBLE_RESULTS: usize = 7;
const MAX_RESULTS: usize = 40;
const CONTEXT: &str = "Panel";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, Some(CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm, Some(CONTEXT)),
        KeyBinding::new("escape", Dismiss, Some(CONTEXT)),
    ]);
}

fn list_height(count: usize, row_height: f32, max_visible: usize) -> f32 {
    if count == 0 {
        EMPTY_HEIGHT
    } else {
        count.min(max_visible) as f32 * row_height
    }
}

pub fn height(clock_count: usize, result_count: Option<usize>, login_available: bool) -> f32 {
    let top = PADDING + FIELD_HEIGHT + FIELD_GAP;
    match result_count {
        Some(count) => top + list_height(count, RESULT_ROW_HEIGHT, MAX_VISIBLE_RESULTS) + PADDING,
        None => {
            let option_rows = if login_available { 5. } else { 4. };
            let login_separator = if login_available { SEPARATOR_HEIGHT } else { 0. };
            top + SECTION_HEADER_HEIGHT
                + list_height(clock_count, CLOCK_ROW_HEIGHT, MAX_VISIBLE_CLOCKS)
                + SEPARATOR_HEIGHT
                + option_rows * MENU_ROW_HEIGHT
                + login_separator
                + SEPARATOR_HEIGHT
                + MENU_ROW_HEIGHT
                + PADDING
        }
    }
}

fn tabular(mut element: Div) -> Div {
    element
        .text_style()
        .get_or_insert_with(Default::default)
        .font_features = Some(FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    element
}

fn separator(theme: &Theme) -> Div {
    div()
        .h(px(SEPARATOR_HEIGHT))
        .px(px(8.))
        .flex()
        .items_center()
        .child(div().h(px(1.)).w_full().bg(theme.separator))
}

fn empty_state(text: &'static str, theme: &Theme) -> Div {
    div()
        .h(px(EMPTY_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.))
        .text_color(theme.secondary)
        .child(text)
}

fn menu_row(
    id: &'static str,
    label: &'static str,
    checked: bool,
    shortcut: Option<&'static str>,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let on_accent = theme.on_accent;
    let on_accent_secondary = theme.on_accent_secondary;
    let accent = theme.accent;
    div()
        .id(id)
        .group(id)
        .h(px(MENU_ROW_HEIGHT))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(5.))
        .text_size(px(13.))
        .text_color(theme.text)
        .hover(move |style| style.bg(accent).text_color(on_accent))
        .on_click(on_click)
        .child(
            div().w(px(14.)).flex().justify_center().when(checked, |column| {
                column.child(
                    svg()
                        .path(assets::CHECK)
                        .size(px(12.))
                        .text_color(theme.text)
                        .group_hover(id, move |style| style.text_color(on_accent)),
                )
            }),
        )
        .child(div().flex_1().child(label))
        .when_some(shortcut, |row, shortcut| {
            row.child(
                div()
                    .text_color(theme.tertiary)
                    .group_hover(id, move |style| style.text_color(on_accent_secondary))
                    .child(shortcut),
            )
        })
}

pub struct Panel {
    input: Entity<TextInput>,
    results: Vec<Clock>,
    selected: usize,
    results_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl Panel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let language = cx.global::<AppState>().language;
        let input = cx.new(|cx| TextInput::new(strings(language).search_placeholder, cx));
        window.focus(&input.focus_handle(cx));

        let subscriptions = vec![
            cx.subscribe_in(&input, window, |this, _, _: &Changed, window, cx| {
                this.search(window, cx);
            }),
            cx.observe_window_activation(window, |_, window, cx| {
                if !window.is_window_active() {
                    window.remove_window();
                    app::panel_closed(cx);
                }
            }),
            cx.observe_window_appearance(window, |_, _, cx| cx.notify()),
        ];

        Self {
            input,
            results: Vec::new(),
            selected: 0,
            results_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn is_searching(&self, cx: &App) -> bool {
        !self.input.read(cx).text().trim().is_empty()
    }

    fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.global::<AppState>();
        self.results = state
            .cities
            .search(self.input.read(cx).text(), state.language, MAX_RESULTS);
        self.selected = 0;
        self.results_scroll.scroll_to_item(0);
        self.sync_size(window, cx);
    }

    fn sync_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.global::<AppState>();
        let result_count = self.is_searching(cx).then_some(self.results.len());
        let height = height(
            state.settings.clocks.len(),
            result_count,
            state.login_available,
        );
        window.resize(size(px(WIDTH), px(height)));
        cx.notify();
    }

    fn change_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Settings),
    ) {
        app::update_settings(cx, change);
        self.sync_size(window, cx);
    }

    fn add(&mut self, index: usize, cx: &mut Context<Self>) {
        let clock = self.results[index].clone();
        app::update_settings(cx, |settings| settings.add_and_pin(clock));
        self.input.update(cx, |input, cx| input.clear(cx));
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.results.is_empty() {
            return;
        }
        let last = self.results.len() as isize - 1;
        self.selected = (self.selected as isize + delta).clamp(0, last) as usize;
        self.results_scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn confirm(&mut self, _: &Confirm, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_searching(cx) && !self.results.is_empty() {
            self.add(self.selected, cx);
        }
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).text().is_empty() {
            window.remove_window();
            app::panel_closed(cx);
        } else {
            self.input.update(cx, |input, cx| input.clear(cx));
        }
    }

    fn render_field(&self, theme: &Theme) -> Div {
        div()
            .h(px(FIELD_HEIGHT))
            .mb(px(FIELD_GAP))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .bg(theme.field)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(theme.text)
            .child(
                svg()
                    .path(assets::SEARCH)
                    .size(px(13.))
                    .flex_none()
                    .text_color(theme.secondary),
            )
            .child(self.input.clone())
    }

    fn render_clocks(
        &self,
        settings: &Settings,
        language: Language,
        strings: &'static Strings,
        now: f64,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut order: Vec<(usize, i64)> = settings
            .clocks
            .iter()
            .enumerate()
            .map(|(index, clock)| (index, system::offset_seconds(&clock.zone, now)))
            .collect();
        order.sort_by(|(index_a, offset_a), (index_b, offset_b)| {
            offset_a.cmp(offset_b).then_with(|| {
                settings.clocks[*index_a]
                    .name(language)
                    .cmp(settings.clocks[*index_b].name(language))
            })
        });

        let rows = order.into_iter().map(|(index, _)| {
            let clock = &settings.clocks[index];
            let pinned = settings.pinned == Some(index);
            let group = SharedString::from(format!("clock-{index}"));
            let hover = theme.hover;
            div()
                .id(ElementId::NamedInteger("clock".into(), index as u64))
                .group(group.clone())
                .h(px(CLOCK_ROW_HEIGHT))
                .flex_none()
                .pl(px(8.))
                .pr(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.change_settings(window, cx, |settings| settings.pin(index));
                }))
                .child(
                    div().w(px(14.)).flex().justify_center().when(pinned, |column| {
                        column.child(
                            svg()
                                .path(assets::CHECK)
                                .size(px(12.))
                                .text_color(theme.accent),
                        )
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .truncate()
                                .child(clock.name(language).to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .text_color(theme.secondary)
                                .truncate()
                                .child(describe::relative_to_local(&clock.zone, language, now)),
                        ),
                )
                .child(
                    tabular(div())
                        .text_size(px(24.))
                        .line_height(px(28.))
                        .font_weight(FontWeight::LIGHT)
                        .text_color(theme.text)
                        .child(describe::row_time(&clock.zone, settings, language, now)),
                )
                .child(
                    div()
                        .id(ElementId::NamedInteger("remove".into(), index as u64))
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .opacity(0.)
                        .group_hover(group, |style| style.opacity(1.))
                        .hover(move |style| style.bg(hover))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.change_settings(window, cx, |settings| settings.remove(index));
                        }))
                        .child(
                            svg()
                                .path(assets::CLOSE)
                                .size(px(10.))
                                .text_color(theme.secondary),
                        ),
                )
        });

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(SECTION_HEADER_HEIGHT))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.secondary)
                    .child(strings.menu_bar_section),
            )
            .when(settings.clocks.is_empty(), |list| {
                list.child(empty_state(strings.empty_clocks, theme))
            })
            .when(!settings.clocks.is_empty(), |list| {
                list.child(
                    div()
                        .id("clocks")
                        .max_h(px(MAX_VISIBLE_CLOCKS as f32 * CLOCK_ROW_HEIGHT))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(rows),
                )
            })
    }

    fn render_results(
        &self,
        settings: &Settings,
        language: Language,
        strings: &'static Strings,
        now: f64,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.results.is_empty() {
            return empty_state(strings.no_results, theme);
        }
        let rows = self.results.iter().enumerate().map(|(index, clock)| {
            let selected = index == self.selected;
            let (primary, secondary) = if selected {
                (theme.on_accent, theme.on_accent_secondary)
            } else {
                (theme.text, theme.secondary)
            };
            let trailing = if settings.contains(clock) {
                strings.added.to_string()
            } else {
                describe::row_time(&clock.zone, settings, language, now)
            };
            div()
                .id(ElementId::NamedInteger("result".into(), index as u64))
                .h(px(RESULT_ROW_HEIGHT))
                .flex_none()
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(7.))
                .when(selected, |row| row.bg(theme.accent))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered && this.selected != index {
                        this.selected = index;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.add(index, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .text_color(primary)
                                .truncate()
                                .child(clock.name(language).to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .text_color(secondary)
                                .truncate()
                                .child(format!(
                                    "{} · {}",
                                    system::zone_name(&clock.zone, language, now),
                                    system::gmt_offset(&clock.zone, language, now)
                                )),
                        ),
                )
                .child(
                    tabular(div())
                        .text_size(px(13.))
                        .text_color(secondary)
                        .child(trailing),
                )
        });
        div().child(
            div()
                .id("results")
                .max_h(px(MAX_VISIBLE_RESULTS as f32 * RESULT_ROW_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&self.results_scroll)
                .flex()
                .flex_col()
                .children(rows),
        )
    }

    fn render_options(
        &self,
        settings: &Settings,
        strings: &'static Strings,
        login_available: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let toggle = |id: &'static str,
                      label: &'static str,
                      checked: bool,
                      change: fn(&mut Settings),
                      cx: &mut Context<Self>| {
            menu_row(
                id,
                label,
                checked,
                None,
                theme,
                cx.listener(move |this, _, window, cx| this.change_settings(window, cx, change)),
            )
        };
        div()
            .flex()
            .flex_col()
            .child(separator(theme))
            .child(toggle(
                "show-city",
                strings.show_city,
                settings.show_city,
                |settings| settings.show_city = !settings.show_city,
                cx,
            ))
            .child(toggle(
                "show-weekday",
                strings.show_weekday,
                settings.show_weekday,
                |settings| settings.show_weekday = !settings.show_weekday,
                cx,
            ))
            .child(toggle(
                "show-seconds",
                strings.show_seconds,
                settings.show_seconds,
                |settings| settings.show_seconds = !settings.show_seconds,
                cx,
            ))
            .child(toggle(
                "use-24-hour",
                strings.use_24_hour,
                settings.use_24_hour,
                |settings| settings.use_24_hour = !settings.use_24_hour,
                cx,
            ))
            .when(login_available, |options| {
                let enabled = login::is_enabled();
                options.child(separator(theme)).child(menu_row(
                    "open-at-login",
                    strings.open_at_login,
                    enabled,
                    None,
                    theme,
                    cx.listener(move |_, _, _, cx| {
                        login::set_enabled(!enabled);
                        cx.notify();
                    }),
                ))
            })
            .child(separator(theme))
            .child(menu_row(
                "quit",
                strings.quit,
                false,
                Some("⌘Q"),
                theme,
                |_, window, cx| window.dispatch_action(Box::new(Quit), cx),
            ))
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(window.appearance());
        let state = cx.global::<AppState>();
        let settings = state.settings.clone();
        let language = state.language;
        let login_available = state.login_available;
        let strings = strings(language);
        let now = system::unix_now();

        let body = if self.is_searching(cx) {
            self.render_results(&settings, language, strings, now, &theme, cx)
        } else {
            self.render_clocks(&settings, language, strings, now, &theme, cx)
                .child(self.render_options(&settings, strings, login_available, &theme, cx))
        };

        div()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::dismiss))
            .size_full()
            .p(px(PADDING))
            .flex()
            .flex_col()
            .bg(theme.tint)
            .text_color(theme.text)
            .child(self.render_field(&theme))
            .child(body)
    }
}
