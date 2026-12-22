use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        $(pub const $name: &str = concat!("icons/", $file);)*

        fn icon(path: &str) -> Option<&'static [u8]> {
            match path {
                $($name => Some(include_bytes!(concat!("../assets/icons/", $file))),)*
                _ => None,
            }
        }
    };
}

icons! {
    CHECK => "check.svg",
    CLOSE => "close.svg",
    COPY => "copy.svg",
    MINUS => "minus.svg",
    NEXT => "next.svg",
    PLUS => "plus.svg",
    PREVIOUS => "previous.svg",
    RENAME => "rename.svg",
    SEARCH => "search.svg",
    SETTINGS => "settings.svg",
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(icon(path).map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
