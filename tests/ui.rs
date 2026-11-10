use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::time::Duration;

use gpui::{
    App, AppContext, Application, AsyncApp, Bounds, Keystroke, Pixels, Window, point, px,
};
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, Message};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSBitmapImageFileType, NSBitmapImageRep, NSEvent, NSEventModifierFlags, NSEventType,
    NSStatusBarButton, NSView,
};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSDictionary, NSPoint, NSProcessInfo};
use worldclock::app::{self, AppState};
use worldclock::panel;
use worldclock::settings::{self, Clock, Settings};
use worldclock::system::{self, Language};
use worldclock::{assets, describe};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCreateImage(
        bounds: CGRect,
        list_option: u32,
        window_id: u32,
        image_option: u32,
    ) -> *mut CGImage;
}

const ON_SCREEN_ONLY: u32 = 1;
const FIRST_CLOCK_TOP: f32 = 66.;
const CLOCK_ROW: f32 = 46.;
const MENU_ROW: f32 = 24.;
const SEPARATOR: f32 = 11.;

fn capture(rect: Bounds<Pixels>, path: &Path) {
    let rect = CGRect {
        origin: CGPoint {
            x: f32::from(rect.origin.x) as f64,
            y: f32::from(rect.origin.y) as f64,
        },
        size: CGSize {
            width: f32::from(rect.size.width) as f64,
            height: f32::from(rect.size.height) as f64,
        },
    };
    let image = unsafe { CGWindowListCreateImage(rect, ON_SCREEN_ONLY, 0, 0) };
    let image = unsafe { CFRetained::from_raw(NonNull::new(image).expect("capture failed")) };
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .expect("cannot encode png");
    std::fs::write(path, png.to_vec()).expect("cannot write screenshot");
}

fn clock(zone: &str, zh: &str, en: &str) -> Clock {
    Clock {
        zone: zone.into(),
        zh: zh.into(),
        en: en.into(),
    }
}

async fn wait(cx: &mut AsyncApp, milliseconds: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(milliseconds))
        .await;
}

fn with_panel<R>(cx: &mut AsyncApp, update: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    let panel = cx
        .update(|cx| app::panel_window(cx))
        .unwrap()
        .expect("panel is not open");
    cx.update_window(panel.into(), |_, window, cx| update(window, cx))
        .unwrap()
}

fn settings(cx: &mut AsyncApp) -> Settings {
    cx.update(|cx| cx.global::<AppState>().settings.clone())
        .unwrap()
}

fn title(cx: &mut AsyncApp) -> Option<String> {
    cx.update(|cx| app::menu_bar_title(cx)).unwrap()
}

fn key(cx: &mut AsyncApp, keystroke: &str) {
    let keystroke = Keystroke::parse(keystroke).unwrap();
    with_panel(cx, |window, cx| {
        assert!(window.dispatch_keystroke(keystroke, cx));
    });
}

fn send_mouse_event(kind: NSEventType, x: f32, y: f32) {
    let mtm = MainThreadMarker::new().unwrap();
    let window = NSApplication::sharedApplication(mtm)
        .windows()
        .iter()
        .find(|window| window.isVisible() && window.frame().size.width == panel::WIDTH as f64)
        .expect("panel window is not on screen");
    let location = NSPoint {
        x: x as f64,
        y: window.frame().size.height - y as f64,
    };
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        location,
        NSEventModifierFlags::empty(),
        NSProcessInfo::processInfo().systemUptime(),
        window.windowNumber(),
        None,
        0,
        1,
        1.0,
    )
    .expect("cannot create mouse event");
    if kind == NSEventType::MouseMoved {
        window
            .firstResponder()
            .expect("panel has no first responder")
            .mouseMoved(&event);
    } else {
        window.sendEvent(&event);
    }
}

fn find_status_button(view: &NSView) -> Option<Retained<NSStatusBarButton>> {
    if let Some(button) = view.downcast_ref::<NSStatusBarButton>() {
        return Some(button.retain());
    }
    view.subviews()
        .iter()
        .find_map(|subview| find_status_button(&subview))
}

fn click_status_item() {
    let mtm = MainThreadMarker::new().unwrap();
    let button = NSApplication::sharedApplication(mtm)
        .windows()
        .iter()
        .filter_map(|window| window.contentView())
        .find_map(|view| find_status_button(&view))
        .expect("status item button is not on screen");
    unsafe { button.performClick(None) };
}

fn move_mouse(x: f32, y: f32) {
    send_mouse_event(NSEventType::MouseMoved, x, y);
}

async fn click(cx: &mut AsyncApp, x: f32, y: f32) {
    move_mouse(x, y);
    wait(cx, 100).await;
    send_mouse_event(NSEventType::LeftMouseDown, x, y);
    send_mouse_event(NSEventType::LeftMouseUp, x, y);
    wait(cx, 300).await;
}

fn panel_bounds(cx: &mut AsyncApp) -> Bounds<Pixels> {
    with_panel(cx, |window, _| window.bounds())
}

fn capture_panel(cx: &mut AsyncApp, directory: &Path, name: &str) {
    let bounds = panel_bounds(cx);
    let margin = px(24.);
    let rect = Bounds::from_corners(
        point(bounds.left() - margin, px(0.)),
        point(bounds.right() + margin, bounds.bottom() + margin),
    );
    capture(rect, &directory.join(name));
}

fn set_appearance(dark: bool) {
    let mtm = MainThreadMarker::new().unwrap();
    let name = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    let appearance = NSAppearance::appearanceNamed(name).unwrap();
    NSApplication::sharedApplication(mtm).setAppearance(Some(&appearance));
}

async fn scenario(cx: &mut AsyncApp, directory: PathBuf) {
    let language = Language::current();
    wait(cx, 800).await;

    let expected = describe::menu_bar_title(&settings(cx), language, system::unix_now());
    assert_eq!(title(cx), expected);
    let tokyo = match language {
        Language::Chinese => "东京 ",
        Language::English => "Tokyo ",
    };
    assert!(title(cx).unwrap().starts_with(tokyo));
    let screen = cx
        .update(|cx| cx.primary_display().unwrap().bounds())
        .unwrap();
    let menu_bar = Bounds::from_corners(
        point(screen.right() - px(700.), px(0.)),
        point(screen.right(), px(40.)),
    );
    capture(menu_bar, &directory.join("01-menu-bar.png"));

    click_status_item();
    wait(cx, 800).await;
    let bounds = panel_bounds(cx);
    assert_eq!(bounds.size.width, px(panel::WIDTH));
    assert_eq!(bounds.size.height, px(panel::height(3, None, false)));
    assert!(bounds.right() <= screen.right() - px(8.));
    let top = bounds.top();
    with_panel(cx, |window, _| assert!(window.is_window_active()));
    capture_panel(cx, &directory, "02-panel.png");

    for dark in [true, false] {
        set_appearance(dark);
        wait(cx, 600).await;
        let name = if dark { "03-panel-dark.png" } else { "04-panel-light.png" };
        capture_panel(cx, &directory, name);
    }
    cx.update(|_| {
        let mtm = MainThreadMarker::new().unwrap();
        NSApplication::sharedApplication(mtm).setAppearance(None);
    })
    .unwrap();

    for character in ["s", "a", "n", "space", "f"] {
        key(cx, character);
    }
    wait(cx, 500).await;
    let bounds = panel_bounds(cx);
    assert_eq!(bounds.top(), top);
    assert!(bounds.size.height < px(panel::height(3, None, false)));
    capture_panel(cx, &directory, "05-search.png");

    key(cx, "enter");
    wait(cx, 500).await;
    let current = settings(cx);
    assert_eq!(current.clocks.len(), 4);
    assert_eq!(current.pinned_clock().unwrap().en, "San Francisco");
    assert_eq!(panel_bounds(cx).size.height, px(panel::height(4, None, false)));
    assert_eq!(panel_bounds(cx).top(), top);
    capture_panel(cx, &directory, "06-added.png");

    for character in ["x", "q", "z", "x"] {
        key(cx, character);
    }
    wait(cx, 400).await;
    capture_panel(cx, &directory, "07-no-results.png");
    key(cx, "escape");
    wait(cx, 400).await;
    assert!(cx.update(|cx| app::panel_window(cx).is_some()).unwrap());

    for character in ["l", "o", "n"] {
        key(cx, character);
    }
    wait(cx, 300).await;
    key(cx, "down");
    key(cx, "up");
    wait(cx, 300).await;
    capture_panel(cx, &directory, "08-search-added.png");
    key(cx, "escape");
    wait(cx, 300).await;

    let row = |index: usize| FIRST_CLOCK_TOP + CLOCK_ROW * index as f32 + CLOCK_ROW / 2.;
    click(cx, 100., row(3)).await;
    assert_eq!(settings(cx).pinned_clock().unwrap().en, "Tokyo");
    assert!(title(cx).unwrap().starts_with(tokyo));

    let options_top = FIRST_CLOCK_TOP + CLOCK_ROW * 4. + SEPARATOR;
    let option = |index: usize| options_top + MENU_ROW * index as f32 + MENU_ROW / 2.;
    click(cx, 100., option(2)).await;
    assert!(settings(cx).show_seconds);
    assert_eq!(title(cx).unwrap().matches(':').count(), 2);
    click(cx, 100., option(0)).await;
    assert!(!settings(cx).show_city);
    assert!(!title(cx).unwrap().starts_with(tokyo));
    click(cx, 100., option(1)).await;
    assert!(settings(cx).show_weekday);
    click(cx, 100., option(3)).await;
    assert!(!settings(cx).use_24_hour);
    move_mouse(100., option(3));
    wait(cx, 300).await;
    capture_panel(cx, &directory, "09-options.png");
    capture(menu_bar, &directory.join("10-menu-bar-options.png"));
    wait(cx, 1100).await;
    assert_eq!(
        title(cx),
        describe::menu_bar_title(&settings(cx), language, system::unix_now())
    );
    for index in 0..4 {
        click(cx, 100., option(index)).await;
    }
    let current = settings(cx);
    assert!(current.show_city && !current.show_weekday);
    assert!(!current.show_seconds && current.use_24_hour);

    move_mouse(279., row(2));
    wait(cx, 300).await;
    capture_panel(cx, &directory, "11-row-hover.png");
    click(cx, 279., row(2)).await;
    let current = settings(cx);
    assert_eq!(current.clocks.len(), 3);
    assert!(current.clocks.iter().all(|clock| clock.en != "London"));
    assert_eq!(current.pinned_clock().unwrap().en, "Tokyo");
    assert_eq!(panel_bounds(cx).size.height, px(panel::height(3, None, false)));
    assert_eq!(panel_bounds(cx).top(), top);

    for _ in 0..3 {
        click(cx, 279., row(0)).await;
    }
    assert!(settings(cx).clocks.is_empty());
    assert_eq!(title(cx), None);
    capture_panel(cx, &directory, "12-empty.png");
    capture(menu_bar, &directory.join("13-menu-bar-empty.png"));

    assert_eq!(settings::load().unwrap(), settings(cx));

    key(cx, "escape");
    wait(cx, 100).await;
    assert!(cx.update(|cx| app::panel_window(cx).is_none()).unwrap());

    click_status_item();
    wait(cx, 50).await;
    assert!(
        cx.update(|cx| app::panel_window(cx).is_none()).unwrap(),
        "panel reopened right after closing"
    );
    wait(cx, 300).await;
    click_status_item();
    wait(cx, 500).await;
    assert!(cx.update(|cx| app::panel_window(cx).is_some()).unwrap());
    click_status_item();
    wait(cx, 100).await;
    assert!(cx.update(|cx| app::panel_window(cx).is_none()).unwrap());

    wait(cx, 300).await;
    click_status_item();
    wait(cx, 500).await;
    assert!(cx.update(|cx| app::panel_window(cx).is_some()).unwrap());
    NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).deactivate();
    wait(cx, 500).await;
    assert!(
        cx.update(|cx| app::panel_window(cx).is_none()).unwrap(),
        "panel stayed open after the application lost focus"
    );
}

fn main() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ui");
    let home = directory.join("home");
    if directory.exists() {
        std::fs::remove_dir_all(&directory).unwrap();
    }
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HOME", &home) };

    let mut initial = Settings::initial(clock("Asia/Tokyo", "东京", "Tokyo"), true);
    initial.add_and_pin(clock("Europe/London", "伦敦", "London"));
    initial.add_and_pin(clock("America/Los_Angeles", "洛杉矶", "Los Angeles"));
    initial.pin(0);
    settings::save(&initial);

    Application::new()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            app::init(cx);
            cx.spawn(async move |cx| {
                scenario(cx, directory.clone()).await;
                println!("ui scenario passed, screenshots in {}", directory.display());
                cx.update(|cx| cx.quit()).unwrap();
            })
            .detach();
        });
}
