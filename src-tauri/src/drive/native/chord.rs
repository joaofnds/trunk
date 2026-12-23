//! Key presses offered to the page.

use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSMenu, NSMenuItem,
};
use objc2_foundation::{NSPoint, NSProcessInfo, NSString};
use serde_json::Value;

use super::main_thread::{WebViewAddress, on_main};
use crate::drive::Result;

/// Presses `chord`, a letter after any of `Meta+`, `Shift+`, `Ctrl+` and
/// `Alt+` as in `Meta+Shift+z`, the way `AppKit` offers a key equivalent to the
/// key window ("The Path of Key Events" in Apple's Cocoa Event Handling Guide).
/// The drive window is never the key window, since it never takes focus, and
/// `NSApplication` would hand the key to the menu bar alone, so the drive offers
/// it to the drive window by name.
///
/// The page's `WKWebView` claims every key so offered and passes one the page
/// leaves on to the whole menu bar, where Cmd+Q quit the drive instance. So a
/// chord that a menu item outside the Edit menu owns, Quit, Minimize, Enter Full
/// Screen and the rest, is refused, and whether the page took a chord shows only
/// in what the page did.
pub fn chord(webview: WebViewAddress, chord: String) -> Result<Value> {
    let chord = Chord::parse(&chord)?;
    on_main(move |main| {
        let menu_bar = NSApplication::sharedApplication(main)
            .mainMenu()
            .ok_or("the app has no menu bar")?;
        if let Some(owner) = owner_outside_edit(&menu_bar, chord) {
            return Err(
                format!("{owner} owns that chord, which the page would pass on to it").into(),
            );
        }
        let window = webview
            .webview(main)
            .window()
            .ok_or("the page has no window")?;
        let keys = NSString::from_str(&chord.typed.to_string());
        let time = NSProcessInfo::processInfo().systemUptime();
        let key = |kind| {
            NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::ZERO,
                chord.flags,
                time,
                window.windowNumber(),
                None,
                &keys,
                &keys,
                false,
                chord.code,
            )
            .ok_or("AppKit made no key event")
        };
        let (down, up) = (key(NSEventType::KeyDown)?, key(NSEventType::KeyUp)?);

        window.performKeyEquivalent(&down);
        window.sendEvent(&up);
        Ok(Value::Null)
    })?
}

/// The title of the menu item outside the Edit menu whose key equivalent is
/// `chord`, as "Trunk > Quit Trunk", searched from the menu bar down.
fn owner_outside_edit(menu_bar: &NSMenu, chord: Chord) -> Option<String> {
    (0..menu_bar.numberOfItems())
        .filter_map(|index| menu_bar.itemAtIndex(index))
        .filter(|item| item.title().to_string() != "Edit")
        .find_map(|item| owner_in(&item, chord, ""))
}

fn owner_in(item: &NSMenuItem, chord: Chord, parents: &str) -> Option<String> {
    let path = format!("{parents}{}", item.title());
    if chord.is_equivalent_of(item) {
        return Some(path);
    }

    let menu = item.submenu()?;
    (0..menu.numberOfItems())
        .filter_map(|index| menu.itemAtIndex(index))
        .find_map(|child| owner_in(&child, chord, &format!("{path} > ")))
}

/// A key press the drive can build: the held modifiers, the letter, its key
/// code on an ANSI keyboard, and the character it types.
#[derive(Clone, Copy)]
struct Chord {
    flags: NSEventModifierFlags,
    letter: char,
    code: u16,
    typed: char,
}

impl Chord {
    fn parse(chord: &str) -> Result<Self> {
        let (held, key) = chord.rsplit_once('+').unwrap_or(("", chord));
        let mut flags = NSEventModifierFlags::empty();
        for modifier in held.split('+').filter(|name| !name.is_empty()) {
            flags |= match modifier {
                "Meta" => NSEventModifierFlags::Command,
                "Shift" => NSEventModifierFlags::Shift,
                "Ctrl" => NSEventModifierFlags::Control,
                "Alt" => NSEventModifierFlags::Option,
                other => return Err(format!("{other} is not Meta, Shift, Ctrl or Alt").into()),
            };
        }

        let mut letters = key.chars();
        let (Some(letter), None) = (letters.next(), letters.next()) else {
            return Err(format!("{key} is not a lowercase letter").into());
        };
        let (_, code) = ANSI_LETTER_CODES
            .into_iter()
            .find(|&(candidate, _)| candidate == letter)
            .ok_or_else(|| format!("{key} is not a lowercase letter"))?;
        let typed = if flags.contains(NSEventModifierFlags::Shift) {
            letter.to_ascii_uppercase()
        } else {
            letter
        };
        Ok(Self {
            flags,
            letter,
            code,
            typed,
        })
    }

    /// Whether `item`'s key equivalent is this chord. `AppKit` reads an
    /// uppercase key equivalent as one that needs Shift.
    fn is_equivalent_of(self, item: &NSMenuItem) -> bool {
        let key = item.keyEquivalent().to_string();
        let mut chars = key.chars();
        let (Some(key), None) = (chars.next(), chars.next()) else {
            return false;
        };
        let mut flags = item.keyEquivalentModifierMask()
            & (NSEventModifierFlags::Command
                | NSEventModifierFlags::Shift
                | NSEventModifierFlags::Control
                | NSEventModifierFlags::Option);
        if key.is_ascii_uppercase() {
            flags |= NSEventModifierFlags::Shift;
        }
        key.to_ascii_lowercase() == self.letter && flags == self.flags
    }
}

/// Each letter with its virtual key code on an ANSI keyboard (`kVK_ANSI_A` and
/// the rest in Carbon's `Events.h`).
const ANSI_LETTER_CODES: [(char, u16); 26] = [
    ('a', 0),
    ('b', 11),
    ('c', 8),
    ('d', 2),
    ('e', 14),
    ('f', 3),
    ('g', 5),
    ('h', 4),
    ('i', 34),
    ('j', 38),
    ('k', 40),
    ('l', 37),
    ('m', 46),
    ('n', 45),
    ('o', 31),
    ('p', 35),
    ('q', 12),
    ('r', 15),
    ('s', 1),
    ('t', 17),
    ('u', 32),
    ('v', 9),
    ('w', 13),
    ('x', 7),
    ('y', 16),
    ('z', 6),
];
