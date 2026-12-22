use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::time::Duration;

use gpui::{App, AppContext, AsyncApp, Bounds, Keystroke, Modifiers, Pixels, Window, point, px};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, Message, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSBitmapImageFileType, NSBitmapImageRep, NSEvent, NSEventModifierFlags, NSEventType,
    NSStatusBarButton, NSView, NSWindow, NSWorkspace,
};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSDictionary, NSPoint, NSProcessInfo, NSString};
use worldclock::app::{self, AppState};
use worldclock::hotkey::Hotkey;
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

async fn wait(cx: &mut AsyncApp, milliseconds: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(milliseconds))
        .await;
}

#[track_caller]
fn with_panel<R>(cx: &mut AsyncApp, update: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    let panel = cx
        .update(|cx| app::panel_window(cx))
        .unwrap_or_else(|| {
            let front = NSWorkspace::sharedWorkspace().frontmostApplication();
            let front = front.and_then(|front| front.localizedName());
            panic!("panel is not open, the front application is {front:?}")
        });
    cx.update_window(panel.into(), |_, window, cx| update(window, cx))
        .unwrap()
}

fn settings(cx: &mut AsyncApp) -> Settings {
    cx.update(|cx| cx.global::<AppState>().settings.clone())
}

fn title(cx: &mut AsyncApp) -> Option<String> {
    cx.update(|cx| app::menu_bar_title(cx))
}

fn key(cx: &mut AsyncApp, keystroke: &'static str) {
    let keystroke = Keystroke::parse(keystroke).unwrap();
    with_panel(cx, |window, cx| {
        assert!(window.dispatch_keystroke(keystroke, cx));
    });
}

fn panel_view() -> Retained<NSWindow> {
    let mtm = MainThreadMarker::new().unwrap();
    NSApplication::sharedApplication(mtm)
        .windows()
        .iter()
        .find(|window| window.isVisible() && window.frame().size.width == panel::WIDTH as f64)
        .expect("panel window is not on screen")
}

fn send_mouse_event(kind: NSEventType, x: f32, y: f32) {
    let window = panel_view();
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
            .contentView()
            .expect("panel has no content")
            .subviews()
            .iter()
            .for_each(|view| view.mouseMoved(&event));
    } else {
        window.sendEvent(&event);
    }
}

fn read_aloud(element: &AnyObject, spoken: &mut Vec<String>) {
    unsafe {
        let title: Option<Retained<NSString>> = msg_send![element, accessibilityTitle];
        let role: Option<Retained<NSString>> = msg_send![element, accessibilityRole];
        if let Some(role) = role {
            spoken.push(format!("{role}: {}", title.unwrap_or_default()));
        }
        let children: Option<Retained<NSArray<AnyObject>>> =
            msg_send![element, accessibilityChildren];
        for child in children.iter().flat_map(|children| children.iter()) {
            read_aloud(&child, spoken);
        }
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

#[track_caller]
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
    wait(cx, 600).await;

    let expected =
        describe::menu_bar_title(&settings(cx), language, system::unix_now(), usize::MAX);
    assert_eq!(title(cx), expected);
    let tokyo = match language {
        Language::Chinese => "东京 ",
        Language::English => "Tokyo ",
    };
    assert!(title(cx).unwrap().starts_with(tokyo));
    let screen = cx.update(|cx| cx.primary_display().unwrap().bounds());

    let was_in_menu_bar = cx.update(|cx| cx.global::<AppState>().is_in_menu_bar());
    click_status_item();
    wait(cx, 700).await;
    let bounds = panel_bounds(cx);
    assert_eq!(bounds.size.width, px(panel::WIDTH));
    assert!(bounds.right() <= screen.right() - px(8.));
    let top = bounds.top();
    with_panel(cx, |window, _| assert!(window.is_window_active()));

    for dark in [true, false] {
        set_appearance(dark);
        wait(cx, 500).await;
        let name = if dark { "dark.png" } else { "light.png" };
        capture_panel(cx, &directory, name);
    }
    cx.update(|_| {
        let mtm = MainThreadMarker::new().unwrap();
        NSApplication::sharedApplication(mtm).setAppearance(None);
    });

    let content = panel_view().contentView().expect("panel has no content");
    read_aloud(&content, &mut Vec::new());
    wait(cx, 500).await;
    let mut spoken = Vec::new();
    read_aloud(&content, &mut spoken);
    std::fs::write(directory.join("spoken.txt"), spoken.join("\n")).unwrap();
    for role in ["AXSlider", "AXCheckBox", "AXButton", "AXTextField"] {
        assert!(
            spoken.iter().any(|line| line.starts_with(role)),
            "no {role} among {spoken:#?}"
        );
    }

    for character in ["s", "a", "n", "space", "f"] {
        key(cx, character);
    }
    wait(cx, 400).await;
    let searching = panel_bounds(cx);
    assert_eq!(searching.top(), top);
    assert!(searching.size.height < bounds.size.height);
    capture_panel(cx, &directory, "search.png");
    key(cx, "enter");
    wait(cx, 400).await;
    let current = settings(cx);
    assert_eq!(current.clocks.last().unwrap().en, "San Francisco");
    let grown = panel_bounds(cx);
    assert_eq!(grown.top(), top);
    assert_eq!(grown.size.height, bounds.size.height + px(panel::CLOCK_ROW_HEIGHT));

    let first_row = panel::PADDING + panel::FIELD_HEIGHT + 4. + panel::SECTION_HEADER_HEIGHT + 20.;
    click(cx, 100., first_row).await;
    wait(cx, 2600).await;
    capture_panel(cx, &directory, "hover.png");
    let current = settings(cx);
    assert_eq!(current.menu_bar_clocks(system::unix_now()).count(), 2);
    let (shown, in_menu_bar) = cx.update(|cx| {
        let state = cx.global::<AppState>();
        (
            state.menu_bar_shortage().unwrap_or(usize::MAX),
            state.is_in_menu_bar(),
        )
    });
    println!("menu bar has room for {shown} clocks");
    assert_eq!(
        title(cx),
        describe::menu_bar_title(&current, language, system::unix_now(), shown)
    );
    assert!(in_menu_bar || !was_in_menu_bar, "the clocks pushed the item out of the menu bar");
    assert_eq!(settings::load(&settings::path()).unwrap(), current);

    key(cx, "escape");
    wait(cx, 100).await;
    assert!(!is_open(cx));
    click_status_item();
    wait(cx, 50).await;
    assert!(!is_open(cx), "panel reopened right after closing");
    wait(cx, 300).await;
    click_status_item();
    wait(cx, 400).await;
    assert!(is_open(cx));
    click_status_item();
    wait(cx, 400).await;
    assert!(!is_open(cx));

    let modifiers = Modifiers {
        control: true,
        alt: true,
        shift: true,
        platform: true,
        ..Default::default()
    };
    const F19: u32 = 80;
    let hotkey = Hotkey::new(F19, "f19", &modifiers).unwrap();
    cx.update(|cx| app::set_hotkey(cx, Some(hotkey)));
    assert!(!cx.update(|cx| cx.global::<AppState>().hotkey_taken));
    cx.update(|cx| app::set_hotkey(cx, None));

    click_status_item();
    wait(cx, 400).await;
    key(cx, "cmd-,");
    wait(cx, 700).await;
    assert!(!is_open(cx), "panel stayed open behind the settings");
    let preferences = cx
        .update(|cx| app::preferences_window(cx))
        .expect("settings are not open");
    let bounds = cx
        .update_window(preferences.into(), |_, window, _| {
            assert!(window.is_window_active());
            window.bounds()
        })
        .unwrap();
    capture(bounds, &directory.join("settings.png"));
    cx.update_window(preferences.into(), |_, window, cx| {
        window.dispatch_keystroke(Keystroke::parse("cmd-w").unwrap(), cx)
    })
    .unwrap();
    wait(cx, 300).await;

    click_status_item();
    wait(cx, 400).await;
    assert!(is_open(cx));
    NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).deactivate();
    wait(cx, 400).await;
    assert!(!is_open(cx), "panel stayed open after the application lost focus");
}

fn is_open(cx: &mut AsyncApp) -> bool {
    cx.update(|cx| app::panel_window(cx).is_some())
}

fn main() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ui");
    let home = directory.join("home");
    if directory.exists() {
        std::fs::remove_dir_all(&directory).unwrap();
    }
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HOME", &home) };

    let tokyo = Clock::new("Asia/Tokyo", "东京", "Tokyo", Some("JP"));
    let mut initial = Settings::initial(tokyo, true);
    initial.add(Clock::new("Europe/London", "伦敦", "London", Some("GB")));
    initial.add(Clock::new("America/Los_Angeles", "洛杉矶", "Los Angeles", Some("US")));
    settings::save(&settings::path(), &initial).unwrap();

    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            app::init(cx);
            cx.spawn(async move |cx| {
                scenario(cx, directory.clone()).await;
                println!("ui scenario passed, screenshots in {}", directory.display());
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}
