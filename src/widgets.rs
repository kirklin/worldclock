use std::sync::Arc;

use gpui::{
    AnyView, App, AppContext, Bounds, Canvas, ClickEvent, Context, Div, ElementId, FontFeatures,
    IntoElement, MouseButton, Pixels, Render, Role, SharedString, Stateful, Toggled, Window,
    canvas, div, fill, point, prelude::*, px, size, svg,
};

use crate::planner::Phase;
use crate::theme::{Theme, theme};

const SEGMENT_GAP: f32 = 1.;
const MARKER_WIDTH: f32 = 2.;
const MARKER_OVERHANG: f32 = 2.5;

pub fn tabular(mut element: Div) -> Div {
    element.text_style().font_features = Some(FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    element
}

pub struct Tooltip {
    text: SharedString,
}

impl Tooltip {
    pub fn build(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
        let text = text.into();
        move |_, cx| cx.new(|_| Tooltip { text: text.clone() }).into()
    }
}

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(window.appearance());
        div()
            .px(px(7.))
            .py(px(3.))
            .rounded(px(5.))
            .bg(theme.window)
            .border_1()
            .border_color(theme.separator)
            .text_size(px(11.))
            .text_color(theme.text)
            .child(self.text.clone())
    }
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    label: impl Into<SharedString>,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    let hover = theme.hover;
    let ring = theme.accent;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .focusable()
        .tab_stop(true)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .size(px(22.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(gpui::transparent_black())
        .hover(move |style| style.bg(hover))
        .focus_visible(move |style| style.border_color(ring))
        .on_click(on_click)
        .tooltip(Tooltip::build(label))
        .child(svg().path(icon).size(px(14.)).text_color(theme.secondary))
}

pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    let hover = theme.hover;
    let ring = theme.accent;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .focusable()
        .tab_stop(true)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .h(px(22.))
        .px(px(8.))
        .flex_none()
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(theme.field)
        .text_size(px(12.))
        .text_color(theme.text)
        .hover(move |style| style.bg(hover))
        .focus_visible(move |style| style.border_color(ring))
        .on_click(on_click)
        .child(label)
}

pub fn link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    url: &'static str,
    theme: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .cursor_pointer()
        .text_color(theme.accent)
        .hover(|style| style.underline())
        .focus_visible(|style| style.underline())
        .on_click(move |_, _, cx| cx.open_url(url))
        .child(url.trim_start_matches("https://"))
}

pub fn switch(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let ring = theme.text;
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .focusable()
        .tab_stop(true)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .w(px(34.))
        .h(px(20.))
        .p(px(1.))
        .flex_none()
        .flex()
        .when(on, |track| track.justify_end())
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(if on { theme.accent } else { theme.tertiary })
        .focus_visible(move |style| style.border_color(ring))
        .on_click(on_click)
        .child(div().size(px(16.)).rounded_full().bg(gpui::white()))
}

pub fn phase_strip(
    phases: Vec<(f32, f32, Phase)>,
    marker: Option<f32>,
    theme: &Theme,
    on_layout: impl Fn(Bounds<Pixels>) + 'static,
) -> Canvas<()> {
    let color = {
        let (work, awake, night) = (theme.work, theme.awake, theme.night);
        move |phase| match phase {
            Phase::Work => work,
            Phase::Awake => awake,
            Phase::Night => night,
        }
    };
    let marker_color = theme.text;
    canvas(
        move |bounds, _, _| on_layout(bounds),
        move |bounds, (), window, _| {
            let width = f32::from(bounds.size.width);
            let count = phases.len();
            for (index, (start, end, phase)) in phases.into_iter().enumerate() {
                let gap = if index + 1 == count { 0. } else { SEGMENT_GAP };
                let segment = Bounds::new(
                    point(bounds.left() + px(start * width), bounds.top()),
                    size(px((end - start) * width - gap), bounds.size.height),
                );
                window.paint_quad(fill(segment, color(phase)).corner_radii(px(1.5)));
            }
            if let Some(marker) = marker {
                let line = Bounds::new(
                    point(
                        bounds.left() + px(marker * width - MARKER_WIDTH / 2.),
                        bounds.top() - px(MARKER_OVERHANG),
                    ),
                    size(
                        px(MARKER_WIDTH),
                        bounds.size.height + px(MARKER_OVERHANG * 2.),
                    ),
                );
                window.paint_quad(fill(line, marker_color).corner_radii(px(1.)));
            }
        },
    )
}
