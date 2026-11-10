pub mod app;
pub mod assets;
pub mod cities;
pub mod describe;
pub mod login;
pub mod panel;
pub mod settings;
pub mod status_item;
pub mod strings;
pub mod system;
pub mod text_input;
pub mod theme;

use gpui::Application;

pub fn run() {
    Application::new().with_assets(assets::Assets).run(app::init);
}
