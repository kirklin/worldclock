pub mod app;
pub mod assets;
pub mod cities;
pub mod describe;
pub mod hotkey;
pub mod login;
pub mod panel;
pub mod planner;
pub mod preferences;
pub mod settings;
pub mod status_item;
pub mod strings;
pub mod system;
pub mod text_input;
pub mod theme;
pub mod widgets;

pub fn run() {
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(app::init);
}
