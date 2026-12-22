use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AccessibleAction, App, Bounds, ClipboardItem, Context, DispatchPhase, Div, ElementId, Entity,
    Focusable, FontWeight, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Role, ScrollHandle, SharedString, Stateful, Subscription, Task, Toggled, Window,
    actions, canvas, div, prelude::*, px, size, svg,
};

use crate::app::{self, AppState, OpenSettings};
use crate::assets;
use crate::describe;
use crate::planner::{self, Day, Place, STEP};
use crate::settings::{Clock, Settings};
use crate::strings::{Strings, strings};
use crate::system::{self, Language};
use crate::text_input::{Changed, TextInput};
use crate::theme::{Theme, theme};
use crate::widgets::{Tooltip, icon_button, phase_strip, tabular, text_button};

actions!(
    panel,
    [
        SelectPrevious,
        SelectNext,
        Confirm,
        Dismiss,
        RemoveSelected,
        RenameSelected,
        MoveUp,
        MoveDown,
        Undo,
        CopyTimes,
        StepBack,
        StepForward,
        HourBack,
        HourForward,
        DayBack,
        DayForward,
        FocusNext,
        FocusPrevious,
    ]
);

pub const WIDTH: f32 = 340.;
pub const PADDING: f32 = 8.;
pub const FIELD_HEIGHT: f32 = 30.;
const FIELD_GAP: f32 = 4.;
pub const SECTION_HEADER_HEIGHT: f32 = 24.;
pub const CLOCK_ROW_HEIGHT: f32 = 60.;
const RESULT_ROW_HEIGHT: f32 = 40.;
const SEPARATOR_HEIGHT: f32 = 11.;
const DATE_ROW_HEIGHT: f32 = 28.;
const SLIDER_HEIGHT: f32 = 22.;
const HOUR_LABELS_HEIGHT: f32 = 14.;
const HOUR_LABEL_WIDTH: f32 = 20.;
const INFO_HEIGHT: f32 = 24.;
const CHANGE_HEIGHT: f32 = 18.;
const EMPTY_HEIGHT: f32 = 60.;
const STRIP_HEIGHT: f32 = 6.;
const KNOB: f32 = 14.;
const ROW_INSET: f32 = 8.;
const CLOCK_BUTTON: f32 = 20.;
const MAX_VISIBLE_CLOCKS: usize = 7;
const MAX_VISIBLE_RESULTS: usize = 7;
const MAX_RESULTS: usize = 40;
const NOTICE_TIME: Duration = Duration::from_millis(1600);
const CONTEXT: &str = "Panel";
const INPUT_CONTEXT: &str = "Panel > TextInput";

pub fn bind_keys(cx: &mut App) {
    let input = Some(INPUT_CONTEXT);
    let panel = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, input),
        KeyBinding::new("down", SelectNext, input),
        KeyBinding::new("enter", Confirm, input),
        KeyBinding::new("cmd-up", MoveUp, input),
        KeyBinding::new("cmd-down", MoveDown, input),
        KeyBinding::new("escape", Dismiss, panel),
        KeyBinding::new("backspace", RemoveSelected, panel),
        KeyBinding::new("f2", RenameSelected, panel),
        KeyBinding::new("cmd-r", RenameSelected, panel),
        KeyBinding::new("cmd-z", Undo, panel),
        KeyBinding::new("cmd-c", CopyTimes, panel),
        KeyBinding::new("left", StepBack, panel),
        KeyBinding::new("right", StepForward, panel),
        KeyBinding::new("shift-left", HourBack, panel),
        KeyBinding::new("shift-right", HourForward, panel),
        KeyBinding::new("cmd-left", DayBack, panel),
        KeyBinding::new("cmd-right", DayForward, panel),
        KeyBinding::new("tab", FocusNext, panel),
        KeyBinding::new("shift-tab", FocusPrevious, panel),
    ]);
}

fn list_height(count: usize, row_height: f32, max_visible: usize) -> f32 {
    if count == 0 {
        EMPTY_HEIGHT
    } else {
        count.min(max_visible) as f32 * row_height
    }
}

pub fn height(state: &AppState, result_count: Option<usize>) -> f32 {
    let top = PADDING + FIELD_HEIGHT + FIELD_GAP;
    match result_count {
        Some(count) => top + list_height(count, RESULT_ROW_HEIGHT, MAX_VISIBLE_RESULTS) + PADDING,
        None => {
            let clock_count = state.settings.clocks.len();
            let change_height = if change_notice(state).is_some() {
                CHANGE_HEIGHT
            } else {
                0.
            };
            top + SECTION_HEADER_HEIGHT
                + list_height(clock_count, CLOCK_ROW_HEIGHT, MAX_VISIBLE_CLOCKS)
                + SEPARATOR_HEIGHT
                + DATE_ROW_HEIGHT
                + SLIDER_HEIGHT
                + HOUR_LABELS_HEIGHT
                + INFO_HEIGHT
                + change_height
                + PADDING
        }
    }
}

fn change_notice(state: &AppState) -> Option<String> {
    let now = state.now();
    let language = state.language;
    let local = strings(language).local;
    let mut changes: Vec<_> = std::iter::once((local, state.home.as_str()))
        .chain(
            state
                .settings
                .clocks
                .iter()
                .filter(|clock| clock.zone != state.home)
                .map(|clock| (clock.name(language), clock.zone.as_str())),
        )
        .filter_map(|(name, zone)| Some((planner::upcoming_change(zone, now)?, name, zone)))
        .collect();
    changes.sort_by(|(a, ..), (b, ..)| a.at.total_cmp(&b.at));
    let (first, _, zone) = *changes.first()?;
    let names: Vec<&str> = changes
        .iter()
        .filter(|(change, ..)| *change == first)
        .map(|(_, name, _)| *name)
        .collect();
    Some(describe::clock_change(&names, zone, language, first))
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

#[derive(Clone)]
struct DraggedClock {
    row: usize,
    name: SharedString,
}

impl Render for DraggedClock {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(window.appearance());
        div()
            .px(px(10.))
            .py(px(5.))
            .rounded(px(7.))
            .bg(theme.accent)
            .text_size(px(13.))
            .text_color(theme.on_accent)
            .child(self.name.clone())
    }
}

enum Notice {
    Removed(usize, Clock),
    Copied(#[allow(dead_code)] Task<()>),
}

struct Rename {
    clock: usize,
    input: Entity<TextInput>,
}

pub struct Panel {
    input: Entity<TextInput>,
    results: Vec<Clock>,
    selected: Option<usize>,
    rename: Option<Rename>,
    picked: Option<f64>,
    scrubbing: bool,
    notice: Option<Notice>,
    track: Rc<Cell<Bounds<Pixels>>>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

struct View<'a> {
    settings: &'a Settings,
    home: Place<'a>,
    language: Language,
    strings: &'static Strings,
    now: f64,
    moment: f64,
    day: Day,
    theme: Theme,
}

impl View<'_> {
    fn is_today(&self) -> bool {
        self.day.contains(self.now)
    }
}

impl Panel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let language = cx.global::<AppState>().language;
        let input = cx.new(|cx| TextInput::new(strings(language).search_placeholder, cx));
        window.focus(&input.focus_handle(cx), cx);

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
            selected: None,
            rename: None,
            picked: None,
            scrubbing: false,
            notice: None,
            track: Rc::default(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn moment(&self, cx: &App) -> f64 {
        self.picked
            .unwrap_or_else(|| cx.global::<AppState>().now())
    }

    pub fn is_live(&self) -> bool {
        self.picked.is_none()
    }

    pub fn track_bounds(&self) -> Bounds<Pixels> {
        self.track.get()
    }

    fn is_searching(&self, cx: &App) -> bool {
        !self.input.read(cx).text().trim().is_empty()
    }

    fn order(&self, cx: &App) -> Vec<usize> {
        cx.global::<AppState>().settings.order(self.moment(cx))
    }

    fn selected_clock(&self, cx: &App) -> Option<usize> {
        if self.is_searching(cx) {
            return None;
        }
        self.order(cx).get(self.selected?).copied()
    }

    fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.global::<AppState>();
        self.results = state.cities.search(
            self.input.read(cx).text(),
            state.language,
            state.now(),
            MAX_RESULTS,
        );
        self.selected = (!self.results.is_empty()).then_some(0);
        self.scroll.scroll_to_item(0);
        self.refresh(window, cx);
    }

    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result_count = self.is_searching(cx).then_some(self.results.len());
        let size = size(px(WIDTH), px(height(cx.global::<AppState>(), result_count)));
        if window.viewport_size() != size {
            window.resize(size);
        }
        cx.notify();
    }

    fn pick(&mut self, moment: Option<f64>, cx: &mut Context<Self>) {
        self.picked = moment;
        cx.notify();
    }

    fn scrub(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let track = self.track.get();
        if track.size.width <= px(0.) {
            return;
        }
        let day = Day::containing(&cx.global::<AppState>().home, self.moment(cx));
        self.pick(Some(day.instant((x - track.left()) / track.size.width)), cx);
    }

    fn step(&mut self, steps: f64, cx: &mut Context<Self>) {
        let moment = self.moment(cx);
        let day = Day::containing(&cx.global::<AppState>().home, moment);
        let current = (moment - day.start) / STEP;
        let current = if steps > 0. {
            current.floor()
        } else {
            current.ceil()
        };
        self.pick(Some(day.start + (current + steps) * STEP), cx);
    }

    fn step_day(&mut self, forward: bool, cx: &mut Context<Self>) {
        let moment = self.moment(cx);
        let home = cx.global::<AppState>().home.clone();
        let day = Day::containing(&home, moment);
        let other = Day::containing(&home, if forward { day.end } else { day.start - 1. });
        let moment = (other.start + moment - day.start).min(other.end - STEP);
        self.pick(Some(moment), cx);
    }

    fn add(&mut self, index: usize, cx: &mut Context<Self>) {
        let clock = self.results[index].clone();
        let added = app::update_settings(cx, |settings| settings.add(clock));
        self.notice = None;
        self.input.update(cx, |input, cx| input.clear(cx));
        let row = self.order(cx).iter().position(|clock| *clock == added);
        cx.defer(move |cx| {
            let Some(panel) = app::panel_window(cx) else {
                return;
            };
            let _ = panel.update(cx, |panel, _, cx| panel.select(row, cx));
        });
    }

    fn select(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        self.selected = row;
        if let Some(row) = row {
            self.scroll.scroll_to_item(row);
        }
        cx.notify();
    }

    fn toggle_menu_bar(&mut self, clock: usize, cx: &mut Context<Self>) {
        app::update_settings(cx, |settings| settings.toggle_menu_bar(clock));
    }

    fn remove(&mut self, clock: usize, window: &mut Window, cx: &mut Context<Self>) {
        let removed = app::update_settings(cx, |settings| settings.remove(clock));
        self.notice = Some(Notice::Removed(clock, removed));
        self.rename = None;
        let count = cx.global::<AppState>().settings.clocks.len();
        self.selected = self
            .selected
            .filter(|_| count > 0)
            .map(|row| row.min(count - 1));
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }

    fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        match self.notice.take() {
            Some(Notice::Removed(index, clock)) => {
                app::update_settings(cx, |settings| settings.restore(index, clock));
                cx.notify();
            }
            notice => self.notice = notice,
        }
    }

    fn start_rename(&mut self, clock: usize, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.global::<AppState>();
        let place = &state.settings.clocks[clock];
        let city = place.city(state.language).to_string();
        let name = place.name(state.language).to_string();
        let input = cx.new(|cx| {
            let mut input = TextInput::new(city, cx);
            input.set_text(&name, cx);
            input
        });
        window.focus(&input.focus_handle(cx), cx);
        self.rename = Some(Rename { clock, input });
        cx.notify();
    }

    fn finish_rename(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Rename { clock, input }) = self.rename.take() else {
            return;
        };
        if keep {
            let language = cx.global::<AppState>().language;
            let name = input.read(cx).text().to_string();
            app::update_settings(cx, |settings| {
                let is_city = name.trim() == settings.clocks[clock].city(language);
                settings.rename(clock, if is_city { "" } else { &name });
            });
        }
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }

    fn move_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let moment = self.moment(cx);
        app::update_settings(cx, |settings| settings.move_clock(from, to, moment));
        self.select(Some(to), cx);
    }

    fn move_selected(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.selected_clock(cx).is_none() {
            return;
        }
        let Some(row) = self.selected else { return };
        let count = cx.global::<AppState>().settings.clocks.len();
        if let Some(to) = row.checked_add_signed(delta).filter(|to| *to < count) {
            self.move_row(row, to, cx);
        }
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.rename.is_some() {
            return;
        }
        let count = if self.is_searching(cx) {
            self.results.len()
        } else {
            cx.global::<AppState>().settings.clocks.len()
        };
        if count == 0 {
            return;
        }
        let last = count as isize - 1;
        let row = match self.selected {
            Some(row) => (row as isize + delta).clamp(0, last),
            None if delta > 0 => 0,
            None => last,
        };
        self.select(Some(row as usize), cx);
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.is_some() {
            self.finish_rename(true, window, cx);
        } else if self.is_searching(cx) {
            let row = self.selected.unwrap_or(0);
            if row < self.results.len() {
                self.add(row, cx);
            }
        } else if let Some(clock) = self.selected_clock(cx) {
            self.toggle_menu_bar(clock, cx);
        }
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.is_some() {
            self.finish_rename(false, window, cx);
        } else if !self.input.read(cx).text().is_empty() {
            self.input.update(cx, |input, cx| input.clear(cx));
            self.selected = None;
        } else if self.picked.is_some() {
            self.pick(None, cx);
        } else {
            window.remove_window();
            app::panel_closed(cx);
        }
    }

    fn copy_times(&mut self, _: &CopyTimes, _: &mut Window, cx: &mut Context<Self>) {
        let state = cx.global::<AppState>();
        let text = describe::share_text(
            &state.home,
            &state.settings,
            state.language,
            self.moment(cx),
        );
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let clear = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_TIME).await;
            let _ = this.update(cx, |this, cx| {
                this.notice = None;
                cx.notify();
            });
        });
        self.notice = Some(Notice::Copied(clear));
        cx.notify();
    }

    fn render_field(&self, view: &View) -> Div {
        let theme = &view.theme;
        div()
            .h(px(FIELD_HEIGHT))
            .mb(px(FIELD_GAP))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .h_full()
                    .flex_1()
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
                    .child(self.input.clone()),
            )
            .child(
                icon_button(
                    "settings",
                    assets::SETTINGS,
                    view.strings.settings,
                    theme,
                    |_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx),
                )
                .size(px(28.))
                .aria_keyshortcuts("⌘,"),
            )
    }

    fn scrub_area(&self, id: impl Into<ElementId>, cx: &mut Context<Self>) -> Stateful<Div> {
        div().id(id).cursor_pointer().on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.scrubbing = true;
                this.scrub(event.position.x, cx);
            }),
        )
    }

    fn render_clock(
        &self,
        row: usize,
        index: usize,
        view: &View,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = &view.theme;
        let settings = view.settings;
        let clock = &settings.clocks[index];
        let name = SharedString::from(clock.name(view.language).to_string());
        let detail = describe::row_detail(
            view.home.zone,
            &clock.zone,
            view.language,
            view.moment,
            view.is_today(),
        );
        let time = describe::time(&clock.zone, settings, view.language, view.moment);
        let selected = self.selected == Some(row);
        let group = SharedString::from(format!("clock-{index}"));
        let hover = theme.hover;
        let accent = theme.accent;
        let rename = self.rename.as_ref().filter(|rename| rename.clock == index);
        let renaming = rename.is_some();
        let dragged = DraggedClock {
            row,
            name: name.clone(),
        };

        let check = div()
            .id(ElementId::NamedInteger("menu-bar".into(), index as u64))
            .role(Role::CheckBox)
            .aria_label(format!("{} {name}", view.strings.menu_bar_section))
            .aria_toggled(if clock.in_menu_bar {
                Toggled::True
            } else {
                Toggled::False
            })
            .size(px(14.))
            .mr(px(2.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_menu_bar(index, cx);
            }))
            .child(
                svg()
                    .path(assets::CHECK)
                    .size(px(12.))
                    .text_color(if clock.in_menu_bar {
                        theme.accent
                    } else {
                        theme.tertiary
                    })
                    .when(!clock.in_menu_bar, |icon| {
                        icon.opacity(0.)
                            .group_hover(group.clone(), |style| style.opacity(1.))
                    }),
            );

        let title = match rename {
            Some(rename) => div()
                .h(px(18.))
                .px(px(4.))
                .ml(px(-4.))
                .flex()
                .items_center()
                .rounded(px(4.))
                .bg(theme.field)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(rename.input.clone()),
            None => div().truncate().child(name.clone()),
        };

        let actions = div()
            .flex()
            .flex_none()
            .when(!selected, |actions| {
                actions
                    .opacity(0.)
                    .group_hover(group.clone(), |style| style.opacity(1.))
            })
            .child(icon_button(
                ElementId::NamedInteger("rename".into(), index as u64),
                assets::RENAME,
                view.strings.rename,
                theme,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.start_rename(index, window, cx);
                }),
            )
            .size(px(CLOCK_BUTTON)))
            .child(icon_button(
                ElementId::NamedInteger("remove".into(), index as u64),
                assets::CLOSE,
                view.strings.remove,
                theme,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.remove(index, window, cx);
                }),
            )
            .size(px(CLOCK_BUTTON)));

        div()
            .id(ElementId::NamedInteger("clock".into(), index as u64))
            .role(Role::ListItem)
            .aria_label(format!("{name}, {time}, {detail}"))
            .aria_position_in_set(row + 1)
            .aria_size_of_set(settings.clocks.len())
            .group(group)
            .h(px(CLOCK_ROW_HEIGHT))
            .flex_none()
            .px(px(ROW_INSET))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(5.))
            .rounded(px(8.))
            .when(selected, |row| row.bg(hover))
            .hover(move |style| style.bg(hover))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let other = this.selected.is_some_and(|selected| selected != row);
                if *hovered && other && !this.is_searching(cx) {
                    this.selected = None;
                    cx.notify();
                }
            }))
            .drag_over::<DraggedClock>(move |style, _, _, _| style.bg(accent.opacity(0.25)))
            .on_drop(cx.listener(move |this, dragged: &DraggedClock, _, cx| {
                this.move_row(dragged.row, row, cx);
            }))
            .when(!renaming, |row| {
                row.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_menu_bar(index, cx)))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(check)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                title
                                    .text_size(px(13.))
                                    .line_height(px(17.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.text),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .text_color(theme.secondary)
                                    .truncate()
                                    .child(detail),
                            ),
                    )
                    .when(!renaming, |row| row.child(actions))
                    .child(
                        tabular(div())
                            .flex_none()
                            .text_size(px(22.))
                            .line_height(px(28.))
                            .text_color(theme.text)
                            .child(time),
                    ),
            )
            .child(
                self.scrub_area(ElementId::NamedInteger("strip".into(), index as u64), cx)
                    .child(
                        phase_strip(
                            planner::phases(clock.into(), settings, view.day),
                            Some(view.day.fraction(view.moment)),
                            theme,
                            |_| {},
                        )
                        .h(px(STRIP_HEIGHT))
                        .w_full(),
                    ),
            )
    }

    fn render_clocks(
        &self,
        view: &View,
        shortage: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = &view.theme;
        let settings = view.settings;
        let rows: Vec<_> = settings
            .order(view.moment)
            .into_iter()
            .enumerate()
            .map(|(row, index)| self.render_clock(row, index, view, cx))
            .collect();

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(SECTION_HEADER_HEIGHT))
                    .px(px(ROW_INSET))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.))
                    .text_color(theme.secondary)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(view.strings.menu_bar_section),
                    )
                    .when_some(shortage, |header, shown| {
                        header.child(describe::menu_bar_is_full(shown, view.language))
                    }),
            )
            .map(|list| {
                if rows.is_empty() {
                    return list.child(empty_state(view.strings.empty_clocks, theme));
                }
                list.child(
                    div()
                        .id("clocks")
                        .role(Role::List)
                        .aria_label(view.strings.clocks)
                        .max_h(px(MAX_VISIBLE_CLOCKS as f32 * CLOCK_ROW_HEIGHT))
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .flex()
                        .flex_col()
                        .children(rows),
                )
            })
    }

    fn render_date(&self, view: &View, cx: &mut Context<Self>) -> Div {
        let theme = &view.theme;
        let strings = view.strings;
        let label = if self.is_live() {
            strings.now
        } else {
            strings.local
        };
        let home = view.home.zone;
        let time = describe::time(home, view.settings, view.language, view.moment);
        div()
            .h(px(DATE_ROW_HEIGHT))
            .pl(px(ROW_INSET))
            .pr(px(2.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .child(
                tabular(div())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(format!("{label} {time}")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(icon_button(
                        "previous-day",
                        assets::PREVIOUS,
                        strings.previous_day,
                        theme,
                        cx.listener(|this, _, _, cx| this.step_day(false, cx)),
                    ))
                    .child(
                        div()
                            .text_color(theme.secondary)
                            .child(describe::date(home, view.language, view.moment)),
                    )
                    .child(icon_button(
                        "next-day",
                        assets::NEXT,
                        strings.next_day,
                        theme,
                        cx.listener(|this, _, _, cx| this.step_day(true, cx)),
                    )),
            )
            .child(div().flex_1())
            .when(!self.is_live(), |row| {
                row.child(
                    text_button(
                        "back-to-now",
                        strings.now,
                        theme,
                        cx.listener(|this, _, _, cx| this.pick(None, cx)),
                    )
                    .aria_label(strings.back_to_now)
                    .tooltip(Tooltip::build(strings.back_to_now)),
                )
            })
            .child(
                icon_button(
                    "copy",
                    assets::COPY,
                    strings.copy_times,
                    theme,
                    cx.listener(|this, _, window, cx| this.copy_times(&CopyTimes, window, cx)),
                )
                .aria_keyshortcuts("⌘C"),
            )
    }

    fn render_slider(&self, view: &View, cx: &mut Context<Self>) -> Div {
        let theme = &view.theme;
        let fraction = view.day.fraction(view.moment);
        let track = self.track.clone();
        let entity = cx.entity();
        let hours = if view.settings.use_24_hour {
            ["0", "6", "12", "18", "24"]
        } else {
            ["12", "6", "12", "6", "12"]
        };
        let steps = (view.day.end - view.day.start) / STEP;
        let adjust = |steps: f64| {
            let entity = entity.downgrade();
            move |_: Option<&_>, _: &mut Window, cx: &mut App| {
                let _ = entity.update(cx, |this, cx| this.step(steps, cx));
            }
        };
        let follow_mouse = canvas(
            |_, _, _| {},
            {
                let entity = entity.clone();
                move |_, (), window, _| {
                    window.on_mouse_event({
                        let entity = entity.clone();
                        move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Bubble {
                                entity.update(cx, |this, cx| {
                                    if this.scrubbing {
                                        this.scrub(event.position.x, cx);
                                    }
                                });
                            }
                        }
                    });
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                        entity.update(cx, |this, _| this.scrubbing = false);
                    });
                }
            },
        );

        div()
            .px(px(ROW_INSET))
            .child(
                self.scrub_area("timeline", cx)
                    .role(Role::Slider)
                    .aria_label(view.strings.timeline)
                    .aria_value(describe::time(
                        view.home.zone,
                        view.settings,
                        view.language,
                        view.moment,
                    ))
                    .aria_numeric_value(f64::from(fraction) * steps)
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(steps - 1.)
                    .on_a11y_action(AccessibleAction::Increment, adjust(1.))
                    .on_a11y_action(AccessibleAction::Decrement, adjust(-1.))
                    .h(px(SLIDER_HEIGHT))
                    .relative()
                    .flex()
                    .items_center()
                    .child(
                        phase_strip(
                            planner::phases(view.home, view.settings, view.day),
                            None,
                            theme,
                            move |bounds| track.set(bounds),
                        )
                        .h(px(STRIP_HEIGHT))
                        .w_full(),
                    )
                    .child(follow_mouse.absolute().size_0())
                    .child(
                        div()
                            .absolute()
                            .left(gpui::relative(fraction))
                            .ml(px(-KNOB / 2.))
                            .size(px(KNOB))
                            .rounded_full()
                            .bg(gpui::white())
                            .border_1()
                            .border_color(gpui::black().opacity(0.18))
                            .shadow_sm(),
                    ),
            )
            .child(
                div()
                    .h(px(HOUR_LABELS_HEIGHT))
                    .relative()
                    .text_size(px(10.))
                    .line_height(px(12.))
                    .text_color(theme.secondary)
                    .children(hours.into_iter().enumerate().map(|(index, hour)| {
                        let at = view.day.start + index as f64 * 6. * 3600.;
                        div()
                            .absolute()
                            .left(gpui::relative(view.day.fraction(at)))
                            .ml(px(-HOUR_LABEL_WIDTH / 2.))
                            .w(px(HOUR_LABEL_WIDTH))
                            .text_center()
                            .child(hour)
                    })),
            )
    }

    fn render_info(&self, view: &View, save_failed: bool, cx: &mut Context<Self>) -> Div {
        let theme = &view.theme;
        let strings = view.strings;
        let row = div()
            .id("status")
            .role(Role::Status)
            .h(px(INFO_HEIGHT))
            .pl(px(ROW_INSET))
            .pr(px(2.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(theme.secondary);
        let row = if save_failed {
            row.aria_label(strings.save_failed).child(strings.save_failed)
        } else {
            match &self.notice {
                Some(Notice::Removed(_, clock)) => {
                    let message = describe::removed(clock.name(view.language), view.language);
                    row.aria_label(message.clone())
                        .child(div().flex_1().min_w_0().truncate().child(message))
                        .child(text_button(
                            "undo",
                            strings.undo,
                            theme,
                            cx.listener(|this, _, window, cx| this.undo(&Undo, window, cx)),
                        ))
                }
                Some(Notice::Copied(_)) => row.aria_label(strings.copied).child(strings.copied),
                None => self.render_shared_work(row, view, cx),
            }
        };
        div().child(row)
    }

    fn render_shared_work(
        &self,
        row: Stateful<Div>,
        view: &View,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if view.settings.clocks.is_empty() {
            return row;
        }
        let places: Vec<Place> = std::iter::once(view.home)
            .chain(view.settings.clocks.iter().map(Place::from))
            .collect();
        let Some(shared) = planner::shared_work(&places, view.settings, view.day) else {
            return row
                .aria_label(view.strings.no_shared_work)
                .child(view.strings.no_shared_work);
        };
        let label = describe::shared_work(view.home.zone, view.settings, view.language, shared);
        let hover = view.theme.text;
        row.child(
            div()
                .id("shared-work")
                .role(Role::Button)
                .aria_label(label.clone())
                .focusable()
                .tab_stop(true)
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .cursor_pointer()
                .hover(move |style| style.text_color(hover))
                .focus_visible(move |style| style.text_color(hover))
                .on_click(cx.listener(move |this, _, _, cx| this.pick(Some(shared.0), cx)))
                .child(tabular(div()).child(label)),
        )
    }

    fn render_results(&self, view: &View, cx: &mut Context<Self>) -> Div {
        let theme = &view.theme;
        if self.results.is_empty() {
            return empty_state(view.strings.no_results, theme);
        }
        let count = self.results.len();
        let rows = self.results.iter().enumerate().map(|(index, clock)| {
            let selected = self.selected == Some(index);
            let (primary, secondary) = if selected {
                (theme.on_accent, theme.on_accent_secondary)
            } else {
                (theme.text, theme.secondary)
            };
            let city = clock.city(view.language).to_string();
            let trailing = if view.settings.position(clock).is_some() {
                view.strings.added.to_string()
            } else {
                describe::time(&clock.zone, view.settings, view.language, view.moment)
            };
            let country = clock
                .country
                .as_ref()
                .and_then(|country| system::country_name(country, view.language));
            let offset = system::gmt_offset(&clock.zone, view.language, view.moment);
            let detail = match country {
                Some(country) if country != city => format!("{country} · {offset}"),
                _ => offset,
            };
            div()
                .id(ElementId::NamedInteger("result".into(), index as u64))
                .role(Role::ListBoxOption)
                .aria_label(format!("{city}, {detail}, {trailing}"))
                .aria_selected(selected)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(count)
                .h(px(RESULT_ROW_HEIGHT))
                .flex_none()
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(7.))
                .when(selected, |row| row.bg(theme.accent))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered && this.selected != Some(index) {
                        this.selected = Some(index);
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
                                .child(city),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .text_color(secondary)
                                .truncate()
                                .child(detail),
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
                .role(Role::ListBox)
                .aria_label(view.strings.search_placeholder)
                .max_h(px(MAX_VISIBLE_RESULTS as f32 * RESULT_ROW_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .flex()
                .flex_col()
                .children(rows),
        )
    }

    fn render_change(&self, notice: String, theme: &Theme) -> Div {
        div()
            .h(px(CHANGE_HEIGHT))
            .px(px(ROW_INSET))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(theme.secondary)
            .child(
                div()
                    .id("clock-change")
                    .role(Role::Label)
                    .aria_label(notice.clone())
                    .truncate()
                    .tooltip(Tooltip::build(notice.clone()))
                    .child(notice),
            )
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.global::<AppState>();
        let settings = state.settings.clone();
        let home = state.home.clone();
        let country = state.home_place().country.map(str::to_string);
        let language = state.language;
        let now = state.now();
        let save_failed = state.save_failed;
        let change = change_notice(state);
        let shortage = state.menu_bar_shortage();
        let moment = self.picked.unwrap_or(now);
        let view = View {
            settings: &settings,
            home: Place {
                zone: &home,
                country: country.as_deref(),
            },
            language,
            strings: strings(language),
            now,
            moment,
            day: Day::containing(&home, moment),
            theme: theme(window.appearance()),
        };
        let theme = &view.theme;

        let body = if self.is_searching(cx) {
            self.render_results(&view, cx)
        } else {
            self.render_clocks(&view, shortage, cx)
                .child(
                    div()
                        .h(px(SEPARATOR_HEIGHT))
                        .px(px(ROW_INSET))
                        .flex()
                        .items_center()
                        .child(div().h(px(1.)).w_full().bg(theme.separator)),
                )
                .child(self.render_date(&view, cx))
                .child(self.render_slider(&view, cx))
                .child(self.render_info(&view, save_failed, cx))
                .when_some(change, |body, notice| {
                    body.child(self.render_change(notice, theme))
                })
        };

        div()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.move_selected(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.move_selected(1, cx)))
            .on_action(cx.listener(|this, _: &RemoveSelected, window, cx| {
                if let Some(clock) = this.selected_clock(cx) {
                    this.remove(clock, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &RenameSelected, window, cx| {
                if let Some(clock) = this.selected_clock(cx) {
                    this.start_rename(clock, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &StepBack, _, cx| this.step(-1., cx)))
            .on_action(cx.listener(|this, _: &StepForward, _, cx| this.step(1., cx)))
            .on_action(cx.listener(|this, _: &HourBack, _, cx| this.step(-4., cx)))
            .on_action(cx.listener(|this, _: &HourForward, _, cx| this.step(4., cx)))
            .on_action(cx.listener(|this, _: &DayBack, _, cx| this.step_day(false, cx)))
            .on_action(cx.listener(|this, _: &DayForward, _, cx| this.step_day(true, cx)))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::copy_times))
            .size_full()
            .p(px(PADDING))
            .flex()
            .flex_col()
            .bg(theme.tint)
            .text_color(theme.text)
            .child(self.render_field(&view))
            .child(body)
    }
}
