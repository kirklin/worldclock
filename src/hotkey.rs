use std::ffi::c_void;
use std::ptr;

use futures::channel::mpsc::UnboundedSender;
use gpui::Modifiers;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEventType};
use serde::{Deserialize, Serialize};

use crate::status_item::Event;

const COMMAND: u32 = 0x0100;
const SHIFT: u32 = 0x0200;
const OPTION: u32 = 0x0800;
const CONTROL: u32 = 0x1000;
const KEYBOARD_CLASS: u32 = u32::from_be_bytes(*b"keyb");
const HOTKEY_PRESSED: u32 = 5;
const SIGNATURE: u32 = u32::from_be_bytes(*b"wclk");

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

#[repr(C)]
struct HotkeyId {
    signature: u32,
    id: u32,
}

type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        type_count: usize,
        types: *const EventType,
        user_data: *mut c_void,
        handler_ref: *mut *mut c_void,
    ) -> i32;
    fn RemoveEventHandler(handler_ref: *mut c_void) -> i32;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        id: HotkeyId,
        target: *mut c_void,
        options: u32,
        hotkey_ref: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(hotkey_ref: *mut c_void) -> i32;
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Hotkey {
    pub key_code: u32,
    pub modifiers: u32,
    pub label: String,
}

impl Hotkey {
    pub fn new(key_code: u32, key: &str, modifiers: &Modifiers) -> Option<Self> {
        if !(modifiers.platform || modifiers.control || modifiers.alt) {
            return None;
        }
        let mut flags = 0;
        let mut label = String::new();
        for (held, flag, symbol) in [
            (modifiers.control, CONTROL, '⌃'),
            (modifiers.alt, OPTION, '⌥'),
            (modifiers.shift, SHIFT, '⇧'),
            (modifiers.platform, COMMAND, '⌘'),
        ] {
            if held {
                flags |= flag;
                label.push(symbol);
            }
        }
        match key {
            "space" => label.push_str("Space"),
            "enter" => label.push('↩'),
            "tab" => label.push('⇥'),
            "left" => label.push('←'),
            "right" => label.push('→'),
            "up" => label.push('↑'),
            "down" => label.push('↓'),
            key => label.push_str(&key.to_uppercase()),
        }
        Some(Self {
            key_code,
            modifiers: flags,
            label,
        })
    }

    pub fn from_current_event(key: &str, modifiers: &Modifiers) -> Option<Self> {
        let application = NSApplication::sharedApplication(MainThreadMarker::new()?);
        let event = application.currentEvent()?;
        if event.r#type() != NSEventType::KeyDown {
            return None;
        }
        Self::new(event.keyCode().into(), key, modifiers)
    }
}

extern "C" fn pressed(_: *mut c_void, _: *mut c_void, events: *mut c_void) -> i32 {
    let events = unsafe { &*events.cast::<UnboundedSender<Event>>() };
    let _ = events.unbounded_send(Event::HotkeyPressed);
    0
}

pub struct Registration {
    hotkey: *mut c_void,
    handler: *mut c_void,
    events: *mut UnboundedSender<Event>,
}

impl Registration {
    pub fn new(hotkey: &Hotkey, events: UnboundedSender<Event>) -> Option<Self> {
        let events = Box::into_raw(Box::new(events));
        let mut registration = Self {
            hotkey: ptr::null_mut(),
            handler: ptr::null_mut(),
            events,
        };
        let kind = EventType {
            class: KEYBOARD_CLASS,
            kind: HOTKEY_PRESSED,
        };
        let id = HotkeyId {
            signature: SIGNATURE,
            id: 1,
        };
        let registered = unsafe {
            let target = GetApplicationEventTarget();
            InstallEventHandler(
                target,
                pressed,
                1,
                &kind,
                events.cast(),
                &mut registration.handler,
            ) == 0
                && RegisterEventHotKey(
                    hotkey.key_code,
                    hotkey.modifiers,
                    id,
                    target,
                    0,
                    &mut registration.hotkey,
                ) == 0
        };
        registered.then_some(registration)
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        unsafe {
            if !self.hotkey.is_null() {
                UnregisterEventHotKey(self.hotkey);
            }
            if !self.handler.is_null() {
                RemoveEventHandler(self.handler);
            }
            drop(Box::from_raw(self.events));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_lists_modifiers_in_menu_order() {
        let modifiers = Modifiers {
            platform: true,
            alt: true,
            ..Default::default()
        };
        let hotkey = Hotkey::new(17, "t", &modifiers).unwrap();
        assert_eq!(hotkey.label, "⌥⌘T");
        assert_eq!(hotkey.modifiers, OPTION | COMMAND);
    }

    #[test]
    fn plain_keys_are_refused() {
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        assert_eq!(Hotkey::new(17, "t", &shift), None);
        assert_eq!(Hotkey::new(17, "t", &Modifiers::default()), None);
    }
}
