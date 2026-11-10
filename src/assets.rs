use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub const CHECK: &str = "icons/check.svg";
pub const SEARCH: &str = "icons/search.svg";
pub const CLOSE: &str = "icons/close.svg";

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            CHECK => include_bytes!("../assets/icons/check.svg"),
            SEARCH => include_bytes!("../assets/icons/search.svg"),
            CLOSE => include_bytes!("../assets/icons/close.svg"),
            other => panic!("unknown asset {other}"),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
