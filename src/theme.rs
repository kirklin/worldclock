use gpui::{Hsla, Rgba, WindowAppearance, rgba};

use crate::system;

pub struct Theme {
    pub tint: Hsla,
    pub text: Hsla,
    pub secondary: Hsla,
    pub tertiary: Hsla,
    pub separator: Hsla,
    pub hover: Hsla,
    pub field: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub on_accent_secondary: Hsla,
    pub selection: Hsla,
}

pub fn theme(appearance: WindowAppearance) -> Theme {
    let (red, green, blue) = system::accent_color();
    let accent = |alpha: f32| -> Hsla {
        Rgba {
            r: red,
            g: green,
            b: blue,
            a: alpha,
        }
        .into()
    };
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Theme {
            tint: rgba(0x1e1e1e73).into(),
            text: rgba(0xffffffeb).into(),
            secondary: rgba(0xffffff8c).into(),
            tertiary: rgba(0xffffff47).into(),
            separator: rgba(0xffffff1f).into(),
            hover: rgba(0xffffff1a).into(),
            field: rgba(0xffffff14).into(),
            accent: accent(1.0),
            on_accent: rgba(0xffffffff).into(),
            on_accent_secondary: rgba(0xffffffbf).into(),
            selection: accent(0.45),
        },
        WindowAppearance::Light | WindowAppearance::VibrantLight => Theme {
            tint: rgba(0xf6f6f6cc).into(),
            text: rgba(0x000000d9).into(),
            secondary: rgba(0x00000080).into(),
            tertiary: rgba(0x00000042).into(),
            separator: rgba(0x0000001a).into(),
            hover: rgba(0x00000012).into(),
            field: rgba(0x0000000f).into(),
            accent: accent(1.0),
            on_accent: rgba(0xffffffff).into(),
            on_accent_secondary: rgba(0xffffffbf).into(),
            selection: accent(0.3),
        },
    }
}
