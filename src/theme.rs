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
    pub work: Hsla,
    pub awake: Hsla,
    pub night: Hsla,
    pub window: Hsla,
    pub card: Hsla,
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
            tint: rgba(0x1e1e1ed9).into(),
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
            work: accent(1.0),
            awake: accent(0.42),
            night: rgba(0xffffff1f).into(),
            window: rgba(0x1e1e1eff).into(),
            card: rgba(0xffffff0d).into(),
        },
        WindowAppearance::Light | WindowAppearance::VibrantLight => Theme {
            tint: rgba(0xf6f6f6d9).into(),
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
            work: accent(1.0),
            awake: accent(0.36),
            night: rgba(0x0000001a).into(),
            window: rgba(0xf2f2f2ff).into(),
            card: rgba(0xffffffff).into(),
        },
    }
}
