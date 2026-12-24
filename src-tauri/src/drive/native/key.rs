//! Key presses and text given to the page.

use objc2::msg_send;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSMenu, NSMenuItem, NSWindow,
};
use objc2_foundation::{NSNotFound, NSPoint, NSProcessInfo, NSRange, NSString};
use serde_json::Value;

use super::main_thread::{WebViewAddress, on_main};
use super::undo_step::end_the_undo_step;
use super::window::open_window;
use crate::drive::Result;
use crate::drive_key::{Held, Key};

/// Presses `combo`, such as `ArrowDown` or `Meta+Shift+z`, the way `AppKit`
/// gives a key to the key window ("The Path of Key Events" in Apple's Cocoa
/// Event Handling Guide): one held with Command or Control is offered as a key
/// equivalent first, and any other goes to the page as typing does. The drive
/// window is never the application's key window, since it never takes focus, so
/// the drive hands the press to it by name.
///
/// The page's `WKWebView` claims every key equivalent and passes one the page
/// leaves on to the whole menu bar, where Cmd+Q quit the drive instance. So a
/// key that a menu item outside the Edit menu owns, Quit, Minimize, Enter Full
/// Screen and the rest, is refused.
pub(crate) fn press_key(webview: WebViewAddress, combo: &str) -> Result<Value> {
    let key: Key = combo.parse()?;
    end_the_undo_step(webview)?;
    on_main(move |main| {
        let menu_bar = NSApplication::sharedApplication(main)
            .mainMenu()
            .ok_or("the app has no menu bar")?;
        if let Some(owner) = owner_outside_edit(&menu_bar, key) {
            return Err(
                format!("{owner} owns that key, which the page would pass on to it").into(),
            );
        }

        let view = webview.webview(main);
        let window = open_window(view)?;
        let down = event(&window, NSEventType::KeyDown, key)?;
        let up = event(&window, NSEventType::KeyUp, key)?;

        let equivalent = key.held.meta || key.held.ctrl;
        if !(equivalent && window.performKeyEquivalent(&down)) {
            view.keyDown(&down);
        }
        view.keyUp(&up);
        Ok(Value::Null)
    })?
}

/// Types `text` where the page's caret is, as an input method hands over what
/// it composed, so any character arrives whatever the user's keyboard layout.
pub(crate) fn insert_text(webview: WebViewAddress, text: String) -> Result<Value> {
    end_the_undo_step(webview)?;
    on_main(move |main| {
        let view = webview.webview(main);
        open_window(view)?;
        let text = NSString::from_str(&text);
        let at_the_caret = NSRange::new(NSNotFound.cast_unsigned(), 0);

        // SAFETY: WKWebView is an NSTextInputClient, whose insertText takes a
        // string and the range it replaces, where NSNotFound is the caret.
        let () = unsafe { msg_send![view, insertText: &*text, replacementRange: at_the_caret] };
        Ok(Value::Null)
    })?
}

fn event(window: &NSWindow, kind: NSEventType, key: Key) -> Result<Retained<NSEvent>> {
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind,
        NSPoint::ZERO,
        flags_of(key),
        NSProcessInfo::processInfo().systemUptime(),
        window.windowNumber(),
        None,
        &NSString::from_str(&key.typed.to_string()),
        &NSString::from_str(&key.label.to_string()),
        false,
        key.code,
    )
    .ok_or_else(|| "AppKit made no key event".into())
}

/// `AppKit` marks every key it gives a private-use character, such as an arrow,
/// as a function key.
fn flags_of(key: Key) -> NSEventModifierFlags {
    let mut flags = held_flags(key.held);
    flags.set(
        NSEventModifierFlags::Function,
        ('\u{f700}'..='\u{f8ff}').contains(&key.typed),
    );
    flags
}

pub(super) fn held_flags(held: Held) -> NSEventModifierFlags {
    let mut flags = NSEventModifierFlags::empty();
    flags.set(NSEventModifierFlags::Command, held.meta);
    flags.set(NSEventModifierFlags::Shift, held.shift);
    flags.set(NSEventModifierFlags::Control, held.ctrl);
    flags.set(NSEventModifierFlags::Option, held.alt);
    flags
}

/// The title of the menu item outside the Edit menu whose key equivalent is
/// `key`, as "Trunk > Quit Trunk", searched from the menu bar down.
fn owner_outside_edit(menu_bar: &NSMenu, key: Key) -> Option<String> {
    (0..menu_bar.numberOfItems())
        .filter_map(|index| menu_bar.itemAtIndex(index))
        .filter(|item| item.title().to_string() != "Edit")
        .find_map(|item| owner_in(&item, key, ""))
}

fn owner_in(item: &NSMenuItem, key: Key, parents: &str) -> Option<String> {
    let path = format!("{parents}{}", item.title());
    if is_equivalent(item, key) {
        return Some(path);
    }

    let menu = item.submenu()?;
    (0..menu.numberOfItems())
        .filter_map(|index| menu.itemAtIndex(index))
        .find_map(|child| owner_in(&child, key, &format!("{path} > ")))
}

/// Whether `item`'s key equivalent is `key`. `AppKit` reads an uppercase key
/// equivalent as one that needs Shift, and a symbol only Shift types says so
/// itself, whether or not its mask does.
fn is_equivalent(item: &NSMenuItem, key: Key) -> bool {
    let equivalent = item.keyEquivalent().to_string();
    let mut chars = equivalent.chars();
    let (Some(owned), None) = (chars.next(), chars.next()) else {
        return false;
    };

    let modifiers = NSEventModifierFlags::Command
        | NSEventModifierFlags::Shift
        | NSEventModifierFlags::Control
        | NSEventModifierFlags::Option;
    let mut mask = item.keyEquivalentModifierMask() & modifiers;
    let shifted = owned.is_ascii_uppercase() || (!owned.is_ascii_lowercase() && key.held.shift);
    if shifted {
        mask |= NSEventModifierFlags::Shift;
    }
    owned.eq_ignore_ascii_case(&key.label) && mask == held_flags(key.held)
}
