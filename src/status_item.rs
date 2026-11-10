use futures::channel::mpsc::UnboundedSender;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSFont, NSFontWeightRegular, NSImage, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
    NSWorkspace, NSWorkspaceDidWakeNotification,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNumber, NSObject, NSObjectProtocol,
    NSSystemClockDidChangeNotification, NSSystemTimeZoneDidChangeNotification, NSUserDefaults,
    ns_string,
};

pub enum Event {
    Clicked,
    EnvironmentChanged,
}

struct Ivars {
    events: UnboundedSender<Event>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "WorldClockStatusTarget"]
    #[ivars = Ivars]
    struct Target;

    impl Target {
        #[unsafe(method(statusItemClicked:))]
        fn status_item_clicked(&self, _sender: Option<&AnyObject>) {
            self.send(Event::Clicked);
        }

        #[unsafe(method(environmentChanged:))]
        fn environment_changed(&self, _notification: &NSNotification) {
            self.send(Event::EnvironmentChanged);
        }
    }

    unsafe impl NSObjectProtocol for Target {}
);

impl Target {
    fn new(mtm: MainThreadMarker, events: UnboundedSender<Event>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { events });
        unsafe { msg_send![super(this), init] }
    }

    fn send(&self, event: Event) {
        self.ivars()
            .events
            .unbounded_send(event)
            .expect("event receiver is gone");
    }
}

pub struct Anchor {
    pub display: u32,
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
    pub fn new(mtm: MainThreadMarker, events: UnboundedSender<Event>) -> Self {
        let position_key = ns_string!("NSStatusItem Preferred Position hk.kirk.worldclock");
        let defaults = NSUserDefaults::standardUserDefaults();
        if defaults.objectForKey(position_key).is_none() {
            defaults.setDouble_forKey(0.0, position_key);
        }

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        item.setAutosaveName(Some(ns_string!("hk.kirk.worldclock")));

        let target = Target::new(mtm, events);
        let button = item.button(mtm).expect("status item has no button");
        let size = NSFont::menuBarFontOfSize(0.0).pointSize();
        let font = unsafe { NSFont::monospacedDigitSystemFontOfSize_weight(size, NSFontWeightRegular) };
        button.setFont(Some(&font));
        unsafe {
            button.setTarget(Some(&target));
            button.setAction(Some(sel!(statusItemClicked:)));

            let center = NSNotificationCenter::defaultCenter();
            for name in [
                NSSystemClockDidChangeNotification,
                NSSystemTimeZoneDidChangeNotification,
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

    fn button(&self) -> Retained<objc2_app_kit::NSStatusBarButton> {
        self.item.button(self.mtm).expect("status item has no button")
    }

    pub fn set_title(&self, title: Option<&str>) {
        let button = self.button();
        match title {
            Some(title) => {
                button.setImage(None);
                button.setTitle(&objc2_foundation::NSString::from_str(title));
            }
            None => {
                let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                    ns_string!("globe"),
                    None,
                )
                .expect("system symbol globe is missing");
                button.setTitle(ns_string!(""));
                button.setImage(Some(&image));
            }
        }
    }

    pub fn set_highlighted(&self, highlighted: bool) {
        self.button().highlight(highlighted);
    }

    pub fn anchor(&self) -> Anchor {
        let window = self.button().window().expect("status item is not on screen");
        let screen = window.screen().expect("status item window has no screen");
        let frame = window.frame();
        let screen_frame = screen.frame();
        let display = screen
            .deviceDescription()
            .objectForKey(ns_string!("NSScreenNumber"))
            .expect("screen has no display number")
            .downcast::<NSNumber>()
            .expect("display number is not a number")
            .unsignedIntValue();
        Anchor {
            display,
            left: (frame.origin.x - screen_frame.origin.x) as f32,
            top: (screen_frame.origin.y + screen_frame.size.height - frame.origin.y) as f32,
            screen_width: screen_frame.size.width as f32,
        }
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
