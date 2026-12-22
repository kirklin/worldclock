use futures::channel::mpsc::UnboundedSender;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationDidChangeScreenParametersNotification, NSEventMask,
    NSEventModifierFlags, NSEventType, NSFont, NSFontWeightRegular, NSImage, NSMenu, NSMenuItem,
    NSStatusBar, NSStatusBarButton, NSStatusItem, NSVariableStatusItemLength,
    NSWindowOcclusionState, NSWorkspace, NSWorkspaceDidWakeNotification,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNumber, NSObject, NSObjectProtocol, NSPoint, NSString,
    NSSystemClockDidChangeNotification, NSSystemTimeZoneDidChangeNotification, NSUserDefaults,
    ns_string,
};

use crate::strings::Strings;

const MENU_GAP: f64 = 6.;

pub enum Event {
    Clicked,
    HotkeyPressed,
    SettingsChosen,
    QuitChosen,
    EnvironmentChanged,
}

struct Ivars {
    events: UnboundedSender<Event>,
    strings: &'static Strings,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "WorldClockStatusTarget"]
    #[ivars = Ivars]
    struct Target;

    impl Target {
        #[unsafe(method(statusItemClicked:))]
        fn status_item_clicked(&self, sender: &NSStatusBarButton) {
            if self.is_menu_click() {
                self.open_menu(sender);
            } else {
                self.send(Event::Clicked);
            }
        }

        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: Option<&AnyObject>) {
            self.send(Event::SettingsChosen);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: Option<&AnyObject>) {
            self.send(Event::QuitChosen);
        }

        #[unsafe(method(environmentChanged:))]
        fn environment_changed(&self, _notification: &NSNotification) {
            self.send(Event::EnvironmentChanged);
        }
    }

    unsafe impl NSObjectProtocol for Target {}
);

impl Target {
    fn new(
        mtm: MainThreadMarker,
        events: UnboundedSender<Event>,
        strings: &'static Strings,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { events, strings });
        unsafe { msg_send![super(this), init] }
    }

    fn send(&self, event: Event) {
        let _ = self.ivars().events.unbounded_send(event);
    }

    fn is_menu_click(&self) -> bool {
        NSApplication::sharedApplication(self.mtm())
            .currentEvent()
            .is_some_and(|event| {
                let with_control = event.modifierFlags().contains(NSEventModifierFlags::Control);
                match event.r#type() {
                    NSEventType::RightMouseUp => true,
                    NSEventType::LeftMouseUp => with_control,
                    _ => false,
                }
            })
    }

    fn open_menu(&self, button: &NSStatusBarButton) {
        let mtm = self.mtm();
        let strings = self.ivars().strings;
        let menu = NSMenu::new(mtm);
        let add = |title: &str, action, key: &str| {
            let item = unsafe {
                menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(title),
                    Some(action),
                    &NSString::from_str(key),
                )
            };
            unsafe { item.setTarget(Some(self)) };
        };
        add(strings.open_settings, sel!(openSettings:), ",");
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(strings.quit, sel!(quit:), "q");
        let below = NSPoint::new(0., button.bounds().size.height + MENU_GAP);
        menu.popUpMenuPositioningItem_atLocation_inView(None, below, Some(button));
    }
}

pub struct Anchor {
    pub display: u64,
    pub left: f32,
    pub top: f32,
    pub screen_width: f32,
}

pub struct StatusItem {
    item: Retained<NSStatusItem>,
    target: Retained<Target>,
    mtm: MainThreadMarker,
}

impl StatusItem {
    pub fn new(
        mtm: MainThreadMarker,
        events: UnboundedSender<Event>,
        strings: &'static Strings,
    ) -> Self {
        let position_key = ns_string!("NSStatusItem Preferred Position hk.kirk.worldclock");
        let defaults = NSUserDefaults::standardUserDefaults();
        if defaults.objectForKey(position_key).is_none() {
            defaults.setDouble_forKey(0.0, position_key);
        }

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        item.setAutosaveName(Some(ns_string!("hk.kirk.worldclock")));

        let target = Target::new(mtm, events, strings);
        let button = item.button(mtm).expect("status item has no button");
        let size = NSFont::menuBarFontOfSize(0.0).pointSize();
        let font =
            unsafe { NSFont::monospacedDigitSystemFontOfSize_weight(size, NSFontWeightRegular) };
        button.setFont(Some(&font));
        unsafe {
            button.setTarget(Some(&target));
            button.setAction(Some(sel!(statusItemClicked:)));
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);

            let center = NSNotificationCenter::defaultCenter();
            for name in [
                NSSystemClockDidChangeNotification,
                NSSystemTimeZoneDidChangeNotification,
                NSApplicationDidChangeScreenParametersNotification,
            ] {
                center.addObserver_selector_name_object(
                    &target,
                    sel!(environmentChanged:),
                    Some(name),
                    None,
                );
            }
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserver_selector_name_object(
                    &target,
                    sel!(environmentChanged:),
                    Some(NSWorkspaceDidWakeNotification),
                    None,
                );
        }

        Self { item, target, mtm }
    }

    fn button(&self) -> Retained<NSStatusBarButton> {
        self.item.button(self.mtm).expect("status item has no button")
    }

    pub fn set_title(&self, title: Option<&str>) {
        let button = self.button();
        match title {
            Some(title) => {
                button.setImage(None);
                button.setTitle(&NSString::from_str(title));
            }
            None => {
                let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                    ns_string!("globe"),
                    Some(ns_string!("World Clock")),
                )
                .expect("system symbol globe is missing");
                button.setTitle(ns_string!(""));
                button.setImage(Some(&image));
            }
        }
    }

    pub fn is_visible(&self) -> bool {
        self.button().window().is_some_and(|window| {
            window
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible)
        })
    }

    pub fn set_highlighted(&self, highlighted: bool) {
        self.button().highlight(highlighted);
    }

    pub fn anchor(&self) -> Option<Anchor> {
        let window = self.button().window()?;
        let screen = window.screen()?;
        let frame = window.frame();
        let screen_frame = screen.frame();
        let display = screen
            .deviceDescription()
            .objectForKey(ns_string!("NSScreenNumber"))?
            .downcast::<NSNumber>()
            .ok()?
            .unsignedLongLongValue();
        Some(Anchor {
            display,
            left: (frame.origin.x - screen_frame.origin.x) as f32,
            top: (screen_frame.origin.y + screen_frame.size.height - frame.origin.y) as f32,
            screen_width: screen_frame.size.width as f32,
        })
    }
}

impl Drop for StatusItem {
    fn drop(&mut self) {
        unsafe {
            NSNotificationCenter::defaultCenter().removeObserver(&self.target);
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(&self.target);
        }
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}
