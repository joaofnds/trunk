//! The instance's own clipboard, so nothing it copies replaces what the user
//! copied, and nothing they copied is pasted into it.

use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, Imp, Sel};
use objc2::{ClassType, msg_send, sel};
use objc2_app_kit::{NSPasteboard, NSPasteboardNameGeneral, NSPasteboardTypeString};
use objc2_foundation::NSString;
use serde_json::{Value, json};

use super::main_thread::on_main;
use crate::drive::Result;

/// `+[NSPasteboard pasteboardWithName:]` as `AppKit` wrote it.
static WITH_NAME: OnceLock<WithName> = OnceLock::new();

/// Has everything in the app that asks for the general pasteboard, the
/// clipboard plugin and the page's own copy and paste alike, get one that
/// belongs to this process.
pub(crate) fn keep_own_clipboard() {
    let general = NSPasteboard::class()
        .class_method(sel!(generalPasteboard))
        .expect("AppKit has always had generalPasteboard");
    let with_name = NSPasteboard::class()
        .class_method(sel!(pasteboardWithName:))
        .expect("AppKit has always had pasteboardWithName:");

    // SAFETY: each replacement has the receiver, selector, arguments and return
    // type of the method it replaces, and the one kept is called as what it is.
    unsafe {
        let _ = WITH_NAME.set(std::mem::transmute::<Imp, WithName>(
            with_name.implementation(),
        ));
        with_name.set_implementation(std::mem::transmute::<WithName, Imp>(own_with_name));
        general.set_implementation(std::mem::transmute::<General, Imp>(own_general));
    }
}

type General = extern "C-unwind" fn(&AnyClass, Sel) -> *mut NSPasteboard;
type WithName = extern "C-unwind" fn(&AnyClass, Sel, &NSString) -> *mut NSPasteboard;

extern "C-unwind" fn own_general(class: &AnyClass, _selector: Sel) -> *mut NSPasteboard {
    named(class, &own_name())
}

extern "C-unwind" fn own_with_name(
    class: &AnyClass,
    _selector: Sel,
    name: &NSString,
) -> *mut NSPasteboard {
    // SAFETY: AppKit's own constant, which lives as long as the process.
    let general = unsafe { NSPasteboardNameGeneral };
    if name == general {
        named(class, &own_name())
    } else {
        named(class, name)
    }
}

fn named(class: &AnyClass, name: &NSString) -> *mut NSPasteboard {
    let with_name = WITH_NAME
        .get()
        .expect("keep_own_clipboard keeps it before it replaces either method");
    with_name(class, sel!(pasteboardWithName:), name)
}

fn own_name() -> Retained<NSString> {
    NSString::from_str(&format!("trunk-drive-{}", std::process::id()))
}

/// The text the instance last copied, or null when it copied none.
pub(crate) fn clipboard() -> Result<Value> {
    on_main(|_| {
        // SAFETY: AppKit's own constant, which lives as long as the process.
        let text = unsafe { NSPasteboardTypeString };
        let copied = NSPasteboard::generalPasteboard().stringForType(text);
        json!(copied.map(|text| text.to_string()))
    })
}

/// Puts `text` on the instance's clipboard, for the app to paste.
pub(crate) fn set_clipboard(text: String) -> Result<Value> {
    on_main(move |_| {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        // SAFETY: AppKit's own constant, which lives as long as the process.
        let kind = unsafe { NSPasteboardTypeString };
        if !pasteboard.setString_forType(&NSString::from_str(&text), kind) {
            return Err("AppKit refused the text".into());
        }
        Ok(Value::Null)
    })?
}

/// Gives the clipboard back to the pasteboard server, which keeps a named one
/// until the user logs out.
pub(crate) fn release_clipboard() {
    let own = NSPasteboard::generalPasteboard();

    // SAFETY: every NSPasteboard has releaseGlobally, which takes and returns
    // nothing, and nothing uses the pasteboard after it.
    let () = unsafe { msg_send![&own, releaseGlobally] };
}
